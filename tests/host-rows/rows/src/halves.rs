//! The two routes that the bridge has for a binding with methods and events (DECISIONS G1532), made by hand here, so that a
//! row can use each of them for the other's work. The module has the bridge's name, and so its rules.

use crate::generated::rows_bridge::{RowsBridge, probe_module_types::probe::*};
use logos_sdk::abi::{LogosResponseOwner, c};
use logos_sdk::async_provider::{
    CallTypedFuture, ConfinedHooks, ConfinedModuleInit, ConfinedRuntime, DispatchFuture, Invocation,
};
use logos_sdk::consumer::RouteSet;
use logos_sdk::failure::{ErrorCode, Failure};
use logos_sdk::host::{HostBridge, NativeBinding, NativeSymbol};
use logos_sdk::lease::{RouteLease, RouteRequest, access_list};
use logos_sdk::module;
use logos_sdk::provider::ConfigurationRoots;
use logos_sdk::runtime_control::logos::runtime_control::RouteAccess;
use std::ffi::{c_char, c_void};
use std::rc::Rc;
use std::sync::Mutex;
use std::time::Duration;

/// For the methods, and for the events. They live until the module stops.
pub static LEASES: Mutex<Option<[RouteLease; 2]>> = Mutex::new(None);

/// A call on `lease`, as the bridge makes it.
pub fn bump(lease: &RouteLease) -> Result<BumpResponse, Failure> {
    lease.call(Duration::from_secs(5), |route| {
        route.call_typed("bump", &BumpRequest { by: 1 }, false, false)
    })
}

struct Halves {
    _set: RouteSet,
}

impl ConfinedRuntime for Halves {
    const HAS_EVENTS: bool = false;
    const CONFIG_ROOTS: Option<ConfigurationRoots> = None;
    const CONFIG_LIVE: bool = false;

    fn init(init: ConfinedModuleInit) -> Result<Self, Failure> {
        let set = RouteSet::new_confined(&init.services)?;
        let of = &RowsBridge::bindings()[0];
        let some = |roots: &[[u8; 32]]| Some(access_list(roots.iter().copied()));
        let ask = |methods: &[[u8; 32]], events: &[[u8; 32]]| {
            let access = RouteAccess {
                methods: some(methods),
                publish_events: some(events),
                subscribe_events: some(events),
            };
            set.lease(RouteRequest::new(of.contract, of.schema).access(access)).start()
        };
        *LEASES.lock().unwrap() = Some([ask(of.methods, &[])?, ask(&[], of.events)?]);
        Ok(Halves { _set: set })
    }

    fn dispatch_async(self: Rc<Self>, _: String, _: Vec<u8>, _: Invocation) -> DispatchFuture {
        Box::pin(async { Err(Failure::new(ErrorCode::MethodNotFound, "none")) })
    }

    unsafe fn call_typed(
        self: Rc<Self>,
        _: usize,
        _: Invocation,
        _: *mut LogosResponseOwner,
        _: &[*const c_void],
    ) -> CallTypedFuture {
        unreachable!("no method is in the table")
    }
}

// Its symbols, as the generated bridge has them ---------------------------------------------------

type Hooks = ConfinedHooks<Halves>;

static MODULE: module::Binding = module::Binding {
    module: c"rows_bridge",
    exports: &[
        ("name", "logos_rows_bridge_MODULE_name"),
        ("init", "logos_rows_bridge_MODULE_init"),
        ("destroy", "logos_rows_bridge_MODULE_destroy"),
    ],
    call_surface: None,
    accepts_admission_reference: false,
    methods: &[],
};

extern "C" fn name() -> *const c_char {
    MODULE.module.as_ptr()
}

unsafe extern "C" fn init(
    input: *const c::logos_module_init_input_t,
    out_context: *mut *mut c::logos_module_context_t,
) -> c::logos_result_t {
    // SAFETY: the Runtime's arguments, passed on unchanged.
    unsafe { <Hooks as module::Hooks>::init(&MODULE, input, out_context) }
}

unsafe extern "C" fn destroy(context: *mut c::logos_module_context_t) {
    // SAFETY: as above.
    unsafe { <Hooks as module::Hooks>::destroy(&MODULE, context) }
}

// SAFETY: the three functions above, which have their symbols' signatures.
static SYMBOLS: [NativeSymbol; 3] = [
    unsafe { NativeSymbol::new(c"logos_rows_bridge_MODULE_name", name as *const ()) },
    unsafe { NativeSymbol::new(c"logos_rows_bridge_MODULE_init", init as *const ()) },
    unsafe { NativeSymbol::new(c"logos_rows_bridge_MODULE_destroy", destroy as *const ()) },
];

pub static TABLE: NativeBinding = NativeBinding::new(c"rows_bridge", &SYMBOLS);
