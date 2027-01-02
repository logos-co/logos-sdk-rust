//! Rows for a generated bridge in the real Runtime, with its real Capability Authority. The SDK's own tests have a
//! stand-in for both. A process has one bridge, so each row is a process of its own:
//!
//! ```text
//! rows BUNDLE [ROW…]          runs these rows, or all
//! rows BUNDLE run ROW DIR     one row, in its own directory
//! rows BUNDLE serve DIR PORT  the provider's Runtime, which a facade row starts and stops itself
//! rows BUNDLE held DIR        the app of the row `must-exit`, which that one starts itself
//! ```

mod config;
mod generated;
mod halves;
mod setup;

use generated::rows_bridge::{RowsBridge, probe_module_types::probe::*};
use logos_runtime::{Runtime, exit_at_once};
use logos_sdk::failure::{ErrorCode, Failure};
use logos_sdk::host::{BindingState, no_wait_thread};
use logos_sdk::runtime_control::logos::{runtime as rt, runtime_control as rc};
use setup::{Done, Far, Place};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use std::{env, process, thread};

/// The longest that something which never waits may take on a busy machine. What it would have to wait for, if it did,
/// lasts at least two seconds in every row.
const AT_ONCE: Duration = Duration::from_secs(1);
const READY: Duration = Duration::from_secs(15);

const fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

// The rows ----------------------------------------------------------------------------------------

/// The provider's instance, when the app starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    /// The orchestrator starts it.
    Started,
    /// It is configured, and the app starts it 5 s later.
    Late,
    /// The app creates it 5 s later, and starts it.
    Created,
}

#[derive(Debug)]
pub struct Row {
    name: &'static str,
    /// The rules of a bridge with every method, or those of one that leaves one out.
    rules: &'static str,
    /// The provider has a process of its own.
    hosted: bool,
    validity_ms: u64,
    provider: Provider,
    /// The bridge may look for a provider that is not there.
    discover: bool,
    /// Not the bridge, but its two routes by hand (halves.rs).
    by_hand: bool,
    run: fn(&mut App, &Row),
}

const ROW: Row = Row {
    name: "",
    rules: "full",
    hosted: true,
    validity_ms: 600_000,
    provider: Provider::Started,
    discover: true,
    by_hand: false,
    run: ready,
};

/// One that waits for the answer, or gets it in a callback.
const WAIT: bool = true;
const START: bool = false;

#[rustfmt::skip]
const ROWS: &[Row] = &[
    Row { name: "two-routes", by_hand: true, run: two_routes, ..ROW },
    Row { name: "facade-two-routes", by_hand: true, run: two_routes, ..ROW },
    Row { name: "ready", ..ROW },
    Row { name: "short", rules: "short", run: short, ..ROW },
    Row { name: "late", provider: Provider::Late, run: late, ..ROW },
    Row { name: "created", provider: Provider::Created, run: late, ..ROW },
    Row { name: "created-no-discover", provider: Provider::Created, discover: false, run: late, ..ROW },
    Row { name: "again", run: again, ..ROW },
    Row { name: "dropped", run: dropped, ..ROW },
    Row { name: "renew", validity_ms: 20_000, run: renew, ..ROW },
    Row { name: "beside", run: beside, ..ROW },
    Row { name: "suspended", run: suspended, ..ROW },
    Row { name: "quit-wait-heed", run: |a, r| quit(a, r, Quit { by: WAIT, heed: true, stand_still: false, clean: true }), ..ROW },
    Row { name: "quit-wait-deaf", run: |a, r| quit(a, r, Quit { by: WAIT, heed: false, stand_still: false, clean: false }), ..ROW },
    Row { name: "quit-wait-suspended", run: |a, r| quit(a, r, Quit { by: WAIT, heed: true, stand_still: true, clean: false }), ..ROW },
    Row { name: "quit-wait-near", hosted: false, run: |a, r| quit(a, r, Quit { by: WAIT, heed: false, stand_still: false, clean: false }), ..ROW },
    Row { name: "quit-start-heed", run: |a, r| quit(a, r, Quit { by: START, heed: true, stand_still: false, clean: true }), ..ROW },
    Row { name: "quit-start-deaf", run: |a, r| quit(a, r, Quit { by: START, heed: false, stand_still: false, clean: false }), ..ROW },
    Row { name: "quit-start-suspended", run: |a, r| quit(a, r, Quit { by: START, heed: true, stand_still: true, clean: false }), ..ROW },
    Row { name: "quit-start-near", hosted: false, run: |a, r| quit(a, r, Quit { by: START, heed: false, stand_still: false, clean: false }), ..ROW },
    Row { name: "given-up-far", run: given_up, ..ROW },
    Row { name: "given-up-near", hosted: false, run: given_up, ..ROW },
    Row { name: "must-exit", hosted: false, run: must_exit, ..ROW },
    Row { name: "facade-late", run: facade_late, ..ROW },
    Row { name: "facade-lost", run: |a, _| facade_back(a, false), ..ROW },
    Row { name: "facade-trust", run: |a, _| facade_back(a, true), ..ROW },
    Row { name: "facade-silent", run: facade_silent, ..ROW },
];

// What a row says ---------------------------------------------------------------------------------

static RED: AtomicBool = AtomicBool::new(false);
/// A provider's process that stands still, for the end of a row.
static STOPPED: AtomicU32 = AtomicU32::new(0);

/// One line of the row, which is red if `holds` is false. Returns `holds`.
macro_rules! expect {
    ($holds:expr, $($what:tt)+) => {{
        let holds: bool = $holds;
        println!("  {} {}", if holds { "ok  " } else { "RED " }, format_args!($($what)+));
        if !holds { RED.store(true, SeqCst); }
        holds
    }};
}

fn why(f: &Failure) -> String {
    format!("{}: {}", f.code(), f.message().unwrap_or("no message"))
}

fn said<T>(r: &Result<T, Failure>) -> String {
    r.as_ref().err().map_or("no failure".into(), why)
}

fn code<T>(r: &Result<T, Failure>) -> Option<ErrorCode> {
    r.as_ref().err().map(Failure::code)
}

fn until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    while !done() {
        if Instant::now() >= end {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}

mod signal {
    unsafe extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    #[cfg(target_os = "linux")]
    pub const STOP: i32 = 19;
    #[cfg(target_os = "linux")]
    pub const CONT: i32 = 18;
    #[cfg(target_os = "macos")]
    pub const STOP: i32 = 17;
    #[cfg(target_os = "macos")]
    pub const CONT: i32 = 19;
    pub const KILL: i32 = 9;

    pub fn send(pid: u32, signal: i32) {
        // SAFETY: two numbers, and a process of this program's own.
        unsafe { kill(i32::try_from(pid).unwrap(), signal) };
    }
}

/// The end of a row: without destructors, which a failed shutdown forbids.
fn leave(app: &App) -> ! {
    if RED.load(SeqCst) {
        app.states.print();
    }
    match STOPPED.load(SeqCst) {
        0 => {}
        pid => signal::send(pid, signal::KILL),
    }
    exit_at_once(i32::from(RED.load(SeqCst)))
}

/// Runs `f` on a thread that may not wait, as a window's.
fn window<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    thread::scope(|s| {
        let in_it = move || {
            let _mark = no_wait_thread();
            f()
        };
        s.spawn(in_it).join().unwrap()
    })
}

// The app -----------------------------------------------------------------------------------------

/// What `on_state` said, in its order.
struct States {
    begun: Instant,
    all: Mutex<Vec<(Duration, BindingState)>>,
}

impl States {
    fn with<T>(&self, f: impl FnOnce(&[(Duration, BindingState)]) -> T) -> T {
        f(&self.all.lock().unwrap())
    }

    /// After the first `Ready`: before that one the provider may still be starting.
    fn failing(&self) -> usize {
        let after = |s: &BindingState| matches!(s, BindingState::Failing { count: 1.., .. });
        self.with(|all| all.iter().filter(|(_, s)| after(s)).count())
    }

    /// `Ready` is the last word: its count, and whether events may be missing.
    fn last_ready(&self) -> Option<(u64, bool)> {
        self.with(|all| match all.last() {
            Some((_, BindingState::Ready { count, events_may_be_missing })) => {
                Some((*count, *events_may_be_missing))
            }
            _ => None,
        })
    }

    fn print(&self) {
        self.with(|all| {
            for (at, s) in all {
                let failure = match s {
                    BindingState::Ready { .. } => String::new(),
                    BindingState::Failing { failure, .. } => why(failure),
                };
                println!("       {} ms: {s:?} {failure}", at.as_millis());
            }
        });
    }
}

struct App {
    place: Place,
    configuration: Vec<u8>,
    far: Option<Far>,
    by_hand: bool,
    runtime: Option<Runtime>,
    bridge: Option<RowsBridge>,
    states: Arc<States>,
}

impl App {
    fn new(place: Place, configuration: Vec<u8>, far: Option<Far>, by_hand: bool) -> App {
        let states = Arc::new(States { begun: Instant::now(), all: Mutex::default() });
        let to = Arc::clone(&states);
        let bridge = RowsBridge::builder()
            .on_state(move |_, _, state| {
                to.all.lock().unwrap().push((to.begun.elapsed(), state.clone()));
            })
            .build();
        App { place, configuration, far, by_hand, runtime: None, bridge: bridge.ok(), states }
    }

    fn start(&mut self) -> bool {
        let builder = Runtime::builder(&self.configuration);
        let started = if self.by_hand {
            builder.native_binding(&halves::TABLE).start()
        } else {
            builder.bridge(self.b()).start()
        };
        let e = started.as_ref().err().map(ToString::to_string).unwrap_or_default();
        self.runtime = started.ok();
        expect!(self.runtime.is_some(), "the Runtime started {e}")
    }

    fn b(&self) -> &RowsBridge {
        self.bridge.as_ref().unwrap()
    }

    fn is_ready(&self, limit: Duration) -> bool {
        let r = self.b().wait_ready(limit);
        expect!(r.is_ok(), "wait_ready: {}", said(&r))
    }

    /// `None` is a clean end.
    fn stop(&mut self) -> (Option<logos_runtime::Error>, Duration) {
        let begun = Instant::now();
        let e = self.runtime.as_mut().unwrap().shutdown().err();
        (e, begun.elapsed())
    }

    /// The end of a row in which nothing is under way any more.
    fn end(&mut self) {
        let (e, took) = self.stop();
        expect!(e.is_none(), "the shutdown took {} ms: {e:?}", took.as_millis());
    }
}

fn hold(ms: u32, heed: bool) -> HoldRequest {
    HoldRequest { ms, heed }
}

/// A call of the window's to its end, and how long it kept the window.
fn ask(app: &App, timeout: Duration) -> (Option<ErrorCode>, Duration) {
    let probe = app.b().probe();
    window(|| {
        let (tell, over) = mpsc::channel();
        let asked = Instant::now();
        let call = probe.bump(&BumpRequest { by: 1 }).timeout(timeout).start(move |answer| {
            let _ = tell.send(code(&answer));
        });
        let kept = asked.elapsed();
        let answer = over.recv_timeout(timeout + secs(10));
        drop(call);
        (answer.unwrap_or_else(|e| panic!("a call never ended: {e}")), kept)
    })
}

fn works(app: &App) -> bool {
    ask(app, secs(3)).0.is_none()
}

/// Which process the provider runs in, after its first answer.
fn provider(app: &App, hosted: bool) -> Option<u32> {
    if !app.is_ready(READY) {
        return None;
    }
    let who = app.b().probe().bump(&BumpRequest { by: 1 }).wait();
    let pid = who.as_ref().map_or(0, |r| r.pid);
    let place = if hosted { "a process of its own" } else { "this process" };
    let holds = who.is_ok() && (pid != process::id()) == hosted;
    expect!(holds, "the provider runs in {place}: {}", said(&who)).then_some(pid)
}

// In one Runtime ----------------------------------------------------------------------------------

/// [DECISIONS G1532] A binding's methods and its events have a route each. The rules, made for the binding as a whole, allow
/// both, and the Runtime refuses on each what the other is for.
fn two_routes(app: &mut App, _: &Row) {
    let mut far = app.far.is_some().then(|| Server::of(app));
    if far.as_mut().is_some_and(|far| !far.start()) {
        return;
    }
    // The module starts after the Runtime.
    let mut leases = None;
    until(READY, || {
        leases = halves::LEASES.lock().unwrap().clone();
        leases.is_some()
    });
    let Some([calls, events]) = leases else {
        expect!(false, "the module has its two leases");
        return;
    };
    for (what, lease) in [("methods", &calls), ("events", &events)] {
        let begun = Instant::now();
        let up = until(secs(30), || lease.renew_if_due().is_ok() && lease.left().is_some());
        let ms = begun.elapsed().as_millis();
        expect!(up, "the route of the {what} is {:?}, after {ms} ms", lease.route_id());
    }
    expect!(calls.route_id() != events.route_id(), "they are two");

    let (tell, totals) = mpsc::channel();
    let heard = Mutex::new(tell);
    let hear = move |e: BumpedEvent| _ = heard.lock().unwrap().send(e.total);
    let sub = events.subscribe::<BumpedEvent>(hear, None);
    expect!(sub.is_ok(), "the events' route subscribes: {}", said(&sub));
    let r = halves::bump(&calls);
    expect!(r.is_ok(), "the methods' route calls: {}", said(&r));
    expect!(totals.recv_timeout(secs(5)).is_ok(), "and the event of that call arrives");

    let r = halves::bump(&events);
    expect!(
        code(&r) == Some(ErrorCode::NotAuthorised),
        "the events' route calls nothing: {}",
        said(&r)
    );
    let r = calls.subscribe::<BumpedEvent>(|_| {}, None);
    let refused = code(&r) == Some(ErrorCode::NotAuthorised);
    expect!(refused, "the methods' route subscribes to nothing: {}", said(&r));
    // What was refused ended neither.
    let r = halves::bump(&calls);
    expect!(r.is_ok() && totals.recv_timeout(secs(5)).is_ok(), "both go on: {}", said(&r));
    drop(sub);
    app.end();
    leave(app);
}

/// Methods and events, with the rules that were made from the bridge's own file.
fn ready(app: &mut App, _: &Row) {
    if !app.is_ready(READY) {
        return;
    }
    let (tell, events) = mpsc::channel();
    let sub = app.b().probe().subscribe_bumped_event(move |e| _ = tell.send(e.total), |_| {});
    let made = sub.wait_made(secs(5));
    if !expect!(made.is_ok(), "subscribed: {}", said(&made)) {
        return;
    }
    let total = app.b().probe().bump(&BumpRequest { by: 7 }).wait().map(|r| r.total);
    expect!(total == Ok(7), "the call was answered: {}", said(&total));
    expect!(events.recv_timeout(secs(5)) == Ok(7), "the event arrived");
}

/// The rules were made from a file that leaves out one method that this bridge asks for. The route is refused as a whole.
fn short(app: &mut App, _: &Row) {
    let begun = Instant::now();
    let r = app.b().wait_ready(READY);
    expect!(code(&r) == Some(ErrorCode::NotAuthorised), "wait_ready failed: {}", said(&r));
    expect!(said(&r).contains(": probe"), "and names the binding");
    expect!(begun.elapsed() < secs(10), "after {} ms of 15 s", begun.elapsed().as_millis());
}

/// The provider comes only 5 s later. The wait goes on until then, for one that is configured and does not run yet, and
/// for one that is not even created. The second needs the rule for `discover`: without it a provider that does not exist
/// looks like one that is forbidden, and the wait ends at once.
fn late(app: &mut App, row: &Row) {
    let name = |s| rt::ModuleName(s);
    let begun = Instant::now();
    let b = app.b().clone();
    let create = row.provider == Provider::Created;
    let starter = thread::spawn(move || {
        thread::sleep(secs(5));
        let module = name("probe_module".try_into().unwrap());
        let mut instance = rt::ModuleInstanceId("probe".try_into().unwrap());
        if create {
            let request = rc::CreateModuleRequest {
                module: module.clone(),
                request_key: "rows".try_into().unwrap(),
            };
            let made = b.runtime_control().create_module(&request).wait();
            let why = said(&made);
            let Ok(rc::CreateModuleResponse::MapInstanceModule(named)) = made else {
                expect!(false, "the provider was created after 5 s: {why}");
                return;
            };
            instance = named.instance;
        }
        let request = rc::StartModuleRequest {
            expected_execution_revision: None,
            instance: Some(instance),
            module,
            provider: None,
            request_key: None,
        };
        let r = b.runtime_control().start_module(&request).wait();
        expect!(r.is_ok(), "the provider was started after 5 s: {}", said(&r));
    });
    let r = app.b().wait_ready(secs(30));
    let took = begun.elapsed();
    starter.join().unwrap();
    if row.discover {
        expect!(r.is_ok(), "wait_ready: {}", said(&r));
        expect!(took >= secs(5), "it waited, for {} ms", took.as_millis());
        expect!(works(app), "a call is answered");
    } else {
        expect!(code(&r) == Some(ErrorCode::NotAuthorised), "wait_ready failed: {}", said(&r));
        expect!(took < secs(5), "before the provider was there, after {} ms", took.as_millis());
    }
}

/// The app ends its Runtime and starts another one with the same bridge. That is the second run of the bridge's module.
fn again(app: &mut App, _: &Row) {
    for count in 1..=2 {
        if app.runtime.is_none() && !app.start() {
            return;
        }
        if !app.is_ready(READY) {
            return;
        }
        let (tell, events) = mpsc::channel();
        let end = move |_| {};
        let sub = app.b().probe().subscribe_bumped_event(move |e| _ = tell.send(e.total), end);
        expect!(sub.wait_made(secs(5)).is_ok(), "subscribed");
        expect!(works(app) && events.recv_timeout(secs(5)).is_ok(), "a call, and its event");
        let is_it = || app.states.last_ready().is_some_and(|(n, _)| n == count);
        expect!(until(secs(5), is_it), "the state has the count {count}");
        if count == 2 {
            return;
        }
        app.end();
        app.runtime = None;
        expect!(sub.is_over(), "the subscription ended with the first Runtime");
        let r = app.b().probe().bump(&BumpRequest { by: 1 }).wait();
        expect!(code(&r) == Some(ErrorCode::NotReady), "a call in between: {}", said(&r));
    }
}

/// The app drops its Runtime on the window's thread, which may not wait. Another thread ends it, and the bridge can be used
/// with the next one.
fn dropped(app: &mut App, _: &Row) {
    if !app.is_ready(READY) {
        return;
    }
    let bridge = app.bridge.take();
    let runtime = app.runtime.take();
    let kept = window(move || {
        let begun = Instant::now();
        drop((runtime, bridge));
        begun.elapsed()
    });
    expect!(kept < AT_ONCE, "the window was kept for {} ms", kept.as_millis());
    // The process can have another bridge once the Runtime has let go of this one, which is after its end.
    let begun = Instant::now();
    let next = || RowsBridge::builder().build().map(|b| app.bridge = Some(b)).is_ok();
    let took = until(secs(30), next).then(|| begun.elapsed().as_millis());
    if expect!(took.is_some(), "the Runtime has ended after {took:?} ms more") && app.start() {
        expect!(app.is_ready(READY) && works(app), "the next one runs");
    }
}

/// Decisions live 20 s, so the routes are renewed all the time. The window's calls go on and no event is lost. Each may
/// last almost as long as a route, so most of them wait for a renewal before they are sent.
fn renew(app: &mut App, _: &Row) {
    if !app.is_ready(READY) {
        return;
    }
    let events = Arc::new(AtomicU64::new(0));
    let to = Arc::clone(&events);
    let heard = move |_| _ = to.fetch_add(1, SeqCst);
    let sub = app.b().probe().subscribe_bumped_event(heard, |_| {});
    if !expect!(sub.wait_made(secs(5)).is_ok(), "subscribed") {
        return;
    }
    let (mut asked, mut answered, mut kept, mut longest) = (0, 0, Duration::ZERO, Duration::ZERO);
    let begun = Instant::now();
    while begun.elapsed() < secs(50) {
        let at = Instant::now();
        let (code, k) = ask(app, Duration::from_millis(19_500));
        asked += 1;
        match code {
            None => answered += 1,
            Some(code) => println!("       {code} after {} ms", at.elapsed().as_millis()),
        }
        (kept, longest) = (kept.max(k), longest.max(at.elapsed()));
        thread::sleep(Duration::from_millis(100));
    }
    expect!(asked > 20 && answered == asked, "{answered} of {asked} calls were answered");
    expect!(kept < AT_ONCE, "none kept the window for more than {} ms", kept.as_millis());
    expect!(longest < secs(5), "none took longer than {} ms", longest.as_millis());
    let all = || events.load(SeqCst) == answered;
    expect!(until(secs(5), all), "{} events arrived", events.load(SeqCst));
    let quiet = app.states.failing() == 0 && app.states.last_ready() == Some((1, false));
    expect!(quiet, "nothing died, and no renewal failed");
}

/// A long call costs the others nothing, on any thread: all of them are on the way at once.
fn beside(app: &mut App, row: &Row) {
    if provider(app, row.hosted).is_none() {
        return;
    }
    let probe = app.b().probe();
    let long = thread::spawn(move || probe.hold(&hold(4_000, true)).wait());
    thread::sleep(Duration::from_millis(500));
    let begun = Instant::now();
    let (code, kept) = ask(app, secs(3));
    let took = begun.elapsed().as_millis();
    let meanwhile = !long.is_finished();
    expect!(
        code.is_none() && meanwhile,
        "the window's call was answered after {took} ms, beside it"
    );
    expect!(kept < AT_ONCE, "and did not keep the window");
    let long = long.join().unwrap();
    expect!(long.is_ok(), "the long call was answered too: {}", said(&long));
}

/// The provider's process stands still. The window's call returns at once and ends by its own limit. When the process
/// goes on, the next call works.
fn suspended(app: &mut App, row: &Row) {
    let Some(pid) = provider(app, row.hosted) else { return };
    signal::send(pid, signal::STOP);
    STOPPED.store(pid, SeqCst);
    let begun = Instant::now();
    let (code, kept) = ask(app, secs(2));
    let took = begun.elapsed();
    expect!(
        code == Some(ErrorCode::Timeout),
        "it ended with {code:?} after {} ms",
        took.as_millis()
    );
    expect!(took < secs(6) && kept < AT_ONCE, "the window was not kept");
    signal::send(pid, signal::CONT);
    STOPPED.store(0, SeqCst);
    expect!(until(secs(15), || works(app)), "the next call works once the process goes on");
}

// The end -----------------------------------------------------------------------------------------

struct Quit {
    by: bool,
    /// The provider returns when its caller gives up.
    heed: bool,
    /// The provider's process stands still.
    stand_still: bool,
    /// The Runtime ends within its grace, 10 s.
    clean: bool,
}

/// The app quits while a call is under way. It is given up, and its caller is told so, whether the provider heeds that or
/// not. A provider that does not holds up the Runtime's own end, and so the process must end.
fn quit(app: &mut App, row: &Row, q: Quit) {
    let Some(pid) = provider(app, row.hosted) else { return };
    let ends = Arc::new(AtomicU32::new(0));
    let to = Arc::clone(&ends);
    let on_end = move |_| _ = to.fetch_add(1, SeqCst);
    let sub = app.b().probe().subscribe_bumped_event(|_| {}, on_end);
    expect!(sub.wait_made(secs(5)).is_ok(), "subscribed");

    let (tell, answers) = mpsc::channel();
    let asked = Arc::new(OnceLock::<Instant>::new());
    let since = Arc::clone(&asked);
    let call = app.b().probe().hold(&hold(60_000, q.heed)).timeout(secs(90));
    let tell = move |answer: Result<HoldResponse, Failure>| {
        let after = since.get().map(Instant::elapsed);
        let _ = tell.send((code(&answer), after));
    };
    let mut pending = None;
    if q.by == WAIT {
        thread::spawn(move || tell(call.wait()));
    } else {
        pending = Some(call.start(tell));
    }
    let early = answers.recv_timeout(Duration::from_millis(500));
    expect!(early == Err(RecvTimeoutError::Timeout), "the call is under way");
    if q.stand_still {
        signal::send(pid, signal::STOP);
        STOPPED.store(pid, SeqCst);
    }

    asked.set(Instant::now()).unwrap();
    let (e, took) = app.stop();
    let ms = took.as_millis();
    if q.clean {
        expect!(e.is_none() && took < secs(8), "the shutdown took {ms} ms: {e:?}");
    } else {
        let given_up = e.as_ref().is_some_and(|e| e.code() == ErrorCode::Module && e.must_exit());
        expect!(given_up, "the shutdown gave up: {}", e.map_or("no".into(), |e| e.to_string()));
        expect!(took >= secs(9) && took < secs(20), "after the grace of 10 s: {ms} ms");
    }
    match answers.recv_timeout(secs(1)) {
        // The bridge gives it up. The Runtime ends the routes of what it stops, too, and tells the provider. If that one
        // returns, this end can be the first, and then it counts [SPEC INTERFACE l.2034; RUNTIME l.1281].
        Ok((Some(code), Some(after)))
            if code == ErrorCode::Cancelled || q.clean && code == ErrorCode::Transport =>
        {
            let soon = after < secs(5) && after <= took + Duration::from_millis(50);
            let ms = after.as_millis();
            expect!(soon, "the call ended with {code:?}, {ms} ms after the app quit");
        }
        other => drop(expect!(false, "the call has ended: {other:?}")),
    }
    if !q.clean {
        leave(app);
    }
    let begun = Instant::now();
    drop((sub, pending));
    (app.runtime, app.bridge) = (None, None);
    expect!(begun.elapsed() < AT_ONCE, "letting go took {} ms", begun.elapsed().as_millis());
    thread::sleep(secs(1));
    let quiet = answers.try_recv().is_err() && ends.load(SeqCst) == 0;
    expect!(quiet, "nothing ran since, and the subscription ended without `on_end`");
    leave(app);
}

/// The app gives up a call that its provider holds and does not look at: that takes no time, although the provider goes on
/// [SPEC INTERFACE l.2053]. No callback begins after it: not when the provider answers after all, and not when the app
/// quits while the provider holds the next one.
fn given_up(app: &mut App, row: &Row) {
    static RAN: AtomicU32 = AtomicU32::new(0);
    if provider(app, row.hosted).is_none() {
        return;
    }
    let give_up = |ms| {
        let probe = app.b().probe();
        window(move || {
            let call = probe.hold(&hold(ms, false)).timeout(secs(90));
            let pending = call.start(|_| _ = RAN.fetch_add(1, SeqCst));
            thread::sleep(Duration::from_millis(500));
            expect!(
                pending.is_pending(),
                "a call that the provider holds for {ms} ms is under way"
            );
            let begun = Instant::now();
            drop(pending);
            expect!(begun.elapsed() < AT_ONCE, "its end took {} ms", begun.elapsed().as_millis());
        });
    };
    give_up(4_000);
    thread::sleep(secs(6));
    expect!(RAN.load(SeqCst) == 0, "the provider has returned since, and no callback ran");

    give_up(60_000);
    let begun = Instant::now();
    let (code, kept) = ask(app, secs(3));
    let took = begun.elapsed().as_millis();
    expect!(
        code.is_none() && kept < AT_ONCE,
        "the next call was answered after {took} ms: {code:?}"
    );
    let (e, took) = app.stop();
    let given_up = e.as_ref().is_some_and(|e| e.code() == ErrorCode::Module && e.must_exit());
    expect!(given_up, "the shutdown gave up, since the provider holds the call: {e:?}");
    expect!(took >= secs(9) && took < secs(20), "after the grace: {} ms", took.as_millis());
    thread::sleep(secs(1));
    expect!(RAN.load(SeqCst) == 0, "and no callback ran");
    leave(app);
}

/// An app that ends as the guide says ends also while its Runtime cannot: with the status 1 once the grace is over, with
/// what it wrote before, and without letting go of anything.
fn must_exit(app: &mut App, _: &Row) {
    app.end();
    (app.runtime, app.bridge) = (None, None);
    let log = app.place.dir.join("held.txt");
    let begun = Instant::now();
    // Beside this row's, where the Module Host is found.
    let dir = app.place.dir.with_file_name("held");
    let Some(mut child) = run_again(&app.place, &["held", dir.to_str().unwrap()], &log) else {
        return;
    };
    let mut status = None;
    while status.is_none() && begun.elapsed() < secs(60) {
        thread::sleep(Duration::from_millis(50));
        status = child.try_wait().unwrap();
    }
    let took = begun.elapsed();
    if !expect!(status.is_some(), "the app ended after {} ms", took.as_millis()) {
        child.kill().unwrap();
    }
    let wrote = fs::read_to_string(log).unwrap();
    expect!(status.and_then(|s| s.code()) == Some(1), "with the status 1: {status:?}");
    expect!(took >= secs(9), "and not before the grace of 10 s");
    expect!(wrote.contains("THE BODY IS THROUGH"), "what it wrote before is there");
    expect!(wrote.contains("so the process must"), "and why");
    expect!(!wrote.contains("IT LET GO"), "it let go of nothing");
    if RED.load(SeqCst) {
        println!("{wrote}");
    }
}

/// That app. Its provider, in its own process, never ends the call.
fn held(place: &Place) -> Done {
    struct LetsGo;
    impl Drop for LetsGo {
        fn drop(&mut self) {
            println!("IT LET GO");
        }
    }
    fs::create_dir_all(&place.dir)?;
    let near = Row { hosted: false, ..ROW };
    let configuration = setup::near(place, &near)?;
    let held = LetsGo;
    let on_state = move |_: &RowsBridge, _: &str, _: &BindingState| {
        let _held = &held;
    };
    let app = RowsBridge::builder().on_state(on_state).build().map_err(|f| why(&f))?;
    let mut runtime = Runtime::builder(&configuration).bridge(&app).start()?;
    app.wait_ready(READY).map_err(|f| why(&f))?;
    let call = app.probe().hold(&hold(600_000, false)).start(|_| {});
    thread::sleep(Duration::from_millis(500));
    println!("THE BODY IS THROUGH");
    drop((call, app));
    runtime.shutdown()?;
    Ok(())
}

// Behind a facade ---------------------------------------------------------------------------------

/// The Runtime of a provider behind a facade, in a process of its own.
fn serve(place: &Place, port: u16) -> Done {
    let configuration = fs::read(place.dir.join("far.cbor"))?;
    let mut app = App::new(place.clone(), configuration, None, false);
    if !app.start() || !app.is_ready(READY) {
        return Err("far: not ready".into());
    }
    let control = app.b().runtime_control();
    let all = rc::ListModulesRequest { cursor: None, instance: None, limit: None, module: None };
    let modules = control.list_modules(&all).wait().map_err(|f| why(&f))?.modules;
    let probe = modules.into_iter().find(|m| m.module.0.as_str() == "probe_module");
    let provider = probe.and_then(|m| m.provider).ok_or("far: no provider")?;
    let listener = rt::TlsTcpRuntimeAddress {
        host: rt::HostName("127.0.0.1".try_into()?),
        port: rt::Port(port),
        profile: rt::AddressProfile("logos.remote.tls-tcp".try_into()?),
        server_name: None,
    };
    let export = rc::ProviderExportRecord {
        enabled: true,
        listener: rt::RemoteListenerAddress::LogosNsRuntimeTlsTcpRuntimeAddress(listener),
        provider: rt::ModuleProviderAddress {
            provider: provider.provider.clone(),
            runtime_instance_id: None,
        },
    };
    let request = rc::SetProviderExportRequest { export };
    control.set_provider_export(&request).wait().map_err(|f| why(&f))?;
    println!("SERVING {}", provider.provider.0);
    // Until it is killed, or the row that started it has gone and its end of this pipe with it.
    let _ = std::io::Read::read(&mut std::io::stdin(), &mut [0]);
    exit_at_once(0)
}

/// This program again, in a process of its own, with both of its outputs in `log`.
fn run_again(place: &Place, words: &[&str], log: &Path) -> Option<Child> {
    let out = File::create(log).unwrap();
    let child = Command::new(place.bundle.join("bin/rows"))
        .arg(&place.bundle)
        .args(words)
        .stdin(Stdio::piped())
        .stderr(out.try_clone().unwrap())
        .stdout(out)
        .spawn();
    expect!(child.is_ok(), "a process was started: {:?}", child.as_ref().err());
    child.ok()
}

/// The provider's Runtime, as a facade row has it.
struct Server {
    place: Place,
    port: u16,
    child: Option<Child>,
    runs: u32,
}

impl Server {
    fn of(app: &App) -> Server {
        let far = app.far.as_ref().unwrap();
        assert!(far.far.exists());
        Server { place: app.place.clone(), port: far.port, child: None, runs: 0 }
    }

    fn start(&mut self) -> bool {
        self.runs += 1;
        let log = self.place.dir.join(format!("far-{}.txt", self.runs));
        let (dir, port) = (self.place.dir.display().to_string(), self.port.to_string());
        self.child = run_again(&self.place, &["serve", &dir, &port], &log);
        let said = || fs::read_to_string(&log).unwrap();
        let up = self.child.is_some() && until(secs(30), || said().contains("SERVING "));
        if !up {
            println!("{}", said());
        }
        expect!(up, "the provider's Runtime runs")
    }

    fn kill(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
            println!("       the provider's Runtime was killed");
        }
    }

    /// Its trust from the next start on.
    fn trust(&self, which: &str) -> bool {
        let dir = self.place.dir.join("far");
        let moved = fs::rename(dir.join(format!("trust-{which}.cbor")), dir.join("trust.cbor"));
        expect!(moved.is_ok(), "the provider's Runtime has the trust `{which}`")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.kill();
    }
}

/// The provider's Runtime starts only later. Until then the wait fails, and says for what.
fn facade_late(app: &mut App, row: &Row) {
    let r = app.b().wait_ready(secs(3));
    let later = r.is_err() && code(&r) != Some(ErrorCode::NotAuthorised);
    expect!(later && said(&r).contains(": probe"), "wait_ready failed: {}", said(&r));
    let mut far = Server::of(app);
    if !far.start() {
        return;
    }
    let begun = Instant::now();
    if app.is_ready(secs(60)) {
        println!("       {} ms after it", begun.elapsed().as_millis());
        ready(app, row);
    }
    // While the provider is there.
    app.end();
    leave(app);
}

/// The provider's Runtime goes, and comes back. In between it may have withdrawn its trust in the app. The bridge then has
/// a new route under the same subscriptions, and says that events may be missing.
fn facade_back(app: &mut App, lose_trust: bool) {
    let mut far = Server::of(app);
    if !far.start() || !app.is_ready(secs(30)) {
        return;
    }
    let events = Arc::new(AtomicU64::new(0));
    let to = Arc::clone(&events);
    let heard = move |_| _ = to.fetch_add(1, SeqCst);
    let sub = app.b().probe().subscribe_bumped_event(heard, |_| {});
    let both = || works(app) && events.load(SeqCst) > 0;
    expect!(until(secs(15), both), "calls are answered, and events arrive");
    expect!(app.states.last_ready() == Some((1, false)), "the state is Ready, for the first time");

    far.kill();
    if lose_trust && (!far.trust("none") || !far.start()) {
        return;
    }
    expect!(until(secs(30), || app.states.failing() > 0), "the state is Failing");
    let (code, kept) = ask(app, secs(3));
    expect!(code.is_some() && kept < AT_ONCE, "a call fails, and the window is not kept: {code:?}");
    if lose_trust {
        thread::sleep(secs(5));
        let still = app.states.last_ready().is_none() && !works(app);
        expect!(still, "it stays so while the trust is gone");
        far.kill();
        if !far.trust("again") {
            return;
        }
    }

    if !far.start() {
        return;
    }
    let begun = Instant::now();
    let back = || app.states.last_ready().is_some();
    expect!(until(secs(60), back), "Ready again, {} ms after it", begun.elapsed().as_millis());
    let missing = app.states.last_ready() == Some((1, true));
    expect!(missing, "with the same count, and events may be missing");
    events.store(0, SeqCst);
    expect!(until(secs(15), both), "calls are answered, and the same subscription hears events");
    expect!(!sub.is_over(), "which has not ended");
}

/// The provider's Runtime stands still, with its connection open. Nothing says so: the call ends by its own limit.
fn facade_silent(app: &mut App, _: &Row) {
    let mut far = Server::of(app);
    if !far.start() || !app.is_ready(secs(30)) {
        return;
    }
    expect!(works(app), "a call was answered");
    let pid = far.child.as_ref().unwrap().id();
    signal::send(pid, signal::STOP);
    let begun = Instant::now();
    let (code, kept) = ask(app, secs(2));
    let took = begun.elapsed().as_millis();
    expect!(code == Some(ErrorCode::Timeout), "the call ended with {code:?} after {took} ms");
    expect!(kept < AT_ONCE, "the window was not kept");
    signal::send(pid, signal::CONT);
    expect!(until(secs(30), || works(app)), "calls are answered once it goes on");
}

// The program -------------------------------------------------------------------------------------

fn one(place: Place, row: &Row) -> Done {
    println!("ROW {}", row.name);
    let (configuration, far) = if cfg!(feature = "far") {
        setup::far(&place).map(|(c, far)| (c, Some(far)))?
    } else {
        (setup::near(&place, row)?, None)
    };
    let mut app = App::new(place, configuration, far, row.by_hand);
    if app.start() {
        (row.run)(&mut app, row);
        if app.runtime.is_some() {
            app.end();
        }
    }
    leave(&app)
}

/// Runs each row in a process and a directory of its own.
fn all(bundle: &Path, only: &[String]) -> Done<bool> {
    // The Runtime makes sockets in a row's directory, and the path of one has 103 bytes at most on macOS. So the names are
    // short, and a long way to the temporary directory is not taken.
    let tmp = Some(env::temp_dir()).filter(|t| t.as_os_str().len() <= 40);
    let work =
        fs::canonicalize(tmp.unwrap_or("/tmp".into()))?.join(format!("rows-{}", process::id()));
    fs::create_dir_all(&work)?;
    let module_host = work.join("logos-module-host");
    fs::copy(bundle.join("bin/logos-module-host"), &module_host)?;
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(&module_host, mode)?;
    if let Some(name) = only.iter().find(|n| !ROWS.iter().any(|r| r.name == **n)) {
        return Err(format!("there is no row {name}").into());
    }
    let mut red = Vec::new();
    let chosen = |r: &Row| only.is_empty() || only.iter().any(|n| n == r.name);
    for (number, row) in ROWS.iter().enumerate().filter(|(_, r)| chosen(r)) {
        let program = if row.name.starts_with("facade-") { "bin/rows-far" } else { "bin/rows" };
        let dir = work.join(number.to_string());
        fs::create_dir_all(&dir)?;
        let begun = Instant::now();
        let mut child = Command::new(bundle.join(program))
            .args([bundle.as_os_str(), "run".as_ref(), row.name.as_ref(), dir.as_os_str()])
            .spawn()?;
        let mut status = None;
        while status.is_none() && begun.elapsed() < secs(300) {
            thread::sleep(Duration::from_millis(50));
            status = child.try_wait()?;
        }
        if status.is_none() {
            child.kill()?;
            child.wait()?;
        }
        let green = status.is_some_and(|s| s.success());
        if !green {
            red.push(row.name);
        }
        let word = if green { "GREEN" } else { "RED" };
        println!("{word} {} after {} s: {status:?}", row.name, begun.elapsed().as_secs());
    }
    fs::remove_dir_all(&work)?;
    println!("{}", if red.is_empty() { "ALL GREEN".to_owned() } else { format!("RED: {red:?}") });
    Ok(red.is_empty())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some((&bundle, words)) = words.split_first() else {
        eprintln!("usage: rows BUNDLE [ROW…]");
        return ExitCode::from(2);
    };
    let bundle = PathBuf::from(bundle);
    let place = |dir: &str| Place { bundle: bundle.clone(), dir: dir.into() };
    let done = match words {
        ["run", row, dir] => {
            let row = ROWS.iter().find(|r| r.name == *row).expect("a row of that name");
            one(place(dir), row).map(|()| true)
        }
        ["serve", dir, port] => serve(&place(dir), port.parse().expect("a port")).map(|()| true),
        ["held", dir] => held(&place(dir)).map(|()| true),
        _ => all(&bundle, &args[1..]),
    };
    match done {
        Ok(green) => ExitCode::from(u8::from(!green)),
        Err(e) => {
            eprintln!("rows: {e}");
            // As in the guide: a module may still run that nobody can end.
            if e.downcast_ref::<logos_runtime::Error>().is_some_and(logos_runtime::Error::must_exit)
            {
                exit_at_once(1);
            }
            ExitCode::FAILURE
        }
    }
}
