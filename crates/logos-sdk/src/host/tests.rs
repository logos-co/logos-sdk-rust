//! A host app's bridge over the stand-in Runtime of `lease_mock.rs`. Its module is started and stopped through the
//! symbols' own functions, as the Runtime does it.

use super::*;
use crate::abi::*;
use crate::consumer::MAX_SUBSCRIPTION_DELIVERIES;
use crate::lease::mock::{Mock, MockCall, MockClock, MockHandle, Reading, Session, VALIDITY};
use crate::module::{Binding, Hooks as _};
use crate::runtime_control::logos::runtime::RouteId;
use crate::runtime_control::logos::runtime_control::{CloseRouteRequest, CloseRouteResponse};
use crate::tests::leak;
use crate::threads;
use crate::typed::BoundedText;
use std::future::{Future, IntoFuture};
use std::pin::{Pin, pin};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Condvar, MutexGuard};
use std::task::{Context, Poll, Wake, Waker};
use std::thread;
use std::time::Instant;

/// A time on the real clock. Miri's goes on with each step of the program, so a few milliseconds of it are over before
/// any thread has come to its work. It jumps past a time in which all of them sleep, so longer ones cost nothing there.
const fn millis(n: u64) -> Duration {
    Duration::from_millis(if cfg!(miri) { 50 * n } else { n })
}

const HUNG: Duration = millis(20_000);
const OFTEN: Duration = millis(2);
/// The bridge's own next look is far away.
const SELDOM: Duration = Duration::from_secs(3600);
/// Past the margin of a renewal, before the route's end.
const DUE: u64 = VALIDITY - 5_500;

const METHODS: &[[u8; 32]] = &[[1; 32], [3; 32]];
const EVENTS: &[[u8; 32]] = &[[2; 32]];

const fn spec(
    alias: &'static str,
    methods: &'static [[u8; 32]],
    events: &'static [[u8; 32]],
    facade: bool,
) -> BindingSpec {
    BindingSpec { alias, contract: [7; 32], schema: &[0xA0], methods, events, facade }
}

trait Kind: 'static {
    const BINDINGS: &'static [BindingSpec];
}

macro_rules! kinds {
    ($($name:ident = [$($spec:expr),*];)*) => {$(
        struct $name;
        impl Kind for $name {
            const BINDINGS: &'static [BindingSpec] = &[$($spec),*];
        }
    )*};
}

kinds! {
    Calls = [spec("a", METHODS, &[], false)];
    Listens = [spec("a", &[], EVENTS, false)];
    Both = [spec("a", METHODS, EVENTS, false)];
    Two = [spec("a", METHODS, &[], false), spec("b", METHODS, &[], false)];
    Far = [spec("chain", METHODS, &[], true)];
}

/// As the generated type. Each test has one of its own, by its line: a process has one bridge of a type.
struct TestBridge<K, const LINE: usize>(Bridge, PhantomData<fn() -> K>);

static SLOTS: [Slot; 3000] = [const { Slot::new() }; 3000];
/// Which start of a thread fails in the module's next init.
static FAIL_START: [AtomicUsize; 3000] = [const { AtomicUsize::new(0) }; 3000];
static NATIVE: NativeBinding = NativeBinding::new(c"test_bridge", &[]);
static MODULE: Binding = Binding {
    module: c"test_bridge",
    exports: &[],
    call_surface: None,
    accepts_admission_reference: false,
    methods: &[],
};

impl<K, const LINE: usize> Clone for TestBridge<K, LINE> {
    fn clone(&self) -> Self {
        TestBridge(self.0.clone(), PhantomData)
    }
}

impl<K: Kind, const LINE: usize> HostBridge for TestBridge<K, LINE> {
    fn bindings() -> &'static [BindingSpec] {
        K::BINDINGS
    }
    fn slot() -> &'static Slot {
        // The module's init asks for it, on the thread that will start the others.
        threads::fail_start(FAIL_START[LINE].swap(0, SeqCst));
        &SLOTS[LINE]
    }
    fn native() -> &'static NativeBinding {
        &NATIVE
    }
    fn of(bridge: Bridge) -> Self {
        TestBridge(bridge, PhantomData)
    }
    fn bridge(&self) -> &Bridge {
        &self.0
    }
}

const ASKED: Reading = Reading { expires_at: 0, revision: 0, valid_for_ms: 0 };

/// The generated method of a binding.
fn read(of: &Bound) -> Call<Reading> {
    of.call("meter.read", &ASKED, false)
}

impl<K: Kind, const LINE: usize> TestBridge<K, LINE> {
    /// Its answer is the number of the handle that served it.
    fn read(&self, binding: usize) -> Call<Reading> {
        read(&self.0.bound(binding))
    }

    /// Hears the numbers of the events, and the subscription's end.
    fn listen(&self, heard: &Seen<u64>, ends: &Seen<ErrorCode>) -> Subscription {
        let (heard, ends) = (heard.clone(), ends.clone());
        let on_event = move |r: Reading| heard.push(r.revision);
        self.0.bound(0).subscribe(on_event, move |code| ends.push(code))
    }
}

/// What came, in order.
struct Seen<T>(Arc<Mutex<Vec<T>>>);

impl<T> Clone for Seen<T> {
    fn clone(&self) -> Self {
        Seen(Arc::clone(&self.0))
    }
}

impl<T: Clone> Seen<T> {
    fn new() -> Self {
        Seen(Arc::default())
    }
    fn push(&self, v: T) {
        self.0.lock().unwrap().push(v);
    }
    fn len(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn all(&self) -> Vec<T> {
        self.0.lock().unwrap().clone()
    }
    #[track_caller]
    fn reaches(&self, n: usize) {
        until("something does not come", || self.len() >= n);
    }
}

/// An instance of the bridge's module.
struct Running<B>(*mut LogosModuleContext, PhantomData<fn() -> B>);

// SAFETY: the Runtime may destroy an instance on any thread but the module's.
unsafe impl<B> Send for Running<B> {}

impl<B: HostBridge> Running<B> {
    fn start(m: &'static Mock) -> Result<Self, Failure> {
        unsafe extern "C" fn current(_: *mut c_void) -> *const LogosInvocationContext {
            std::ptr::null()
        }
        let state = (&raw const *m).cast_mut().cast();
        let input = LogosModuleInitInput {
            abi_version: LOGOS_MODULE_INIT_ABI_VERSION,
            struct_size: size_of::<LogosModuleInitInput>(),
            runtime_control: leak(m.binding()),
            publish_user_data: std::ptr::null_mut(),
            publish: None,
            state_dir: std::ptr::null(),
            configuration_cbor: std::ptr::null(),
            configuration_cbor_len: 0,
            invocation_access: LogosInvocationAccess { state, current: Some(current) },
        };
        let mut context = std::ptr::null_mut();
        // SAFETY: an input and an output for the time of the call, and a binding that lasts.
        let r = unsafe { Hooks::<B>::init(&MODULE, &input, &mut context) };
        if r.code == LOGOS_OK {
            return Ok(Running(context, PhantomData));
        }
        // SAFETY: a result's message lasts until this thread's next call.
        let said = unsafe { CStr::from_ptr(r.message) }.to_str().unwrap();
        Err(Failure::new(ErrorCode::from_raw(r.code).unwrap(), said))
    }

    /// A call of the module's own method.
    fn dispatch(&self, method: &CStr) -> ErrorCode {
        let (none, mut response, mut len) = (std::ptr::null(), std::ptr::null_mut(), 0);
        // SAFETY: an instance that runs, no parameters, and the outputs for the time of the call.
        let r = unsafe {
            let (response, len) = (&mut response, &mut len);
            Hooks::<B>::dispatch(&MODULE, self.0, method.as_ptr(), none, 0, response, len)
        };
        ErrorCode::from_raw(r.code).unwrap()
    }

    fn stop(self) {
        // SAFETY: an instance of `start`, destroyed once.
        unsafe { Hooks::<B>::destroy(&MODULE, self.0) };
    }
}

/// An app: its bridge, what that told it, and the Runtime that starts and stops the bridge's module.
struct App<K: Kind, const LINE: usize> {
    m: &'static Mock,
    told: Seen<(String, BindingState)>,
    bridge: Option<TestBridge<K, LINE>>,
    running: Option<Running<TestBridge<K, LINE>>>,
}

macro_rules! app {
    ($kind:ident) => {
        app!($kind, OFTEN)
    };
    ($kind:ident, $period:expr) => {
        app!($kind, $period, |_, _, _| {})
    };
    ($kind:ident, $period:expr, $also:expr) => {
        App::<$kind, { line!() as usize }>::new($period, $also)
    };
}

// After the macro, which it uses too.
#[path = "marked_tests.rs"]
mod marked;

impl<K: Kind, const LINE: usize> App<K, LINE> {
    fn new(
        period: Duration,
        also: impl FnMut(&TestBridge<K, LINE>, &str, &BindingState) + Send + 'static,
    ) -> Self {
        let (m, told) = (Mock::new(), Seen::new());
        let bridge = Some(Self::build(m, &told, period, also).unwrap());
        App { m, told, bridge, running: None }
    }

    fn build(
        m: &'static Mock,
        told: &Seen<(String, BindingState)>,
        period: Duration,
        mut also: impl FnMut(&TestBridge<K, LINE>, &str, &BindingState) + Send + 'static,
    ) -> Result<TestBridge<K, LINE>, Failure> {
        let told = told.clone();
        let on_state = move |b: &TestBridge<K, LINE>, alias: &str, state: &BindingState| {
            told.push((alias.to_owned(), state.clone()));
            also(b, alias, state);
        };
        Builder::new().on_state(on_state).period(period).clock(MockClock(m)).build()
    }

    fn another(&self) -> Result<TestBridge<K, LINE>, Failure> {
        Self::build(self.m, &self.told, OFTEN, |_, _, _| {})
    }

    fn b(&self) -> TestBridge<K, LINE> {
        self.bridge.clone().unwrap()
    }

    fn shared(&self) -> Arc<Shared> {
        Arc::clone(&self.bridge.as_ref().unwrap().0.owner.shared)
    }

    fn start(&mut self) {
        assert!(self.running.replace(Running::start(self.m).unwrap()).is_none());
    }

    fn fail_start(&self, n: usize) {
        FAIL_START[LINE].store(n, SeqCst);
    }

    /// Why an instance does not start.
    #[track_caller]
    fn start_fails(&self) -> Failure {
        let started = Running::<TestBridge<K, LINE>>::start(self.m);
        started.err().expect("it started")
    }

    /// Started, and every binding was told ready.
    fn runs(mut self) -> Self {
        self.start();
        self.told.reaches(K::BINDINGS.len());
        self.ready();
        self
    }

    #[track_caller]
    fn ready(&self) {
        self.b().0.wait_ready(HUNG).unwrap();
    }

    fn stop(&mut self) {
        self.running.take().unwrap().stop();
    }

    /// The stop on another thread, which says when it is over.
    fn stops(&mut self) -> Receiver<()> {
        let running = self.running.take().unwrap();
        on_a_thread(move || running.stop())
    }

    /// Moves the clock by a second at a time, with looks between, until `done`: how far that was.
    #[track_caller]
    fn passes(&self, limit: u64, done: impl Fn() -> bool) -> u64 {
        for gone in (0..=limit).step_by(1000) {
            for _ in 0..8 {
                if done() {
                    return gone;
                }
                thread::sleep(millis(1));
            }
            self.m.advance(1000);
        }
        panic!("not within {limit} ms of the clock");
    }

    fn last(&self) -> BindingState {
        self.told.all().pop().unwrap().1
    }
}

impl<K: Kind, const LINE: usize> Drop for App<K, LINE> {
    fn drop(&mut self) {
        self.m.off();
        if thread::panicking() {
            // Without the stop: what holds the test up may hold that up as well.
            return;
        }
        if self.running.is_some() {
            self.stop();
        }
        self.bridge = None;
        self.m.clean();
    }
}

fn ready(count: u64, events_may_be_missing: bool) -> BindingState {
    BindingState::Ready { count, events_may_be_missing }
}

fn failing(state: &BindingState) -> (u64, ErrorCode) {
    match state {
        BindingState::Failing { count, failure } => (*count, failure.code()),
        BindingState::Ready { .. } => panic!("it is ready"),
    }
}

fn store(code: &std::sync::atomic::AtomicI32, to: Option<ErrorCode>) {
    code.store(to.map_or(0, |c| c.raw().0), SeqCst);
}

/// Long enough for several looks at each route.
fn some_looks() {
    thread::sleep(millis(40));
}

fn on_a_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = channel();
    thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx
}

#[track_caller]
fn got<T>(rx: &Receiver<T>) -> T {
    rx.recv_timeout(HUNG).expect("it hung")
}

#[track_caller]
fn until(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + HUNG;
    while !done() {
        assert!(Instant::now() < end, "{what}");
        thread::sleep(millis(1));
    }
}

/// On a thread that is marked as the app's window.
#[track_caller]
fn window<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = channel();
    thread::spawn(move || {
        let _mark = no_wait_thread();
        let _ = tx.send(f());
    });
    rx.recv_timeout(millis(5_000)).expect("the app's window waited")
}

/// Holds the threads that come to it until it is opened.
#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<(usize, bool)>, Condvar)>);

impl Gate {
    fn lock(&self) -> MutexGuard<'_, (usize, bool)> {
        self.0.0.lock().unwrap()
    }
    fn hold(&self) {
        let mut g = self.lock();
        g.0 += 1;
        self.0.1.notify_all();
        let _ = self.0.1.wait_timeout_while(g, 2 * HUNG, |g| !g.1).unwrap();
    }
    #[track_caller]
    fn reached(&self) {
        until("nobody comes to the gate", || self.lock().0 > 0);
    }
    fn open(&self) {
        self.lock().1 = true;
        self.0.1.notify_all();
    }
}

impl Mock {
    /// From now on the operation stands still until the gate is opened.
    fn holds(&self, operation: &'static str) -> Gate {
        let gate = Gate::default();
        let held = gate.clone();
        self.on(move |what| {
            if what == operation {
                held.hold();
            }
        });
        gate
    }

    /// The prepared calls of the contract's method.
    fn reads(&self) -> Vec<&'static MockCall> {
        self.calls.lock().unwrap().iter().filter(|c| c.name == "meter.read").copied().collect()
    }

    /// The `i`th of them, once it is there.
    #[track_caller]
    fn the_read(&self, i: usize) -> &'static MockCall {
        until("the call does not come to the Runtime", || self.reads().len() > i);
        let c = self.reads()[i];
        until("the call is not submitted", || c.submitted.load(SeqCst));
        c
    }

    /// The handles of the routes to methods, or to events.
    fn routes(&self, events: bool) -> Vec<&'static MockHandle> {
        let all = self.handles.lock().unwrap().clone();
        let has = |h: &&MockHandle| {
            self.request_of(h.route).access.methods.is_some_and(|m| m.is_empty()) == events
        };
        all.into_iter().filter(has).collect()
    }

    /// The newest handle of a route to events, once it has so many subscriptions.
    #[track_caller]
    fn listened(&self, n: usize) -> &'static MockHandle {
        let last = || self.routes(true).pop().filter(|h| h.subscriptions() == n);
        until("the subscriptions are not there", || last().is_some());
        self.routes(true).pop().unwrap()
    }
}

/// Runs a future on this thread.
fn block_on<F: Future>(f: F) -> F::Output {
    struct Unpark(thread::Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut f = pin!(f);
    let end = Instant::now() + HUNG;
    loop {
        if let Poll::Ready(r) = f.as_mut().poll(&mut Context::from_waker(&waker)) {
            return r;
        }
        assert!(Instant::now() < end, "a future hung");
        thread::park_timeout(Duration::from_secs(1));
    }
}

/// The code of an answer, or the number that it carries.
fn short(r: Result<Reading, Failure>) -> Result<u64, ErrorCode> {
    r.map(|r| r.revision).map_err(|f| f.code())
}

fn text(r: Result<(), Failure>) -> String {
    r.err().map_or("ok".to_owned(), |f| f.message().unwrap_or("(no message)").to_owned())
}

/// Starts a call whose answer goes to `to`.
fn start_read(of: &Bound, to: &Seen<Result<u64, ErrorCode>>) -> Pending {
    let to = to.clone();
    read(of).start(move |r| to.push(short(r)))
}

// One bridge, and its module -----------------------------------------------------------------------

#[test]
fn a_process_has_one_bridge_of_a_kind() {
    let mut app = app!(Calls).runs();
    let second = app.another().err().unwrap();
    assert_eq!(second.code(), ErrorCode::NotReady);
    assert_eq!(second.message(), Some("the process has this bridge already"));
    // The app's object has gone, although the module still runs.
    app.bridge = None;
    let next = app.another().unwrap();
    assert_eq!(text(next.0.wait_ready(Duration::ZERO)), "the bridge's module is not running");
    app.stop();
}

#[test]
fn the_module_does_not_start_without_the_app() {
    let mut app = app!(Calls);
    app.bridge = None;
    let f = app.start_fails();
    assert_eq!(f.code(), ErrorCode::NotReady);
    assert!(f.message().unwrap().contains("make it before the Runtime starts"), "{f:?}");
    assert_eq!(app.m.counts(), (0, 0, 0));
}

#[test]
fn the_module_does_not_start_after_the_app_dropped_its_bridge() {
    let mut app = app!(Calls).runs();
    let bound = app.b().0.bound(0);
    app.bridge = None;
    let f = app.start_fails();
    assert_eq!(
        (f.code(), f.message()),
        (ErrorCode::NotReady, Some("the app has dropped its bridge"))
    );
    assert_eq!(read(&bound).wait().unwrap_err(), f);
}

#[test]
fn the_module_runs_once_at_a_time() {
    let mut app = app!(Calls).runs();
    let f = app.start_fails();
    assert_eq!(f.message(), Some("the bridge's module is running already"));
    app.ready(); // the first one's
    app.b().read(0).wait().unwrap();
    app.stop();
    app.start();
    app.ready();
}

#[test]
fn a_thread_that_does_not_start_fails_the_modules_start() {
    for n in 1..=2 {
        let mut app = app!(Both);
        app.fail_start(n);
        let f = app.start_fails();
        assert!(f.message().unwrap().contains("did not start"), "{f:?}");
        let said = text(app.b().0.wait_ready(Duration::ZERO));
        assert_eq!(said, "the bridge's module is not running");
        app.start();
        app.ready();
    }
}

#[test]
fn the_module_has_no_method() {
    let app = app!(Calls).runs();
    let code = app.running.as_ref().unwrap().dispatch(c"a.method");
    assert_eq!(code, ErrorCode::MethodNotFound);
}

// `wait_ready` -------------------------------------------------------------------------------------

#[test]
fn it_is_ready_once_every_binding_has_a_route() {
    let mut app = app!(Two);
    let b = app.b();
    assert_eq!(text(b.0.wait_ready(OFTEN)), "the bridge's module is not running");
    assert_eq!(short(b.read(0).wait()), Err(ErrorCode::NotReady));
    let waits = on_a_thread(move || b.0.wait_ready(HUNG));
    some_looks();
    app.start();
    got(&waits).unwrap();
    assert_eq!(app.m.counts(), (2, 0, 2));
    assert_eq!(short(app.b().read(0).wait()).is_ok(), short(app.b().read(1).wait()).is_ok());
    app.told.reaches(2);
    let mut told = app.told.all();
    told.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(told, [("a".to_owned(), ready(1, false)), ("b".to_owned(), ready(1, false))]);
}

#[test]
fn a_refusal_ends_the_wait_and_names_the_binding() {
    let mut app = app!(Far);
    store(&app.m.establish_code, Some(ErrorCode::NotAuthorised));
    app.start();
    let begun = Instant::now();
    let f = app.b().0.wait_ready(Duration::from_secs(600)).unwrap_err();
    assert!(begun.elapsed() < HUNG);
    assert_eq!(f.code(), ErrorCode::NotAuthorised);
    assert_eq!(f.message(), Some("chain: refused, or no decision could be obtained"));
    // The rules were changed: an old refusal does not answer a new wait.
    store(&app.m.establish_code, None);
    app.ready();
}

#[test]
fn a_route_that_opened_and_whose_handle_was_refused_gives_the_facades_hint() {
    let mut app = app!(Far);
    store(&app.m.materialize_code, Some(ErrorCode::NotAuthorised));
    app.start();
    let said = text(app.b().0.wait_ready(Duration::from_secs(600)));
    assert!(said.starts_with("chain: refused, or no decision could be obtained"), "{said}");
    assert!(
        said.ends_with("; the listener's address may be missing from the app's rules"),
        "{said}"
    );
    // A provider on the app's own Runtime has no listener.
    let mut app = app!(Calls);
    store(&app.m.materialize_code, Some(ErrorCode::NotAuthorised));
    app.start();
    let said = text(app.b().0.wait_ready(Duration::from_secs(600)));
    assert!(said.starts_with("a: refused") && !said.contains("listener"), "{said}");
}

#[test]
fn it_waits_for_what_may_come_later() {
    let mut app = app!(Two);
    store(&app.m.establish_code, Some(ErrorCode::NotReady));
    app.start();
    let b = app.b();
    let f = b.0.wait_ready(millis(50)).unwrap_err();
    assert_eq!(f.code(), ErrorCode::NotReady);
    assert!(f.message().unwrap().starts_with("a: "), "{f:?}");
    assert!(app.m.counts().0 >= 2);
    let waits = on_a_thread(move || b.0.wait_ready(HUNG));
    some_looks();
    store(&app.m.establish_code, None);
    got(&waits).unwrap();
}

#[test]
fn a_wait_takes_the_longest_time_there_is() {
    let app = app!(Calls).runs();
    app.b().0.wait_ready(Duration::MAX).unwrap();
}

/// On a marked thread, in a callback and on the module's thread nothing waits.
#[test]
fn a_wait_is_refused_where_nothing_may_wait() {
    let refused: Seen<(ErrorCode, ErrorCode)> = Seen::new();
    let to = refused.clone();
    let app = app!(Both, OFTEN, move |b, _, _| to.push(both(b))).runs();
    fn both<const LINE: usize>(b: &TestBridge<Both, LINE>) -> (ErrorCode, ErrorCode) {
        let (ready, answer) = (b.0.wait_ready(HUNG), b.read(0).wait());
        (ready.unwrap_err().code(), answer.unwrap_err().code())
    }
    refused.reaches(1);
    let b = app.b();
    refused.push(window(move || both(&b)));
    let (b, to) = (app.b(), refused.clone());
    app.shared().on_module(move || to.push(both(&b)));
    refused.reaches(3);
    // In an answer's callback, in an event's handler and in its end.
    let (b, to) = (app.b(), refused.clone());
    app.b().read(0).start(move |_| to.push(both(&b))).detach();
    refused.reaches(4);
    let (b, to) = (app.b(), refused.clone());
    let (c, end) = (app.b(), refused.clone());
    let on_end = move |_| end.push(both(&c));
    let _sub = app.b().0.bound(0).subscribe(move |_: Reading| to.push(both(&b)), on_end);
    app.m.listened(1).deliver(1);
    refused.reaches(5);
    app.m.listened(1).end_subscriptions(ErrorCode::NotAuthorised);
    refused.reaches(6);
    assert_eq!(refused.all(), [(ErrorCode::NotReady, ErrorCode::NotReady); 6]);
    // The mark goes with its value, and marks add up.
    let (one, two) = (no_wait_thread(), no_wait_thread());
    drop(one);
    assert!(may_wait("it").is_err());
    drop(two);
    may_wait("it").unwrap();
}

// The states ---------------------------------------------------------------------------------------

#[test]
fn a_binding_fails_once_until_a_renewal_succeeds() {
    let app = app!(Calls).runs();
    store(&app.m.renew_code, Some(ErrorCode::NotReady));
    app.m.advance(DUE); // due, and the handle lives on
    app.told.reaches(2);
    assert_eq!(failing(&app.last()), (1, ErrorCode::NotReady));
    // In the lease's pause a use of it answers with the handle: neither ready, nor failing again.
    some_looks();
    app.b().read(0).wait().unwrap();
    assert_eq!(app.told.len(), 2);
    app.b().0.wait_ready(Duration::ZERO).unwrap(); // a handle is what it waits for
    store(&app.m.renew_code, None);
    app.m.advance(1_500); // past the pause: a quarter of what was left
    app.told.reaches(3);
    assert_eq!(app.last(), ready(1, false));
    assert_eq!(app.m.counts().2, 1);
}

#[test]
fn a_new_reason_is_told() {
    let app = app!(Calls).runs();
    store(&app.m.establish_code, Some(ErrorCode::NotReady));
    app.m.revoke(1);
    app.m.handle(0).end(ErrorCode::NotAuthorised);
    app.told.reaches(2);
    assert_eq!(failing(&app.last()), (1, ErrorCode::NotReady));
    store(&app.m.establish_code, Some(ErrorCode::NotAuthorised));
    app.told.reaches(3);
    assert_eq!(failing(&app.last()), (1, ErrorCode::NotAuthorised));
    some_looks();
    assert_eq!(app.told.len(), 3);
}

#[test]
fn a_binding_that_never_had_a_route_fails_with_the_count_0() {
    let mut app = app!(Both);
    store(&app.m.establish_code, Some(ErrorCode::NotAuthorised));
    app.start();
    app.told.reaches(1);
    assert_eq!(failing(&app.last()), (0, ErrorCode::NotAuthorised));
    store(&app.m.establish_code, None);
    app.told.reaches(2);
    assert_eq!(app.last(), ready(1, false));
}

/// Before its first `Ready` the app has read nothing that could be out of date.
#[test]
fn what_was_lost_before_the_first_ready_is_not_told() {
    let mut app = app!(Both);
    let gate = Gate::default();
    let held = gate.clone();
    app.m.on(move |what| {
        if what == "establish_route" && thread::current().name() == Some("lcn-route-0") {
            held.hold();
        }
    });
    app.start();
    gate.reached();
    until("the events' route", || app.m.routes(true).len() == 1);
    let events = app.m.routes(true)[0];
    app.m.revoke(events.route);
    events.end(ErrorCode::NotAuthorised);
    until("its next route", || app.m.routes(true).len() == 2);
    app.shared().looked(1);
    assert_eq!(app.told.len(), 0);
    gate.open();
    app.told.reaches(1);
    assert_eq!(app.last(), ready(1, false));
}

#[test]
fn a_new_route_may_have_lost_events() {
    let app = app!(Listens).runs();
    let (heard, ends) = (Seen::new(), Seen::new());
    let sub = app.b().listen(&heard, &ends);
    sub.wait_made(HUNG).unwrap();
    app.m.revoke(1);
    app.m.handle(0).end(ErrorCode::NotAuthorised);
    app.told.reaches(2);
    assert_eq!(app.last(), ready(1, true)); // the subscription goes on
    assert_eq!(app.m.handle(1).subscriptions(), 1);
    app.m.handle(1).deliver(7);
    heard.reaches(1);
    assert_eq!((heard.all(), ends.len()), (vec![7], 0));
}

#[test]
fn the_same_route_after_a_lost_connection_may_have_lost_events() {
    let app = app!(Listens).runs();
    app.m.handle(0).end(ErrorCode::Transport);
    app.told.reaches(2);
    assert_eq!((app.m.counts().0, app.m.counts().2), (1, 2)); // renewed
    assert_eq!(app.last(), ready(1, true));
}

/// Calls lose nothing with their route's handle: the next one goes on the next.
#[test]
fn a_new_handle_for_calls_is_no_news() {
    let app = app!(Both).runs();
    let first = app.m.routes(false)[0];
    assert_eq!(short(app.b().read(0).wait()), Ok(first.index as u64));
    first.end(ErrorCode::Transport);
    until("a new handle", || app.m.routes(false).len() == 2);
    some_looks();
    assert_eq!(app.told.len(), 1);
    assert_eq!(short(app.b().read(0).wait()), Ok(app.m.routes(false)[1].index as u64));
}

/// A provider's Runtime takes the app's trust away and gives it back.
#[test]
fn it_goes_on_after_a_lost_trust() {
    let app = app!(Listens).runs();
    let (heard, ends) = (Seen::new(), Seen::new());
    let sub = app.b().listen(&heard, &ends);
    sub.wait_made(HUNG).unwrap();
    store(&app.m.establish_code, Some(ErrorCode::NotAuthorised));
    app.m.revoke(1);
    app.m.handle(0).end(ErrorCode::NotAuthorised);
    app.told.reaches(2);
    assert_eq!(failing(&app.last()), (1, ErrorCode::NotAuthorised));
    store(&app.m.establish_code, None);
    app.told.reaches(3);
    assert_eq!(app.last(), ready(1, true));
    app.m.handle(1).deliver(8);
    heard.reaches(1);
    assert_eq!((heard.all(), ends.len()), (vec![8], 0));
}

#[test]
fn a_new_handle_beside_a_live_one_loses_nothing() {
    let app = app!(Listens).runs();
    app.m.set_session(Session::NotContinued);
    app.m.advance(DUE);
    until("a new handle", || app.m.counts().2 == 2);
    app.m.set_session(Session::None);
    some_looks();
    assert_eq!(app.told.len(), 1);
}

#[test]
fn it_hears_of_a_handle_that_the_apps_own_use_found_dead() {
    let app = app!(Listens, SELDOM).runs();
    app.m.handle(0).end(ErrorCode::Transport);
    some_looks();
    assert_eq!(app.told.len(), 1);
    let sub = app.b().listen(&Seen::new(), &Seen::new());
    sub.wait_made(HUNG).unwrap();
    app.told.reaches(2);
    assert_eq!(app.last(), ready(1, true));
}

#[test]
fn a_wake_looks_at_once() {
    let app = app!(Listens, SELDOM).runs();
    app.m.handle(0).end(ErrorCode::Transport);
    some_looks();
    assert_eq!(app.told.len(), 1);
    let b = app.b();
    window(move || b.0.wake());
    app.told.reaches(2);
}

#[test]
fn a_callback_may_use_the_bridge_and_holds_up_no_route() {
    let (gate, answers) = (Gate::default(), Seen::new());
    let (held, to) = (gate.clone(), answers.clone());
    let mut app = app!(Two, OFTEN, move |b, alias, _| {
        b.0.wake();
        start_read(&b.0.bound(usize::from(alias == "b")), &to).detach();
        held.hold();
    });
    app.start();
    gate.reached();
    app.ready();
    app.m.advance(DUE);
    until("both routes are renewed", || app.m.counts().1 == 2);
    assert_eq!((app.told.len(), answers.len()), (1, 0)); // the thread is in the callback
    gate.open();
    app.told.reaches(2);
    answers.reaches(2);
    assert!(answers.all().iter().all(Result::is_ok));
}

#[test]
fn it_goes_on_after_a_panic_in_on_state() {
    let app = app!(Both, OFTEN, |_, _, _| panic!("the app's")).runs();
    app.m.routes(true)[0].end(ErrorCode::Transport);
    app.told.reaches(2);
    app.b().read(0).wait().unwrap();
}

/// A subscription is made again in `on_state`, and only there: on each new count.
#[test]
fn on_state_subscribes_on_a_new_count() {
    let (heard, kept) = (Seen::new(), Arc::new(Mutex::new(None)));
    let (to, slot, mut seen) = (heard.clone(), Arc::clone(&kept), 0);
    let mut app = app!(Listens, OFTEN, move |b, _, state| {
        if let BindingState::Ready { count, .. } = state {
            if std::mem::replace(&mut seen, *count) != *count {
                *slot.lock().unwrap() = Some(b.listen(&to, &Seen::new()));
            }
        }
    });
    for run in 1..=3 {
        app.start();
        app.m.listened(1).deliver(run);
        heard.reaches(run);
        app.stop();
    }
    assert_eq!(heard.all(), [1, 2, 3]);
}

// Routes -------------------------------------------------------------------------------------------

/// [DECISIONS G1532] A binding with methods and events has a route for each, and neither permits what the other is for.
#[test]
fn calls_and_events_have_a_route_each() {
    let app = app!(Both).runs();
    let (calls, events) = (app.m.routes(false), app.m.routes(true));
    assert_eq!((calls.len(), events.len()), (1, 1));
    let calls = app.m.request_of(calls[0].route).access;
    let none = Some(Vec::new());
    assert_eq!(calls.methods, Some(METHODS.to_vec()));
    assert_eq!((&calls.publish_events, &calls.subscribe_events), (&none, &none));
    let events = app.m.request_of(events[0].route).access;
    assert_eq!(events.methods, none);
    let all = Some(EVENTS.to_vec());
    assert_eq!((&events.publish_events, &events.subscribe_events), (&all, &all));
    let sub = app.b().listen(&Seen::new(), &Seen::new());
    sub.wait_made(HUNG).unwrap();
    app.b().read(0).wait().unwrap();
    assert_eq!(app.m.routes(true)[0].subscriptions(), 1);
    assert_eq!(app.m.routes(false)[0].subscriptions(), 0);
}

#[test]
fn a_route_that_only_listens_is_kept() {
    let app = app!(Listens).runs();
    let (heard, ends) = (Seen::new(), Seen::new());
    let sub = app.b().listen(&heard, &ends);
    sub.wait_made(HUNG).unwrap();
    for i in 1..=4 {
        // Past the end that the first answer gave, three times over.
        app.m.advance(DUE);
        until("a renewal", || app.m.counts().1 == i);
        app.m.handle(0).deliver(i);
        heard.reaches(i);
        app.shared().looked(0);
    }
    assert_eq!(app.m.counts(), (1, 4, 1));
    assert_eq!((app.m.handle(0).subscriptions(), app.told.len(), ends.len()), (1, 1, 0));
}

#[test]
fn a_slow_renewal_holds_up_no_other_route() {
    let app = app!(Two).runs();
    let gate = Gate::default();
    let held = gate.clone();
    app.m.on(move |what| {
        if what == "renew_route" && thread::current().name() == Some("lcn-route-0") {
            held.hold();
        }
    });
    for i in 1..=4 {
        app.m.advance(DUE);
        gate.reached();
        until("the other route's renewal", || app.m.counts().1 == i);
        app.shared().looked(1);
        app.b().read(1).wait().unwrap();
    }
    assert_eq!((app.m.counts().0, app.told.len()), (2, 2));
    gate.open();
}

/// The Runtime's `subscribe` can wait for a provider on another Runtime. Calls go on, and so does their route.
#[test]
fn calls_go_on_while_a_subscribe_waits_in_the_runtime() {
    for lost in [false, true] {
        for held in ["subscribe", "unsubscribe"] {
            let app = app!(Both).runs();
            let first = app.b().listen(&Seen::new(), &Seen::new());
            first.wait_made(HUNG).unwrap();
            let gate = app.m.holds(held);
            let second = app.b().listen(&Seen::new(), &Seen::new());
            if held == "unsubscribe" {
                drop(first);
            }
            gate.reached();
            if lost {
                // Its route gets a new handle, and moves the subscriptions: that waits for the operation.
                app.m.routes(true)[0].end(ErrorCode::Transport);
                some_looks();
            }
            let handle = app.m.routes(false)[0].index as u64;
            for _ in 0..3 {
                app.m.advance(DUE);
                app.shared().looked(0);
                let answer = on_a_thread({
                    let b = app.b();
                    move || short(b.read(0).timeout(Duration::from_secs(20)).wait())
                });
                assert_eq!(got(&answer), Ok(handle), "{held}, lost: {lost}");
            }
            gate.open();
            drop(second);
        }
    }
}

/// The state is the binding's: it fails while one of its routes does.
#[test]
fn a_failure_of_the_events_route_is_told_and_calls_go_on() {
    let app = app!(Both).runs();
    let events = app.m.routes(true)[0];
    store(&app.m.establish_code, Some(ErrorCode::NotReady));
    app.m.revoke(events.route);
    events.end(ErrorCode::NotAuthorised);
    app.told.reaches(2);
    assert_eq!(failing(&app.last()), (1, ErrorCode::NotReady));
    app.b().read(0).wait().unwrap();
    some_looks();
    assert_eq!(app.told.len(), 2);
    store(&app.m.establish_code, None);
    app.told.reaches(3);
    assert_eq!(app.last(), ready(1, true));
}

// Subscriptions ------------------------------------------------------------------------------------

#[test]
#[cfg_attr(miri, ignore = "its 1,024 events take Miri minutes")]
fn a_subscription_that_overflows_ends_and_says_so() {
    let (gate, ends) = (Gate::default(), Seen::new());
    let app = app!(Listens).runs();
    let (held, to) = (gate.clone(), ends.clone());
    let sub =
        app.b().0.bound(0).subscribe(move |_: Reading| held.hold(), move |code| to.push(code));
    sub.wait_made(HUNG).unwrap();
    app.m.handle(0).deliver(0);
    gate.reached();
    (0..MAX_SUBSCRIPTION_DELIVERIES + 2).for_each(|i| app.m.handle(0).deliver(i));
    gate.open();
    ends.reaches(1);
    some_looks();
    assert_eq!(ends.all(), [ErrorCode::Module]);
    assert!(sub.is_over());
    assert_eq!(app.told.len(), 1); // the route lives: this is the subscription's own
}

/// The lease's rule (R6), by the bridge's looks alone: no call and no other use of the lease comes.
#[test]
fn a_subscription_that_stays_refused_ends() {
    let app = app!(Listens).runs();
    let ends = Seen::new();
    let sub = app.b().listen(&Seen::new(), &ends);
    sub.wait_made(HUNG).unwrap();
    let asked = app.m.subscribes();
    app.m.answer_subscribe(Some(ErrorCode::NotAuthorised));
    app.m.handle(0).end(ErrorCode::Transport);
    let after = app.passes(40_000, || ends.len() == 1);
    assert!(after >= 15_000, "after {after} ms");
    assert!(app.m.subscribes() - asked >= 5);
    some_looks();
    assert_eq!(ends.all(), [ErrorCode::NotAuthorised]);
    // The route is in order, and the state says so: the subscription's end is the only sign.
    assert_eq!(app.last(), ready(1, true));
}

#[test]
fn a_subscription_is_carried_past_a_short_refusal() {
    let app = app!(Listens).runs();
    let (heard, ends) = (Seen::new(), Seen::new());
    let sub = app.b().listen(&heard, &ends);
    sub.wait_made(HUNG).unwrap();
    let asked = app.m.subscribes();
    app.m.answer_subscribe(Some(ErrorCode::NotReady));
    app.m.handle(0).end(ErrorCode::Transport);
    app.passes(10_000, || app.m.subscribes() >= asked + 2);
    app.m.answer_subscribe(None);
    app.passes(10_000, || app.m.handle(1).subscriptions() == 1);
    app.m.handle(1).deliver(5);
    heard.reaches(1);
    assert_eq!((heard.all(), ends.len()), (vec![5], 0));
}

#[test]
fn a_subscription_may_go_inside_its_own_handler() {
    let mut app = app!(Listens).runs();
    let (slot, heard) = (Arc::new(Mutex::new(None::<Subscription>)), Seen::new());
    let (own, to) = (Arc::clone(&slot), heard.clone());
    let sub = app.b().0.bound(0).subscribe(
        move |r: Reading| {
            drop(own.lock().unwrap().take());
            to.push(r.revision);
        },
        |_| {},
    );
    sub.wait_made(HUNG).unwrap();
    *slot.lock().unwrap() = Some(sub);
    app.m.handle(0).deliver(1);
    heard.reaches(1);
    app.m.handle(0).deliver(2);
    app.stop();
    assert_eq!(heard.all(), [1]);
}

#[test]
fn a_subscription_is_made_on_a_thread_of_the_bridges() {
    let app = app!(Both).runs();
    let (heard, ends) = (Seen::new(), Seen::new());
    let gate = app.m.holds("subscribe");
    let (b, to, end) = (app.b(), heard.clone(), ends.clone());
    let sub = window(move || b.listen(&to, &end));
    gate.reached();
    assert_eq!(text(sub.wait_made(OFTEN)), "the Runtime has not taken the subscription yet");
    gate.open();
    sub.wait_made(HUNG).unwrap();
    let handle = app.m.listened(1);
    assert!(handle.subscribed_on.lock().unwrap().is_some());
    handle.deliver(7);
    heard.reaches(1);
    // The author's end is no news for the author.
    window(move || drop(sub));
    app.m.listened(0);
    assert_eq!((heard.all(), ends.len()), (vec![7], 0));
}

#[test]
fn a_refused_subscribe_is_told_once_on_the_thread_of_the_callbacks() {
    let app = app!(Listens).runs();
    app.m.answer_subscribe(Some(ErrorCode::NotAuthorised));
    let ends = Seen::new();
    let (b, to) = (app.b(), ends.clone());
    let on_end = move |code| to.push((code, thread::current().name().map(str::to_owned)));
    let sub = window(move || b.0.bound(0).subscribe(|_: Reading| {}, on_end));
    assert_eq!(sub.wait_made(HUNG).unwrap_err().code(), ErrorCode::NotAuthorised);
    ends.reaches(1);
    assert!(sub.is_over());
    window(move || drop(sub));
    some_looks();
    assert_eq!(ends.all(), [(ErrorCode::NotAuthorised, Some("lcn-app-calls".to_owned()))]);
}

/// Its `on_end` waits behind another callback, and the app lets go of it meanwhile.
#[test]
fn an_end_that_waits_to_be_told_is_silent_once_the_app_let_go() {
    let app = app!(Both).runs();
    let (gate, ends) = (Gate::default(), Seen::new());
    let held = gate.clone();
    app.b().read(0).start(move |_| held.hold()).detach();
    gate.reached();
    app.m.answer_subscribe(Some(ErrorCode::NotAuthorised));
    let sub = app.b().listen(&Seen::new(), &ends);
    assert_eq!(sub.wait_made(HUNG).unwrap_err().code(), ErrorCode::NotAuthorised);
    window(move || drop(sub));
    gate.open();
    app.shared().flush();
    assert_eq!(ends.len(), 0);
}

#[test]
fn a_subscription_that_ends_by_itself_is_told() {
    let app = app!(Listens).runs();
    let (heard, ends) = (Seen::new(), Seen::new());
    let sub = app.b().listen(&heard, &ends);
    app.m.listened(1).end_subscriptions(ErrorCode::NotAuthorised);
    ends.reaches(1);
    assert!(sub.is_over());
    // The app subscribes again, and the old one goes.
    let again = app.b().listen(&heard, &ends);
    drop(sub);
    app.m.listened(1).deliver(1);
    heard.reaches(1);
    assert!(!again.is_over());
    assert_eq!((heard.all(), ends.all()), (vec![1], vec![ErrorCode::NotAuthorised]));
}

#[test]
fn a_subscription_ends_while_the_runtime_stands_still() {
    let app = app!(Listens).runs();
    let (heard, ends) = (Seen::new(), Seen::new());
    let sub = app.b().listen(&heard, &ends);
    let handle = app.m.listened(1);
    handle.deliver(1);
    heard.reaches(1);
    let gate = app.m.holds("unsubscribe");
    window(move || drop(sub));
    gate.reached();
    // The Runtime has it still: an event and an end that come now are for nobody.
    handle.deliver(2);
    handle.end_subscriptions(ErrorCode::Module);
    some_looks();
    gate.open();
    assert_eq!((heard.all(), ends.len()), (vec![1], 0));
}

#[test]
fn an_ended_subscription_is_silent_before_its_thread_comes_to_it() {
    let app = app!(Listens).runs();
    let (heard, ends) = (Seen::new(), Seen::new());
    let sub = app.b().listen(&heard, &ends);
    let handle = app.m.listened(1);
    let gate = app.m.holds("subscribe");
    let other = app.b().listen(&Seen::new(), &Seen::new());
    gate.reached();
    window(move || drop(sub));
    // Nobody has told the SDK: only the bridge knows that this is for nobody.
    handle.deliver(1);
    handle.end_subscriptions(ErrorCode::Module);
    some_looks();
    assert_eq!((heard.len(), ends.len()), (0, 0));
    gate.open();
    drop(other);
}

/// The lease refuses it when the route gets a new handle at that moment: then the subscription is on that one. No other
/// subscription ends here, which would have it asked for too.
#[test]
fn an_end_that_is_refused_is_asked_for_again() {
    let mut app = app!(Listens).runs();
    let (m, asked) = (app.m, Arc::new(AtomicUsize::new(0)));
    let (ends, count) = (Seen::new(), Arc::clone(&asked));
    m.on(move |what| {
        if what == "unsubscribe" {
            let code =
                if count.fetch_add(1, SeqCst) < 2 { ErrorCode::Transport.raw().0 } else { 0 };
            m.handle(0).unsubscribe_code.store(code, SeqCst);
        }
    });
    let sub = app.b().listen(&Seen::new(), &ends);
    sub.wait_made(HUNG).unwrap();
    drop(sub);
    until("the Runtime still has it", || m.handle(0).subscriptions() == 0);
    some_looks();
    assert_eq!((asked.load(SeqCst), ends.len()), (3, 0));
    app.stop();
}

/// Neither as fast as it can, nor after the module's stop.
#[test]
fn an_end_that_stays_refused_is_asked_for_with_pauses() {
    let mut app = app!(Listens).runs();
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    app.m.on(move |what| {
        count.fetch_add(usize::from(what == "unsubscribe"), SeqCst);
    });
    app.m.handle(0).unsubscribe_code.store(ErrorCode::Transport.raw().0, SeqCst);
    let sub = app.b().listen(&Seen::new(), &Seen::new());
    sub.wait_made(HUNG).unwrap();
    let begun = Instant::now();
    drop(sub);
    until("it is asked for again", || asked.load(SeqCst) >= 4);
    let times = asked.load(SeqCst) as u128;
    let most = 1 + begun.elapsed().as_millis() / 50;
    assert!(times <= most, "{times} times, and {most} at most");
    app.stop();
    let at_the_stop = asked.load(SeqCst);
    thread::sleep(millis(120));
    assert_eq!(asked.load(SeqCst), at_the_stop);
}

/// A subscription that the app gave up before the Runtime was asked is never made.
#[test]
fn a_subscription_that_was_given_up_early_is_not_made() {
    let app = app!(Listens).runs();
    let gate = app.m.holds("subscribe");
    let first = app.b().listen(&Seen::new(), &Seen::new());
    gate.reached();
    let (b, of_the_app) = (app.b(), Arc::new(()));
    let held = Arc::downgrade(&of_the_app);
    window(move || {
        let on_event = move |_: Reading| drop(Arc::clone(&of_the_app));
        drop(b.0.bound(0).subscribe(on_event, |_| {}));
    });
    gate.open();
    first.wait_made(HUNG).unwrap();
    until("its handler goes", || held.upgrade().is_none());
    assert_eq!(app.m.subscribes(), 1);
}

/// What a window shows, which is gone when the window is.
struct Window<H> {
    shown: Mutex<u64>,
    holds: Mutex<Option<H>>,
}

impl<H> Window<H> {
    fn new() -> Arc<Self> {
        Arc::new(Window { shown: Mutex::new(0), holds: Mutex::new(None) })
    }
}

#[test]
fn a_window_goes_while_its_handler_runs_and_the_runtime_stands_still() {
    let app = app!(Listens).runs();
    let (inside, heard) = (Gate::default(), Seen::new());
    let its = Window::new();
    let (weak, held, to) = (Arc::downgrade(&its), inside.clone(), heard.clone());
    let sub = app.b().0.bound(0).subscribe(
        move |r: Reading| {
            held.hold();
            let w = weak.upgrade();
            w.iter().for_each(|w| *w.shown.lock().unwrap() = r.revision);
            to.push(w.is_some());
        },
        |_| {},
    );
    *its.holds.lock().unwrap() = Some(sub);
    let handle = app.m.listened(1);
    handle.deliver(1);
    handle.deliver(2);
    inside.reached();
    let gate = app.m.holds("unsubscribe");
    window(move || drop(its));
    assert_eq!(heard.len(), 0);
    inside.open();
    heard.reaches(1);
    gate.open();
    app.m.listened(0);
    assert_eq!(heard.all(), [false]); // the second event was for nobody
}

#[test]
fn a_detached_subscription_goes_on_until_the_module_stops() {
    let mut app = app!(Listens).runs();
    let (heard, ends) = (Seen::new(), Seen::new());
    app.b().listen(&heard, &ends).detach();
    app.m.listened(1).deliver(1);
    heard.reaches(1);
    app.stop();
    assert_eq!((heard.all(), ends.len()), (vec![1], 0));
}

// Calls --------------------------------------------------------------------------------------------

#[test]
fn a_window_calls_and_hears_of_each_answer_once() {
    let app = app!(Both).runs();
    let stands = app.m.holds("subscribe");
    let _sub = app.b().listen(&Seen::new(), &Seen::new());
    app.m.manual.store(true, SeqCst);
    let answers = Seen::new();
    let (b, to) = (app.b(), answers.clone());
    let (first, second) = window(move || {
        let on = b.0.bound(0);
        (start_read(&on, &to), start_read(&on, &to))
    });
    assert!(first.is_pending() && second.is_pending());
    app.m.the_read(1);
    app.m.the_read(0).finish(None);
    answers.reaches(1);
    assert!(!first.is_pending() && second.is_pending());
    app.m.the_read(1).finish(Some(ErrorCode::Timeout));
    answers.reaches(2);
    let handle = app.m.routes(false)[0].index as u64;
    assert_eq!(answers.all(), [Ok(handle), Err(ErrorCode::Timeout)]);
    // The end of a call that is over waits for nothing either.
    let (b, to) = (app.b(), answers.clone());
    window(move || drop((first, start_read(&b.0.bound(0), &to))));
    until("all are released", || app.m.reads().iter().all(|c| c.released.load(SeqCst)));
    drop(second);
    assert_eq!(answers.len(), 2);
    stands.open();
}

#[test]
fn a_window_gives_up_a_call_while_the_runtime_stands_still() {
    let app = app!(Calls).runs();
    app.m.manual.store(true, SeqCst);
    let answers = Seen::new();
    let call = start_read(&app.b().0.bound(0), &answers);
    let its = app.m.the_read(0);
    let gate = app.m.holds("call release");
    window(move || drop(call));
    gate.reached();
    // The Runtime has it still: an answer that comes now is for nobody. And the window goes on.
    its.finish(None);
    let (b, to) = (app.b(), answers.clone());
    window(move || drop(start_read(&b.0.bound(0), &to)));
    gate.open();
    until("it is released", || its.released.load(SeqCst));
    some_looks();
    assert_eq!(answers.len(), 0);
}

#[test]
fn a_call_that_was_given_up_is_silent_before_the_modules_thread_comes_to_it() {
    let mut app = app!(Calls).runs();
    app.m.manual.store(true, SeqCst);
    let (answers, gate) = (Seen::new(), Gate::default());
    let call = start_read(&app.b().0.bound(0), &answers);
    let its = app.m.the_read(0);
    let held = gate.clone();
    app.shared().on_module(move || held.hold());
    gate.reached();
    its.finish(None);
    window(move || drop(call));
    // One that the thread has not begun yet is not made at all.
    let (b, to) = (app.b(), answers.clone());
    window(move || drop(start_read(&b.0.bound(0), &to)));
    gate.open();
    until("it is released", || its.released.load(SeqCst));
    app.stop();
    assert_eq!((app.m.reads().len(), answers.len()), (1, 0));
}

#[test]
fn a_window_goes_while_its_answer_is_handled() {
    let app = app!(Calls).runs();
    let (inside, heard) = (Gate::default(), Seen::new());
    let its = Window::new();
    let (weak, held, to) = (Arc::downgrade(&its), inside.clone(), heard.clone());
    let call = app.b().read(0).start(move |_| {
        held.hold();
        to.push(weak.upgrade().is_some());
    });
    *its.holds.lock().unwrap() = Some(call);
    inside.reached();
    window(move || drop(its));
    assert_eq!(heard.len(), 0);
    inside.open();
    heard.reaches(1);
    assert_eq!(heard.all(), [false]);
}

#[test]
fn a_call_may_go_inside_its_own_callback() {
    let app = app!(Calls).runs();
    app.m.manual.store(true, SeqCst);
    let (slot, heard) = (Arc::new(Mutex::new(None::<Pending>)), Seen::new());
    let (own, to) = (Arc::clone(&slot), heard.clone());
    let call = app.b().read(0).start(move |r| {
        drop(own.lock().unwrap().take());
        to.push(short(r).is_ok());
    });
    *slot.lock().unwrap() = Some(call);
    app.m.the_read(0).finish(None);
    heard.reaches(1);
    assert_eq!(heard.all(), [true]);
}

/// A window's call that may take a little less than 10 s.
fn long_call<K: Kind, const LINE: usize>(
    app: &App<K, LINE>,
    answers: &Seen<Result<u64, ErrorCode>>,
) -> Pending {
    let (b, to) = (app.b(), answers.clone());
    let timeout = Duration::from_millis(9_999) + Duration::from_micros(1);
    window(move || b.read(0).timeout(timeout).start(move |r| to.push(short(r))))
}

/// A call whose route must be renewed first waits for that in the background, and nobody else does.
#[test]
fn a_call_waits_for_its_route_in_the_background() {
    let mut app = app!(Calls, SELDOM);
    let answers = Seen::new();
    let early = long_call(&app, &answers); // the module does not run
    answers.reaches(1);
    app.start();
    app.ready();
    app.m.manual.store(true, SeqCst);
    app.m.advance(VALIDITY - 8_000); // not due yet, and less than the call may take
    let call = long_call(&app, &answers);
    until("a renewal", || app.m.pending("renew_route").is_some());
    some_looks();
    assert_eq!((app.m.reads().len(), answers.len()), (0, 1));
    app.m.pending("renew_route").unwrap().finish(None);
    let its = app.m.the_read(0);
    assert_eq!(its.timeout_ms, Some(10_000)); // not less than was asked for
    its.finish(None);
    answers.reaches(2);
    app.stop();
    let late = long_call(&app, &answers);
    answers.reaches(3);
    assert_eq!(answers.all(), [Err(ErrorCode::NotReady), Ok(0), Err(ErrorCode::NotReady)]);
    drop((early, call, late));
}

/// No route lives that long, and none is sent that could outlive its route.
#[test]
fn a_timeout_past_a_routes_validity_is_not_met() {
    let app = app!(Calls).runs();
    let f = app.b().read(0).timeout(Duration::from_millis(VALIDITY + 1)).wait().unwrap_err();
    assert_eq!(f.code(), ErrorCode::NotReady);
    assert_eq!(f.message(), Some("no handle of the route lease has the time left"));
    assert!(app.m.reads().is_empty());
}

#[test]
fn a_call_is_awaited_on_any_executor() {
    let app = app!(Calls).runs();
    let b = app.b();
    let twice = async move { (short(b.read(0).await), short(b.read(0).await)) };
    assert_eq!(block_on(twice), (Ok(0), Ok(0)));
    // It is made when it is first polled, and given up when it is dropped.
    app.m.manual.store(true, SeqCst);
    let call = app.b().read(0).into_future();
    some_looks();
    assert_eq!(app.m.reads().len(), 2);
    let mut call = Box::pin(call);
    let waker = Waker::noop();
    assert!(call.as_mut().poll(&mut Context::from_waker(waker)).is_pending());
    let its = app.m.the_read(2);
    window(move || drop(call));
    until("it is cancelled and released", || its.released.load(SeqCst));
}

/// An executor's waker, which says where each thing happened to it, and uses the bridge meanwhile.
struct Noted {
    seen: Seen<(&'static str, Option<String>)>,
    bridge: Bridge,
    gate: Option<Gate>,
}

impl Noted {
    fn note(&self, what: &'static str) {
        // With a lock of the bridge's held this would hang.
        self.bridge.wake();
        read(&self.bridge.bound(0)).start(|_| {}).detach();
        self.seen.push((what, thread::current().name().map(str::to_owned)));
    }
}

impl Wake for Noted {
    fn wake(self: Arc<Self>) {
        self.note("woken");
        self.gate.iter().for_each(Gate::hold);
    }
}

impl Drop for Noted {
    fn drop(&mut self) {
        self.note("dropped");
    }
}

/// It is the app's code: it may wait for a lock of its executor's. So it runs where the app's callbacks do, and holds up
/// neither the module's thread nor a thread that waits for an answer.
#[test]
fn an_executors_waker_runs_and_ends_on_the_apps_threads() {
    let mut app = app!(Calls).runs();
    let here = thread::current().name().map(str::to_owned);
    let callbacks = Some("lcn-app-calls".to_owned());
    let (b, seen) = (app.b(), Seen::new());
    let under_way = |gate: Option<Gate>, others: usize| {
        let waker = Waker::from(Arc::new(Noted { seen: seen.clone(), bridge: b.0.clone(), gate }));
        let mut f = b.read(0).into_future();
        // What another waker started has to be over, or it is taken for this call.
        until("the other calls", || app.shared().calls() == others);
        let before = app.m.reads().len();
        app.m.manual.store(true, SeqCst);
        assert!(Pin::new(&mut f).poll(&mut Context::from_waker(&waker)).is_pending());
        drop(waker);
        let its = app.m.the_read(before);
        app.m.manual.store(false, SeqCst);
        (f, its)
    };
    // Woken, and it stands still.
    let gate = Gate::default();
    let (mut f, its) = under_way(Some(gate.clone()), 0);
    its.finish(None);
    gate.reached();
    b.read(0).wait().unwrap();
    assert!(Pin::new(&mut f).poll(&mut Context::from_waker(Waker::noop())).is_ready());
    gate.open();
    seen.reaches(2);
    assert_eq!(seen.all(), [("woken", callbacks.clone()), ("dropped", callbacks.clone())]);
    // Given up: it ends where the future does, and the module's thread has nothing of it.
    let (f, its) = under_way(None, 0);
    drop(f);
    assert_eq!(seen.all()[2..], [("dropped", here)]);
    until("it is released", || its.released.load(SeqCst));
    // Another waker takes its place, and the stop.
    let (mut f, _) = under_way(None, 0);
    assert!(Pin::new(&mut f).poll(&mut Context::from_waker(Waker::noop())).is_pending());
    assert_eq!(seen.len(), 4);
    let (g, _) = under_way(None, 1);
    app.stop();
    // Before the stop is over, as every callback.
    assert_eq!(seen.all()[4..], [("woken", callbacks.clone()), ("dropped", callbacks)]);
    for mut f in [f, g] {
        let r = Pin::new(&mut f).poll(&mut Context::from_waker(Waker::noop()));
        assert_eq!(r.map(short), Poll::Ready(Err(ErrorCode::Cancelled)));
    }
}

/// The module's thread comes to the call while the future is still going.
#[test]
fn a_future_that_goes_wakes_nobody() {
    struct Counts(AtomicUsize);
    impl Wake for Counts {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, SeqCst);
        }
    }
    let app = app!(Calls).runs();
    app.m.manual.store(true, SeqCst);
    let (b, woken) = (app.b(), Arc::new(Counts(AtomicUsize::new(0))));
    let mut f = b.read(0).into_future();
    let waker = Waker::from(Arc::clone(&woken));
    assert!(Pin::new(&mut f).poll(&mut Context::from_waker(&waker)).is_pending());
    app.m.the_read(0);
    super::call::SLOWLY.set(millis(40));
    drop(f);
    until("it is over", || app.shared().calls() == 0);
    app.shared().flush();
    assert_eq!(woken.0.load(SeqCst), 0);
}

/// The Runtime's own methods go past every binding.
#[test]
fn the_runtimes_own_methods_are_called() {
    let app = app!(Calls).runs();
    let control = app.b().0.runtime_control();
    let route = |n: &str| RouteId(BoundedText::new(n).unwrap());
    let request = CloseRouteRequest { reason: None, route: route("route-1") };
    let close = || control.call::<_, CloseRouteResponse>("close_route", &request, false);
    assert_eq!(close().wait().unwrap().route, route("route-1"));
    let f = control.call::<_, CloseRouteResponse>("no_method", &request, false).wait();
    assert_eq!(f.unwrap_err().code(), ErrorCode::MethodNotFound);
    assert!(app.m.reads().is_empty());
}

#[test]
fn answers_come_in_order_on_one_thread() {
    let app = app!(Calls).runs();
    let heard = Seen::new();
    for i in 0..50 {
        let to = heard.clone();
        let on = app.b().read(0);
        on.start(move |_| to.push((i, thread::current().name().map(str::to_owned)))).detach();
    }
    heard.reaches(50);
    let thread = || Some("lcn-app-calls".to_owned());
    assert_eq!(heard.all(), (0..50).map(|i| (i, thread())).collect::<Vec<_>>());
}

#[test]
#[cfg_attr(miri, ignore = "its 1,024 calls take Miri minutes")]
fn one_call_more_than_may_be_under_way_is_refused() {
    let app = app!(Calls).runs();
    app.m.manual.store(true, SeqCst);
    let (answers, on) = (Seen::new(), app.b().0.bound(0));
    let mut all: Vec<_> = (0..run::MOST_CALLS).map(|_| start_read(&on, &answers)).collect();
    until("all are under way", || app.m.reads().len() == run::MOST_CALLS);
    let f = read(&on).wait().unwrap_err();
    assert_eq!(f.message(), Some("too many calls are under way"));
    let refused = start_read(&on, &answers);
    answers.reaches(1);
    // One is given up, and there is room for the next.
    drop(all.pop());
    until("there is room", || app.m.reads().iter().any(|c| c.released.load(SeqCst)));
    let next = app.b();
    let room = on_a_thread(move || {
        until("there is room", || {
            let heard = Seen::new();
            let call = start_read(&next.0.bound(0), &heard);
            thread::sleep(OFTEN);
            heard.len() == 0 && call.is_pending()
        });
    });
    got(&room);
    assert_eq!(answers.all(), [Err(ErrorCode::NotReady)]);
    drop((all, refused));
}

/// As one in any module's handler does. The bridge answers what it owes, and the Runtime may start its module again.
#[test]
#[cfg_attr(miri, ignore = "a failed instance reads the system's clock, which Miri keeps from it")]
fn a_panic_in_an_answers_callback_fails_the_module() {
    let mut app = app!(Calls).runs();
    app.m.manual.store(true, SeqCst);
    let answers = Seen::new();
    let other = start_read(&app.b().0.bound(0), &answers);
    app.b().read(0).start(|_| panic!("the app's")).detach();
    app.m.the_read(1).finish(None);
    answers.reaches(1);
    app.m.manual.store(false, SeqCst);
    assert_eq!(answers.all(), [Err(ErrorCode::Module)]);
    assert_eq!(short(app.b().read(0).wait()), Err(ErrorCode::Module));
    app.told.reaches(2);
    assert_eq!(failing(&app.last()), (1, ErrorCode::Module));
    app.stop();
    app.start();
    app.ready();
    app.b().read(0).wait().unwrap();
    drop(other);
}

// The ends -----------------------------------------------------------------------------------------

/// [SPEC INTERFACE l.2052] A call that is under way holds the stop up for nothing, and hears of it before it is over.
#[test]
fn a_stop_answers_the_calls_that_are_under_way() {
    let mut app = app!(Calls).runs();
    app.m.manual.store(true, SeqCst);
    let answers = Seen::new();
    let started = start_read(&app.b().0.bound(0), &answers);
    let (waits, awaits) = (app.b(), app.b());
    let waits = on_a_thread(move || short(waits.read(0).wait()));
    let awaits = on_a_thread(move || short(block_on(awaits.read(0).into_future())));
    app.m.the_read(2);
    app.stop();
    assert_eq!(answers.all(), [Err(ErrorCode::Cancelled)]);
    assert!(!started.is_pending());
    assert_eq!((got(&waits), got(&awaits)), (Err(ErrorCode::Cancelled), Err(ErrorCode::Cancelled)));
}

/// A call that the module's thread comes to after its stop has begun. What it is told does not depend on how far the end
/// of that thread is.
#[test]
fn a_call_beside_the_stop_is_not_sent_and_says_so() {
    for ends_later in [true, false] {
        let mut app = app!(Calls).runs();
        let stands = |gate: &Gate| {
            let held = gate.clone();
            app.shared().on_module(move || held.hold());
        };
        let (first, second) = (Gate::default(), Gate::default());
        stands(&first);
        first.reached();
        let (b, shared) = (app.b(), app.shared());
        let stop = app.stops();
        some_looks(); // the stop waits behind the first gate
        if !ends_later {
            let held = second.clone();
            shared.on_module(move || held.hold());
        }
        let answers = Seen::new();
        let started = start_read(&b.0.bound(0), &answers);
        let (waits, awaits) = (b.clone(), b.clone());
        let waits = on_a_thread(move || waits.read(0).wait());
        let awaits = on_a_thread(move || block_on(awaits.read(0).into_future()));
        until("three calls are under way", || shared.calls() == 3);
        first.open();
        if !ends_later {
            second.reached();
            some_looks(); // the executor's end is behind the calls now
            second.open();
        }
        got(&stop);
        assert_eq!(answers.all(), [Err(ErrorCode::NotReady)]);
        for answer in [got(&waits), got(&awaits)] {
            assert_eq!(text(answer.map(drop)), "the bridge's module is not running");
        }
        drop(started);
        assert_eq!(app.m.reads().len(), 0);
    }
}

/// The Runtime cancels such an operation at the stop, and the stand-in here is a provider that does not react.
#[test]
fn a_stop_waits_for_a_subscribe_in_the_runtime_and_begins_no_other() {
    let mut app = app!(Listens).runs();
    let (gate, ends) = (app.m.holds("subscribe"), Seen::new());
    let first = app.b().listen(&Seen::new(), &ends);
    gate.reached();
    let second = app.b().listen(&Seen::new(), &ends);
    let stop = app.stops();
    some_looks();
    assert!(stop.try_recv().is_err());
    gate.open();
    got(&stop);
    assert_eq!(text(second.wait_made(HUNG)), "the bridge's module has stopped");
    assert!(first.is_over() && second.is_over());
    assert_eq!((app.m.subscribes(), ends.len()), (1, 0));
}

/// So what these use has to live until the stop is over. After it none begins.
#[test]
fn a_stop_waits_for_the_callback_that_runs() {
    for of in ["on_state", "an event", "an answer", "an end"] {
        let (gate, begun, over) = (Gate::default(), Seen::new(), Seen::new());
        let held = {
            let (gate, begun, over) = (gate.clone(), begun.clone(), over.clone());
            move || {
                begun.push(());
                gate.hold();
                over.push(());
            }
        };
        let in_state = held.clone();
        let mut app = app!(Both, OFTEN, move |_, _, _| if of == "on_state" {
            in_state()
        });
        app.start();
        app.ready();
        let (on_event, on_end) = (held.clone(), held.clone());
        let sub = app.b().0.bound(0).subscribe(move |_: Reading| on_event(), move |_| on_end());
        sub.wait_made(HUNG).unwrap();
        match of {
            "an event" => (1..=2).for_each(|i| app.m.listened(1).deliver(i)),
            "an answer" => (0..2).for_each(|_| {
                let held = held.clone();
                app.b().read(0).start(move |_| held()).detach();
            }),
            "an end" => app.m.listened(1).end_subscriptions(ErrorCode::Module),
            _ => {}
        }
        gate.reached();
        let stop = app.stops();
        some_looks();
        assert!(stop.try_recv().is_err(), "{of}");
        gate.open();
        got(&stop);
        // A second answer is owed, and comes before the stop is over. A second event is not.
        let n = if of == "an answer" { 2 } else { 1 };
        assert_eq!((over.len(), begun.len()), (n, n), "{of}");
        some_looks();
        assert_eq!(begun.len(), n, "{of}");
    }
}

/// What the app holds of a run goes on any thread after it, and asks the Runtime for nothing.
#[test]
fn what_the_app_holds_goes_after_the_stop() {
    let mut app = app!(Both).runs();
    let (sub, answers) = (app.b().listen(&Seen::new(), &Seen::new()), Seen::new());
    sub.wait_made(HUNG).unwrap();
    app.m.manual.store(true, SeqCst);
    let bound = app.b().0.bound(0);
    let call = start_read(&bound, &answers);
    app.m.the_read(0);
    let instance = app.shared().instance();
    app.stop();
    until("the instance goes", || instance.upgrade().is_none());
    let asked = Seen::new();
    let to = asked.clone();
    app.m.on(move |what| to.push(what.to_owned()));
    let bridge = app.bridge.take();
    window(move || drop((sub, call, bound, bridge)));
    some_looks();
    assert_eq!((answers.len(), asked.all()), (1, Vec::new()));
}

/// What is given to a bridge that has ended is refused on a thread of its own, and kept by nobody.
#[test]
fn a_bridge_that_ended_keeps_nothing_that_is_given_to_it() {
    let mut app = app!(Both).runs();
    let (bound, control) = (app.b().0.bound(0), app.b().0.runtime_control());
    app.stop();
    app.bridge = None;
    let of_the_app = Arc::new(());
    let (held, ends) = (Arc::downgrade(&of_the_app), Seen::new());
    let (a, b, to) = (Arc::clone(&of_the_app), of_the_app, ends.clone());
    let on_event = move |_: Reading| drop(Arc::clone(&a));
    let on_end = ends.clone();
    let sub = bound.subscribe(on_event, move |code| on_end.push(code));
    let call = read(&bound).start(move |r| {
        drop(b);
        to.push(short(r).unwrap_err());
    });
    ends.reaches(2);
    assert_eq!(ends.all(), [ErrorCode::NotReady; 2]);
    until("what it was given goes", || held.upgrade().is_none());
    assert!(!call.is_pending() && sub.is_over());
    let request =
        CloseRouteRequest { reason: None, route: RouteId(BoundedText::new("route-1").unwrap()) };
    let f = control.call::<_, CloseRouteResponse>("close_route", &request, false).wait();
    assert_eq!(f.unwrap_err().message(), Some("the app has dropped its bridge"));
}

#[test]
fn a_subscription_goes_in_any_order_with_the_run_and_the_bridge() {
    let mut app = app!(Listens).runs();
    let ends = Seen::new();
    let old = app.b().listen(&Seen::new(), &ends);
    app.m.listened(1);
    app.stop();
    app.start();
    app.told.reaches(2);
    let last = app.b().listen(&Seen::new(), &ends);
    let handle = app.m.listened(1);
    drop(old); // of the run before
    some_looks();
    assert_eq!(handle.subscriptions(), 1);
    // The app's object goes while it still holds one, which ends with it.
    app.bridge = None;
    until("it is over", || last.is_over());
    until("the Runtime has it no more", || handle.subscriptions() == 0);
    drop(last);
    assert_eq!(ends.len(), 0);
}

/// The drop waits for nothing, whatever the bridge's threads do.
#[test]
fn a_bridge_goes_while_its_callback_runs_and_the_runtime_stands_still() {
    let inside = Gate::default();
    let held = inside.clone();
    let mut app = app!(Both, OFTEN, move |_, _, _| held.hold());
    app.start();
    inside.reached();
    app.ready();
    let gate = app.m.holds("subscribe");
    let sub = app.b().listen(&Seen::new(), &Seen::new());
    gate.reached();
    let bridge = app.bridge.take();
    window(move || drop((bridge, sub)));
    inside.open();
    gate.open();
    app.stop();
    assert_eq!(app.told.len(), 1);
}

#[test]
fn a_bridge_may_go_before_its_module() {
    let mut app = app!(Both).runs();
    app.m.manual.store(true, SeqCst);
    let (answers, told) = (Seen::new(), app.told.len());
    let call = start_read(&app.b().0.bound(0), &answers);
    let b = app.b();
    let waits = on_a_thread(move || {
        let bound = b.0.bound(0);
        drop(b);
        short(read(&bound).wait())
    });
    app.m.the_read(1);
    app.m.manual.store(false, SeqCst); // the routes' end is no call of the app's
    app.bridge = None;
    // Each call has its answer, and the routes are closed without the module's stop.
    answers.reaches(1);
    assert!(answers.all()[0].is_err() && got(&waits).is_err());
    until("both routes are closed", || app.m.closes.load(SeqCst) == 2);
    some_looks();
    assert_eq!(app.told.len(), told);
    app.stop();
    assert_eq!(app.m.closes.load(SeqCst), 2);
    drop(call);
}

#[test]
fn the_runs_of_the_module_are_counted() {
    let mut app = app!(Calls).runs();
    let bound = app.b().0.bound(0);
    read(&bound).wait().unwrap();
    app.stop();
    assert_eq!(app.m.closes.load(SeqCst), 1);
    some_looks();
    assert_eq!(app.told.len(), 1); // the stop is not a failure of the binding
    assert_eq!(short(read(&bound).wait()), Err(ErrorCode::NotReady));
    app.start();
    app.told.reaches(2);
    assert_eq!(app.last(), ready(2, false));
    read(&bound).wait().unwrap(); // it finds the present run
}

#[test]
fn a_stop_ends_a_wait_and_an_open_that_is_under_way() {
    let mut app = app!(Calls);
    let gate = app.m.holds("establish_route");
    app.start(); // it does not wait for the route
    gate.reached();
    let b = app.b();
    let waits = on_a_thread(move || text(b.0.wait_ready(millis(200))));
    let stop = app.stops();
    assert_eq!(got(&waits), "the bridge's module is not running");
    gate.open();
    got(&stop);
    assert_eq!(app.m.closes.load(SeqCst), 1); // the route that nobody uses
    assert_eq!(app.told.len(), 0);
}

#[test]
fn a_bridge_that_goes_ends_a_wait() {
    let mut app = app!(Calls);
    let gate = Gate::default();
    let bridge = app.b();
    let held = gate.clone();
    // The wait is the shared part's: a thread of the app's cannot wait on a bridge that it has dropped.
    let shared = app.shared();
    let waits = on_a_thread(move || {
        held.hold();
        text(shared.wait_ready(HUNG))
    });
    gate.reached();
    gate.open();
    some_looks();
    app.bridge = None;
    drop(bridge);
    assert_eq!(got(&waits), "the app has dropped its bridge");
}

/// Every way into the module, from threads of the app, while the Runtime stops and starts it.
#[test]
fn many_threads_use_it_while_its_module_stops() {
    let mut app = app!(Both).runs();
    let enough = Arc::new(AtomicBool::new(false));
    let done: [Arc<AtomicUsize>; 5] = Default::default();
    let mut threads = Vec::new();
    let mut again = |mut f: Box<dyn FnMut() + Send>| {
        let enough = Arc::clone(&enough);
        threads.push(thread::spawn(move || {
            while !enough.load(SeqCst) {
                f();
                thread::sleep(millis(1));
            }
        }));
    };
    let counts = |i: usize| {
        let n = Arc::clone(&done[i]);
        move |well: bool| {
            n.fetch_add(usize::from(well), SeqCst);
        }
    };
    let (b, n) = (app.b(), counts(0));
    again(Box::new(move || n(b.read(0).wait().is_ok())));
    let (b, n) = (app.b().0.bound(0), counts(1)); // from before the first stop
    again(Box::new(move || n(block_on(read(&b).into_future()).is_ok())));
    let (b, n) = (app.b(), counts(2));
    again(Box::new(move || {
        let n = n.clone();
        b.read(0).start(move |r| n(r.is_ok())).detach();
        drop(b.read(0).start(|_| {}));
    }));
    let (b, n) = (app.b(), counts(3));
    again(Box::new(move || {
        let sub = b.listen(&Seen::new(), &Seen::new());
        n(sub.wait_made(HUNG).is_ok());
    }));
    let (b, n) = (app.b(), counts(4));
    again(Box::new(move || {
        let _mark = no_wait_thread();
        b.0.wake();
        drop(b.listen(&Seen::new(), &Seen::new()));
        let n = n.clone();
        b.read(0).start(move |r| n(r.is_ok())).detach();
    }));
    for _ in 0..12 {
        thread::sleep(millis(10));
        app.stop();
        app.start();
    }
    until("each way has worked", || done.iter().all(|n| n.load(SeqCst) > 0));
    enough.store(true, SeqCst);
    threads.into_iter().for_each(|t| t.join().unwrap());
    app.stop();
    app.bridge = None;
}
