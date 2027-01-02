//! The wrapper over a Runtime that answers what a test says (`stand_in.rs`).

use crate::stand_in::Script;
use crate::*;
use logos_sdk::host::{BindingSpec, Bridge, NativeSymbol, Slot, no_wait_thread};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

extern "C" fn symbol() {}

/// A bridge without a binding, one type for each test: whether the process still has one is what `another` says.
#[derive(Clone)]
struct TestBridge<const N: usize>(Bridge);

static SLOTS: [Slot; 20] = [const { Slot::new() }; 20];
// SAFETY: nobody calls them.
static SYMBOLS: [NativeSymbol; 2] = unsafe {
    [
        NativeSymbol::new(c"logos_a_MODULE_init", symbol as *const ()),
        NativeSymbol::new(c"logos_a_MODULE_destroy", symbol as *const ()),
    ]
};
static TABLE: NativeBinding = NativeBinding::new(c"app_bridge", &SYMBOLS);
static OTHER: NativeBinding = NativeBinding::new(c"other", &SYMBOLS);

impl<const N: usize> HostBridge for TestBridge<N> {
    fn bindings() -> &'static [BindingSpec] {
        &[]
    }
    fn slot() -> &'static Slot {
        &SLOTS[N]
    }
    fn native() -> &'static NativeBinding {
        &TABLE
    }
    fn of(bridge: Bridge) -> Self {
        TestBridge(bridge)
    }
    fn bridge(&self) -> &Bridge {
        &self.0
    }
}

fn a_bridge<const N: usize>() -> Result<TestBridge<N>, Failure> {
    logos_sdk::host::Builder::new().build()
}

/// The process has no bridge `N` any more.
fn is_gone<const N: usize>() -> bool {
    a_bridge::<N>().is_ok()
}

#[track_caller]
fn until(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "{what}");
        thread::sleep(Duration::from_millis(1));
    }
}

const REGISTERED: &str = "register app_bridge: logos_a_MODULE_init logos_a_MODULE_destroy";
const CREATED: &str = "create logos-core-nim.app-config.v1";

#[test]
fn a_runtime_starts_with_its_bridge_and_ends_in_order() {
    let script = Script::of(b"in order");
    let bridge = a_bridge::<0>().unwrap();
    let mut runtime =
        Runtime::builder(b"in order").bridge(&bridge).native_binding(&OTHER).start().unwrap();
    let other = "register other: logos_a_MODULE_init logos_a_MODULE_destroy";
    assert_eq!(script.log(), [CREATED, REGISTERED, other, "start"]);
    drop(bridge);
    assert!(!is_gone::<0>(), "the Runtime holds it");
    runtime.shutdown().unwrap();
    assert!(is_gone::<0>());
    let all = [CREATED, REGISTERED, other, "start", "request", "wait", "destroy"];
    assert_eq!(script.log(), all);
    // It is over, whatever is asked now.
    runtime.shutdown().unwrap();
    runtime.request_shutdown().unwrap();
    runtime.wait_for_shutdown().unwrap();
    drop(runtime);
    assert_eq!(script.log(), all);
}

#[test]
fn another_format_goes_to_the_runtime() {
    let script = Script::of(b"format");
    drop(Runtime::builder(b"format").format(c"another.v2").start().unwrap());
    assert_eq!(script.log(), ["create another.v2", "start", "request", "wait", "destroy"]);
}

#[test]
fn a_configuration_that_is_refused_leaves_nothing() {
    let script = Script::of(b"refused");
    script.fails("create", ErrorCode::InvalidParams, "no such module");
    let bridge = a_bridge::<1>().unwrap();
    let e = Runtime::builder(b"refused").bridge(&bridge).start().unwrap_err();
    assert_eq!((e.code(), e.must_exit()), (ErrorCode::InvalidParams, false));
    assert_eq!(e.to_string(), "the Runtime: INVALID_PARAMS: no such module");
    assert_eq!(script.log(), [CREATED]);
    drop(bridge);
    assert!(is_gone::<1>());
}

#[test]
fn a_table_that_is_refused_ends_the_runtime_without_a_start() {
    let script = Script::of(b"table");
    script.fails("register", ErrorCode::InvalidParams, "duplicate");
    let bridge = a_bridge::<2>().unwrap();
    let e = Runtime::builder(b"table").bridge(&bridge).start().unwrap_err();
    assert_eq!((e.code(), e.must_exit()), (ErrorCode::InvalidParams, false));
    assert_eq!(script.log(), [CREATED, REGISTERED, "destroy"]);
    drop(bridge);
    assert!(is_gone::<2>());
}

#[test]
fn a_start_that_fails_ends_the_runtime() {
    let script = Script::of(b"start");
    script.fails("start", ErrorCode::Timeout, "the orchestrator");
    let bridge = a_bridge::<3>().unwrap();
    let e = Runtime::builder(b"start").bridge(&bridge).start().unwrap_err();
    assert_eq!((e.code(), e.must_exit()), (ErrorCode::Timeout, false));
    assert_eq!(e.failure().message(), Some("the orchestrator"));
    assert_eq!(script.log(), [CREATED, REGISTERED, "start", "request", "wait", "destroy"]);
    drop(bridge);
    assert!(is_gone::<3>());
}

#[test]
fn a_start_and_an_end_that_fail_keep_everything() {
    let script = Script::of(b"both");
    script.fails("start", ErrorCode::Timeout, "first");
    script.fails("wait", ErrorCode::Module, "second");
    let bridge = a_bridge::<4>().unwrap();
    let e = Runtime::builder(b"both").bridge(&bridge).start().unwrap_err();
    assert_eq!((e.code(), e.must_exit()), (ErrorCode::Timeout, true));
    assert_eq!(e.failure().message(), Some("first; then its end: MODULE_ERROR: second"));
    assert_eq!(script.log(), [CREATED, REGISTERED, "start", "request", "wait"]);
    drop(bridge);
    assert!(!is_gone::<4>());
}

/// [SPEC RUNTIME l.4246] The registered code is kept until the Runtime is destroyed.
#[test]
fn a_shutdown_that_fails_keeps_everything() {
    let script = Script::of(b"held");
    script.fails("wait", ErrorCode::Module, "a module is held");
    let bridge = a_bridge::<5>().unwrap();
    let mut runtime = Runtime::builder(b"held").bridge(&bridge).start().unwrap();
    drop(bridge);
    let e = runtime.shutdown().unwrap_err();
    assert_eq!((e.code(), e.must_exit()), (ErrorCode::Module, true));
    assert!(e.to_string().ends_with("(the Runtime did not end, so the process must)"), "{e}");
    // [SPEC RUNTIME §13.4] Asked again, it gives the same answer, and the Runtime is not.
    let again = [runtime.shutdown(), runtime.wait_for_shutdown(), runtime.request_shutdown()];
    assert!(again.iter().all(|r| r.as_ref() == Err(&e)));
    drop(runtime);
    assert!(!is_gone::<5>());
    assert_eq!(script.log(), [CREATED, REGISTERED, "start", "request", "wait"]);
}

#[test]
fn a_shutdown_that_cannot_be_asked_for_keeps_everything() {
    let script = Script::of(b"unasked");
    script.fails("request", ErrorCode::Module, "no more threads");
    let bridge = a_bridge::<14>().unwrap();
    let mut runtime = Runtime::builder(b"unasked").bridge(&bridge).start().unwrap();
    drop(bridge);
    let e = runtime.shutdown().unwrap_err();
    assert_eq!((e.code(), e.must_exit()), (ErrorCode::Module, true));
    drop(runtime);
    assert!(!is_gone::<14>());
    assert_eq!(script.log(), [CREATED, REGISTERED, "start", "request"]);
}

/// [SPEC RUNTIME l.4267] A wait answers as the one before, and only a shutdown that succeeded ends the Runtime.
#[test]
fn a_wait_that_failed_frees_nothing_then_or_at_the_drop() {
    let script = Script::of(b"waited");
    script.fails("wait", ErrorCode::Module, "a module is held");
    let bridge = a_bridge::<17>().unwrap();
    let runtime = Runtime::builder(b"waited").bridge(&bridge).start().unwrap();
    drop(bridge);
    runtime.request_shutdown().unwrap();
    let e = runtime.wait_for_shutdown().unwrap_err();
    assert_eq!((e.code(), e.must_exit()), (ErrorCode::Module, true));
    assert!(!is_gone::<17>());
    drop(runtime);
    assert!(!is_gone::<17>());
    assert_eq!(script.log()[2..], ["start", "request", "wait", "request", "wait"]);
}

#[test]
fn a_drop_ends_what_a_failed_request_left() {
    let script = Script::of(b"asked twice");
    script.fails("request", ErrorCode::Module, "no more threads");
    let bridge = a_bridge::<18>().unwrap();
    let runtime = Runtime::builder(b"asked twice").bridge(&bridge).start().unwrap();
    drop(bridge);
    let e = runtime.request_shutdown().unwrap_err();
    assert_eq!((e.code(), e.must_exit()), (ErrorCode::Module, true));
    assert!(!is_gone::<18>());
    script.works("request");
    drop(runtime);
    assert!(is_gone::<18>());
    assert_eq!(script.log()[2..], ["start", "request", "request", "wait", "destroy"]);
}

#[test]
fn a_runtime_that_cannot_be_destroyed_is_kept() {
    let script = Script::of(b"destroy");
    let bridge = a_bridge::<6>().unwrap();
    let mut runtime = Runtime::builder(b"destroy").bridge(&bridge).start().unwrap();
    script.fails("destroy", ErrorCode::NotReady, "still in use");
    drop(bridge);
    let e = runtime.shutdown().unwrap_err();
    assert_eq!((e.code(), e.must_exit()), (ErrorCode::NotReady, true));
    assert!(!is_gone::<6>());
}

#[test]
fn a_drop_ends_the_runtime() {
    let script = Script::of(b"drop");
    let bridge = a_bridge::<7>().unwrap();
    let runtime = Runtime::builder(b"drop").bridge(&bridge).start().unwrap();
    drop((bridge, runtime));
    assert_eq!(script.log()[2..], ["start", "request", "wait", "destroy"]);
    assert_eq!(script.waits_on(), Some(thread::current().id()));
    assert!(is_gone::<7>());
}

#[test]
fn nothing_waits_on_a_marked_thread() {
    let script = Script::of(b"marked");
    let bridge = a_bridge::<8>().unwrap();
    {
        let _window = no_wait_thread();
        let e = Runtime::builder(b"marked").bridge(&bridge).start().unwrap_err();
        assert_eq!((e.code(), e.must_exit()), (ErrorCode::NotReady, false));
    }
    assert!(script.log().is_empty());
    let mut runtime = Runtime::builder(b"marked").bridge(&bridge).start().unwrap();
    drop(bridge);
    {
        let _window = no_wait_thread();
        for refused in [runtime.wait_for_shutdown(), runtime.shutdown()] {
            let e = refused.unwrap_err();
            assert_eq!((e.code(), e.must_exit()), (ErrorCode::NotReady, false));
        }
        assert_eq!(script.log()[2..], ["start"], "it goes on");
        runtime.request_shutdown().unwrap();
        // A thread of its own ends it.
        drop(runtime);
    }
    until("the Runtime does not end", is_gone::<8>);
    assert_eq!(script.log().last().unwrap(), "destroy");
    assert_ne!(script.waits_on(), Some(thread::current().id()));
}

/// The window goes on at once, and nothing is freed before the Runtime has ended, or at all if it does not end.
#[test]
fn a_drop_on_a_marked_thread_waits_for_nothing_and_frees_nothing_early() {
    for ends in [true, false] {
        let script = Script::of(if ends { b"window 1" } else { b"window 2" });
        let configuration: &[u8] = if ends { b"window 1" } else { b"window 2" };
        let bridge = a_bridge::<9>().unwrap();
        let runtime = Runtime::builder(configuration).bridge(&bridge).start().unwrap();
        drop(bridge);
        script.holds(true);
        {
            let _window = no_wait_thread();
            drop(runtime);
        }
        // It was asked before the drop returned, and somebody else waits.
        assert_eq!(script.log()[2..4], ["start", "request"]);
        until("nobody waits for the end", || script.waits_on().is_some());
        assert_ne!(script.waits_on(), Some(thread::current().id()));
        assert!(!is_gone::<9>(), "the Runtime still runs");
        if !ends {
            script.fails("wait", ErrorCode::Module, "a module is held");
        }
        script.holds(false);
        if ends {
            until("the Runtime does not end", is_gone::<9>);
            assert_eq!(script.log().last().unwrap(), "destroy");
        } else {
            until("the wait is not over", || script.log().last().unwrap() == "wait");
            thread::sleep(Duration::from_millis(20));
            assert!(!is_gone::<9>() && script.log().last().unwrap() == "wait");
        }
    }
}

#[test]
fn one_thread_waits_while_another_asks() {
    let script = Script::of(b"two threads");
    let runtime = Arc::new(Runtime::builder(b"two threads").start().unwrap());
    let waits = Arc::clone(&runtime);
    let waiting = thread::spawn(move || waits.wait_for_shutdown());
    until("nobody waits", || script.waits_on().is_some());
    assert!(!waiting.is_finished());
    runtime.request_shutdown().unwrap();
    waiting.join().unwrap().unwrap();
    drop(runtime);
    assert_eq!(script.log()[1..], ["start", "request", "wait", "request", "wait", "destroy"]);
}

/// Another process: this test again, which then ends at once.
#[test]
fn exit_at_once_runs_nothing_more() {
    const CHILD: &str = "LOGOS_RUNTIME_TEST_EXITS";
    struct Says;
    impl Drop for Says {
        fn drop(&mut self) {
            println!("dropped");
        }
    }
    if std::env::var_os(CHILD).is_some() {
        let _says = Says;
        println!("before");
        exit_at_once(7);
    }
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "tests::exit_at_once_runs_nothing_more", "--nocapture"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(7));
    let said = String::from_utf8(out.stdout).unwrap();
    assert!(said.contains("before") && !said.contains("dropped"), "{said}");
}
