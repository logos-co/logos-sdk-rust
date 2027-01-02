//! The bridge of logos-sdk-common's own example, as `lib.mkLogosRustHostBridge` writes it: what the generated code adds
//! to `logos_sdk::host`, whose own tests are in the SDK.
//!
//! The module is started and stopped through the table that the app gives to the Runtime, so by its real `_MODULE_init`
//! and `_MODULE_destroy`, over the SDK's stand-in Runtime (`lease_mock.rs`). Each case is one of the C++ bridge's
//! (`tests/host_bridge/test_app_bridge.cpp`) and has its name.

use goldens::{
    conform_probe_client, ledger_module_client, meter_module_client, sensor_module_client,
};
use host_bridge::app_bridge::{
    AppBridge, Ledger, Meter, Probe, RuntimeControl, Sensor,
    conform_probe_types::conform_probe,
    ledger_module_types::ledger,
    meter_module_types::meter,
    sensor_module_types::{metrics_types as sensor_metrics, sensor},
};
use logos_sdk as sdk;
use logos_sdk::abi::*;
use logos_sdk::failure::{ErrorCode, Failure};
use logos_sdk::host::{BindingState, HostBridge, NativeBinding, no_wait_thread};
use logos_sdk::provider::Event;
use logos_sdk::runtime_control::logos::runtime_control as rc;
use logos_sdk::typed::{BoundedText, to_cbor};
use mock::{Mock, MockCall, MockClock, MockHandle};
use std::ffi::{CStr, c_char, c_void};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

#[path = "../../../crates/logos-sdk/src/lease_mock.rs"]
#[allow(dead_code)]
mod mock;

const HUNG: Duration = Duration::from_secs(20);

const METER: [u8; 32] = meter_module_client::CONTRACT_ROOT;
const PROBE: [u8; 32] = conform_probe_client::CONTRACT_ROOT;
const LEDGER: [u8; 32] = ledger_module_client::CONTRACT_ROOT;
const SENSOR: [u8; 32] = sensor_module_client::CONTRACT_ROOT;

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

#[track_caller]
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + HUNG;
    while !done() {
        assert!(Instant::now() < end, "{what}");
        thread::sleep(Duration::from_millis(1));
    }
}

type Init =
    unsafe extern "C" fn(*const LogosModuleInitInput, *mut *mut LogosModuleContext) -> LogosResult;
type Destroy = unsafe extern "C" fn(*mut LogosModuleContext);

/// The app and its Runtime. The process has one bridge of this type, so the tests take turns.
struct App {
    m: &'static Mock,
    told: Arc<Mutex<Vec<String>>>,
    bridge: Option<AppBridge>,
    module: *mut LogosModuleContext,
    _turn: MutexGuard<'static, ()>,
}

impl App {
    fn new() -> Self {
        static TURN: Mutex<()> = Mutex::new(());
        let turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
        let m = Mock::new();
        App { m, told: Arc::default(), bridge: None, module: std::ptr::null_mut(), _turn: turn }
    }

    fn make(&self) -> Result<AppBridge, Failure> {
        let told = Arc::clone(&self.told);
        AppBridge::builder()
            .on_state(move |_, alias, _: &BindingState| told.lock().unwrap().push(alias.into()))
            .period(Duration::from_millis(2))
            .clock(MockClock(self.m))
            .build()
    }

    fn with_bridge() -> Self {
        let mut app = Self::new();
        app.bridge = Some(app.make().unwrap());
        app
    }

    fn running() -> Self {
        let mut app = Self::with_bridge();
        app.start().unwrap();
        app.b().wait_ready(HUNG).unwrap();
        app
    }

    fn b(&self) -> &AppBridge {
        self.bridge.as_ref().unwrap()
    }

    fn table() -> &'static NativeBinding {
        <AppBridge as HostBridge>::native()
    }

    /// The Runtime's part, over the table that it was given.
    fn start(&mut self) -> Result<(), ErrorCode> {
        unsafe extern "C" fn current(_: *mut c_void) -> *const LogosInvocationContext {
            std::ptr::null()
        }
        let state = (&raw const *self.m).cast_mut().cast();
        let input = LogosModuleInitInput {
            abi_version: LOGOS_MODULE_INIT_ABI_VERSION,
            struct_size: size_of::<LogosModuleInitInput>(),
            runtime_control: leak(self.m.binding()),
            publish_user_data: std::ptr::null_mut(),
            publish: None,
            state_dir: std::ptr::null(),
            configuration_cbor: std::ptr::null(),
            configuration_cbor_len: 0,
            invocation_access: LogosInvocationAccess { state, current: Some(current) },
        };
        let init = Self::table().symbol(c"logos_app_bridge_MODULE_init").unwrap();
        // SAFETY: the symbol with the contract's signature [SPEC INTERFACE §2.6], an input and an output for the time of
        // the call, and a binding that lasts.
        let r = unsafe { std::mem::transmute::<*const (), Init>(init)(&input, &mut self.module) };
        if r.code == LOGOS_OK { Ok(()) } else { Err(ErrorCode::from_raw(r.code).unwrap()) }
    }

    fn stop(&mut self) {
        let module = std::mem::replace(&mut self.module, std::ptr::null_mut());
        if !module.is_null() {
            let destroy = Self::table().symbol(c"logos_app_bridge_MODULE_destroy").unwrap();
            // SAFETY: as in `start`; an instance of it, destroyed once.
            unsafe { std::mem::transmute::<*const (), Destroy>(destroy)(module) };
        }
    }

    /// The handles of the routes for this contract: for the calls, then for the events.
    fn handles(&self, contract: [u8; 32]) -> Vec<&'static MockHandle> {
        let all = self.m.handles.lock().unwrap().clone();
        let of = |h: &&MockHandle| root_of(&self.m.request_of(h.route)) == contract;
        let mut its: Vec<_> = all.into_iter().filter(of).collect();
        its.sort_by_key(|h| self.m.request_of(h.route).access.methods != Some(Vec::new()));
        its.reverse();
        its
    }

    /// The calls that came for this contract.
    fn calls(&self, contract: [u8; 32]) -> Vec<&'static MockCall> {
        let of = |h: &MockHandle| root_of(&self.m.request_of(h.route)) == contract;
        let all = self.m.calls.lock().unwrap();
        all.iter().copied().filter(|c| c.handle.is_some_and(of)).collect()
    }

    #[track_caller]
    fn call(&self, contract: [u8; 32], i: usize) -> &'static MockCall {
        until("no such call is submitted", || {
            self.calls(contract).get(i).is_some_and(|c| c.submitted.load(SeqCst))
        });
        self.calls(contract)[i]
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if thread::panicking() {
            return;
        }
        self.stop();
        self.bridge = None;
        self.m.clean();
    }
}

fn root_of(r: &rc::EstablishRouteRequest) -> [u8; 32] {
    r.contract.schema_root
}

fn sorted(mut roots: Vec<[u8; 32]>) -> Vec<[u8; 32]> {
    roots.sort_unstable();
    roots
}

fn text<const A: u64, const B: u64>(s: &str) -> BoundedText<A, B> {
    BoundedText::new(s).unwrap()
}

fn volt(value: u64) -> Vec<u8> {
    let reading = meter::Reading { label: None, value };
    to_cbor(&meter::ReadResponse { label: text("volt"), reading })
}

#[test]
fn table_is_its_modules() {
    type Name = extern "C" fn() -> *const c_char;
    let table = App::table();
    assert_eq!(table.binding(), c"app_bridge");
    let name = table.symbol(c"logos_app_bridge_MODULE_name").unwrap();
    // SAFETY: the symbol with the contract's signature [SPEC INTERFACE §2.6]; its string is static.
    let name = unsafe { CStr::from_ptr(std::mem::transmute::<*const (), Name>(name)()) };
    assert_eq!(name, c"app_bridge");
    assert!(table.symbol(c"logos_app_bridge_MODULE_dispatch").is_none());
}

#[test]
fn module_needs_the_apps_object() {
    let mut app = App::new();
    assert_eq!(app.start(), Err(ErrorCode::NotReady));
    assert!(app.module.is_null());
    app.bridge = Some(app.make().unwrap());
    app.start().unwrap();
    app.b().wait_ready(HUNG).unwrap();
}

/// Each binding has a route for its methods and one for its events (DECISIONS G1532). Together they ask for what the
/// file lists, and each for an empty list of the other, which permits nothing.
#[test]
fn asks_for_exactly_what_the_file_lists() {
    let app = App::running();
    let want = [
        (
            METER,
            vec![meter_module_client::METHOD_ROOT_READ],
            vec![meter_module_client::EVENT_ROOT_CHANGED_EVENT],
        ),
        (PROBE, vec![conform_probe_client::METHOD_ROOT_COUNTS], vec![]),
        // Without `seal`, whose payload is marked: the provider is on another Runtime.
        (
            LEDGER,
            vec![
                ledger_module_client::METHOD_ROOT_POST,
                ledger_module_client::METHOD_ROOT_PROBE,
                ledger_module_client::METHOD_ROOT_WAIT,
            ],
            vec![ledger_module_client::EVENT_ROOT_POSTED_EVENT],
        ),
        (SENSOR, vec![sensor_module_client::METHOD_ROOT_CONFIGURE], vec![]),
    ];
    assert_eq!(app.m.opens.load(SeqCst), 6);
    for (contract, methods, events) in want {
        let asked: Vec<_> =
            app.handles(contract).iter().map(|h| app.m.request_of(h.route)).collect();
        assert_eq!(asked.len(), 1 + usize::from(!events.is_empty()));
        let roots = |list: &Option<Vec<_>>| -> Vec<[u8; 32]> {
            list.clone().expect("no list permits everything")
        };
        for r in &asked {
            assert_eq!(r.access.publish_events, r.access.subscribe_events);
            assert!(r.provider.is_none());
        }
        assert_eq!(roots(&asked[0].access.methods), sorted(methods));
        assert!(roots(&asked[0].access.subscribe_events).is_empty());
        if let Some(listens) = asked.get(1) {
            assert!(roots(&listens.access.methods).is_empty());
            assert_eq!(roots(&listens.access.subscribe_events), sorted(events));
        }
    }
}

#[test]
fn is_one_in_a_process() {
    let mut app = App::with_bridge();
    assert_eq!(app.make().unwrap_err().code(), ErrorCode::NotReady);
    app.bridge = None;
    app.bridge = Some(app.make().unwrap());
}

#[test]
fn names_its_bindings_by_the_files_aliases() {
    let app = App::running();
    until("not all are told", || app.told.lock().unwrap().len() == 4);
    let mut told = app.told.lock().unwrap().clone();
    told.sort();
    assert_eq!(told, ["ledger", "meter", "probe", "sensor"]);
}

#[test]
fn hints_at_a_missing_address_only_behind_a_facade() {
    const HINT: &str = "; the listener's address may be missing from the app's rules";
    for (contract, alias) in [(LEDGER, "ledger"), (METER, "meter")] {
        let mut app = App::with_bridge();
        *app.m.refused.lock().unwrap() = Some(contract);
        app.start().unwrap();
        let refused = app.b().wait_ready(HUNG).unwrap_err();
        assert_eq!(refused.code(), ErrorCode::NotAuthorised);
        let said = refused.message().unwrap();
        assert!(said.starts_with(&format!("{alias}: ")), "{said}");
        assert_eq!(said.ends_with(HINT), alias == "ledger", "{said}");
    }
}

#[test]
fn accessors_are_the_bindings_clients() {
    let mut app = App::with_bridge();
    // Each has its own type.
    let b = app.b().clone();
    let (m, p, l, s): (Meter, Probe, Ledger, Sensor) =
        (b.meter(), b.probe(), b.ledger(), b.sensor());
    let read = meter::ReadRequest { channel: 0 };
    // Before the module runs a call is refused, and does not wait.
    assert_eq!(m.read(&read).wait().unwrap_err().code(), ErrorCode::NotReady);
    app.start().unwrap();
    b.wait_ready(HUNG).unwrap();

    // Each goes to the handle of its own route, so an accessor with another binding's route shows.
    let counts = || [METER, PROBE, LEDGER, SENSOR].map(|c| app.calls(c).len());
    // The mock's answer is no response of theirs; that the call arrived is what counts.
    m.read(&read).wait().unwrap_err();
    assert_eq!(counts(), [1, 0, 0, 0]);
    p.counts(&conform_probe::CountsRequest {}).wait().unwrap_err();
    assert_eq!(counts(), [1, 1, 0, 0]);
    l.probe(&ledger::ProbeRequest { channel: 0, value: 0 }).wait().unwrap_err();
    assert_eq!(counts(), [1, 1, 1, 0]);
    s.configure(&configuration()).wait().unwrap_err();
    assert_eq!(counts(), [1, 1, 1, 1]);
}

#[test]
fn makes_a_typed_call_and_hears_an_event() {
    let app = App::running();
    app.m.manual.store(true, SeqCst);
    let answer = Arc::new(Mutex::new(None));
    let to = Arc::clone(&answer);
    let _call = app.b().meter().read(&meter::ReadRequest { channel: 3 }).start(move |r| {
        *to.lock().unwrap() = Some(r);
    });
    let call = app.call(METER, 0);
    assert_eq!(call.name, "read");
    assert_eq!(call.params, to_cbor(&meter::ReadRequest { channel: 3 }));
    call.finish_with(|| Ok(volt(42)));
    until("no answer comes", || answer.lock().unwrap().is_some());
    let got = answer.lock().unwrap().take().unwrap().unwrap();
    assert_eq!((got.label.as_str(), got.reading.value), ("volt", 42));

    let heard = Arc::new(Mutex::new(Vec::new()));
    let to = Arc::clone(&heard);
    let sub =
        app.b().meter().subscribe_changed_event(move |e| to.lock().unwrap().push(e.value), |_| {});
    sub.wait_made(HUNG).unwrap();
    let h = app.handles(METER)[1];
    h.deliver_as(meter::ChangedEvent::EVENT_ID, &to_cbor(&meter::ChangedEvent { value: 7 }));
    until("no event comes", || *heard.lock().unwrap() == [7]);
}

#[test]
fn calls_without_waiting() {
    let app = App::running();
    app.m.manual.store(true, SeqCst);
    let answers = Arc::new(Mutex::new(Vec::new()));
    let read = |channel| {
        let to = Arc::clone(&answers);
        let call = app.b().meter().read(&meter::ReadRequest { channel });
        call.timeout(Duration::from_secs(2)).start(move |r| {
            to.lock().unwrap().push(r.map(|r| r.reading.value).map_err(|f| f.code()));
        })
    };
    let (first, second) = {
        let _window = no_wait_thread();
        (read(3), read(4))
    };
    let (c1, c2) = (app.call(METER, 0), app.call(METER, 1));
    c1.finish_with(|| Ok(volt(42)));
    until("no answer comes", || *answers.lock().unwrap() == [Ok(42)]);
    assert!(!first.is_pending() && second.is_pending());
    {
        let _window = no_wait_thread();
        drop(second);
    }
    until("it is not cancelled", || c2.completed.load(SeqCst) && c2.released.load(SeqCst));
    assert_eq!(*answers.lock().unwrap(), [Ok(42)]);
}

#[test]
fn subscribes_without_waiting() {
    let app = App::running();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let to = Arc::clone(&heard);
    let _sub = {
        let _window = no_wait_thread();
        app.b().ledger().subscribe_posted_event(move |e| to.lock().unwrap().push(e.total), |_| {})
    };
    let h = app.handles(LEDGER)[1];
    until("there is no subscription", || h.subscriptions() == 1);
    let event = ledger::PostedEvent { key: text("k"), total: 9 };
    h.deliver_as(ledger::PostedEvent::EVENT_ID, &to_cbor(&event));
    until("no event comes", || *heard.lock().unwrap() == [9]);
}

#[test]
fn calls_the_named_runtime_control_methods() {
    let mut app = App::with_bridge();
    let control: RuntimeControl = app.b().runtime_control();
    let ask = rc::ListModulesRequest { cursor: None, instance: None, limit: Some(5), module: None };
    assert_eq!(control.list_modules(&ask).wait().unwrap_err().code(), ErrorCode::NotReady);
    app.start().unwrap();
    let empty = rc::ListModulesResponse { modules: Vec::new(), next_cursor: None };
    *app.m.other.lock().unwrap() = Some(to_cbor(&empty));
    assert!(control.list_modules(&ask).wait().unwrap().modules.is_empty());
    let asked = app.m.calls.lock().unwrap().clone();
    let asked: Vec<_> = asked.iter().filter(|c| c.name == "list_modules").collect();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].params, to_cbor(&ask));
    // The file's other one.
    let _ = RuntimeControl::set_provider_export;
}

/// What the file leaves out is not there. A method of the type's own goes before a trait's of the same name, so this
/// compiles only while the types have none of these.
#[test]
fn has_no_method_that_the_file_leaves_out() {
    struct NotThere;
    trait Out {
        fn capabilities(&self) -> NotThere {
            NotThere
        }
        fn subscribe_burst_event(&self) -> NotThere {
            NotThere
        }
        fn seal(&self) -> NotThere {
            NotThere
        }
        fn list_routes(&self) -> NotThere {
            NotThere
        }
    }
    impl Out for Probe {}
    impl Out for Ledger {}
    impl Out for RuntimeControl {}
    let app = App::with_bridge();
    let NotThere = app.b().probe().capabilities();
    let NotThere = app.b().probe().subscribe_burst_event();
    let NotThere = app.b().ledger().seal();
    let NotThere = app.b().runtime_control().list_routes();
}

fn configuration() -> sensor::control::ConfigureRequest {
    let settings = sensor::control::Settings { limit: sensor_metrics::Counter(1) };
    sensor::control::ConfigureRequest { settings }
}
