//! The six functions of a Runtime that the tests script. A Runtime is found by its configuration, so each test uses its
//! own; what was called, and what it answers, is in its [`Script`].

use crate::ffi::LogosRuntime;
use logos_sdk::abi::host::{LogosRuntimeConfig, LogosRuntimeNativeBinding};
use logos_sdk::abi::{LOGOS_ERR_NOT_READY, LogosResult};
use logos_sdk::diag::{fail, ok_result};
use logos_sdk::failure::ErrorCode;
use std::collections::HashMap;
use std::ffi::CStr;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};

#[derive(Default)]
pub struct Script {
    state: Mutex<State>,
    asked: Condvar,
}

#[derive(Default)]
struct State {
    answers: HashMap<&'static str, (ErrorCode, &'static str)>,
    log: Vec<String>,
    asked: bool,
    waits_on: Option<ThreadId>,
    /// The wait stands still.
    held: bool,
}

static ALL: Mutex<Vec<(Vec<u8>, Arc<Script>)>> = Mutex::new(Vec::new());

impl Script {
    /// That of the Runtime with this configuration.
    pub fn of(configuration: &[u8]) -> Arc<Script> {
        let script = Arc::<Script>::default();
        ALL.lock().unwrap().push((configuration.to_vec(), Arc::clone(&script)));
        script
    }

    /// `function` fails from now on.
    pub fn fails(&self, function: &'static str, code: ErrorCode, message: &'static str) {
        self.state.lock().unwrap().answers.insert(function, (code, message));
    }

    /// `function` works again.
    pub fn works(&self, function: &'static str) {
        self.state.lock().unwrap().answers.remove(function);
    }

    /// The wait for the shutdown stands still from now on, or goes on.
    pub fn holds(&self, held: bool) {
        self.state.lock().unwrap().held = held;
        self.asked.notify_all();
    }

    /// What was called, in order.
    pub fn log(&self) -> Vec<String> {
        self.state.lock().unwrap().log.clone()
    }

    /// The thread that waits, or waited last.
    pub fn waits_on(&self) -> Option<ThreadId> {
        self.state.lock().unwrap().waits_on
    }

    fn answer(&self, function: &'static str, what: String) -> LogosResult {
        let mut g = self.state.lock().unwrap();
        g.log.push(what);
        g.answers.get(function).map_or_else(ok_result, |(code, message)| fail(*code, message))
    }

    unsafe fn at(runtime: *mut LogosRuntime) -> &'static Script {
        // SAFETY: of `logos_runtime_create`, and never freed.
        unsafe { &*runtime.cast::<Script>() }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn logos_runtime_create(
    config: *const LogosRuntimeConfig,
    out_runtime: *mut *mut LogosRuntime,
) -> LogosResult {
    // SAFETY: the wrapper's two pointers, and what the first one names, for the time of the call.
    unsafe {
        *out_runtime = std::ptr::null_mut();
        let c = &*config;
        assert_eq!((c.abi_version, c.struct_size), (1, size_of::<LogosRuntimeConfig>()));
        let format = CStr::from_ptr(c.configuration_format).to_str().unwrap();
        let bytes = std::slice::from_raw_parts(c.configuration, c.configuration_len);
        let all = ALL.lock().unwrap();
        let (_, script) = all.iter().find(|(b, _)| b == bytes).expect("a script of this test");
        let answer = script.answer("create", format!("create {format}"));
        if logos_sdk::diag::is_ok(&answer) {
            *out_runtime = Arc::into_raw(Arc::clone(script)).cast_mut().cast();
        }
        answer
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn logos_runtime_register_binding(
    runtime: *mut LogosRuntime,
    binding: *const LogosRuntimeNativeBinding,
) -> LogosResult {
    // SAFETY: a handle of `logos_runtime_create`, and the wrapper's table for the time of the call.
    unsafe {
        let b = &*binding;
        assert_eq!((b.abi_version, b.struct_size), (1, size_of::<LogosRuntimeNativeBinding>()));
        let name = CStr::from_ptr(b.binding).to_str().unwrap();
        let symbols = std::slice::from_raw_parts(b.symbols, b.symbol_count);
        let names: Vec<_> =
            symbols.iter().map(|s| CStr::from_ptr(s.name).to_str().unwrap()).collect();
        assert!(symbols.iter().all(|s| !s.address.is_null()));
        Script::at(runtime).answer("register", format!("register {name}: {}", names.join(" ")))
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn logos_runtime_start(runtime: *mut LogosRuntime) -> LogosResult {
    // SAFETY: a handle of `logos_runtime_create`.
    unsafe { Script::at(runtime) }.answer("start", "start".into())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn logos_runtime_request_shutdown(runtime: *mut LogosRuntime) -> LogosResult {
    // SAFETY: as above.
    let script = unsafe { Script::at(runtime) };
    script.state.lock().unwrap().asked = true;
    script.asked.notify_all();
    script.answer("request", "request".into())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn logos_runtime_wait_for_shutdown(runtime: *mut LogosRuntime) -> LogosResult {
    // SAFETY: as above.
    let script = unsafe { Script::at(runtime) };
    let mut g = script.state.lock().unwrap();
    g.waits_on = Some(thread::current().id());
    drop(script.asked.wait_while(g, |g| !g.asked || g.held).unwrap());
    script.answer("wait", "wait".into())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn logos_runtime_destroy(runtime: *mut LogosRuntime) -> LogosResult {
    // SAFETY: as above.
    let script = unsafe { Script::at(runtime) };
    let g = script.state.lock().unwrap();
    // [SPEC RUNTIME §13.2] Before the first start, or after the shutdown.
    let over = !g.log.iter().any(|l| l == "start") || g.log.last().is_some_and(|l| l == "wait");
    drop(g);
    if !over {
        return LogosResult { code: LOGOS_ERR_NOT_READY, ..LogosResult::OK };
    }
    script.answer("destroy", "destroy".into())
}
