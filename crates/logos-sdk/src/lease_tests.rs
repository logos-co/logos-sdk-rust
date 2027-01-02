//! The lease's tests, over [`mock`](super::mock). Each names the rule of ROUTE-LEASE.md that it holds the lease to.

use super::mock::*;
use super::*;
use crate::abi::LogosRuntimeControlBinding;
use crate::consumer::{RcSource, RemoteBinding};
use crate::executor::{ConfinedExecutor, Poster};
use crate::failure::RefusedHere;
use crate::panic::FailState;
use crate::report::ReleaseSet;
use crate::service::ServiceThread;
use crate::threads;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{Receiver, Sender, channel};

impl crate::provider::Event for Reading {
    const EVENT_ID: &'static std::ffi::CStr = c"meter.changed_event";
}

const HUNG: Duration = Duration::from_secs(20);
/// Past the margin of a renewal, before the route's end.
const DUE: u64 = VALIDITY - 5_000;
const ANY: Duration = Duration::ZERO;

fn on_a_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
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
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Runs a future on this thread.
fn block_on<F: Future>(f: F) -> F::Output {
    struct Unpark(std::thread::Thread);
    impl std::task::Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut f = std::pin::pin!(f);
    let end = Instant::now() + HUNG;
    loop {
        if let Poll::Ready(r) = f.as_mut().poll(&mut Context::from_waker(&waker)) {
            return r;
        }
        assert!(Instant::now() < end, "a future hung");
        std::thread::park_timeout(Duration::from_secs(1));
    }
}

/// A module instance's sets over `m`, plain or, with `poster`, confined.
fn new_set(m: &'static Mock, fail: &Arc<FailState>, poster: Option<Poster>) -> Arc<RouteSet> {
    let service = Arc::new(ServiceThread::new("mock"));
    let to = Arc::clone(&service);
    let handoff = Arc::new(move |t| to.post(t).is_ok());
    let rc: &'static LogosRuntimeControlBinding = leak(m.binding());
    let source = RcSource::Own(&raw const *rc as usize);
    Arc::new(RouteSet::with(source, poster, service, handoff, Arc::clone(fail)))
}

/// One module instance over a mock Runtime.
struct Rig {
    m: &'static Mock,
    fail: Arc<FailState>,
    set: Arc<RouteSet>,
    exec: Option<ConfinedExecutor>,
}

impl Rig {
    fn plain() -> Rig {
        let (m, fail) = (Mock::new(), Arc::default());
        Rig { m, set: new_set(m, &fail, None), fail, exec: None }
    }

    fn confined() -> Rig {
        let (m, fail) = (Mock::new(), Arc::default());
        let exec = ConfinedExecutor::start("lease", Arc::clone(&fail)).unwrap();
        Rig { m, set: new_set(m, &fail, Some(exec.poster())), fail, exec: Some(exec) }
    }

    /// Runs `f` on the module's thread, which a plain module has not.
    fn on<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> T {
        match &self.exec {
            Some(exec) => exec.run_sync(f).unwrap(),
            None => f(),
        }
    }

    /// Runs the future that `f` makes on the module's thread.
    fn spawn<F: Future + 'static>(
        &self,
        f: impl FnOnce() -> F + Send + 'static,
    ) -> Receiver<F::Output>
    where
        F::Output: Send + 'static,
    {
        let (tx, rx) = channel();
        self.on(move || {
            let f = f();
            crate::executor::spawn_local(async move {
                let _ = tx.send(f.await);
            });
        });
        rx
    }

    fn builder(&self) -> LeaseBuilder<'_> {
        self.set.lease(request()).clock(MockClock(self.m))
    }

    fn lease(&self) -> RouteLease {
        self.builder().start().unwrap()
    }

    fn stop(&mut self) {
        if let Some(exec) = self.exec.take() {
            exec.shutdown_and_join();
        }
        let fail = Arc::clone(&self.fail);
        let ended = on_a_thread(move || {
            fail.bindings.end(&ServiceThread::new("mock"), &ReleaseSet::new());
        });
        got(&ended);
    }

    /// Closes the set, stops the instance, and checks that nothing is left at the Runtime.
    #[track_caller]
    fn done(self) {
        self.set.close();
        self.end();
    }

    #[track_caller]
    fn end(mut self) {
        self.stop();
        assert!(!self.fail.is_failed(), "{:?}", self.fail.reason());
        self.m.clean();
    }
}

fn code<T: std::fmt::Debug>(r: Result<T, Failure>) -> ErrorCode {
    r.unwrap_err().code()
}

const ASKED: Reading = Reading { expires_at: 0, revision: 0, valid_for_ms: 0 };

/// The generated client's blocking call. It answers the number of the handle that served it.
fn read(l: &RouteLease) -> Result<usize, Failure> {
    let r: Result<Reading, _> = l.call_typed("meter.read", &ASKED, false, false);
    r.map(|r| usize::try_from(r.revision).unwrap())
}

/// The same as a future.
fn read_async(l: &RouteLease, timeout: Option<u64>) -> AsyncCall<Reading> {
    l.call_async_typed("meter.read", &ASKED, timeout, false, false)
}

/// One more handle, beside the one there is: a refused call makes it (R7).
#[track_caller]
fn replace(l: &RouteLease) {
    try_replace(l).unwrap();
}

/// The same where a callback may close the lease before the second attempt has its handle.
fn try_replace(l: &RouteLease) -> Result<(), Failure> {
    let mut first = None;
    l.call(ANY, |route| match first {
        None => {
            first = Some(route.id());
            Err(Failure::bare(ErrorCode::NotReady))
        }
        Some(old) => {
            assert_ne!(old, route.id());
            Ok(())
        }
    })
}

/// R10, and the bridge's: what tells of a lease cannot take it from `renew_if_due` alone, which answers OK in the pause
/// after a failed renewal and to a use that did not run it.
#[test]
fn a_failed_renewal_is_told_until_one_succeeds() {
    let r = Rig::plain();
    let (m, l) = (r.m, r.lease());
    let told = || l.renewal_failure().map(|f| f.code());
    assert_eq!((told(), m.counts()), (None, (0, 0, 0)), "nothing was asked yet");
    l.route_for(ANY).unwrap();
    assert_eq!(told(), None);

    m.renew_code.store(ErrorCode::NotReady.raw().0, SeqCst);
    m.advance(VALIDITY - 4_000);
    l.route_for(ANY).unwrap(); // the handle still fits, so this use hears of no failure
    assert_eq!((told(), m.counts().1), (Some(ErrorCode::NotReady), 1));
    m.advance(500);
    l.renew_if_due().unwrap(); // in the pause nothing is asked
    assert_eq!((told(), m.counts().1), (Some(ErrorCode::NotReady), 1));

    m.renew_code.store(ErrorCode::Transport.raw().0, SeqCst);
    m.advance(500);
    assert_eq!(
        (told(), m.counts().1),
        (Some(ErrorCode::NotReady), 1),
        "due, and telling asks nothing"
    );
    assert_eq!(code(l.renew_if_due()), ErrorCode::Transport);
    assert_eq!((told(), m.counts().1), (Some(ErrorCode::Transport), 2));

    m.renew_code.store(0, SeqCst);
    m.advance(1_000);
    l.renew_if_due().unwrap();
    assert_eq!((told(), m.counts()), (None, (1, 3, 1)));
    r.done();
}

#[test]
fn a_failed_open_is_told_and_so_is_the_end_of_a_lease() {
    let r = Rig::plain();
    let l = r.lease();
    r.m.establish_code.store(ErrorCode::NotAuthorised.raw().0, SeqCst);
    assert_eq!(code(l.route_for(ANY)), ErrorCode::NotAuthorised);
    assert_eq!(l.renewal_failure().map(|f| f.code()), Some(ErrorCode::NotAuthorised));
    r.m.establish_code.store(0, SeqCst);
    l.route_for(ANY).unwrap();
    assert!(l.renewal_failure().is_none());
    // A closed lease tells what each use of it answers, not that all is well.
    l.close();
    let use_of_it = code(l.route_for(ANY));
    assert_eq!(l.renewal_failure().map(|f| f.code()), Some(use_of_it));
    assert_eq!(r.m.counts().1, 0);
    r.done();
}

fn seen<T: Send + 'static>() -> (Arc<Mutex<Vec<T>>>, impl Fn(T) + Send + Sync + Clone) {
    let seen: Arc<Mutex<Vec<T>>> = Arc::default();
    let to = Arc::clone(&seen);
    (seen, move |v| to.lock().unwrap().push(v))
}

type Seen<T> = Arc<Mutex<Vec<T>>>;

fn listen(l: &RouteLease) -> (LeaseSubscription, Seen<u64>, Seen<ErrorCode>) {
    let (events, event) = seen();
    let (ends, end) = seen();
    let sub = l.subscribe(move |r: Reading| event(r.revision), Some(Box::new(end))).unwrap();
    (sub, events, ends)
}

fn all<T: Clone>(seen: &Mutex<Vec<T>>) -> Vec<T> {
    seen.lock().unwrap().clone()
}

// What it is made from (R1) ------------------------------------------------------------------------

/// (R1) One route, to a contract with a schema.
#[test]
fn one_route_to_a_contract_with_a_schema() {
    let r = Rig::plain();
    let of = |request| code(r.set.lease(request).start());
    let all = request().cardinality(ProviderRequirementCardinality::AllRuntimeVisible);
    assert_eq!(of(all), ErrorCode::InvalidParams);
    assert_eq!(of(RouteRequest::new(ROOT, [])), ErrorCode::InvalidParams);
    assert_eq!(of(request().request_key("")), ErrorCode::InvalidParams);
    assert_eq!(of(request().request_key("k".repeat(129))), ErrorCode::InvalidParams);
    assert_eq!(r.m.counts(), (0, 0, 0));
    r.set.close();
    assert_eq!(of(request()), code(r.set.open(&request(), None)));
    r.done();
}

/// (R1, R4) It opens at its first use. The caller's key is for that open only.
#[test]
fn it_opens_at_its_first_use() {
    let r = Rig::plain();
    let l = r.set.lease(request().request_key("mine")).clock(MockClock(r.m)).start().unwrap();
    assert_eq!((r.m.counts(), l.route_id(), l.left()), ((0, 0, 0), None, None));
    assert_eq!(read(&l).unwrap(), 0);
    assert_eq!((r.m.counts(), l.route_id()), ((1, 0, 1), Some("route-1".into())));
    assert_eq!(l.left(), Some(Duration::from_millis(VALIDITY)));
    assert_eq!(l.expires_at(), Some(T0 + VALIDITY));
    r.m.advance(VALIDITY);
    assert_eq!(l.left(), None);
    assert_eq!(read(&l).unwrap(), 1);
    let keys: Vec<_> = (0..2).map(|i| r.m.opened(i).request_key.to_string()).collect();
    assert_eq!(keys[0], "mine");
    assert!(keys[1] != "mine" && !keys[1].is_empty());
    r.done();
}

/// The request reaches the Runtime as it was made, for `open` too.
#[test]
fn the_request_is_the_callers() {
    let r = Rig::plain();
    let provider = r.m.a_provider();
    let access =
        RouteAccess { methods: Some(vec![]), publish_events: None, subscribe_events: Some(vec![]) };
    let asked = request().provider(provider.clone()).access(access.clone());
    let l = r.set.lease(asked.clone()).clock(MockClock(r.m)).start().unwrap();
    assert_eq!(read(&l).unwrap(), 0);
    let all = ProviderRequirementCardinality::AllRuntimeVisible;
    r.set.open(&asked.request_key("mine").cardinality(all.clone()), None).unwrap();
    for (i, cardinality) in [ProviderRequirementCardinality::Single, all].into_iter().enumerate() {
        let sent = r.m.opened(i);
        assert_eq!(sent.contract.schema_root, ROOT);
        assert_eq!((sent.provider, sent.access), (Some(provider.clone()), access.clone()));
        assert_eq!(sent.cardinality, cardinality);
        assert_eq!(sent.request_key.to_string() == "mine", i == 1);
    }
    r.done();
}

// Renewals and opens (R2 to R4) --------------------------------------------------------------------

/// (R2, R3) Ahead of the expiry, on the same handle.
#[test]
fn it_renews_ahead_of_the_expiry() {
    let r = Rig::plain();
    let l = r.lease();
    r.m.set_session(Session::Continued);
    assert_eq!(read(&l).unwrap(), 0);
    r.m.advance(DUE - 5_000);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 0, 1)));
    r.m.advance(5_000);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 1, 1)));
    assert_eq!(l.expires_at(), Some(r.m.now() + VALIDITY));
    // A call that needs more than is left renews first.
    r.m.advance(1_000);
    let needs = Duration::from_millis(VALIDITY - 500);
    assert!(l.route_for(needs).is_ok());
    assert_eq!(r.m.counts(), (1, 2, 1));
    r.done();
}

/// (R3) The monotonic clock counts too: a wall clock that was set back renews in time.
#[test]
fn it_counts_on_both_clocks() {
    let r = Rig::plain();
    let l = r.lease();
    assert_eq!(read(&l).unwrap(), 0);
    r.m.mono.store(DUE, SeqCst);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 1, 1)));
    // Another clock has the wall clock's time for both.
    struct Wall(u64);
    impl LeaseClock for Wall {
        fn wall_ms(&self) -> u64 {
            self.0
        }
    }
    assert_eq!(Wall(1_500).monotonic(), Duration::from_millis(1_500));
    r.done();
}

/// (R3) Without `expires_at` nothing is due.
#[test]
fn without_an_end_it_never_renews() {
    let r = Rig::plain();
    r.m.validity.store(0, SeqCst);
    let l = r.lease();
    assert_eq!(read(&l).unwrap(), 0);
    r.m.advance(1_000 * VALIDITY);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 0, 1)));
    assert!(l.renew_if_due().is_ok());
    assert_eq!((l.left(), l.expires_at()), (Some(Duration::MAX), None));
    assert_eq!(r.m.counts(), (1, 0, 1));
    r.done();
}

/// (R2) [G1402] A failed renewal keeps the handle while it lives, and the next one waits.
#[test]
fn a_failed_renewal_keeps_the_handle_and_pauses() {
    let r = Rig::plain();
    let l = r.lease();
    assert_eq!(read(&l).unwrap(), 0);
    r.m.advance(DUE);
    r.m.renew_code.store(ErrorCode::Transport.raw().0, SeqCst);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 1, 1)));
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 1, 1)));
    // One that is due answers its own failure.
    r.m.advance(5_000 - 1);
    assert_eq!(read(&l).unwrap(), 0);
    let renews = r.m.renews.load(SeqCst);
    assert!(renews > 1, "the pause is shorter than the margin");
    // With no time left the failure is the answer.
    r.m.advance(1);
    assert_eq!(code(read(&l)), ErrorCode::Transport);
    r.m.renew_code.store(0, SeqCst);
    assert_eq!((read(&l).unwrap(), r.m.counts().0), (1, 2));
    r.done();
}

/// (R2) [G1402] A renewal that gains nothing pauses, and a gain ends the pause.
#[test]
fn a_renewal_without_a_gain_pauses() {
    let r = Rig::plain();
    let l = r.lease();
    assert_eq!(read(&l).unwrap(), 0);
    r.m.stuck.store(true, SeqCst);
    r.m.advance(DUE);
    for _ in 0..3 {
        assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 1, 1)));
    }
    r.m.stuck.store(false, SeqCst);
    // On demand it does not wait for the pause.
    assert!(l.renew_now().is_ok());
    assert_eq!(r.m.counts(), (1, 2, 1));
    r.m.advance(DUE);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 3, 1)));
    r.done();
}

/// (R2) [G1402] A gain ends the pause, also one on demand: what is due next comes at once.
#[test]
fn a_gain_ends_the_pause() {
    let r = Rig::plain();
    let l = r.lease();
    let needs = |ms| l.route_for(Duration::from_millis(ms)).map(drop);
    needs(0).unwrap();
    r.m.stuck.store(true, SeqCst);
    r.m.advance(20_000);
    // It gains nothing: a pause of 10 s.
    needs(50_000).unwrap();
    needs(50_000).unwrap();
    assert_eq!(r.m.counts(), (1, 1, 1));
    r.m.stuck.store(false, SeqCst);
    assert!(l.renew_now().is_ok());
    assert_eq!(r.m.counts(), (1, 2, 1));
    r.m.advance(8_000);
    needs(55_000).unwrap();
    assert_eq!(r.m.counts(), (1, 3, 1));
    r.done();
}

/// (R2) [G1411] On demand: also when nothing is due. It begins no pause.
#[test]
fn it_renews_on_demand() {
    let r = Rig::plain();
    let l = r.lease();
    assert!(l.renew_now().is_ok(), "the first use opens");
    assert_eq!(r.m.counts(), (1, 0, 1));
    r.m.advance(1_000);
    assert!(l.renew_now().is_ok());
    assert_eq!((r.m.counts(), l.expires_at()), ((1, 1, 1), Some(T0 + 1_000 + VALIDITY)));
    r.m.renew_code.store(ErrorCode::Transport.raw().0, SeqCst);
    r.m.advance(DUE);
    assert_eq!(code(l.renew_now()), ErrorCode::Transport);
    // It has begun no pause: the next use renews.
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 3, 1)));
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 3, 1)));
    assert_eq!(block_on(l.renew_now_async()).unwrap_err().code(), ErrorCode::Transport);
    r.m.renew_code.store(0, SeqCst);
    assert!(block_on(l.renew_now_async()).is_ok());
    assert_eq!(r.m.counts(), (1, 5, 1));
    r.done();
}

/// (R2) [G1411] The Runtime renewed the route, and the handle that it asked for cannot be made: OK on demand, for the
/// lease has a handle. A use that needs more than that one has left hears why there is no other.
#[test]
fn renewed_on_demand_without_the_new_handle() {
    let r = Rig::plain();
    let l = r.lease();
    assert_eq!(read(&l).unwrap(), 0);
    r.m.set_session(Session::NotContinued);
    r.m.materialize_code.store(ErrorCode::Transport.raw().0, SeqCst);
    r.m.advance(1_000);
    assert!(l.renew_now().is_ok());
    assert_eq!(r.m.counts(), (1, 1, 1));
    assert_eq!(code(l.route_for(Duration::from_millis(VALIDITY))), ErrorCode::Transport);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 2, 1)));
    r.done();
}

/// (R4) [G1400] After the handle's end the route is renewed first.
#[test]
fn after_the_handles_end_the_route_is_renewed_first() {
    let r = Rig::plain();
    let l = r.lease();
    r.m.set_session(Session::NotContinued);
    assert_eq!(read(&l).unwrap(), 0);
    r.m.handle(0).end(ErrorCode::Transport);
    assert_eq!(l.left(), None);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (1, (1, 1, 2)));
    // Refused, it opens again.
    r.m.revoke(1);
    r.m.handle(1).end(ErrorCode::NotAuthorised);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (2, (2, 2, 3)));
    // Another failure says nothing of the route.
    r.m.renew_code.store(ErrorCode::Transport.raw().0, SeqCst);
    r.m.handle(2).end(ErrorCode::Transport);
    assert_eq!(code(read(&l)), ErrorCode::Transport);
    assert_eq!(r.m.counts(), (2, 3, 3));
    r.done();
}

/// (R4) A late renewal is refused, and the lease opens a new route.
#[test]
fn a_late_renewal_opens_a_new_route() {
    let r = Rig::plain();
    let (told, tell) = seen();
    let on = move |w: &Replacement| tell((w.old.ended(), w.reopened));
    let l = r.builder().on_replaced(on).start().unwrap();
    assert_eq!(read(&l).unwrap(), 0);
    r.m.advance(VALIDITY);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (1, (2, 1, 2)));
    assert_eq!(l.route_id(), Some("route-2".into()));
    assert_eq!(all(&told), [(None, true)]);
    r.done();
}

/// (R4) A refused open is asked again by the next use, with no renewal before it.
#[test]
fn a_refused_open_is_asked_again() {
    let r = Rig::plain();
    let l = r.lease();
    r.m.establish_code.store(ErrorCode::NotReady.raw().0, SeqCst);
    assert_eq!(code(read(&l)), ErrorCode::NotReady);
    assert_eq!(code(l.renew_if_due()), ErrorCode::NotReady);
    assert_eq!(r.m.counts(), (2, 0, 0));
    r.m.establish_code.store(0, SeqCst);
    assert_eq!(read(&l).unwrap(), 0);
    r.m.advance(VALIDITY);
    r.m.establish_code.store(ErrorCode::NotAuthorised.raw().0, SeqCst);
    assert_eq!(code(read(&l)), ErrorCode::NotAuthorised);
    assert_eq!(code(read(&l)), ErrorCode::NotAuthorised);
    assert_eq!(r.m.counts(), (5, 1, 1));
    r.m.establish_code.store(0, SeqCst);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (1, (6, 1, 2)));
    r.done();
}

/// (R4) A new route whose handle cannot be made does not bring back the old route's.
#[test]
fn a_handle_that_cannot_be_made_is_tried_again() {
    let r = Rig::plain();
    let l = r.lease();
    r.m.materialize_code.store(ErrorCode::Transport.raw().0, SeqCst);
    assert_eq!(code(read(&l)), ErrorCode::Transport);
    r.m.materialize_code.store(0, SeqCst);
    r.m.set_session(Session::Continued);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (0, (1, 1, 1)));
    r.m.advance(VALIDITY);
    r.m.materialize_code.store(ErrorCode::Transport.raw().0, SeqCst);
    assert_eq!(code(read(&l)), ErrorCode::Transport);
    assert_eq!(r.m.counts(), (2, 2, 1));
    assert_eq!((l.route_id(), l.left()), (Some("route-2".into()), None));
    r.m.materialize_code.store(0, SeqCst);
    assert_eq!((read(&l).unwrap(), r.m.counts()), (1, (2, 3, 2)));
    r.done();
}

/// (R2) What a renewal says of the session [SPEC RUNTIME l.3608-3654].
#[test]
fn what_a_renewal_says_of_the_session() {
    for (session, handles) in
        [(Session::Continued, 1), (Session::NotContinued, 2), (Session::Unconfirmed, 1)]
    {
        let r = Rig::plain();
        let l = r.lease();
        r.m.set_session(session);
        assert_eq!(read(&l).unwrap(), 0);
        r.m.advance(DUE);
        assert_eq!(read(&l).unwrap(), handles - 1);
        assert_eq!(r.m.counts(), (1, 1, handles));
        r.done();
    }
}

// The handles (R5) ---------------------------------------------------------------------------------

/// (R5) A replaced handle stays until its own end, or until it is the oldest of too many.
#[test]
fn a_replaced_handle_stays_until_its_end() {
    let r = Rig::plain();
    let l = r.lease();
    let first = l.route_for(ANY).unwrap();
    let released = || {
        let g = r.m.handles.lock().unwrap();
        g.iter().filter(|h| h.released.load(SeqCst) > 0).map(|h| h.index).collect::<Vec<_>>()
    };
    replace(&l);
    assert!(first.call_raw("meter.read", &[0xA0]).is_ok(), "a call on the old one");
    assert!(released().is_empty());
    r.m.handle(0).end(ErrorCode::Transport);
    assert_eq!(read(&l).unwrap(), 1);
    assert_eq!(released(), [0]);
    (2..=5).for_each(|_| replace(&l));
    assert_eq!(released(), [0], "four that have not ended are kept");
    replace(&l);
    assert_eq!((released(), r.m.counts().2), (vec![0, 1], 7));
    r.done();
}

/// (R5) A call that is prepared or in flight keeps its handle.
#[test]
fn a_prepared_call_keeps_its_handle() {
    let r = Rig::plain();
    let l = r.lease();
    r.m.set_session(Session::NotContinued);
    let (tx, answered) = channel();
    let call = l
        .prepare_typed("meter.read", &ASKED, None, false, false, move |a: Result<Reading, _>| {
            tx.send(a.map(|a| a.revision)).unwrap();
        })
        .unwrap();
    l.renew_now().unwrap();
    r.m.handle(0).end(ErrorCode::Transport);
    assert_eq!(read(&l).unwrap(), 1);
    assert_eq!(r.m.handle(0).released.load(SeqCst), 0);
    call.submit();
    assert_eq!(got(&answered).unwrap(), 0);
    drop(call);
    assert_eq!(read(&l).unwrap(), 1);
    assert_eq!(r.m.handle(0).released.load(SeqCst), 1);
    r.done();
}

// The end of it ------------------------------------------------------------------------------------

/// (R4, R12) A close releases the handles and closes the route, once. Nothing works after it.
#[test]
fn a_close_is_the_end() {
    let r = Rig::plain();
    let l = r.lease();
    let (sub, events, ends) = listen(&l);
    r.m.publish(1);
    until("the event", || !events.lock().unwrap().is_empty());
    let other = l.clone();
    l.close();
    other.close();
    block_on(l.close_async());
    assert_eq!(r.m.log(), ["release 0", "close 1"]);
    assert_eq!(code(read(&other)), ErrorCode::NotReady);
    assert_eq!(code(l.renew_if_due()), ErrorCode::NotReady);
    assert_eq!(code(l.renew_now()), ErrorCode::NotReady);
    assert_eq!(code(l.subscribe(|_: Reading| {}, None)), ErrorCode::NotReady);
    assert_eq!(block_on(l.route_async(ANY)).unwrap_err().code(), ErrorCode::NotReady);
    assert_eq!((l.left(), r.m.counts()), (None, (1, 0, 1)));
    assert!(sub.unsubscribe().is_ok());
    assert!(all(&ends).is_empty(), "a closed lease tells nothing");
    r.done();
}

/// (R12) The last clone closes it, and a subscription is one.
#[test]
fn the_last_clone_closes_it() {
    let r = Rig::plain();
    let l = r.lease();
    let (sub, events, _) = listen(&l);
    let other = l.clone();
    drop((l, other));
    r.m.publish(1);
    until("the event", || !events.lock().unwrap().is_empty());
    assert_eq!(r.m.closes.load(SeqCst), 0);
    drop(sub);
    assert_eq!(r.m.log(), ["release 0", "close 1"]);
    r.done();
}

/// (R1, R12) The set closes its leases, and the instance's stop does too.
#[test]
fn a_set_closes_its_leases() {
    for closes in [true, false] {
        let r = Rig::plain();
        let (l, unused) = (r.lease(), r.lease());
        let (_sub, _, ends) = listen(&l);
        if closes {
            r.set.close();
            assert_eq!(r.m.log(), ["release 0", "close 1"]);
            assert_eq!(code(read(&l)), ErrorCode::NotReady);
            assert_eq!(code(read(&unused)), ErrorCode::NotReady);
        }
        let m = r.m;
        r.end();
        assert_eq!(m.log(), ["release 0", "close 1"]);
        assert_eq!(code(read(&l)), ErrorCode::NotReady);
        assert!(all(&ends).is_empty());
    }
}

// A refused call (R7) ------------------------------------------------------------------------------

/// (R7) Once more, on another handle, and only what never reached the provider.
#[test]
fn a_refused_call_is_made_once_more() {
    for (of, again) in ErrorCode::ALL.map(|c| (c, retry_is_safe(&Failure::bare(c)))) {
        if of == ErrorCode::Ok {
            continue;
        }
        for asynchronous in [false, true] {
            let r = Rig::plain();
            let l = r.lease();
            r.m.set_session(Session::NotContinued);
            assert_eq!(read(&l).unwrap(), 0);
            r.m.handle(0).code.store(of.raw().0, SeqCst);
            let answer = if asynchronous {
                block_on(read_async(&l, None)).map(|r| usize::try_from(r.revision).unwrap())
            } else {
                read(&l)
            };
            assert_eq!(answer.map_err(|f| f.code()), if again { Ok(1) } else { Err(of) });
            assert_eq!(r.m.counts(), (1, usize::from(again), 1 + usize::from(again)));
            r.done();
        }
    }
}

/// (R7) The second answer stands. Where there is no other handle, the first failure does.
#[test]
fn which_failure_stands() {
    let raw = |c: ErrorCode| c.raw().0;
    for asynchronous in [false, true] {
        let r = Rig::plain();
        let (m, l) = (r.m, r.lease());
        let calls =
            |l| if asynchronous { code(block_on(read_async(l, None))) } else { code(read(l)) };
        m.set_session(Session::NotContinued);
        m.handle_code.store(raw(ErrorCode::NotReady), SeqCst);
        l.renew_if_due().unwrap();
        m.handle_code.store(raw(ErrorCode::NotAuthorised), SeqCst);
        assert_eq!(calls(&l), ErrorCode::NotAuthorised);
        assert_eq!(m.counts(), (1, 1, 2), "a third attempt");

        // No handle can be made.
        m.handle(1).code.store(raw(ErrorCode::NotReady), SeqCst);
        m.materialize_code.store(raw(ErrorCode::Transport), SeqCst);
        assert_eq!(calls(&l), ErrorCode::NotReady);
        assert_eq!(m.counts(), (1, 2, 2));
        m.materialize_code.store(0, SeqCst);
        assert_eq!(calls(&l), ErrorCode::NotAuthorised);
        assert_eq!(m.counts(), (1, 3, 3));
        // The renewal is refused, and so is the open.
        m.handle(2).code.store(raw(ErrorCode::NotReady), SeqCst);
        m.revoke(1);
        m.establish_code.store(raw(ErrorCode::NotAuthorised), SeqCst);
        assert_eq!(calls(&l), ErrorCode::NotReady);
        assert_eq!(m.counts(), (2, 4, 3));
        r.done();
    }
}

/// (R7) The same around a call of the consumer's own.
#[test]
fn a_call_of_the_consumers_own() {
    let r = Rig::plain();
    let l = r.lease();
    r.m.set_session(Session::NotContinued);
    let mut on = Vec::new();
    let answer = l.call(ANY, |route| {
        on.push(route.id());
        if on.len() == 1 { Err(Failure::bare(ErrorCode::NotReady)) } else { Ok(7) }
    });
    assert_eq!((answer.unwrap(), on.len(), on[0] == on[1]), (7, 2, false));
    let mut calls = 0;
    let answer: Result<(), _> = l.call(ANY, |_| {
        calls += 1;
        Err(Failure::bare(ErrorCode::Transport))
    });
    assert_eq!((code(answer), calls), (ErrorCode::Transport, 1));
    r.done();
}

/// (R7) [G1413] A blocking call in a handler of its route is made on another handle for the same route. The events that
/// wait for that handler are not lost.
#[test]
fn a_call_in_a_handler_of_its_route() {
    let r = Rig::plain();
    let l = r.lease();
    r.m.set_session(Session::NotContinued);
    let (events, event) = seen();
    let (gate_tx, gate) = channel::<()>();
    let (gate, in_handler) = (Mutex::new(gate), l.clone());
    let sub = l
        .subscribe(
            move |e: Reading| {
                if e.revision == 1 {
                    gate.lock().unwrap().recv_timeout(HUNG).unwrap();
                }
                let served = (e.revision <= 2).then(|| read(&in_handler).map_err(|f| f.code()));
                event((e.revision, served));
            },
            None,
        )
        .unwrap();
    (1..=5).for_each(|n| r.m.publish(n));
    gate_tx.send(()).unwrap();
    until("the events", || events.lock().unwrap().len() == 5);
    let got = all(&events);
    assert_eq!(got.iter().map(|e| e.0).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
    assert_eq!(got[0].1, Some(Ok(1)));
    assert!(matches!(got[1].1, Some(Ok(1 | 2))));
    assert_eq!(r.m.opens.load(SeqCst), 1, "a second route");
    drop(sub);
    r.done();
}

/// (R7) [G1413] There a refused renewal opens nothing, and the first failure stands. A handle that ended meanwhile has
/// ended all the same.
#[test]
fn a_refused_renewal_in_a_handler() {
    for ends in [false, true] {
        let r = Rig::plain();
        let (m, l) = (r.m, r.lease());
        assert_eq!(read(&l).unwrap(), 0);
        m.renew_code.store(ErrorCode::NotReady.raw().0, SeqCst);
        if ends {
            m.on(move |what| {
                if what == "renew_route" && m.opens.load(SeqCst) == 1 {
                    m.handle(0).end(ErrorCode::Transport);
                }
            });
        }
        let (told, tell) = seen();
        let in_handler = l.clone();
        let sub =
            l.subscribe(move |_: Reading| tell(read(&in_handler).map_err(|f| f.code())), None);
        m.publish(1);
        until("the handler", || !told.lock().unwrap().is_empty());
        let (answer, opens) = if ends { (Ok(1), 2) } else { (Err(ErrorCode::NotReady), 1) };
        assert_eq!((all(&told), m.counts().0), (vec![answer], opens));
        assert!(l.left().is_some());
        m.off();
        m.renew_code.store(0, SeqCst);
        assert_eq!(read(&l).unwrap(), usize::from(ends), "the handle still lives");
        drop(sub);
        r.done();
    }
}

/// (R7) [G1413] A use whose call the Runtime refused joins the renewal that a handler began, and that one may open.
#[test]
fn a_refused_call_joins_a_handlers_renewal() {
    let r = Rig::plain();
    let (m, l) = (r.m, r.lease());
    assert_eq!(read(&l).unwrap(), 0);
    m.revoke(1);
    m.handle(0).code.store(ErrorCode::NotAuthorised.raw().0, SeqCst);
    let ((call_tx, call), (renew_tx, renew)) = (channel::<()>(), channel::<()>());
    let (call, renew) = (Mutex::new(call), Mutex::new(renew));
    let (began_tx, began) = channel();
    m.on(move |what| {
        if m.opens.load(SeqCst) > 1 {
            return;
        }
        let gate = match what {
            "route" => &call,
            "renew_route" => &renew,
            _ => return,
        };
        let _ = began_tx.send(what.to_owned());
        let _ = gate.lock().unwrap().recv_timeout(HUNG);
    });
    let (told, tell) = seen();
    let in_handler = l.clone();
    let on_event = move |_: Reading| tell(read(&in_handler).map_err(|f| f.code()));
    let sub = l.subscribe(on_event, None).unwrap();
    // This call is on its way when the handler's renewal begins, and then the Runtime refuses it.
    let other = l.clone();
    let other = on_a_thread(move || read(&other).map_err(|f| f.code()));
    assert_eq!(got(&began), "route");
    m.publish(1);
    let renews =
        |in_handler| l.core().lock().job.as_ref().is_some_and(|job| job.in_handler == in_handler);
    until("the handler's renewal", || renews(true));
    drop(call_tx);
    assert_eq!(got(&began), "renew_route");
    until("the call that joins it", || renews(false));
    drop(renew_tx);
    assert_eq!(got(&other), Ok(1));
    until("the handler", || !told.lock().unwrap().is_empty());
    assert_eq!((all(&told), m.counts()), (vec![Ok(1)], (2, 1, 2)));
    m.off();
    drop(sub);
    r.done();
}

// Subscriptions (R6) -------------------------------------------------------------------------------

/// (R6) It stays on its handle across a renewal, and moves to a new one before the replacement callback.
#[test]
fn a_subscription_moves_before_the_callback() {
    let r = Rig::plain();
    let m = r.m;
    let (told, tell) = seen();
    let on = move |w: &Replacement| {
        tell((m.handle(0).subscriptions(), m.handle(1).subscriptions(), w.reopened));
    };
    let l = r.builder().on_replaced(on).start().unwrap();
    let (_sub, events, ends) = listen(&l);
    m.set_session(Session::Continued);
    l.renew_now().unwrap();
    assert_eq!((m.handle(0).subscriptions(), all(&told).len()), (1, 0));
    m.publish(1);
    m.set_session(Session::NotContinued);
    l.renew_now().unwrap();
    assert_eq!(all(&told), [(0, 1, false)]);
    m.publish(2);
    until("the events", || events.lock().unwrap().len() == 2);
    // The old handle's end is not the subscription's.
    m.handle(0).end(ErrorCode::Transport);
    assert!(l.renew_if_due().is_ok());
    m.publish(3);
    until("the events", || events.lock().unwrap().len() == 3);
    assert_eq!((all(&events), all(&ends)), (vec![1, 2, 3], vec![]));
    r.done();
}

/// (R6) The Runtime ends it once, and it does not move any more.
#[test]
fn a_subscriptions_own_end() {
    let r = Rig::plain();
    let l = r.lease();
    r.m.set_session(Session::NotContinued);
    let (sub, events, ends) = listen(&l);
    r.m.publish(1);
    r.m.handle(0).end_subscriptions(ErrorCode::NotAuthorised);
    until("the end", || !ends.lock().unwrap().is_empty());
    l.renew_now().unwrap();
    assert_eq!(r.m.handle(1).subscriptions(), 0);
    assert_eq!((all(&events), all(&ends)), (vec![1], vec![ErrorCode::NotAuthorised]));
    assert!(sub.unsubscribe().is_ok());
    r.done();
}

/// (R6) A resubscription that is refused is tried at once at the next replacement, unless it was refused for good.
#[test]
fn a_refused_resubscription() {
    for (refused, for_good) in [
        (ErrorCode::NotAuthorised, false),
        (ErrorCode::NotReady, false),
        (ErrorCode::Transport, false),
        (ErrorCode::InvalidParams, true),
    ] {
        let r = Rig::plain();
        let (m, l) = (r.m, r.lease());
        let (_sub, events, ends) = listen(&l);
        m.on(move |what| {
            if what == "renew_route" {
                m.subscribe_code.store(refused.raw().0, SeqCst);
            }
        });
        replace(&l);
        m.off();
        m.subscribe_code.store(0, SeqCst);
        if for_good {
            until("the end", || !ends.lock().unwrap().is_empty());
            assert_eq!(all(&ends), [refused]);
            m.publish(1);
            r.done();
            assert!(all(&events).is_empty());
            continue;
        }
        // The old one goes on until its handle ends.
        m.publish(1);
        until("the event", || events.lock().unwrap().len() == 1);
        assert_eq!((m.handle(0).subscriptions(), m.handle(1).subscriptions()), (1, 0));
        replace(&l);
        assert_eq!((m.handle(0).subscriptions(), m.handle(2).subscriptions()), (0, 1));
        m.publish(2);
        until("the event", || events.lock().unwrap().len() == 2);
        assert_eq!((all(&events), all(&ends).len()), (vec![1, 2], 0));
        r.done();
    }
}

/// Nothing that a use of `l` has begun is still to be done.
fn is_idle(l: &RouteLease) -> bool {
    let g = l.core().lock();
    g.job.is_none() && g.tells.is_empty() && !g.telling
}

/// A subscription whose handle's successor refuses it, and the ticks of its consumer after that.
struct Refused {
    r: Rig,
    l: RouteLease,
    _sub: LeaseSubscription,
    events: Seen<u64>,
    ends: Seen<ErrorCode>,
    /// The ticks are futures.
    asynchronous: bool,
}

/// The blocking form, a confined module's thread, and a future on a thread of a plain module.
const FORMS: [(fn() -> Rig, bool); 3] =
    [(Rig::plain, false), (Rig::confined, false), (Rig::plain, true)];

impl Refused {
    fn new(r: Rig, code: ErrorCode) -> Self {
        let l = r.lease();
        Self::of(r, l, code)
    }

    fn of(r: Rig, l: RouteLease, code: ErrorCode) -> Self {
        l.renew_if_due().unwrap();
        // On a confined module's thread: this SDK refuses no subscription there.
        let on = l.clone();
        let (_sub, events, ends) = r.on(move || listen(&on));
        r.m.answer_subscribe(Some(code));
        Refused { r, l, _sub, events, ends, asynchronous: false }
    }

    fn tries(&self) -> usize {
        self.r.m.subscribes() - 1
    }

    /// One use, and what it has begun.
    fn tick(&self) -> Result<(), Failure> {
        let tries = self.tries();
        let l = self.l.clone();
        let answer = if self.asynchronous {
            block_on(l.renew_if_due_async())
        } else {
            self.r.on(move || l.renew_if_due())
        };
        until("the lease", || is_idle(&self.l));
        // A try may wait. So it is made in a use that may wait too, or on a thread of the lease's.
        if self.tries() > tries && (self.asynchronous || self.r.exec.is_some()) {
            let handles = self.r.m.handles.lock().unwrap();
            let on = *handles.last().unwrap().subscribed_on.lock().unwrap();
            let user = self.r.on(|| std::thread::current().id());
            assert!(on.is_some_and(|on| on != user));
        }
        answer
    }

    /// How often a resubscription was tried once `ms` more have passed, with a use at least every second.
    fn after(&self, ms: u64) -> usize {
        let mut left = ms;
        loop {
            let step = left.min(1000);
            self.r.m.advance(step);
            self.tick().unwrap();
            left -= step;
            if left == 0 {
                return self.tries();
            }
        }
    }

    fn hears(&self, event: u64) {
        self.r.m.publish(event.try_into().unwrap());
        until("the event", || self.events.lock().unwrap().last() == Some(&event));
    }

    /// Its end was told, once.
    fn ended_with(&self, code: ErrorCode) {
        until("the end", || !self.ends.lock().unwrap().is_empty());
        assert_eq!(all(&self.ends), [code]);
    }

    /// Nothing was told, nor will be.
    fn goes_on(&self) {
        std::thread::sleep(Duration::from_millis(20));
        assert!(all(&self.ends).is_empty());
    }
}

/// (R6, R8) [G1417] A handle ends, and the new one, which then lives, refuses the subscription for a while. No
/// replacement comes, so the uses of the lease try again: after 1 s, then twice as long each time.
#[test]
fn a_refused_resubscription_on_a_handle_that_stays() {
    for (rig, asynchronous) in FORMS {
        let t = Refused { asynchronous, ..Refused::new(rig(), ErrorCode::NotReady) };
        let m = t.r.m;
        m.handle(0).end(ErrorCode::NotReady);
        assert_eq!((t.after(0), t.after(999), t.after(1)), (1, 1, 2));
        assert_eq!((t.after(1999), t.after(1), m.handle(0).released.load(SeqCst)), (2, 3, 1));
        m.answer_subscribe(None);
        assert_eq!((t.after(3999), t.after(1), m.handle(1).subscriptions()), (3, 4, 1));
        t.hears(1);
        assert_eq!((t.after(100_000), m.counts().2), (4, 2));
        // The next time begins with the short pause again, and with the count.
        m.answer_subscribe(Some(ErrorCode::Transport));
        m.handle(1).end(ErrorCode::Transport);
        assert_eq!((t.after(0), t.after(1000)), (5, 6));
        m.answer_subscribe(None);
        assert_eq!((t.after(2000), m.counts().2), (7, 3));
        t.hears(2);
        t.goes_on();
        t.r.done();
    }
}

/// (R6, R8) [G1417] A refusal that stays: the fifth in a row, 15 s after the first, ends the subscription with its own
/// code, once.
#[test]
fn a_resubscription_that_is_refused_for_long() {
    let codes = [ErrorCode::NotAuthorised, ErrorCode::NotReady, ErrorCode::Transport];
    for (rig, asynchronous) in FORMS {
        for (i, refused) in codes.into_iter().enumerate() {
            let last = codes[(i + 1) % codes.len()];
            let t = Refused { asynchronous, ..Refused::new(rig(), refused) };
            t.r.m.handle(0).end(ErrorCode::NotReady);
            assert_eq!([0, 1000, 2000, 4000, 7999].map(|ms| t.after(ms)), [1, 2, 3, 4, 4]);
            t.goes_on();
            t.r.m.answer_subscribe(Some(last));
            assert_eq!(t.after(1), 5);
            t.ended_with(last);
            assert_eq!(t.after(100_000), 5);
            t.r.m.answer_subscribe(None);
            assert_eq!(t.after(100_000), 5);
            t.ended_with(last);
            t.r.done();
        }
    }
}

/// (R5, R6) [G1417] A handle that a call keeps is not released, though its end was reported. Nothing comes from it any
/// more all the same.
#[test]
fn a_refused_resubscription_whose_old_handle_ended_and_is_kept() {
    let t = Refused::new(Rig::plain(), ErrorCode::NotReady);
    let call =
        t.l.prepare_typed("meter.read", &ASKED, None, false, false, |_: Result<Reading, _>| {});
    let call = call.unwrap();
    t.r.m.handle(0).end(ErrorCode::NotReady);
    assert_eq!([0, 1000, 2000, 4000].map(|ms| t.after(ms)), [1, 2, 3, 4]);
    t.goes_on();
    assert_eq!((t.after(8000), t.r.m.handle(0).released.load(SeqCst)), (5, 0));
    t.ended_with(ErrorCode::NotReady);
    drop(call);
    t.r.done();
}

/// (R6) [G1417] How soon it is told depends on the uses: with one every 10 s the fifth refusal comes after 40 s.
#[test]
fn a_resubscription_that_is_refused_at_rare_uses() {
    let t = Refused::new(Rig::plain(), ErrorCode::NotReady);
    t.r.m.handle(0).end(ErrorCode::NotReady);
    assert_eq!(t.after(0), 1);
    for tries in 2..=5 {
        t.goes_on();
        t.r.m.advance(10_000);
        t.tick().unwrap();
        assert_eq!(t.tries(), tries);
    }
    t.ended_with(ErrorCode::NotReady);
    t.r.done();
}

/// (R6) [G1417] Replacements that follow each other at once are tries too. They end nothing before the 15 s are over,
/// though the old handle is gone; then the next refusal does.
#[test]
fn a_resubscription_that_is_refused_five_times_in_a_moment() {
    for at_a_use in [true, false] {
        let t = Refused::new(Rig::plain(), ErrorCode::NotReady);
        let m = t.r.m;
        m.handle(0).end(ErrorCode::NotReady);
        assert_eq!(t.after(0), 1);
        for tries in 2..=6 {
            m.advance(100);
            replace(&t.l);
            assert_eq!(t.tries(), tries);
        }
        assert_eq!(m.handle(0).released.load(SeqCst), 1);
        t.goes_on();
        if at_a_use {
            // Each of the six doubled the pause.
            assert_eq!(t.after(29_999), 6);
            t.goes_on();
            assert_eq!(t.after(1), 7);
        } else {
            m.advance(14_499);
            replace(&t.l);
            assert_eq!(t.tries(), 7);
            t.goes_on();
            m.advance(1);
            replace(&t.l);
            assert_eq!(t.tries(), 8);
        }
        t.ended_with(ErrorCode::NotReady);
        t.r.done();
    }
}

/// (R6) [G1417] One try is for all that wait, and the pause is the lease's: nine refusals in one try double it once.
#[test]
fn nine_refused_resubscriptions() {
    let r = Rig::plain();
    let l = r.lease();
    let more: Vec<_> = (0..8).map(|_| listen(&l)).collect();
    let t = Refused::of(r, l, ErrorCode::NotReady);
    let m = t.r.m;
    m.handle(0).end(ErrorCode::NotReady);
    let tries = [0, 999, 1, 1999, 1].map(|ms| t.after(ms) - 8);
    assert_eq!(tries, [9, 9, 18, 18, 27]);
    m.answer_subscribe(None);
    assert_eq!([3999, 1].map(|ms| t.after(ms) - 8), [27, 36]);
    assert_eq!(m.handle(1).subscriptions(), 9);
    t.hears(1);
    until("the events", || more.iter().all(|(_, events, _)| all(events) == [1]));
    assert!(more.iter().all(|(_, _, ends)| all(ends).is_empty()));
    t.goes_on();
    t.r.done();
}

/// (R4, R6) [G1417] A refused open makes no handle, so no try: nothing is counted while there is none.
#[test]
fn a_refused_resubscription_and_no_handle() {
    let t = Refused::new(Rig::plain(), ErrorCode::NotReady);
    let m = t.r.m;
    m.handle(0).end(ErrorCode::NotReady);
    assert_eq!(t.after(0), 1);
    let no = ErrorCode::NotReady.raw().0;
    m.renew_code.store(no, SeqCst);
    m.establish_code.store(no, SeqCst);
    m.handle(1).end(ErrorCode::NotReady);
    for _ in 0..100 {
        m.advance(1000);
        assert_eq!(code(t.tick()), ErrorCode::NotReady);
    }
    assert_eq!(t.tries(), 1);
    t.goes_on();
    m.renew_code.store(0, SeqCst);
    m.establish_code.store(0, SeqCst);
    assert_eq!((t.after(0), t.after(1999)), (2, 2));
    m.answer_subscribe(None);
    assert_eq!(t.after(1), 3);
    t.hears(1);
    t.goes_on();
    t.r.done();
}

/// (R6) [G1417] A lease that is closed in the pause tries nothing more, and tells nothing.
#[test]
fn a_refused_resubscription_and_a_close() {
    let t = Refused::new(Rig::plain(), ErrorCode::NotReady);
    t.r.m.handle(0).end(ErrorCode::NotReady);
    assert_eq!((t.after(0), t.after(1000)), (1, 2));
    t.l.close();
    for _ in 0..100 {
        t.r.m.advance(1000);
        assert_eq!(code(t.l.renew_if_due()), ErrorCode::NotReady);
    }
    assert_eq!(t.tries(), 2);
    t.goes_on();
    t.r.done();
}

/// (R6, R8) [G1417] A try that one use has queued is not made by the next one, when both are futures: neither before the
/// lease's thread has come to it, nor when that thread did not start. A use that may wait makes it.
#[test]
fn a_try_that_a_use_has_queued_is_left_to_a_thread_that_may_wait() {
    let t = Refused::new(Rig::plain(), ErrorCode::NotReady);
    let m = t.r.m;
    m.handle(0).end(ErrorCode::NotReady);
    assert_eq!(t.after(0), 1);
    let here = std::thread::current().id();
    let on = || m.handle(1).subscribed_on.lock().unwrap().unwrap();
    let uses = |n: usize| (0..n).for_each(|_| block_on(t.l.renew_if_due_async()).unwrap());
    let elsewhere = |tries| {
        until("the try", || t.tries() == tries && is_idle(&t.l));
        assert_ne!(on(), here);
    };
    // The thread has started, and not come to it yet.
    m.advance(1000);
    let held = threads::hold_start();
    uses(3);
    assert_eq!(t.tries(), 1);
    drop(held);
    elsewhere(2);
    // It did not start, and then it does.
    m.advance(2000);
    for _ in 0..3 {
        threads::fail_start(1);
        uses(1);
    }
    assert_eq!(t.tries(), 2);
    uses(1);
    elsewhere(3);
    // Nor for a use whose renewal ends on its own thread, since it cannot be asked for.
    m.advance(4000);
    m.prepare_code.store(ErrorCode::NotReady.raw().0, SeqCst);
    threads::fail_start(1);
    assert!(block_on(t.l.renew_now_async()).is_err());
    m.prepare_code.store(0, SeqCst);
    elsewhere(4);
    // It did not start, and a use that may wait comes.
    m.advance(8000);
    threads::fail_start(1);
    uses(1);
    assert_eq!(t.tries(), 4);
    m.answer_subscribe(None);
    t.l.renew_if_due().unwrap();
    assert_eq!((t.tries(), on()), (5, here));
    t.goes_on();
    t.r.done();
}

/// (R6, R7) [G1417] A consumer that uses the lease in a handler only. This SDK refuses a subscription inside a handler of
/// the same route, so the tries are made outside it, and count.
#[test]
fn a_refused_resubscription_and_uses_in_a_handler() {
    for stays in [false, true] {
        let t = Refused::new(Rig::plain(), ErrorCode::NotReady);
        let (m, l) = (t.r.m, t.l.clone());
        m.handle(0).end(ErrorCode::NotReady);
        assert_eq!(t.after(0), 1);
        m.answer_subscribe(None);
        let (user, ticks) = (l.clone(), Arc::new(AtomicUsize::new(15)));
        let left = Arc::clone(&ticks);
        let on_event = move |_: Reading| {
            while left.load(SeqCst) > 0 {
                m.advance(1000);
                user.renew_if_due().unwrap();
                until("the try that this use may have begun", || is_idle(&user));
                left.fetch_sub(1, SeqCst);
            }
        };
        let _user = l.subscribe(on_event, None).unwrap();
        assert_eq!(t.tries(), 2);
        if stays {
            m.answer_subscribe(Some(ErrorCode::Transport));
        }
        m.handle(1).deliver(1);
        until("the handler", || ticks.load(SeqCst) == 0);
        if stays {
            until("the tries", || t.tries() == 6);
            t.ended_with(ErrorCode::Transport);
        } else {
            until("the try", || m.handle(1).subscriptions() == 2);
            assert_eq!(t.tries(), 3);
            m.handle(1).deliver(2);
            until("the event", || all(&t.events) == [2]);
            t.goes_on();
        }
        t.r.done();
    }
}

/// (R6) [G1417] While the old handle lives, its subscription delivers: the lease tries every 30 s and tells nothing,
/// until that one has ended.
#[test]
fn a_refused_resubscription_whose_old_one_delivers() {
    let t = Refused::new(Rig::plain(), ErrorCode::NotReady);
    let m = t.r.m;
    replace(&t.l);
    let mut tries = 1;
    for pause in [1000, 2000, 4000, 8000, 16_000, 30_000, 30_000] {
        assert_eq!((t.after(pause - 1), t.after(1)), (tries, tries + 1));
        tries += 1;
    }
    assert_eq!((m.handle(0).subscriptions(), m.counts().2), (1, 2));
    t.hears(1);
    m.handle(0).end(ErrorCode::NotAuthorised);
    assert_eq!(t.after(29_999), tries);
    t.goes_on();
    assert_eq!(t.after(1), tries + 1);
    t.ended_with(ErrorCode::NotReady);
    t.r.done();
}

/// (R6) [G1417] The consumer may release the replaced handle in its callback. Nothing comes from that one either.
#[test]
fn a_refused_resubscription_whose_old_handle_was_released() {
    let r = Rig::plain();
    let l = r.builder().on_replaced(|w: &Replacement| w.old.release()).start().unwrap();
    let t = Refused::of(r, l, ErrorCode::NotReady);
    replace(&t.l);
    assert_eq!(t.r.m.handle(0).released.load(SeqCst), 1);
    assert_eq!([0, 1000, 2000, 4000, 7999].map(|ms| t.after(ms)), [1, 2, 3, 4, 4]);
    assert_eq!((t.after(1), t.after(100_000)), (5, 5));
    t.ended_with(ErrorCode::NotReady);
    t.r.done();
}

/// (R6) An unsubscription in its own handler is the last of it. One that the Runtime refuses changes nothing: the
/// subscription still moves.
#[test]
fn an_unsubscription() {
    let r = Rig::plain();
    let (m, l) = (r.m, r.lease());
    let own: Arc<Mutex<Option<LeaseSubscription>>> = Arc::default();
    let (events, event) = seen();
    let in_handler = Arc::clone(&own);
    let (gate_tx, gate) = channel::<()>();
    let gate = Mutex::new(gate);
    let sub = l
        .subscribe(
            move |e: Reading| {
                gate.lock().unwrap().recv_timeout(HUNG).unwrap();
                event(e.revision);
                let sub = in_handler.lock().unwrap().take().unwrap();
                assert!(sub.unsubscribe().is_ok());
            },
            None,
        )
        .unwrap();
    *own.lock().unwrap() = Some(sub);
    (1..=3).for_each(|n| m.publish(n));
    gate_tx.send(()).unwrap();
    until("the unsubscription", || m.handle(0).subscriptions() == 0);

    let (sub, others, _) = listen(&l);
    m.handle(0).unsubscribe_code.store(ErrorCode::Transport.raw().0, SeqCst);
    assert_eq!(code(sub.unsubscribe()), ErrorCode::Transport);
    m.handle(0).unsubscribe_code.store(0, SeqCst);
    replace(&l);
    assert_eq!((m.handle(0).subscriptions(), m.handle(1).subscriptions()), (0, 1));
    m.publish(4);
    until("the event", || others.lock().unwrap().len() == 1);
    assert!(sub.unsubscribe().is_ok());
    m.publish(5);
    r.done();
    assert_eq!((all(&events), all(&others)), (vec![1], vec![4]));
}

/// (R6) [G1412] What waits for its handler moves with it: each event once and in order.
#[test]
fn waiting_events_move_with_their_subscription() {
    let r = Rig::plain();
    let (m, l) = (r.m, r.lease());
    m.set_session(Session::NotContinued);
    let (gate_tx, gate) = channel::<()>();
    let gate = Mutex::new(gate);
    let (events, event) = seen();
    let on_event = move |e: Reading| {
        if e.revision == 1 {
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        }
        event(e.revision);
    };
    let _sub = l.subscribe(on_event, None).unwrap();
    (1..=10).for_each(|n| m.publish(n));
    let mover = l.clone();
    let moved = on_a_thread(move || mover.renew_now().is_ok());
    until("the new handle", || m.counts().2 == 2);
    drop(gate_tx);
    assert!(got(&moved));
    (11..=20).for_each(|n| m.publish(n));
    until("the events", || events.lock().unwrap().len() >= 20);
    assert_eq!(all(&events), (1..=20).collect::<Vec<u64>>());
    r.done();
}

// The callbacks (R6, R12) --------------------------------------------------------------------------

/// (R6) The replacement callback uses the lease: it gets the new handle and renews nothing. It runs outside its lock.
#[test]
fn the_callback_uses_the_lease() {
    let r = Rig::plain();
    let m = r.m;
    m.set_session(Session::NotContinued);
    let own: Arc<Mutex<Option<RouteLease>>> = Arc::default();
    let (told, tell) = seen();
    let in_hook = Arc::clone(&own);
    let on = move |w: &Replacement| {
        // Due, on demand and not long enough: none of them asks the Runtime here.
        m.advance(VALIDITY);
        let l = in_hook.lock().unwrap().clone().unwrap();
        let new = l.route_for(Duration::from_millis(2 * VALIDITY)).unwrap().id() == w.new.id();
        let elsewhere = l.clone();
        let elsewhere = got(&on_a_thread(move || elsewhere.route_id()));
        let on_demand = l.renew_now().is_ok() && l.renew_if_due().is_ok();
        let waits = block_on(l.route_async(ANY)).unwrap().id() == w.new.id();
        tell((new, waits, on_demand, elsewhere, read(&l).ok(), m.counts()));
    };
    let l = r.builder().on_replaced(on).start().unwrap();
    *own.lock().unwrap() = Some(l.clone());
    assert_eq!(read(&l).unwrap(), 0);
    m.advance(DUE);
    let _ = l.renew_if_due();
    let route = Some("route-1".to_owned());
    assert_eq!(all(&told), [(true, true, true, route, Some(1), (1, 1, 2))]);
    own.lock().unwrap().take();
    r.done();
}

/// (R12) A use in a handler does not run the callback there: what the callback does may wait for that handler.
#[test]
fn a_use_in_a_handler_runs_no_callback() {
    let r = Rig::plain();
    let (hooks, hook) = seen();
    let on = move |_: &Replacement| hook(std::thread::current().id());
    let l = r.builder().on_replaced(on).start().unwrap();
    r.m.set_session(Session::NotContinued);
    let (handlers, handler) = seen();
    let in_handler = l.clone();
    let on_event = move |_: Reading| {
        assert_eq!(read(&in_handler).unwrap(), 1);
        handler(std::thread::current().id());
    };
    let sub = l.subscribe(on_event, None).unwrap();
    r.m.publish(1);
    until("the handler", || handlers.lock().unwrap().len() == 1);
    until("the callback", || hooks.lock().unwrap().len() == 1);
    assert_ne!(all(&hooks), all(&handlers));
    drop(sub);
    r.done();
}

/// (R12) The replacement callback may close the lease and its set, an event's handler the lease.
#[test]
fn a_callback_may_close_the_lease() {
    for closes_set in [false, true] {
        let r = Rig::plain();
        let m = r.m;
        m.set_session(Session::NotContinued);
        let own: Arc<Mutex<Option<RouteLease>>> = Arc::default();
        let (told, tell) = seen();
        let (in_hook, set) = (Arc::clone(&own), Arc::clone(&r.set));
        let on = move |_: &Replacement| {
            let l = in_hook.lock().unwrap().take().unwrap();
            if closes_set {
                set.close()
            } else {
                l.close()
            }
            tell(code(read(&l)));
        };
        let l = r.builder().on_replaced(on).start().unwrap();
        *own.lock().unwrap() = Some(l.clone());
        assert_eq!(read(&l).unwrap(), 0);
        assert!(l.renew_now().is_err());
        assert_eq!(all(&told), [ErrorCode::NotReady]);
        r.done();
        assert_eq!(m.closes.load(SeqCst), 1);
    }
    let r = Rig::plain();
    let l = r.lease();
    let (told, tell) = seen();
    let in_handler = l.clone();
    let on_event = move |e: Reading| {
        in_handler.close();
        tell(e.revision);
    };
    let _sub = l.subscribe(on_event, None).unwrap();
    r.m.publish(1);
    r.m.publish(2);
    until("the close", || r.m.closes.load(SeqCst) == 1 && !told.lock().unwrap().is_empty());
    let m = r.m;
    r.done();
    assert_eq!((all(&told), m.closes.load(SeqCst)), (vec![1], 1));
}

/// A panic in a callback fails the instance, as in every callback of the author's [G611], and nothing hangs.
#[test]
#[cfg_attr(miri, ignore = "a failed instance reads the system's clock, which Miri keeps from it")]
fn a_callback_that_panics() {
    let mut r = Rig::plain();
    r.m.set_session(Session::NotContinued);
    let on = |_: &Replacement| panic!("a probe's panic");
    let l = r.builder().on_replaced(on).start().unwrap();
    assert_eq!(read(&l).unwrap(), 0);
    let _ = l.renew_now();
    assert!(r.fail.is_failed());
    drop(l);
    r.set.close();
    r.stop();
    r.m.clean();
}

// Many threads (R2, R10, R12) ----------------------------------------------------------------------

/// (R2) One renewal serves every use that waits for it.
#[test]
fn one_renewal_serves_all() {
    let r = Rig::plain();
    let (m, l) = (r.m, r.lease());
    m.set_session(Session::Continued);
    assert_eq!(read(&l).unwrap(), 0);
    let (gate_tx, gate) = channel::<()>();
    let (gate, (began_tx, began)) = (Mutex::new(gate), channel());
    m.on(move |what| {
        if what == "renew_route" {
            let _ = began_tx.send(());
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        }
    });
    m.advance(DUE);
    let uses: Vec<_> = (0..6)
        .map(|i| {
            let l = l.clone();
            on_a_thread(move || match i % 3 {
                0 => read(&l).map(|_| ()),
                1 => l.renew_now(),
                _ => block_on(l.route_async(Duration::from_millis(VALIDITY))).map(drop),
            })
        })
        .collect();
    got(&began);
    std::thread::sleep(Duration::from_millis(30));
    drop(gate_tx);
    uses.iter().for_each(|u| assert!(got(u).is_ok()));
    assert_eq!(m.counts(), (1, 1, 1));
    m.off();
    r.done();
}

/// (R12) A close answers the uses that wait before it asks the Runtime anything.
#[test]
fn a_close_answers_the_uses_that_wait() {
    let r = Rig::plain();
    let (m, l) = (r.m, r.lease());
    assert_eq!(read(&l).unwrap(), 0);
    let (gate_tx, gate) = channel::<()>();
    let (gate, (began_tx, began)) = (Mutex::new(gate), channel());
    let (served_tx, served) = channel();
    let served = Mutex::new(served);
    m.on(move |what| match what {
        "renew_route" => {
            let _ = began_tx.send(());
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        }
        "route release" => assert_eq!(got(&served.lock().unwrap()), 2),
        _ => {}
    });
    m.advance(DUE);
    let first = l.clone();
    let first = on_a_thread(move || code(read(&first)));
    got(&began);
    let waiting = Arc::new(AtomicUsize::new(0));
    for asynchronous in [false, true] {
        let (l, waiting, served) = (l.clone(), Arc::clone(&waiting), served_tx.clone());
        std::thread::spawn(move || {
            let long = Duration::from_millis(VALIDITY);
            let answer =
                if asynchronous { block_on(l.route_async(long)) } else { l.route_for(long) };
            assert_eq!(code(answer), ErrorCode::NotReady);
            if waiting.fetch_add(1, SeqCst) == 1 {
                served.send(2).unwrap();
            }
        });
    }
    std::thread::sleep(Duration::from_millis(50));
    l.close();
    drop(gate_tx);
    assert_eq!(got(&first), ErrorCode::NotReady);
    m.off();
    r.done();
}

/// (R12) A close while the lease opens closes the new route too.
#[test]
fn a_close_while_it_opens() {
    for asynchronous in [false, true] {
        let r = Rig::plain();
        let (m, l) = (r.m, r.lease());
        let (gate_tx, gate) = channel::<()>();
        let (gate, (began_tx, began)) = (Mutex::new(gate), channel());
        m.on(move |what| {
            if what == "establish_route" {
                began_tx.send(()).unwrap();
                let _ = gate.lock().unwrap().recv_timeout(HUNG);
            }
        });
        let user = l.clone();
        let user = on_a_thread(move || {
            if asynchronous { code(block_on(user.route_async(ANY))) } else { code(read(&user)) }
        });
        got(&began);
        l.close();
        let closed = l.close_async();
        drop(gate_tx);
        assert_eq!(got(&user), ErrorCode::NotReady);
        block_on(closed);
        assert_eq!((m.log(), m.counts()), (vec!["close 1".to_owned()], (1, 0, 0)));
        m.off();
        r.done();
    }
}

/// (R10) Calls, events, replacements and ends on many threads: no call is lost, and every event comes in order.
#[test]
fn many_threads() {
    let r = Rig::plain();
    let (m, l) = (r.m, r.lease());
    let (sub, events, ends) = listen(&l);
    let stops = Arc::new(AtomicBool::new(false));
    let users: Vec<_> = (0..4)
        .map(|i| {
            let (l, stops) = (l.clone(), Arc::clone(&stops));
            on_a_thread(move || {
                // One at least, on a machine however busy.
                loop {
                    if i % 2 == 0 {
                        read(&l).unwrap();
                    } else {
                        block_on(read_async(&l, None)).unwrap();
                    }
                    if stops.load(SeqCst) {
                        return;
                    }
                }
            })
        })
        .collect();
    for n in 1..=200 {
        m.publish(n);
        if n % 10 == 0 {
            replace(&l);
        }
        if n % 50 == 0 {
            // Nothing is lost with a handle whose subscription has moved.
            let old = m.handle(m.counts().2 - 2);
            until("the move", || old.subscriptions() == 0);
            old.end(ErrorCode::Transport);
        }
    }
    until("the events", || events.lock().unwrap().last() == Some(&200));
    stops.store(true, SeqCst);
    users.iter().for_each(got);
    // Each came, and first in its order. One may come twice at a move.
    let mut first = Vec::new();
    for e in all(&events) {
        if !first.contains(&e) {
            first.push(e);
        }
    }
    assert!(first.is_sorted());
    assert_eq!((first.len(), all(&ends).len(), m.opens.load(SeqCst)), (200, 0, 1));
    drop(sub);
    r.done();
}

/// (R12) A close while other threads use the lease.
#[test]
fn a_close_among_uses() {
    for _ in 0..if cfg!(miri) { 4 } else { 20 } {
        let r = Rig::plain();
        let (m, l) = (r.m, r.lease());
        let (_sub, ..) = listen(&l);
        let users: Vec<_> = (0..4)
            .map(|i| {
                let l = l.clone();
                on_a_thread(move || {
                    loop {
                        let answer = match i {
                            0 => read(&l).map(drop),
                            1 => l
                                .call(ANY, |_| Err(Failure::bare(ErrorCode::NotReady)))
                                .or_else(|_: Failure| l.renew_now()),
                            2 => block_on(read_async(&l, None)).map(drop),
                            _ => l.renew_if_due(),
                        };
                        if let Err(f) = answer {
                            return f.code();
                        }
                    }
                })
            })
            .collect();
        (1..=20).for_each(|n| m.publish(n));
        l.close();
        users.iter().for_each(|u| assert_eq!(got(u), ErrorCode::NotReady));
        r.done();
        assert_eq!(m.closes.load(SeqCst), 1);
    }
}

// Without a thread to wait on (R8) -----------------------------------------------------------------

/// (R8) On a confined module's thread the plain form never waits. A future does. [G1404] The handle is made on another
/// thread.
#[test]
fn on_a_confined_modules_thread() {
    let r = Rig::confined();
    let (m, l) = (r.m, r.lease());
    m.manual.store(true, SeqCst);
    let on: Arc<Mutex<Vec<bool>>> = Arc::default();
    let to = Arc::clone(&on);
    m.on(move |what| {
        if what == "materialize" {
            to.lock().unwrap().push(is_on_any_module_thread());
        }
    });
    let plain = {
        let l = l.clone();
        move || l.route_for(ANY).map(|h| h.id()).map_err(|f| f.code())
    };
    assert_eq!(r.on(plain.clone()), Err(ErrorCode::NotReady));
    assert_eq!(r.on(plain.clone()), Err(ErrorCode::NotReady));
    let waits = l.clone();
    let waits = r.spawn(move || async move { waits.route_async(ANY).await.map(|h| h.id()) });
    assert_eq!(m.prepared("establish_route"), 1, "one open for all of them");
    m.pending("establish_route").unwrap().finish(None);
    let id = got(&waits).unwrap();
    assert_eq!((r.on(plain.clone()), all(&on)), (Ok(id), vec![false]));
    // One that is due begins behind the call.
    m.advance(DUE);
    assert_eq!(r.on(plain.clone()), Ok(id));
    assert_eq!(r.on(plain), Ok(id));
    assert_eq!(m.prepared("renew_route"), 1);
    m.pending("renew_route").unwrap().finish(None);
    until("the renewal", || l.left() == Some(Duration::from_millis(VALIDITY)));
    m.off();
    r.done();
    assert_eq!(m.counts(), (1, 1, 1));
}

/// (R8) A future gets a handle with the time left, or a failure: the renewal's, or that none can be had.
#[test]
fn what_a_future_answers() {
    let r = Rig::confined();
    let (m, l) = (r.m, r.lease());
    let take = |ms| {
        let l = l.clone();
        let needs = Duration::from_millis(ms);
        got(&r.spawn(
            move || async move { l.route_async(needs).await.map(drop).map_err(|f| f.code()) },
        ))
    };
    assert_eq!(take(0), Ok(()));
    m.advance(DUE);
    m.renew_code.store(ErrorCode::Transport.raw().0, SeqCst);
    assert_eq!(take(5_000), Ok(()));
    assert_eq!(take(5_001), Err(ErrorCode::Transport));
    m.renew_code.store(0, SeqCst);
    assert_eq!(take(5_001), Ok(()));
    // [G1402] No renewal can give that much, and one is asked for it at a time.
    let renews = m.renews.load(SeqCst);
    assert_eq!(take(2 * VALIDITY), Err(ErrorCode::NotReady));
    assert_eq!(m.renews.load(SeqCst), renews + 1);
    m.set_session(Session::Unconfirmed);
    m.advance(DUE);
    assert_eq!(take(VALIDITY), Err(ErrorCode::NotReady));
    r.done();
}

/// (R4, R8) After a handle's end the route is renewed, then opened again, all in the background. A handle that cannot be
/// made is tried again.
#[test]
fn it_opens_again_in_the_background() {
    let r = Rig::confined();
    let (m, l) = (r.m, r.lease());
    let take = || {
        let l = l.clone();
        got(&r.spawn(move || async move { read_async(&l, None).await })).map(|r| r.revision)
    };
    assert_eq!(take().unwrap(), 0);
    m.handle(0).end(ErrorCode::Transport);
    assert_eq!((take().unwrap(), m.counts()), (1, (1, 1, 2)));
    m.revoke(1);
    m.handle(1).end(ErrorCode::NotAuthorised);
    assert_eq!((take().unwrap(), m.counts()), (2, (2, 2, 3)));
    m.advance(VALIDITY);
    m.materialize_code.store(ErrorCode::Transport.raw().0, SeqCst);
    assert_eq!((code(take()), m.counts()), (ErrorCode::Transport, (3, 3, 3)));
    m.materialize_code.store(0, SeqCst);
    assert_eq!((take().unwrap(), m.counts()), (3, (3, 4, 4)));
    r.done();
}

/// (R8) A future also waits for a renewal that another thread makes with the blocking form, and the other way round.
#[test]
fn both_forms_wait_for_one_renewal() {
    let r = Rig::confined();
    let (m, l) = (r.m, r.lease());
    let (gate_tx, gate) = channel::<()>();
    let (gate, (began_tx, began)) = (Mutex::new(gate), channel());
    m.on(move |what| {
        if what == "establish_route" {
            began_tx.send(()).unwrap();
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        }
    });
    let blocks = l.clone();
    let blocks = on_a_thread(move || blocks.route_for(ANY).unwrap().id());
    got(&began);
    let waits = l.clone();
    let waits = r.spawn(move || async move { waits.route_async(ANY).await.unwrap().id() });
    gate_tx.send(()).unwrap();
    assert_eq!(got(&blocks), got(&waits));
    // Off the module's thread the blocking form waits for a renewal that a future began.
    m.off();
    m.manual.store(true, SeqCst);
    m.advance(VALIDITY);
    let waits = l.clone();
    let waits = r.spawn(move || async move { waits.route_async(ANY).await.unwrap().id() });
    until("the renewal", || m.pending("renew_route").is_some());
    let blocks = l.clone();
    let blocks = on_a_thread(move || blocks.route_for(ANY).unwrap().id());
    std::thread::sleep(Duration::from_millis(30));
    m.pending("renew_route").unwrap().finish(None);
    until("the open", || m.pending("establish_route").is_some());
    m.pending("establish_route").unwrap().finish(None);
    assert_eq!(got(&blocks), got(&waits));
    assert_eq!(m.counts(), (2, 1, 2));
    r.done();
}

/// (R7) [G1413] On a confined module's thread a blocking call is refused by its cause, whatever the lease's state, and
/// starts nothing: no renewal, one that is due included, no handle and no callback.
#[test]
fn a_blocking_call_there_starts_nothing() {
    let r = Rig::confined();
    let m = r.m;
    let (told, tell) = seen();
    let l = r.builder().on_replaced(move |_| tell(())).start().unwrap();
    let there = |what: &str| {
        let l = l.clone();
        let before = (m.counts(), m.calls.lock().unwrap().len());
        r.on(move || {
            for f in [read(&l).unwrap_err(), l.renew_now().unwrap_err()] {
                assert_eq!(f.code(), ErrorCode::NotReady);
                assert_eq!(f.why_refused_here(), Some(RefusedHere::MayNotBlock));
                assert!(!retry_is_safe(&f));
            }
        });
        assert_eq!((m.counts(), m.calls.lock().unwrap().len()), before, "{what}");
        assert!(told.lock().unwrap().is_empty(), "{what}");
    };
    there("not opened");
    assert_eq!(read(&l).unwrap(), 0);
    there("a live handle");
    // Through a function of the consumer's own as well, which is run once.
    let own = l.clone();
    let runs = r.on(move || {
        let mut runs = 0;
        let answer = own.call(ANY, |route| {
            runs += 1;
            route.call_raw("meter.read", &[0xA0])
        });
        (code(answer), runs)
    });
    assert_eq!((runs, m.counts()), ((ErrorCode::NotReady, 1), (1, 0, 1)));
    m.advance(DUE);
    there("one is due");
    m.handle(0).end(ErrorCode::Transport);
    there("an ended handle");
    // Six of them, with a Runtime that refuses: still the one route.
    m.renew_code.store(ErrorCode::NotAuthorised.raw().0, SeqCst);
    (0..6).for_each(|_| there("a Runtime that refuses"));
    m.renew_code.store(0, SeqCst);
    // The form for that thread begins one that is due.
    let due = l.clone();
    assert!(r.on(move || due.renew_if_due()).is_ok());
    until("the renewal", || m.counts() == (1, 1, 2));
    r.done();
}

/// (R7) An asynchronous call in a handler of its route waits for the handler's end, and needs no other handle.
#[test]
fn a_future_that_a_handler_makes() {
    let r = Rig::plain();
    let (m, l) = (r.m, r.lease());
    let ((tx, calls), (over, second)) = (channel(), channel());
    let in_handler = l.clone();
    let on_event = move |e: Reading| {
        if e.revision == 1 {
            tx.send(read_async(&in_handler, None)).unwrap();
        } else {
            // Polled there it needs one.
            let mut call = read_async(&in_handler, None);
            let _ = tx.send(AsyncCall::immediate_err(Failure::bare(ErrorCode::Timeout)));
            over.send(block_on(&mut call).map(|r| r.revision).map_err(|f| f.code())).unwrap();
        }
    };
    let sub = l.subscribe(on_event, None).unwrap();
    m.publish(1);
    let call = got(&calls);
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(block_on(call).unwrap().revision, 0);
    assert_eq!(m.counts(), (1, 0, 1));
    m.publish(2);
    assert_eq!(code(block_on(got(&calls))), ErrorCode::Timeout);
    assert_eq!(got(&second), Ok(1));
    assert_eq!(m.counts(), (1, 1, 2));
    until("the second handler", || m.handle(1).subscriptions() == 1);
    drop(sub);
    r.done();
}

/// (R7, R9) A call is cancelled while it waits for its handle, and in flight. One that is dropped changes nothing.
#[test]
fn a_cancelled_call() {
    let r = Rig::confined();
    let (m, l) = (r.m, r.lease());
    m.manual.store(true, SeqCst);
    let waits = read_async(&l, None);
    drop(read_async(&l, None));
    waits.cancel();
    assert_eq!(code(block_on(waits)), ErrorCode::Cancelled);
    m.pending("establish_route").unwrap().finish(None);
    until("the open", || l.left().is_some());
    assert_eq!(m.prepared("meter.read"), 0);
    let flies = read_async(&l, None);
    assert_eq!(m.prepared("meter.read"), 1);
    flies.cancel();
    assert_eq!(code(block_on(flies)), ErrorCode::Cancelled);
    // Between the two attempts.
    let refused = read_async(&l, None);
    m.pending("meter.read").unwrap().finish(Some(ErrorCode::NotReady));
    refused.cancel();
    assert_eq!(code(block_on(refused)), ErrorCode::NotReady);
    assert_eq!((m.counts(), m.prepared("meter.read")), ((1, 0, 1), 2));
    r.done();
}

/// (R9) What the call needs is its deadline.
#[test]
fn a_call_needs_its_deadline() {
    let r = Rig::plain();
    let (m, l) = (r.m, r.lease());
    assert_eq!(read(&l).unwrap(), 0);
    m.advance(1_000);
    assert!(block_on(read_async(&l, Some(VALIDITY - 1_000))).is_ok());
    assert_eq!(m.counts().1, 0);
    assert!(block_on(read_async(&l, Some(VALIDITY - 999))).is_ok());
    assert_eq!(m.counts().1, 1);
    r.done();
}

/// (R6, R8) A confined module's subscriptions move on a thread of the lease's, and its callback is a task of its own.
#[test]
fn a_confined_modules_callback() {
    let r = Rig::confined();
    let m = r.m;
    let (told, tell) = seen();
    let on = move |w: &Replacement| {
        tell((is_on_any_module_thread(), m.handle(0).subscriptions(), w.new.ended().is_none()));
    };
    let l = r.builder().on_replaced(on).start().unwrap();
    let (_sub, events, _) = listen(&l);
    m.publish(1);
    m.handle(0).code.store(ErrorCode::NotReady.raw().0, SeqCst);
    let user = l.clone();
    let after = Arc::clone(&told);
    let answer = got(&r.spawn(move || async move {
        let r = read_async(&user, None).await.map(|r| r.revision);
        // [ROUTE-LEASE R12] Its task was queued before this one went on.
        (r.unwrap(), after.lock().unwrap().len())
    }));
    assert_eq!(answer, (1, 1));
    m.publish(2);
    until("the events", || events.lock().unwrap().len() == 2);
    assert_eq!((all(&told), all(&events)), (vec![(true, 0, true)], vec![1, 2]));
    r.done();
}

/// (R12) A confined module's callback closes the lease, or its set. One that is not told yet is dropped with a close.
#[test]
fn a_confined_modules_callback_closes() {
    for closes_set in [false, true] {
        let r = Rig::confined();
        let m = r.m;
        let own: Arc<Mutex<Option<RouteLease>>> = Arc::default();
        let (told, tell) = seen();
        let (in_hook, set) = (Arc::clone(&own), Arc::clone(&r.set));
        let on = move |_: &Replacement| {
            let l = in_hook.lock().unwrap().take().unwrap();
            if closes_set {
                set.close()
            } else {
                l.close()
            }
            tell(l.renew_if_due().is_err());
        };
        let l = r.builder().on_replaced(on).start().unwrap();
        *own.lock().unwrap() = Some(l.clone());
        // The callback comes first where it can (R12).
        let answer = try_replace(&l).map_err(|f| f.code());
        assert!(matches!(answer, Ok(()) | Err(ErrorCode::NotReady)));
        until("the callback", || !told.lock().unwrap().is_empty());
        block_on(l.close_async());
        assert_eq!((all(&told), m.closes.load(SeqCst)), (vec![true], 1));
        r.done();
    }
    let r = Rig::confined();
    let (told, tell) = seen();
    let l = r.builder().on_replaced(move |_| tell(())).start().unwrap();
    assert_eq!(read(&l).unwrap(), 0);
    let (gate_tx, gate) = channel::<()>();
    let poster = r.exec.as_ref().unwrap().poster();
    poster.post(move || {
        let _ = gate.recv_timeout(HUNG);
    });
    replace(&l);
    l.close();
    drop(gate_tx);
    r.done();
    assert!(all(&told).is_empty());
}

/// (R12) `close_async` ends when nothing runs any more: after an open, whose route it closes, and after the making of a
/// handle.
#[test]
fn an_asynchronous_close() {
    let r = Rig::confined();
    let (m, l) = (r.m, r.lease());
    m.manual.store(true, SeqCst);
    let first = l.clone();
    assert!(r.on(move || first.renew_if_due()).is_ok());
    let closing = l.clone();
    let closed = r.spawn(move || closing.close_async());
    std::thread::sleep(Duration::from_millis(20));
    assert!(closed.try_recv().is_err());
    m.pending("establish_route").unwrap().finish(None);
    got(&closed);
    assert_eq!((m.log(), m.counts()), (vec!["close 1".to_owned()], (1, 0, 0)));

    let l = r.lease();
    m.manual.store(false, SeqCst);
    let (gate_tx, gate) = channel::<()>();
    let (gate, (began_tx, began)) = (Mutex::new(gate), channel());
    m.on(move |what| {
        if what == "materialize" {
            began_tx.send(()).unwrap();
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        }
    });
    let first = l.clone();
    let waits = r.spawn(move || async move { code(first.route_async(ANY).await) });
    got(&began);
    let closing = l.clone();
    let closed = r.spawn(move || closing.close_async());
    assert_eq!(got(&waits), ErrorCode::NotReady);
    assert!(closed.try_recv().is_err());
    drop(gate_tx);
    got(&closed);
    assert_eq!(m.log()[1..], ["release 0", "close 2"]);
    m.off();
    r.done();
}

/// (R12) The module's stop with nothing closed: a renewal on its way, a use that waits and a subscription.
#[test]
fn a_confined_modules_stop() {
    for manual in [true, false] {
        let r = Rig::confined();
        let (m, l) = (r.m, r.lease());
        let (_sub, _, ends) = listen(&l);
        m.advance(DUE);
        m.manual.store(manual, SeqCst);
        let waits = l.clone();
        let needs = Duration::from_millis(VALIDITY);
        let _waits = r.spawn(move || async move { waits.route_async(needs).await.map(drop) });
        r.end();
        assert_eq!((m.log().len(), all(&ends).len()), (2, 0));
        assert_eq!(code(read(&l)), ErrorCode::NotReady);
    }
}

// Over a remote binding (R11) ----------------------------------------------------------------------

/// Endpoints of which a lease reads one thing: `admission` is there for Open Admission only. The mock reads none.
const ENROLLED: &[u8] = &[0xA0];
const ADMITTED: &[u8] = b"\xA1\x69admission\xA0";

type Inside = Arc<Mutex<Option<Box<dyn FnOnce(&str) + Send>>>>;

/// A lease over the binding of another Runtime, which writes down what is told.
struct Remote {
    /// `m` is the module's own Runtime.
    r: Rig,
    far: &'static Mock,
    binding: Option<RemoteBinding>,
    set: Arc<RouteSet>,
    lease: RouteLease,
    sub: Option<LeaseSubscription>,
    inside: Inside,
}

impl Remote {
    fn new(confined: bool, endpoint: &[u8]) -> Remote {
        Remote::over(if confined { Rig::confined() } else { Rig::plain() }, endpoint)
    }

    fn over(r: Rig, endpoint: &[u8]) -> Remote {
        let far = Mock::new();
        r.m.connects_to(far);
        let root = crate::provider::EXPECTED_RC_SCHEMA_ROOT;
        let binding = r.set.connect_remote(endpoint, root).unwrap();
        let set = Arc::new(RouteSet::over(&binding).unwrap());
        let inside = Inside::default();
        let run = Arc::clone(&inside);
        let on_end = move |c: ErrorCode| {
            far.note(format!("lease {c:?}"));
            let f = run.lock().unwrap().take();
            f.into_iter().for_each(|f| f("lease"));
        };
        let of = set.lease(request()).clock(MockClock(far)).on_end(on_end);
        let lease = of.start().unwrap();
        Remote { r, far, binding: Some(binding), set, lease, sub: None, inside }
    }

    /// Opens the route, and subscribes.
    fn open(mut self) -> Self {
        let (far, run) = (self.far, Arc::clone(&self.inside));
        let on_end = move |c: ErrorCode| {
            far.note(format!("subscription {c:?}"));
            let f = run.lock().unwrap().take();
            f.into_iter().for_each(|f| f("subscription"));
        };
        let sub = self.lease.subscribe(|_: Reading| {}, Some(Box::new(on_end))).unwrap();
        self.sub = Some(sub);
        self
    }

    fn ended(&self) -> bool {
        self.far.log().iter().any(|l| l.starts_with("lease"))
    }

    #[track_caller]
    fn done(self) {
        let Remote { r, far, binding, set, lease, sub, inside } = self;
        inside.lock().unwrap().take();
        drop((binding, set, lease, sub));
        r.done();
        far.clean();
        assert_eq!(far.releases.load(SeqCst), 1);
    }
}

/// (R11) The Runtimes refresh their decisions by themselves [SPEC INTERFACE l.3947]: no clock ends the lease.
#[test]
fn no_clock_ends_a_lease_under_an_admission() {
    for confined in [false, true] {
        let r = Remote::new(confined, ADMITTED).open();
        for _ in 0..20 {
            r.far.advance(DUE);
            read(&r.lease).unwrap();
            assert_eq!(r.lease.left(), Some(Duration::from_millis(VALIDITY)));
        }
        assert_eq!(r.far.counts(), (1, 20, 1));
        assert!(r.far.log().is_empty());
        r.done();
    }
}

/// (R11) The admission's end ends the lease. The consumer hears it once, its subscriptions first, and the Runtime is
/// asked nothing more.
#[test]
fn an_admissions_end() {
    for confined in [false, true] {
        let r = Remote::new(confined, ADMITTED).open();
        r.far.end_admission();
        assert_eq!(code(read(&r.lease)), ErrorCode::NotAuthorised);
        let before = r.far.counts();
        assert_eq!(code(read(&r.lease)), ErrorCode::NotAuthorised);
        assert_eq!(code(r.lease.renew_now()), ErrorCode::NotAuthorised);
        until("the end", || r.ended());
        assert_eq!((r.far.counts(), r.lease.left()), (before, None));
        let far = r.far;
        r.done();
        // Nobody is told twice, and the route is closed by its name before the binding goes.
        let told = ["subscription NotAuthorised", "lease NotAuthorised", "close 1", "binding"];
        assert_eq!(far.log_with_an_ended_handle(), told);
    }
}

/// (R11, R12) The lease's end waits for each end handler, also for one that the subscription's own end has begun. What
/// such a handler posts to a confined module's thread is there before the lease's end.
#[test]
fn an_end_comes_after_each_end_handler() {
    for (confined, own) in [(false, false), (false, true), (true, false), (true, true)] {
        let r = Remote::new(confined, ADMITTED);
        let far = r.far;
        let poster = r.r.exec.as_ref().map(|e| e.poster());
        let (begins, begun) = channel();
        let on_end = move |c: ErrorCode| {
            begins.send(()).unwrap();
            // Longer than a lease's end takes that does not wait.
            std::thread::sleep(Duration::from_millis(50));
            let note = move || far.note(format!("subscription {c:?}"));
            match &poster {
                Some(p) => assert!(p.post(note)),
                None => note(),
            }
        };
        let sub = r.lease.subscribe(|_: Reading| {}, Some(Box::new(on_end))).unwrap();
        if own {
            far.handle(0).end_subscriptions(ErrorCode::Timeout);
            got(&begun);
        }
        far.end_admission();
        assert_eq!(code(read(&r.lease)), ErrorCode::NotAuthorised);
        until("the end", || r.ended());
        let first = if own { "subscription Timeout" } else { "subscription NotAuthorised" };
        until("both", || far.log().len() >= 2);
        assert_eq!(far.log()[..2], [first, "lease NotAuthorised"], "{confined} {own}");
        drop(sub);
        r.done();
    }
}

/// (R11) A renewal and an open that are both refused, with a handle that has reported its end. The
/// refusals alone prove nothing, and neither does a lease without an admission.
#[test]
fn an_admission_that_the_other_side_ends() {
    for (admission, ends) in [(true, true), (true, false), (false, true)] {
        let r = Remote::new(false, if admission { ADMITTED } else { ENROLLED }).open();
        r.far.revoke(1);
        r.far.establish_code.store(ErrorCode::NotAuthorised.raw().0, SeqCst);
        if ends {
            r.far.handle(0).end(ErrorCode::NotAuthorised);
        } else {
            r.far.handle(0).code.store(ErrorCode::NotAuthorised.raw().0, SeqCst);
        }
        assert_eq!(code(read(&r.lease)), ErrorCode::NotAuthorised);
        assert_eq!(r.ended(), admission && ends);
        let opens = r.far.counts().0;
        let _ = read(&r.lease);
        assert_eq!(r.far.counts().0 > opens, !r.ended());
        r.done();
    }
}

/// (R11) [G1409] A release: the route is closed by its name, the handles go, the consumer is told, and then the binding
/// is given back. In the background it is the same.
#[test]
fn a_release_in_its_order() {
    for (confined, asynchronous) in [(false, false), (false, true), (true, true)] {
        let mut r = Remote::new(confined, ENROLLED).open();
        let binding = r.binding.take().unwrap();
        if asynchronous {
            let released = r.r.on(move || binding.release_async());
            assert!(block_on(released).is_ok());
        } else {
            binding.release();
        }
        let told = ["close 1", "release 0", "subscription NotReady", "lease NotReady", "binding"];
        assert_eq!(r.far.log(), told);
        assert_eq!(code(read(&r.lease)), ErrorCode::NotReady);
        assert_eq!(code(r.set.lease(request()).start()), ErrorCode::NotReady);
        r.done();
    }
}

/// (R11) Where nothing may wait, a plain release goes on in the background and calls no callback from then on.
#[test]
fn a_release_where_nothing_may_wait() {
    for dropped in [false, true] {
        let mut r = Remote::new(true, ENROLLED).open();
        let binding = r.binding.take().unwrap();
        r.r.on(move || if dropped { drop(binding) } else { binding.release() });
        until("the release", || r.far.releases.load(SeqCst) == 1);
        assert_eq!(r.far.log(), ["close 1", "release 0", "binding"]);
        assert_eq!(code(read(&r.lease)), ErrorCode::NotReady);
        r.done();
    }
}

/// Holds the operation `what` of `m`, and says that it has begun, until the sender is dropped.
fn hold(m: &Mock, what: &'static str) -> (Receiver<()>, Sender<()>) {
    let (gate_tx, gate) = channel::<()>();
    let (gate, (began_tx, began)) = (Mutex::new(gate), channel());
    m.on(move |operation| {
        if operation == what {
            let _ = began_tx.send(());
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        }
    });
    (began, gate_tx)
}

/// What a release does at the Runtime, with nobody told.
const UNHEARD: [&str; 3] = ["close 1", "release 0", "binding"];

/// (R11) A release that is unfinished when the module's own destroy has run calls no callback any more, and its future
/// ends. It ran before, and goes on while the bindings end, or before they do; or it began after that destroy.
#[test]
fn a_stop_that_finds_a_release_unfinished() {
    for confined in [false, true] {
        for case in ["ends in the stop", "ends before it", "begins late"] {
            let mut r = Remote::new(confined, ENROLLED).open();
            let far = r.far;
            let binding = r.binding.take().unwrap();
            if case == "begins late" {
                r.r.fail.bindings.after_destroy();
                let released = r.r.on(move || binding.release_async());
                assert!(block_on(released).is_ok());
                r.r.stop();
            } else {
                let (began, gate) = hold(far, "close_route");
                let released = r.r.on(move || binding.release_async());
                got(&began);
                if case == "ends before it" {
                    r.r.fail.bindings.after_destroy();
                    drop(gate);
                    assert!(block_on(released).is_ok());
                    r.r.stop();
                } else {
                    let mut rig = r.r;
                    let stopped = on_a_thread(move || {
                        rig.stop();
                        rig
                    });
                    assert!(stopped.recv_timeout(Duration::from_millis(100)).is_err(), "it waits");
                    drop(gate);
                    r.r = got(&stopped);
                    assert!(block_on(released).is_ok());
                }
                far.off();
            }
            assert_eq!(far.log(), UNHEARD, "confined: {confined}, {case}");
            r.done();
        }
    }
}

/// (R11) The same while the stop is still at another binding, which comes first.
#[test]
fn a_stop_that_another_binding_holds_up() {
    for confined in [false, true] {
        let Remote { r, far, binding, set, lease, sub, .. } =
            Remote::new(confined, ENROLLED).open();
        let mut second = Remote::over(r, ENROLLED).open();
        let (at_first, first_gate) = hold(far, "close_route");
        let (at_second, second_gate) = hold(second.far, "close_route");
        let released = {
            let binding = second.binding.take().unwrap();
            second.r.on(move || binding.release_async())
        };
        got(&at_second);
        let mut rig = second.r;
        let stopped = on_a_thread(move || {
            rig.stop();
            rig
        });
        got(&at_first);
        drop(second_gate);
        assert!(block_on(released).is_ok());
        assert_eq!(second.far.log(), UNHEARD, "confined: {confined}");
        drop(first_gate);
        second.r = got(&stopped);
        assert_eq!(far.log(), UNHEARD);
        far.off();
        second.far.off();
        drop((binding, set, lease, sub));
        far.clean();
        second.done();
    }
}

/// (R11, R12) No callback of a lease begins between the module's own destroy and the end of its bindings: neither the
/// replacement's, also over the module's own binding, nor those of an admission's end.
#[test]
fn a_lease_calls_nothing_once_the_module_is_gone() {
    for confined in [false, true] {
        let r = if confined { Rig::confined() } else { Rig::plain() };
        let (hooks, hooked) = channel();
        let l = r.builder().on_replaced(move |_| hooks.send(()).unwrap()).start().unwrap();
        read(&l).unwrap();
        let (began, gate) = hold(r.m, "materialize");
        let replacing = {
            let l = l.clone();
            on_a_thread(move || replace(&l))
        };
        got(&began);
        r.fail.bindings.after_destroy();
        drop(gate);
        got(&replacing);
        r.on(|| {});
        assert!(hooked.try_recv().is_err(), "confined: {confined}");
        r.m.off();
        r.done();

        let r = Remote::new(confined, ADMITTED).open();
        r.r.fail.bindings.after_destroy();
        r.far.end_admission();
        assert_eq!(code(read(&r.lease)), ErrorCode::NotAuthorised);
        let far = r.far;
        r.done();
        assert_eq!(far.log_with_an_ended_handle(), ["close 1", "binding"], "confined: {confined}");
    }
}

/// (R11, R12) Each callback of an end may close the lease, which stops the rest, or release the binding. It is the same
/// for an end that the admission makes and for one that a release does.
#[test]
fn what_an_end_callback_may_do() {
    for (by_release, in_sub) in [(false, true), (false, false), (true, true), (true, false)] {
        let mut r = Remote::new(false, ADMITTED).open();
        let l = r.lease.clone();
        *r.inside.lock().unwrap() = Some(Box::new(move |_| l.close()));
        if !in_sub {
            // The subscription's callback comes first.
            let (l, inside) = (r.lease.clone(), Arc::clone(&r.inside));
            *r.inside.lock().unwrap() = Some(Box::new(move |who| {
                assert_eq!(who, "subscription");
                *inside.lock().unwrap() = Some(Box::new(move |_| l.close()));
            }));
        }
        if by_release {
            r.binding.take().unwrap().release();
        } else {
            r.far.end_admission();
            assert_eq!(code(read(&r.lease)), ErrorCode::NotAuthorised);
        }
        until("the close", || r.far.closes.load(SeqCst) == 1);
        let far = r.far;
        r.done();
        let told = far.log().iter().filter(|l| l.starts_with(['s', 'l'])).count();
        assert_eq!((told, far.closes.load(SeqCst)), (if in_sub { 1 } else { 2 }, 1));
    }
    // A release in it goes on in the background.
    for confined in [false, true] {
        let mut r = Remote::new(confined, ADMITTED).open();
        let binding = r.binding.take().unwrap();
        *r.inside.lock().unwrap() = Some(Box::new(move |_| {
            drop(binding.release_async());
        }));
        r.far.end_admission();
        assert_eq!(code(read(&r.lease)), ErrorCode::NotAuthorised);
        until("the release", || r.far.releases.load(SeqCst) == 1);
        r.done();
    }
}

/// (R12) The set's close returns when no callback of its leases runs on another thread, so whoever closes it may free what
/// that one uses. The same for a lease that was closed before, whose own close waits for none.
#[test]
fn a_set_close_waits_for_a_callback_elsewhere() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum In {
        Hook,
        SubscriptionEnd,
        LeaseEnd,
    }
    for confined in [false, true] {
        for at in [In::Hook, In::SubscriptionEnd, In::LeaseEnd] {
            for lease_first in [false, true] {
                let r = Remote::new(confined, ADMITTED);
                let far = r.far;
                let ((began_tx, began), (gate, wait)) = (channel(), channel::<()>());
                let over = Arc::new(AtomicBool::new(false));
                let (wait, left) = (Mutex::new(wait), Arc::clone(&over));
                let held = move || {
                    began_tx.send(()).unwrap();
                    let _ = wait.lock().unwrap().recv_timeout(HUNG);
                    left.store(true, SeqCst);
                };
                let (l, sub) = match at {
                    In::Hook => {
                        far.set_session(Session::NotContinued);
                        let of = r.set.lease(request()).clock(MockClock(far));
                        (of.on_replaced(move |_| held()).start().unwrap(), None)
                    }
                    In::SubscriptionEnd => {
                        let l = r.lease.clone();
                        let on_end: SubscriptionEndCallback = Box::new(move |_| held());
                        let sub = l.subscribe(|_: Reading| {}, Some(on_end)).unwrap();
                        (l, Some(sub))
                    }
                    In::LeaseEnd => {
                        *r.inside.lock().unwrap() = Some(Box::new(move |_| held()));
                        (r.lease.clone(), None)
                    }
                };
                read(&l).unwrap();
                let of = l.clone();
                let used = on_a_thread(move || {
                    if at == In::Hook {
                        let _ = of.renew_now();
                    } else {
                        far.end_admission();
                        let _ = read(&of);
                    }
                });
                got(&began);
                if lease_first {
                    l.close();
                    assert!(!over.load(SeqCst));
                }
                let set = Arc::clone(&r.set);
                let closes = on_a_thread(move || {
                    set.close();
                    over.load(SeqCst)
                });
                let early = closes.recv_timeout(Duration::from_millis(60));
                assert!(early.is_err(), "it did not wait: {confined} {at:?} {lease_first}");
                gate.send(()).unwrap();
                assert!(got(&closes), "it did not wait: {confined} {at:?} {lease_first}");
                got(&used);
                drop(sub);
                r.done();
            }
        }
    }
}

/// (R12) A callback closes the set while another thread does, whose close waits for that callback. A first close in one
/// ends what the lease had, the thread of its subscription too, and the instance's stop finds what is left.
#[test]
fn two_closes_of_a_set_with_one_in_a_callback() {
    let mut hung = Vec::new();
    for (confined, at_end) in [(false, false), (false, true), (true, false), (true, true)] {
        for beside in [true, false] {
            let r = Remote::new(confined, ADMITTED);
            let far = r.far;
            let (began_tx, began) = channel();
            let closes = move |set: &RouteSet| {
                began_tx.send(()).unwrap();
                if beside {
                    // It takes no lease any more.
                    let refused = || set.lease(request()).clock(MockClock(far)).start().is_err();
                    until("the other close", refused);
                }
                set.close();
            };
            let (set, in_callback) = (Arc::clone(&r.set), Arc::downgrade(&r.set));
            let in_callback = move || closes(&in_callback.upgrade().unwrap());
            let (l, sub) = if at_end {
                *r.inside.lock().unwrap() = Some(Box::new(move |_| in_callback()));
                (r.lease.clone(), None)
            } else {
                far.set_session(Session::NotContinued);
                let of = set.lease(request()).clock(MockClock(far));
                let l = of.on_replaced(move |_| in_callback()).start().unwrap();
                let sub = l.subscribe(|_: Reading| {}, None).unwrap();
                (l, Some(sub))
            };
            read(&l).unwrap();
            let used = on_a_thread(move || {
                if at_end {
                    far.end_admission();
                    let _ = read(&l);
                } else {
                    let _ = l.renew_now();
                }
            });
            got(&began);
            let other = on_a_thread(move || {
                if beside {
                    set.close()
                }
            });
            if other.recv_timeout(HUNG).is_err() || used.recv_timeout(HUNG).is_err() {
                hung.push((confined, at_end));
                std::mem::forget((r, sub)); // its close would wait too
                continue;
            }
            until("the close", || far.closes.load(SeqCst) == 1);
            // A confined module's callback may still be at that.
            until("the subscription's end", || {
                sub.as_ref().is_none_or(|sub| sub.carried.sub.worker().is_finished())
            });
            drop(sub);
            r.done();
            assert_eq!(far.closes.load(SeqCst), 1);
        }
    }
    assert!(
        hung.is_empty(),
        "(confined, at the lease's end): the closes wait for each other: {hung:?}"
    );
}

/// (R11) A release waits for an open on its way, and closes that route.
#[test]
fn a_release_waits_for_an_open() {
    let mut r = Remote::new(false, ENROLLED);
    let far = r.far;
    let (gate_tx, gate) = channel::<()>();
    let (gate, (began_tx, began)) = (Mutex::new(gate), channel());
    far.on(move |what| {
        if what == "establish_route" {
            began_tx.send(()).unwrap();
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        }
    });
    let user = r.lease.clone();
    let user = on_a_thread(move || code(read(&user)));
    got(&began);
    let binding = r.binding.take().unwrap();
    let released = on_a_thread(move || binding.release());
    until("the release", || r.lease.core().lock().is_dead());
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(far.releases.load(SeqCst), 0);
    drop(gate_tx);
    got(&released);
    assert_eq!(got(&user), ErrorCode::NotReady);
    assert_eq!(far.log(), ["close 1", "lease NotReady", "binding"]);
    far.off();
    r.done();
}

/// (R6, R11) [G1417] The release has ended the lease, which holds its handle still, for a renewal that runs. A use then
/// tries no refused resubscription, although the pause is over.
#[test]
fn a_lease_that_is_over_tries_no_resubscription() {
    let mut r = Remote::new(false, ENROLLED).open();
    let far = r.far;
    far.answer_subscribe(Some(ErrorCode::NotReady));
    far.handle(0).end(ErrorCode::NotReady);
    r.lease.renew_if_due().unwrap();
    let asked = far.subscribes();
    let (began, gate) = hold(far, "renew_route");
    let user = r.lease.clone();
    let renewed = on_a_thread(move || user.renew_now().is_ok());
    got(&began);
    let binding = r.binding.take().unwrap();
    let released = on_a_thread(move || binding.release());
    until("the release", || r.lease.core().lock().is_dead());
    far.advance(1000);
    assert_eq!(code(r.lease.renew_if_due()), ErrorCode::NotReady);
    assert_eq!((far.subscribes(), far.handle(1).released.load(SeqCst)), (asked, 0));
    drop(gate);
    got(&released);
    got(&renewed);
    far.off();
    r.done();
}

/// (R6, R11) [G1417] Nor does one that the release has not come to yet. It refuses every use from its beginning, and
/// waits here for a renewal in the lease made first, which it ends first.
#[test]
fn a_lease_whose_release_has_begun_tries_no_resubscription() {
    let mut r = Remote::new(false, ENROLLED).open();
    let far = r.far;
    let second = r.set.lease(request()).clock(MockClock(far)).start().unwrap();
    let sub = second.subscribe(|_: Reading| {}, None).unwrap();
    far.answer_subscribe(Some(ErrorCode::NotReady));
    far.handle(1).end(ErrorCode::NotReady);
    second.renew_if_due().unwrap();
    let asked = far.subscribes();
    let (began, gate) = hold(far, "renew_route");
    let user = r.lease.clone();
    let renewed = on_a_thread(move || user.renew_now().is_ok());
    got(&began);
    let binding = r.binding.take().unwrap();
    let released = on_a_thread(move || binding.release());
    until("the release", || second.renew_if_due().is_err());
    far.advance(1000);
    assert_eq!(code(second.renew_if_due()), ErrorCode::NotReady);
    assert_eq!(far.subscribes(), asked);
    assert!(!second.core().lock().is_dead());
    drop(gate);
    got(&released);
    got(&renewed);
    assert_eq!(far.subscribes(), asked);
    far.off();
    drop((sub, second));
    r.done();
}

/// (R11) A `connect_remote` waits for a release that still runs in the background: the other side knows this module by
/// one session at a time.
#[test]
fn a_connect_waits_for_a_release() {
    let mut r = Remote::new(true, ENROLLED).open();
    let far = r.far;
    let (gate_tx, gate) = channel::<()>();
    let gate = Mutex::new(gate);
    far.on(move |what| {
        if what == "release" {
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        }
    });
    let binding = r.binding.take().unwrap();
    r.r.on(move || binding.release());
    let set = Arc::clone(&r.r.set);
    let near = r.r.m;
    let other = Mock::new();
    near.connects_to(other);
    let root = crate::provider::EXPECTED_RC_SCHEMA_ROOT;
    let connected = on_a_thread(move || {
        let binding = set.connect_remote(&[0xA0], root);
        (binding.is_ok(), far.releases.load(SeqCst))
    });
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(near.connects.load(SeqCst), 1);
    drop(gate_tx);
    assert_eq!(got(&connected), (true, 1));
    r.done();
    assert_eq!(other.releases.load(SeqCst), 1);
}

/// (R11, R12) The instance's stop releases what nobody did, and tells nothing.
#[test]
fn a_stop_releases_and_tells_nothing() {
    for confined in [false, true] {
        let r = Remote::new(confined, ENROLLED).open();
        let Remote { r, far, binding, set, lease, sub, .. } = r;
        r.end();
        assert_eq!(far.log(), ["close 1", "release 0", "binding"]);
        drop((binding, set, lease, sub));
        far.clean();
        assert_eq!(far.releases.load(SeqCst), 1);
    }
}

/// (R10, R11) A lease for each thread over one set, until the release.
#[test]
fn a_lease_for_each_thread() {
    for _ in 0..if cfg!(miri) { 1 } else { 5 } {
        let mut r = Remote::new(false, ENROLLED);
        let (served, first_calls) = channel();
        let users: Vec<_> = (0..5)
            .map(|_| {
                let l = r.set.lease(request()).clock(MockClock(r.far)).start().unwrap();
                let served = served.clone();
                on_a_thread(move || {
                    let (sub, _, ends) = listen(&l);
                    // From here on it has its subscription, which the release has to end.
                    read(&l).unwrap();
                    served.send(()).unwrap();
                    loop {
                        if let Err(f) = read(&l) {
                            return (f.code(), ends, sub);
                        }
                    }
                })
            })
            .collect();
        (0..5).for_each(|_| got(&first_calls));
        (1..=10).for_each(|n| r.far.publish(n));
        let binding = r.binding.take().unwrap();
        let released = on_a_thread(move || binding.release());
        let users: Vec<_> = users.iter().map(got).collect();
        got(&released);
        for (code, ends, _sub) in users {
            assert_eq!(code, ErrorCode::NotReady);
            assert_eq!(all(&ends), [ErrorCode::NotReady]);
        }
        let far = r.far;
        r.done();
        assert_eq!(far.closes.load(SeqCst), 5);
    }
}
