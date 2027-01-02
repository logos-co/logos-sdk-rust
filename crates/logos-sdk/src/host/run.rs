//! What the app's object and the bridge's module share, and one run of that module: its routes, and the threads that keep
//! them.

use super::{
    BindingSpec, BindingState, Bridge, Owner, call::Reply, call::Ticket, event::Subscriber,
};
use super::{may_wait, not_ready};
use crate::async_provider::ConfinedServices;
use crate::consumer::RouteSet;
use crate::executor::{Poster, spawn_local};
use crate::failure::{ErrorCode, Failure};
use crate::lease::{LeaseClock, Payload, Replacement, RouteLease, RouteRequest, access_list};
use crate::panic::{self, FailState};
use crate::runtime_control::logos::runtime_control::RouteAccess;
use crate::threads;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::thread::{JoinHandle, ThreadId};
use std::time::{Duration, Instant};

/// Until a route has had its first handle it is asked for sooner than each period: after so long, then twice that.
const FIRST_PAUSE: Duration = Duration::from_millis(100);
/// The longest wait that is taken as a figure: [`Duration::MAX`] would be past the end of a clock.
pub(super) const LONGEST_WAIT: Duration = Duration::from_secs(365 * 24 * 60 * 60);
/// The calls that may be under way.
pub(super) const MOST_CALLS: usize = 1024;
/// Added to the refusal of a route's handle behind the facade.
const FACADE_HINT: &str = "; the listener's address may be missing from the app's rules";

pub(super) type StateFn = Box<dyn FnMut(Bridge, &str, &BindingState) + Send>;

static NEXT_RUN: AtomicU64 = AtomicU64::new(1);

/// What a call is made on.
#[derive(Clone, Copy, Debug)]
pub(super) enum Target {
    Binding(usize),
    Control,
}

/// A call to make.
pub(super) struct Ask {
    pub(super) method: &'static str,
    pub(super) params: Payload,
    pub(super) timeout_ms: Option<u64>,
    /// The response is marked.
    pub(super) marked: bool,
}

// One run of the module ----------------------------------------------------------------------------

/// One route: of a binding's methods, or of its events.
struct Line {
    binding: usize,
    of_events: bool,
    lease: RouteLease,
}

/// From the module's init to its stop.
pub(super) struct Run {
    id: u64,
    poster: Poster,
    pub(super) fail: Arc<FailState>,
    set: RouteSet,
    lines: Vec<Line>,
    subscribers: Vec<Option<Subscriber>>,
    under_way: Arc<AtomicUsize>,
    threads: Mutex<Vec<JoinHandle<()>>>,
    /// Its stop has begun.
    over: AtomicBool,
}

impl Run {
    fn line(&self, binding: usize, of_events: bool) -> Option<&Line> {
        self.lines.iter().find(|l| l.binding == binding && l.of_events == of_events)
    }

    /// What makes the subscriptions of a binding with events, and on which route.
    pub(super) fn subscriber(&self, binding: usize) -> Option<(&Subscriber, &RouteLease)> {
        self.subscribers[binding].as_ref().zip(self.line(binding, true).map(|l| &l.lease))
    }

    /// Nothing that the app asked for begins any more. It waits for nothing.
    fn close_subscribers(&self) {
        self.subscribers.iter().flatten().for_each(Subscriber::close);
    }

    /// Waits for the run's threads.
    fn join(&self) {
        let threads = std::mem::take(&mut *self.threads.lock().unwrap_or_else(|p| p.into_inner()));
        for t in threads {
            let _ = t.join();
        }
        self.subscribers.iter().flatten().for_each(Subscriber::join);
    }
}

/// What is known of a route, under the bridge's lock.
#[derive(Default)]
struct Look {
    /// To be looked at now.
    woken: bool,
    /// The looks that began, and the one that gave what follows.
    begun: u64,
    answered: u64,
    /// It has a handle.
    usable: bool,
    /// It had one once.
    opened: bool,
    failure: Option<Failure>,
}

/// What the app was told of a binding, under the bridge's lock.
#[derive(Default)]
struct Told {
    ready_once: bool,
    failing: Option<ErrorCode>,
    /// Events may have been lost since the last `Ready`.
    lost: bool,
}

/// The run that is the bridge's present one.
struct Current {
    run: Arc<Run>,
    /// Of each of its lines.
    looks: Vec<Look>,
    /// Of each binding.
    told: Vec<Told>,
}

#[derive(Default)]
struct State {
    /// The app's object is gone.
    closed: bool,
    current: Option<Current>,
    /// Of each binding, over every run.
    counts: Vec<u64>,
}

impl State {
    fn of(&mut self, run: u64) -> Option<&mut Current> {
        self.current.as_mut().filter(|c| c.run.id == run)
    }

    /// What there is to tell of `binding`, if its state is another one than before.
    fn news(&mut self, binding: usize) -> Option<BindingState> {
        let c = self.current.as_mut()?;
        let told = &mut c.told[binding];
        let count = &mut self.counts[binding];
        let mut failure = None;
        let mut all_answered = true;
        for (look, _) in c.looks.iter().zip(&c.run.lines).filter(|(_, l)| l.binding == binding) {
            all_answered &= look.answered > 0;
            failure = failure.or(look.failure.as_ref());
        }
        if let Some(f) = failure {
            let news = told.failing.replace(f.code()) != Some(f.code());
            return news.then(|| BindingState::Failing { count: *count, failure: f.clone() });
        }
        if !all_answered {
            return None;
        }
        let first = !std::mem::replace(&mut told.ready_once, true);
        // Before the first one the app has read nothing that could be out of date.
        let lost = std::mem::take(&mut told.lost) && !first;
        *count += u64::from(first);
        let news = first || told.failing.take().is_some() || lost;
        news.then_some(BindingState::Ready { count: *count, events_may_be_missing: lost })
    }
}

// The bridge ---------------------------------------------------------------------------------------

/// Shared by the app's object and the module. Nothing that can wait or that is the app's runs under its lock.
pub(super) struct Shared {
    specs: &'static [BindingSpec],
    period: Duration,
    clock: Option<Arc<dyn LeaseClock>>,
    on_state: Option<Arc<Mutex<StateFn>>>,
    owner: Weak<Owner>,
    teller: Teller,
    state: Mutex<State>,
    /// A look has ended, a route is to be looked at, or the run is another one.
    changed: Condvar,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared").finish_non_exhaustive()
    }
}

fn dropped() -> Failure {
    not_ready("the app has dropped its bridge")
}

fn not_running() -> Failure {
    not_ready("the bridge's module is not running")
}

impl Shared {
    pub(super) fn new(
        specs: &'static [BindingSpec],
        on_state: Option<StateFn>,
        period: Duration,
        clock: Option<Arc<dyn LeaseClock>>,
        owner: Weak<Owner>,
    ) -> Arc<Self> {
        Arc::new(Shared {
            specs,
            period,
            clock,
            on_state: on_state.map(|f| Arc::new(Mutex::new(f))),
            owner,
            teller: Teller::default(),
            state: Mutex::new(State { counts: vec![0; specs.len()], ..State::default() }),
            changed: Condvar::new(),
        })
    }

    pub(super) fn start_teller(&self) -> Result<(), Failure> {
        self.teller.start()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(super) fn spec(&self, binding: usize) -> &'static BindingSpec {
        &self.specs[binding]
    }

    pub(super) fn is_closed(&self) -> bool {
        self.lock().closed
    }

    /// The thread of the app's callbacks, for who may outlive this.
    pub(super) fn teller(&self) -> Teller {
        self.teller.clone()
    }

    /// Runs `job` on the thread of the app's callbacks, after those that wait for it.
    pub(super) fn tell(&self, job: impl FnOnce() + Send + 'static) {
        self.teller.push(Box::new(job));
    }

    /// Waits until the app has heard what there was to tell.
    pub(super) fn flush(&self) {
        self.teller.flush();
    }

    // The app's side -------------------------------------------------------------------------------

    pub(super) fn wait_ready(&self, timeout: Duration) -> Result<(), Failure> {
        may_wait("wait_ready")?;
        let until = Instant::now() + timeout.min(LONGEST_WAIT);
        // The run whose routes were woken for this wait, and the looks that they had begun by then.
        let mut asked = 0;
        let mut before: Vec<u64> = Vec::new();
        let mut g = self.lock();
        loop {
            if g.closed {
                return Err(dropped());
            }
            let over = Instant::now() >= until;
            let answer = match &mut g.current {
                None => not_running(),
                Some(c) => {
                    if c.run.id != asked {
                        asked = c.run.id;
                        before = c.looks.iter().map(|l| l.begun).collect();
                        c.looks.iter_mut().filter(|l| !l.usable).for_each(|l| l.woken = true);
                        self.changed.notify_all();
                    }
                    let missing = || (0..c.looks.len()).filter(|i| !c.looks[*i].usable);
                    // An answer that is older than this wait may be from before the rules were changed.
                    let refused = missing().find(|i| {
                        let l = &c.looks[*i];
                        let code = l.failure.as_ref().map(Failure::code);
                        code == Some(ErrorCode::NotAuthorised) && l.answered > before[*i]
                    });
                    if let Some(i) = refused {
                        return Err(self.why_not(c, i));
                    }
                    let Some(first) = missing().next() else { return Ok(()) };
                    // One with an answer says more than one without.
                    self.why_not(
                        c,
                        missing().find(|i| c.looks[*i].failure.is_some()).unwrap_or(first),
                    )
                }
            };
            if over {
                return Err(answer);
            }
            let left = until.saturating_duration_since(Instant::now());
            g = self.changed.wait_timeout(g, left).unwrap_or_else(|p| p.into_inner()).0;
        }
    }

    /// The answer of a route without a handle, with its binding's alias.
    fn why_not(&self, c: &Current, line: usize) -> Failure {
        let (look, of) = (&c.looks[line], &c.run.lines[line]);
        let spec = self.spec(of.binding);
        let Some(f) = &look.failure else {
            return not_ready(&format!("{}: no answer yet", spec.alias));
        };
        let said = f.message().filter(|m| !m.is_empty());
        let mut text = match (f.code(), said) {
            (ErrorCode::NotAuthorised, said) => {
                let said = said.map(|m| format!(": {m}")).unwrap_or_default();
                format!("refused, or no decision could be obtained{said}")
            }
            (_, Some(m)) => m.to_owned(),
            (_, None) => "no route yet".to_owned(),
        };
        // The Runtime named a route, and no handle came of it.
        let refused = f.code() == ErrorCode::NotAuthorised && !look.opened;
        if refused && spec.facade && of.lease.route_id().is_some() {
            text.push_str(FACADE_HINT);
        }
        Failure::new(f.code(), format!("{}: {text}", spec.alias))
    }

    pub(super) fn wake(&self) {
        if let Some(c) = &mut self.lock().current {
            c.looks.iter_mut().for_each(|l| l.woken = true);
        }
        self.changed.notify_all();
    }

    /// Makes the call on the module's thread. It waits for nothing, and `reply` hears of a refusal too.
    pub(super) fn call(&self, target: Target, ask: Ask, mut reply: Reply, ticket: Arc<Ticket>) {
        let g = self.lock();
        let refused = match &g.current {
            None if g.closed => dropped(),
            None => not_running(),
            Some(c) => match UnderWay::begin(&c.run.under_way) {
                None => not_ready("too many calls are under way"),
                Some(one) => {
                    let run = Arc::clone(&c.run);
                    reply.of(&run.fail);
                    // Under the lock: while this is the bridge's run, its thread still takes what is posted, and a stop
                    // comes after it.
                    c.run.poster.post_internal(move || {
                        if ticket.is_over() {
                            return;
                        }
                        // It came beside the stop, and is not sent: as if it had come after it.
                        if run.over.load(Ordering::SeqCst) {
                            return reply.give(Err(not_running()));
                        }
                        let call = run.submit(target, ask);
                        spawn_local(super::call::running(call, ticket, reply, one));
                    });
                    return;
                }
            },
        };
        drop(g);
        reply.give(Err(refused));
    }

    /// The run of the module, or why there is none.
    pub(super) fn run(&self) -> Result<Arc<Run>, Failure> {
        let g = self.lock();
        match &g.current {
            None if g.closed => Err(dropped()),
            None => Err(not_running()),
            Some(c) => Ok(Arc::clone(&c.run)),
        }
    }

    /// The app's object is gone. It waits for nothing: what the run still has goes behind it.
    pub(super) fn end(&self) {
        let run = {
            let mut g = self.lock();
            g.closed = true;
            g.current.take().map(|c| c.run)
        };
        self.changed.notify_all();
        if let Some(run) = run {
            // Its threads close its routes.
            run.close_subscribers();
        }
        self.teller.close();
    }

    // The module's side ----------------------------------------------------------------------------

    /// In the module's init: the leases, and the threads that keep them. The routes open behind it.
    pub(super) fn begin(
        self: &Arc<Self>,
        services: &ConfinedServices,
    ) -> Result<Arc<Run>, Failure> {
        let id = NEXT_RUN.fetch_add(1, Ordering::Relaxed);
        let set = RouteSet::new_for_host(services)?;
        let mut lines = Vec::new();
        for (binding, spec) in self.specs.iter().enumerate() {
            for (of_events, roots) in [(false, spec.methods), (true, spec.events)] {
                if !roots.is_empty() {
                    let lease = self.lease(&set, spec, of_events, (id, binding))?;
                    lines.push(Line { binding, of_events, lease });
                }
            }
        }
        let subscriber = |spec: &BindingSpec| (!spec.events.is_empty()).then(Subscriber::default);
        let run = Arc::new(Run {
            id,
            poster: services.poster(),
            fail: Arc::clone(services.fail_state()),
            set,
            lines,
            subscribers: self.specs.iter().map(subscriber).collect(),
            under_way: Arc::default(),
            threads: Mutex::default(),
            over: AtomicBool::new(false),
        });
        {
            let mut g = self.lock();
            if g.closed {
                return Err(dropped());
            }
            if g.current.is_some() {
                return Err(not_ready("the bridge's module is running already"));
            }
            g.current = Some(Current {
                looks: run.lines.iter().map(|_| Look::default()).collect(),
                told: self.specs.iter().map(|_| Told::default()).collect(),
                run: Arc::clone(&run),
            });
        }
        for line in 0..run.lines.len() {
            let (me, its_run) = (Arc::clone(self), Arc::clone(&run));
            let started = threads::start(format!("lcn-route-{line}"), move || {
                panic::guard_thread();
                me.keep(&its_run, line);
            });
            match started {
                Ok(t) => run.threads.lock().unwrap_or_else(|p| p.into_inner()).push(t),
                Err(f) => {
                    self.finish(&run);
                    return Err(f);
                }
            }
        }
        Ok(run)
    }

    /// [DECISIONS G1532] One half of a binding's access, and nothing of the other: an empty list permits nothing [SPEC
    /// RUNTIME l.3157].
    fn lease(
        self: &Arc<Self>,
        set: &RouteSet,
        spec: &'static BindingSpec,
        of_events: bool,
        (run, binding): (u64, usize),
    ) -> Result<RouteLease, Failure> {
        let list = |roots: &[[u8; 32]], ours: bool| {
            Some(access_list(roots.iter().filter(|_| ours).copied()))
        };
        let access = RouteAccess {
            methods: list(spec.methods, !of_events),
            publish_events: list(spec.events, of_events),
            subscribe_events: list(spec.events, of_events),
        };
        let mut lease = set.lease(RouteRequest::new(spec.contract, spec.schema).access(access));
        if let Some(clock) = &self.clock {
            lease = lease.clock(Arc::clone(clock));
        }
        let me = Arc::downgrade(self);
        lease
            .on_replaced(move |r| {
                if let Some(me) = me.upgrade() {
                    me.replaced(run, binding, of_events, r);
                }
            })
            .start()
    }

    /// At the module's stop, on its thread. When it returns nothing of the run is on any other thread, and every event
    /// handler has returned. A call that is under way has its answer, or gets it as the module's tasks are dropped.
    pub(super) fn finish(&self, run: &Arc<Run>) {
        run.over.store(true, Ordering::SeqCst);
        {
            let mut g = self.lock();
            if g.of(run.id).is_some() {
                g.current = None;
            }
        }
        self.changed.notify_all();
        run.close_subscribers();
        // First: it ends what a thread waits for in a lease.
        run.set.close();
        run.join();
    }

    // A route's thread -----------------------------------------------------------------------------

    /// A lease has a new handle. It runs on the thread of whichever use found it: it only notes.
    fn replaced(&self, run: u64, binding: usize, of_events: bool, r: &Replacement) {
        // [ROUTE-LEASE R4, R6] Where the old handle still lived, the lease subscribed on the new one first. Where it had
        // ended, what was published in between is lost, on a renewed route as well as on a new one.
        let lost = of_events && (r.reopened || r.old.ended().is_some());
        if let Some(c) = self.lock().of(run) {
            c.told[binding].lost |= lost;
            let its = |l: &Line| l.binding == binding && l.of_events == of_events;
            let line = c.run.lines.iter().position(its);
            line.into_iter().for_each(|i| c.looks[i].woken = true);
        }
        self.changed.notify_all();
    }

    fn keep(&self, run: &Arc<Run>, line: usize) {
        let mut pause = self.period.min(FIRST_PAUSE);
        loop {
            if panic::catch(|| self.look(run, line)).is_err() {
                panic::log_line("a panic in the bridge's look at a route: it looks again");
            }
            let mut g = self.lock();
            if g.of(run.id).is_some_and(|c| c.looks[line].opened) {
                pause = self.period;
            }
            let waits = |g: &mut State| g.of(run.id).is_some_and(|c| !c.looks[line].woken);
            let waited = self.changed.wait_timeout_while(g, pause, waits);
            g = waited.unwrap_or_else(|p| p.into_inner()).0;
            if g.of(run.id).is_none() {
                break;
            }
            pause = self.period.min(2 * pause);
        }
        // The app's object may have gone before the module. Then nobody else closes the routes.
        run.set.close();
    }

    /// Asks the lease once, and tells the app when the binding's state is another one than before.
    fn look(&self, run: &Arc<Run>, line: usize) {
        let number = {
            let mut g = self.lock();
            let Some(c) = g.of(run.id) else { return };
            let l = &mut c.looks[line];
            l.woken = false;
            l.begun += 1;
            l.begun
        };
        let Line { binding, lease, .. } = &run.lines[line];
        let failed = run.fail.is_failed();
        let failure = if failed {
            Some(Failure::module(panic::FAILED_MESSAGE))
        } else {
            lease.renew_if_due().err().or_else(|| lease.renewal_failure())
        };
        let usable = failure.is_none() || (!failed && lease.left().is_some());
        {
            let mut g = self.lock();
            // After a stop the failure is the stop's.
            let Some(c) = g.of(run.id) else { return };
            let l = &mut c.looks[line];
            l.answered = number;
            l.usable = usable;
            l.opened |= failure.is_none();
            l.failure = failure;
            let news = g.news(*binding);
            // Under the lock, for the order.
            news.into_iter().for_each(|s| self.tell_state(self.spec(*binding).alias, s));
        }
        self.changed.notify_all();
    }

    fn tell_state(&self, alias: &'static str, state: BindingState) {
        let Some(f) = self.on_state.clone() else { return };
        let owner = self.owner.clone();
        self.tell(move || {
            let Some(owner) = owner.upgrade() else { return };
            let mut f = f.lock().unwrap_or_else(|p| p.into_inner());
            f(Bridge { owner }, alias, &state);
        });
    }
}

#[cfg(test)]
impl Shared {
    /// Until the route was looked at once more, from the beginning to the end.
    pub(super) fn looked(&self, line: usize) {
        let look = |f: fn(&Look) -> u64| f(&self.lock().current.as_ref().unwrap().looks[line]);
        let before = look(|l| l.begun);
        self.wake();
        let end = Instant::now() + Duration::from_secs(20);
        while look(|l| l.answered) <= before {
            assert!(Instant::now() < end, "a route is not looked at");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Runs `f` on the module's thread, and waits for nothing.
    pub(super) fn on_module(&self, f: impl FnOnce() + Send + 'static) {
        assert!(self.run().unwrap().poster.post_internal(f));
    }

    /// How many calls are under way.
    pub(super) fn calls(&self) -> usize {
        self.run().unwrap().under_way.load(Ordering::SeqCst)
    }

    /// The instance that runs, for whoever wants to know that it goes.
    pub(super) fn instance(&self) -> Weak<FailState> {
        Arc::downgrade(&self.run().unwrap().fail)
    }
}

/// One call under way, until it is dropped.
pub(super) struct UnderWay(Arc<AtomicUsize>);

impl UnderWay {
    /// Under the bridge's lock.
    fn begin(all: &Arc<AtomicUsize>) -> Option<Self> {
        if all.load(Ordering::SeqCst) >= MOST_CALLS {
            return None;
        }
        all.fetch_add(1, Ordering::SeqCst);
        Some(UnderWay(Arc::clone(all)))
    }
}

impl Drop for UnderWay {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Run {
    /// On the module's thread.
    fn submit(&self, target: Target, ask: Ask) -> super::call::Submitted {
        let Ask { method, params, timeout_ms, marked } = ask;
        let decode = super::call::copy_of(marked);
        match target {
            Target::Control => {
                self.set.call_rc_encoded(method, &params.bytes, timeout_ms, marked, decode)
            }
            Target::Binding(i) => match self.line(i, false) {
                Some(l) => l.lease.call_encoded(method, params, timeout_ms, marked, decode),
                None => super::call::Submitted::immediate_err(Failure::module("no such binding")),
            },
        }
    }
}

// The thread of the app's callbacks ----------------------------------------------------------------

type Job = Box<dyn FnOnce() + Send>;

/// The thread that runs the app's callbacks, in the order that they were asked for. It waits for nothing but them.
#[derive(Clone, Default)]
pub(super) struct Teller(Arc<(Mutex<Jobs>, Condvar)>);

#[derive(Default)]
struct Jobs {
    waiting: VecDeque<Job>,
    /// How many were taken on, and how many have run.
    asked: u64,
    done: u64,
    thread: Option<ThreadId>,
    /// The thread ends once nothing waits.
    closed: bool,
}

impl Teller {
    fn lock(&self) -> MutexGuard<'_, Jobs> {
        self.0.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn start(&self) -> Result<(), Failure> {
        self.start_locked(&mut self.lock())
    }

    fn start_locked(&self, g: &mut Jobs) -> Result<(), Failure> {
        if g.thread.is_none() {
            let me = self.clone();
            let thread = threads::start("lcn-app-calls".into(), move || me.run())?;
            g.thread = Some(thread.thread().id());
        }
        Ok(())
    }

    /// After a close a thread comes back for it.
    pub(super) fn push(&self, job: Job) {
        let mut g = self.lock();
        g.waiting.push_back(job);
        g.asked += 1;
        if let Err(f) = self.start_locked(&mut g) {
            panic::log_line(&format!("a callback of the app waits: {f:?}"));
        }
        drop(g);
        self.0.1.notify_all();
    }

    fn close(&self) {
        self.lock().closed = true;
        self.0.1.notify_all();
    }

    /// Waits for the callbacks that were asked for by now.
    fn flush(&self) {
        let g = self.lock();
        let asked = g.asked;
        if g.thread != Some(std::thread::current().id()) {
            let waits = |g: &mut Jobs| g.done < asked && g.thread.is_some();
            drop(self.0.1.wait_while(g, waits));
        }
    }

    fn run(&self) {
        panic::guard_thread();
        let _mark = super::no_wait_thread();
        let mut g = self.lock();
        loop {
            if let Some(job) = g.waiting.pop_front() {
                drop(g);
                // The hook has told where. One that is an instance's failure was caught before.
                let _ = panic::catch(job);
                g = self.lock();
                g.done += 1;
                self.0.1.notify_all();
            } else if g.closed {
                g.thread = None;
                self.0.1.notify_all();
                return;
            } else {
                g = self.0.1.wait(g).unwrap_or_else(|p| p.into_inner());
            }
        }
    }
}
