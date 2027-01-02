//! The app's own panic hook. A process has one: the tests that set it do not meet, for one of them runs in processes of its own.

use host_bridge::app_bridge::{AppBridge, meter_module_types::meter::ReadRequest};
use std::panic::{PanicHookInfo, set_hook};
use std::sync::Mutex;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

/// Which hook was called, and with what.
static SEEN: Mutex<Vec<(&str, String)>> = Mutex::new(Vec::new());

fn hook(which: &'static str) -> impl Fn(&PanicHookInfo<'_>) + Send + Sync {
    move |info| {
        let said = info.payload().downcast_ref::<String>().map_or("no text", String::as_str);
        let at = info.location().unwrap().file().rsplit('/').next().unwrap();
        SEEN.lock().unwrap().push((which, format!("{said} at {at}")));
    }
}

fn seen() -> Vec<(&'static str, String)> {
    std::mem::take(&mut SEEN.lock().unwrap())
}

/// A panic of the app's own, on a thread of its own.
fn panics(what: &'static str) {
    assert!(thread::spawn(move || panic!("{what}")).join().is_err());
}

/// One in an answer's callback. No module runs, so the answer is `NOT_READY`.
fn panics_in_a_callback(bridge: &AppBridge) {
    let (tell, over) = channel::<()>();
    let call = bridge.meter().read(&ReadRequest { channel: 0 }).start(move |_| {
        let _tells_when_it_goes = tell;
        panic!("{}", "the app's secret");
    });
    assert!(over.recv_timeout(Duration::from_secs(20)).is_err());
    drop(call);
}

#[test]
fn every_panic_that_is_not_the_bridges_comes_to_the_apps_hook() {
    let of = |which, what: &str| vec![(which, format!("{what} at panic_hook.rs"))];
    // Set before the bridge is made.
    set_hook(Box::new(hook("first")));
    let bridge = AppBridge::builder().build().unwrap();
    panics("one");
    assert_eq!(seen(), of("first", "one"));
    // On a thread of the bridge's, where the message may hold anything.
    panics_in_a_callback(&bridge);
    assert_eq!(seen(), []);
    // Set after it: nothing of the bridge's comes back over it, with a second bridge neither.
    set_hook(Box::new(hook("second")));
    drop(bridge);
    let bridge = AppBridge::builder().build().unwrap();
    panics("two");
    assert_eq!(seen(), of("second", "two"));
    // It took the place of the SDK's, so it sees the bridge's as well, until the SDK's is before it again.
    panics_in_a_callback(&bridge);
    assert_eq!(seen(), of("second", "the app's secret"));
    logos_sdk::panic::reinstall_panic_hook(logos_sdk::panic::HookScope::Guarded);
    panics_in_a_callback(&bridge);
    assert_eq!(seen(), []);
    panics("three");
    assert_eq!(seen(), of("second", "three"));
}

/// The hook is there when `build` returns: one that the app sets right after it is not lost.
#[test]
#[ignore = "another process: it is run by the next one"]
fn sets_its_hook_right_after() {
    let bridge = AppBridge::builder().build().unwrap();
    set_hook(Box::new(hook("the app's")));
    // Were the SDK's set later, by a thread of the bridge's, it would be over the app's here and keep this to itself.
    panics_in_a_callback(&bridge);
    assert_eq!(seen(), [("the app's", "the app's secret at panic_hook.rs".to_owned())]);
    panics("four");
    assert_eq!(seen(), [("the app's", "four at panic_hook.rs".to_owned())]);
}

#[test]
fn a_hook_that_is_set_right_after_is_not_lost() {
    for _ in 0..20 {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "sets_its_hook_right_after", "--ignored"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    }
}
