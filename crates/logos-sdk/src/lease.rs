//! A lease on one route [IMPL] (`logos-sdk-common` docs/ROUTE-LEASE.md): it renews the route ahead of its end, opens a
//! new one after it, moves the subscriptions that were made through it, and makes a refused call once more.
//!
//! **One replacement at a time** [ROUTE-LEASE R2; G348]: a renewal, the open that may follow it, and the new handle. A
//! use that may block makes it on its own thread. Any other use begins it in the background: prepared Runtime Control
//! calls go on from answer to answer, and a thread of the lease's makes the handle, for `materialize_route` has no
//! asynchronous form [G1404].
//!
//! **What may not happen where a use runs** waits in the lease's state until a thread that may do it comes by: a
//! thread of the lease's, the next use, a close, or the instance's destroy. That is the release of a handle, a
//! `close_route`, and whatever the consumer is told.
//!
//! **The lock** of the state is held for no call to the Runtime and for none of the author's code, a waker's or a
//! clock's included. The locks of a handle, of a subscription and of a remote binding are taken under it, never the
//! other way round.

use crate::common::logos::SchemaCommitment;
use crate::consumer::{
    AsyncCall, Callee, OnDone, PreparedCall, RawCallResult, Route, RouteSet, SetCore, SubShared,
    Submitted, SubscriptionEndCallback, decode_as, decode_checked_response, decode_sensitive,
    deliver_typed, encode_checked_request, fresh_request_key, may_not_block, may_wait_here,
};
use crate::executor::is_on_any_module_thread;
use crate::failure::{ErrorCode, Failure};
use crate::lease_term::{
    Do, NO_END, Plan, RenewalContext, Step, Term, Time, read_open, read_renewal,
};
use crate::panic;
use crate::provider::Event;
use crate::report::Hold;
use crate::runtime_control::logos::runtime::{ModuleProviderAddress, RouteId};
use crate::runtime_control::logos::runtime_control::{
    CloseRouteRequest, EstablishRouteRequest, EstablishRouteResponse,
    ProviderRequirementCardinality, RenewRouteRequest, RenewRouteResponse, RouteAccess,
};
use crate::service::Marks;
use crate::typed::{BoundedText, Typed};
use crate::wipe::{Sensitive, Wipe};
use std::collections::VecDeque;
use std::ffi::CStr;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::task::{Context, Poll, Waker, ready};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub use crate::lease_term::retry_is_safe;

/// [ROUTE-LEASE R5; IMPL] How many replaced handles that have not ended a lease keeps.
const RETIRED_KEPT: usize = 4;
/// [ROUTE-LEASE R6; G1417, IMPL] The pause before refused resubscriptions are tried again, in milliseconds. It doubles
/// for each try that left one refused, up to the second figure.
const CARRY_PAUSE: u64 = 1_000;
const CARRY_PAUSE_MAX: u64 = 30_000;
/// [The same] A subscription to which nothing comes any more ends at so many refusals in a row, and so long after the
/// first of them.
const CARRY_REFUSALS: u32 = 5;
const CARRY_END: u64 = 15_000;

static NEXT_LEASE_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// The leases whose replacement callback this thread is inside.
    static HOOKS: Marks = const { Marks::new() };
    /// The leases that this thread is inside any callback of.
    static CALLBACKS: Marks = const { Marks::new() };
}

/// Whether this thread is inside a lease's callback.
pub(crate) fn in_callback() -> bool {
    CALLBACKS.with(Marks::any)
}

struct InCallback {
    id: u64,
    hook: bool,
}

impl InCallback {
    fn enter(id: u64, hook: bool) -> Self {
        CALLBACKS.with(|c| c.enter(id));
        if hook {
            HOOKS.with(|c| c.enter(id));
        }
        InCallback { id, hook }
    }
}

impl Drop for InCallback {
    fn drop(&mut self) {
        CALLBACKS.with(|c| c.leave(self.id));
        if self.hook {
            HOOKS.with(|c| c.leave(self.id));
        }
    }
}

// What a lease is made from ------------------------------------------------------------------------

/// What [`RouteSet::open`] and [`RouteSet::lease`] ask the Runtime for: a route to a provider of one contract.
#[derive(Clone, Debug)]
pub struct RouteRequest {
    pub(crate) root: [u8; 32],
    pub(crate) schema: Vec<u8>,
    provider: Option<ModuleProviderAddress>,
    access: RouteAccess,
    cardinality: ProviderRequirementCardinality,
    request_key: Option<String>,
}

impl RouteRequest {
    /// For one route to the contract with the root `root`, whose schema response is `schema`, with access to all of it.
    pub fn new(root: [u8; 32], schema: impl Into<Vec<u8>>) -> Self {
        RouteRequest {
            root,
            schema: schema.into(),
            provider: None,
            access: RouteAccess { methods: None, publish_events: None, subscribe_events: None },
            cardinality: ProviderRequirementCardinality::Single,
            request_key: None,
        }
    }

    /// To this provider only.
    pub fn provider(mut self, provider: ModuleProviderAddress) -> Self {
        self.provider = Some(provider);
        self
    }

    /// With no more access than this.
    pub fn access(mut self, access: RouteAccess) -> Self {
        self.access = access;
        self
    }

    /// How many providers it asks for. A lease is always one route.
    pub fn cardinality(mut self, cardinality: ProviderRequirementCardinality) -> Self {
        self.cardinality = cardinality;
        self
    }

    /// The request's key, 1 to 128 bytes, instead of a fresh one [SPEC RUNTIME l.3318-3330]. A lease uses it for its
    /// first open only.
    pub fn request_key(mut self, key: impl Into<String>) -> Self {
        self.request_key = Some(key.into());
        self
    }

    pub(crate) fn key(&self) -> Result<Option<BoundedText<1, 128>>, Failure> {
        let key = self.request_key.clone().map(BoundedText::new).transpose();
        key.map_err(|_| invalid("the request key is not 1 to 128 bytes of text"))
    }

    pub(crate) fn establish(&self, request_key: BoundedText<1, 128>) -> EstablishRouteRequest {
        EstablishRouteRequest {
            access: self.access.clone(),
            cardinality: self.cardinality.clone(),
            contract: SchemaCommitment { schema_root: self.root },
            provider: self.provider.clone(),
            request_key,
        }
    }
}

/// [SPEC RUNTIME l.3152-3153] One list of a [`RouteAccess`], from the roots that a generated client has as
/// `METHOD_ROOT_<METHOD>` and `EVENT_ROOT_<EVENT>`: in ascending order and without duplicates, as the
/// Runtime takes it. An empty list permits nothing; a list left out (`None`) permits all of its kind.
pub fn access_list(roots: impl IntoIterator<Item = [u8; 32]>) -> Vec<[u8; 32]> {
    let mut list: Vec<[u8; 32]> = roots.into_iter().collect();
    list.sort_unstable();
    list.dedup();
    list
}

fn invalid(message: &str) -> Failure {
    Failure::new(ErrorCode::InvalidParams, message)
}

/// [ROUTE-LEASE R3; G1401] The two clocks of a lease, for tests. Without one it uses the system's.
pub trait LeaseClock: Send + Sync {
    /// Unix time in milliseconds.
    fn wall_ms(&self) -> u64;

    /// The time since any fixed moment, which never goes back. A clock that has none follows its wall clock.
    fn monotonic(&self) -> Duration {
        Duration::from_millis(self.wall_ms())
    }
}

/// A clock that its test keeps too.
impl<C: LeaseClock + ?Sized> LeaseClock for Arc<C> {
    fn wall_ms(&self) -> u64 {
        (**self).wall_ms()
    }

    fn monotonic(&self) -> Duration {
        (**self).monotonic()
    }
}

struct SystemClock(Instant);

impl LeaseClock for SystemClock {
    fn wall_ms(&self) -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, whole_ms)
    }

    fn monotonic(&self) -> Duration {
        self.0.elapsed()
    }
}

fn whole_ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// A time that a call needs, not less than it is.
fn needed_ms(d: Duration) -> u64 {
    u64::try_from(d.as_nanos().div_ceil(1_000_000)).unwrap_or(u64::MAX)
}

/// A lease's new handle, for [`LeaseBuilder::on_replaced`].
#[derive(Clone, Debug)]
pub struct Replacement {
    /// The handle before it, which stays until its own end or the lease's.
    pub old: Route,
    /// The new handle.
    pub new: Route,
    /// Whether it is on a new route: the old one had ended.
    pub reopened: bool,
}

type ReplacedCallback = dyn Fn(&Replacement) + Send + Sync + 'static;
type LeaseEndCallback = Box<dyn FnOnce(ErrorCode) + Send + 'static>;

/// A lease that is not started yet, from [`RouteSet::lease`].
pub struct LeaseBuilder<'a> {
    set: &'a RouteSet,
    request: RouteRequest,
    clock: Option<Box<dyn LeaseClock>>,
    on_replaced: Option<Arc<ReplacedCallback>>,
    on_end: Option<LeaseEndCallback>,
}

impl std::fmt::Debug for LeaseBuilder<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LeaseBuilder").field("request", &self.request).finish()
    }
}

impl RouteSet {
    /// [ROUTE-LEASE R1] A lease on one route, as `request` asks for it. The set holds it from its
    /// [`start`](LeaseBuilder::start) on, and closes it with itself.
    pub fn lease(&self, request: RouteRequest) -> LeaseBuilder<'_> {
        LeaseBuilder { set: self, request, clock: None, on_replaced: None, on_end: None }
    }
}

impl LeaseBuilder<'_> {
    /// [ROUTE-LEASE R6] `callback` runs once for each new handle, after the lease has moved its own subscriptions:
    /// subscribe on `new` what was made on `old`, then unsubscribe it there. A use of the lease in it gets `new` and
    /// renews nothing. It may close the lease, and the set.
    ///
    /// It runs on a confined module's thread. In any other module it runs on the thread of the use that made the
    /// replacement, or on one of the lease's.
    pub fn on_replaced(mut self, callback: impl Fn(&Replacement) + Send + Sync + 'static) -> Self {
        self.on_replaced = Some(Arc::new(callback));
        self
    }

    /// [ROUTE-LEASE R11] `callback` runs once when the lease is over with its remote binding: `NOT_AUTHORISED` when
    /// the admission ended, `NOT_READY` when the binding was released. Every later use answers that code. It runs
    /// where [`on_replaced`](Self::on_replaced) does, and may close the lease and the set. A lease that was closed
    /// does not run it.
    pub fn on_end(mut self, callback: impl FnOnce(ErrorCode) + Send + 'static) -> Self {
        self.on_end = Some(Box::new(callback));
        self
    }

    /// With these clocks, for a test.
    pub fn clock(mut self, clock: impl LeaseClock + 'static) -> Self {
        self.clock = Some(Box::new(clock));
        self
    }

    /// Starts the lease. It asks the Runtime nothing yet: the first use opens the route.
    pub fn start(self) -> Result<RouteLease, Failure> {
        let set = self.set.core();
        if self.request.schema.is_empty() {
            return Err(invalid("an empty schema"));
        }
        if self.request.cardinality != ProviderRequirementCardinality::Single {
            return Err(invalid("a route lease is one route: its cardinality is single"));
        }
        let first_key = self.request.key()?;
        let core = LeaseCore {
            id: NEXT_LEASE_ID.fetch_add(1, Ordering::Relaxed),
            set: Arc::clone(set),
            request: self.request,
            clock: self.clock.unwrap_or_else(|| Box::new(SystemClock(Instant::now()))),
            state: Mutex::default(),
            changed: Condvar::new(),
        };
        *core.lock() = State {
            first_key,
            admitted: set.is_admitted(),
            on_replaced: self.on_replaced,
            on_end: self.on_end,
            ..State::default()
        };
        let core = Arc::new(core);
        set.add_lease(Arc::clone(&core))?;
        Ok(RouteLease { handle: Arc::new(LeaseHandle(core)) })
    }
}

// What it holds ------------------------------------------------------------------------------------

/// What a use asks of the lease.
#[derive(Clone, Copy, Debug)]
struct Need {
    kind: NeedKind,
    /// The least the handle must have left, in milliseconds. 0: any time.
    ms: u64,
    /// The handle that refused the use's call.
    refused: Option<u64>,
    /// It refused because the call was made in a handler of its route.
    in_handler: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NeedKind {
    /// A handle for a call.
    Handle,
    /// A renewal, if one is due.
    Due,
    /// A renewal.
    Now,
}

impl Need {
    fn of(kind: NeedKind) -> Self {
        Need { kind, ms: 0, refused: None, in_handler: false }
    }

    fn handle(ms: u64) -> Self {
        Need { ms, ..Need::of(NeedKind::Handle) }
    }

    /// Another handle than `route`, which has just refused a call of this thread's [ROUTE-LEASE R7].
    fn instead(ms: u64, route: &Route, in_handler: bool) -> Self {
        Need { refused: Some(route.id()), in_handler, ..Need::handle(ms) }
    }
}

/// A handle for one use, which the lease does not release before this is dropped.
struct Held {
    route: Route,
    _hold: Hold,
}

impl Held {
    fn new(route: &Route) -> Self {
        Held { route: route.clone(), _hold: route.hold() }
    }
}

/// One replacement, from its beginning to its [`settle`](LeaseCore::settle).
struct Job {
    serial: u64,
    /// It opens a route. Else it renews the one there is.
    reopen: bool,
    /// When it began there was no handle, or its end was reported, or it had refused the call.
    gone: bool,
    /// It had, and only because the call was made in a handler of its route.
    in_handler: bool,
    /// [`RouteLease::renew_now`], with a live handle.
    on_demand: bool,
    start: Time,
    /// The Runtime Control call in flight, in the background form.
    call: Option<PreparedCall>,
    /// What a thread of the lease's makes the handle from.
    plan: Option<Plan>,
}

/// One thing that the consumer has still to hear.
enum Tell {
    Replaced(Replacement),
    /// The subscriptions that are not on this handle yet move there.
    Moved(Route),
    /// The lease is over.
    Over(ErrorCode),
}

/// A subscription that the lease carries [ROUTE-LEASE R6].
struct Carried {
    event: &'static CStr,
    sub: Arc<SubShared>,
    /// The last handle that it was, or could not be, moved to.
    tried: AtomicU64,
    /// How often in a row it was refused, and when for the first time, on the monotonic clock.
    refused: AtomicU32,
    refused_at: AtomicU64,
}

/// When the lease tries again what is not on its handle, on the monotonic clock, and the pause after that.
#[derive(Clone, Copy)]
struct CarryAgain {
    at: u64,
    pause: u64,
}

/// What the last replacement came to.
#[derive(Default)]
struct Last {
    renewed: bool,
    failure: Option<Failure>,
}

#[derive(Default)]
struct State {
    closed: bool,
    /// [ROUTE-LEASE R11] It ended with its remote binding, and what every use answers since.
    over: Option<ErrorCode>,

    route: Option<String>,
    /// A renewal was refused and its handle was gone [ROUTE-LEASE R4]: with this.
    refusal: Option<ErrorCode>,
    /// This lease has closed the route.
    route_closed: bool,
    first_key: Option<BoundedText<1, 128>>,
    current: Option<Route>,
    /// `current` is of the route before: the new one's handle could not be made.
    stale: bool,
    /// [ROUTE-LEASE R2] `current` was made after a `not-continued` with a descriptor.
    after_descriptor: bool,
    /// Of the last `continued`.
    revision: Option<u64>,
    /// Its routes are under Open Admission.
    admitted: bool,
    term: Term,

    job: Option<Job>,
    /// The handle that it made. A stop finds it here once the binding's uses have ended.
    fresh: Option<Route>,
    started: u64,
    settled: u64,
    last: Last,

    /// [ROUTE-LEASE R5] The replaced handles, the oldest first.
    retired: Vec<Route>,
    to_release: Vec<Route>,
    to_close: Vec<String>,
    /// The threads that release or close something.
    cleaning: usize,
    /// A thread of the lease's comes to clean.
    cleaner: bool,

    tells: VecDeque<Tell>,
    telling: bool,
    /// A thread of the lease's comes to tell.
    teller: bool,
    /// Callbacks that a confined module's thread has still to run, or runs.
    posted: usize,

    subs: Vec<Arc<Carried>>,
    carry_again: Option<CarryAgain>,
    /// The try that is made now has left one refused.
    carry_refused: bool,
    /// Of the futures that wait for the lease. Each change wakes all of them.
    wakers: Vec<Waker>,
    on_replaced: Option<Arc<ReplacedCallback>>,
    on_end: Option<LeaseEndCallback>,
}

fn over_failure(code: ErrorCode) -> Failure {
    Failure::of_lease(code, "the route lease ended with its remote Runtime Control binding")
}

fn not_ready(why: &str) -> Failure {
    Failure::of_lease(ErrorCode::NotReady, why)
}

impl State {
    fn is_dead(&self) -> bool {
        self.closed || self.over.is_some()
    }

    fn dead_failure(&self) -> Failure {
        self.over.map_or_else(|| not_ready("the route lease is closed"), over_failure)
    }

    /// The handle that a call may use: it is the route's, its end was not reported, and it is not `refused`.
    fn usable(&self, refused: Option<u64>) -> Option<&Route> {
        let current = self.current.as_ref().filter(|_| !self.stale && self.refusal.is_none())?;
        (refused != Some(current.id()) && current.ended().is_none()).then_some(current)
    }

    /// The same if it lives, as far as the lease knows.
    fn live(&self, refused: Option<u64>, t: Time) -> Option<&Route> {
        self.usable(refused).filter(|_| self.term.left(t) > 0)
    }

    /// [ROUTE-LEASE R11; G1403] The lease is over: nothing is asked of the Runtime any more.
    fn end(&mut self, code: ErrorCode) {
        self.over = Some(code);
        self.tells.push_back(Tell::Over(code));
        self.retired.extend(self.current.take());
    }

    fn begin(&mut self, need: &Need, t: Time) {
        self.started += 1;
        self.job = Some(Job {
            serial: self.started,
            reopen: self.route.is_none() || self.refusal.is_some(),
            gone: self.usable(need.refused).is_none(),
            in_handler: need.in_handler && self.usable(None).is_some(),
            on_demand: need.kind == NeedKind::Now && self.live(need.refused, t).is_some(),
            start: t,
            call: None,
            plan: None,
        });
    }

    /// A use whose call the Runtime refused on the current handle waits for a renewal that a call in a handler began:
    /// from now on a refused renewal re-opens [ROUTE-LEASE R4].
    fn join(&mut self, need: &Need) {
        let current = self.current.as_ref().map(Route::id);
        if let Some(job) = &mut self.job {
            if need.refused.is_some() && !need.in_handler && need.refused == current {
                job.in_handler = false;
            }
        }
    }

    /// Whether the replacement that a use waited for left it with nothing but the handle that refused its call.
    /// Another use had begun that one, for another reason.
    fn left_the_refuser(&self, need: &Need) -> bool {
        let current = self.current.as_ref().map(Route::id);
        self.last.failure.is_none() && need.refused.is_some() && need.refused == current
    }

    /// [ROUTE-LEASE R2] For a use that waited for a replacement or made it: the handle, whatever it has left, for no
    /// better one exists. After a failure the handle while it has the time left, else the failure.
    fn after(&self, need: &Need, t: Time) -> Result<Held, Failure> {
        let usable = self.usable(need.refused);
        let Some(failure) = self.last.failure.as_ref() else {
            let held = usable.map(Held::new);
            return held.ok_or_else(|| not_ready("the route lease has no usable handle"));
        };
        let enough = match need.kind {
            NeedKind::Now => self.last.renewed,
            NeedKind::Due => false,
            NeedKind::Handle => self.term.fits(t, need.ms),
        };
        usable.filter(|_| enough).map(Held::new).ok_or_else(|| failure.clone())
    }

    /// The same for a use that did not block [ROUTE-LEASE R8]: never a handle with less than its time left.
    fn answer(&self, need: &Need, t: Time) -> Result<Held, Failure> {
        let fits = self.live(None, t).is_some() && self.term.fits(t, need.ms);
        if need.kind != NeedKind::Now && self.last.failure.is_none() && !fits {
            return Err(short());
        }
        self.after(need, t)
    }

    /// [ROUTE-LEASE R5] Lets go of the replaced handles that have ended and are idle and, past [`RETIRED_KEPT`] that
    /// have not ended, of the oldest idle ones. A call in flight is never cancelled by it. Not before the consumer has
    /// heard of the replacement: what it has on the old handle is still to be moved.
    fn sweep(&mut self) {
        if !self.tells.is_empty() || self.telling || self.posted > 0 {
            return;
        }
        let mut living = self.retired.iter().filter(|h| h.ended().is_none()).count();
        for h in std::mem::take(&mut self.retired) {
            let ended = h.ended().is_some();
            if h.is_idle() && (ended || living > RETIRED_KEPT) {
                living -= usize::from(!ended);
                self.to_release.push(h);
            } else {
                self.retired.push(h);
            }
        }
    }

    /// Takes everything that a closed or ended lease has at the Runtime into what is to be cleaned.
    fn drop_all(&mut self) {
        self.to_release.extend(self.fresh.take());
        self.to_release.extend(self.current.take());
        self.to_release.append(&mut self.retired);
        if !self.route_closed {
            self.route_closed = self.route.is_some();
            self.to_close.extend(self.route.clone());
        }
    }

    /// Nothing of a closed lease runs any more, and it has nothing at the Runtime.
    fn is_done(&self) -> bool {
        let clean = self.to_release.is_empty() && self.to_close.is_empty() && self.cleaning == 0;
        self.closed && self.job.is_none() && self.fresh.is_none() && clean
    }

    fn renewal_call(&self, also_open: bool) -> Option<u64> {
        let job = self.job.as_ref().filter(|j| also_open || !j.reopen)?;
        job.call.as_ref().map(PreparedCall::id)
    }
}

fn short() -> Failure {
    not_ready("no handle of the route lease has the time left")
}

/// What the lease has in common with its set, its threads and its uses.
pub(crate) struct LeaseCore {
    id: u64,
    set: Arc<SetCore>,
    request: RouteRequest,
    clock: Box<dyn LeaseClock>,
    state: Mutex<State>,
    /// A replacement was settled, or something else that a thread waits for.
    changed: Condvar,
}

/// Who comes to clean.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    /// A use, whose caller may hold a lock that a handler takes. It leaves a closed lease's to the close.
    Use,
    /// The end of a replacement, in a use as well.
    Settled,
    /// A close, or a thread of the lease's.
    End,
}

impl LeaseCore {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn wait_while(&self, goes_on: impl FnMut(&mut State) -> bool) -> MutexGuard<'_, State> {
        self.changed.wait_while(self.lock(), goes_on).unwrap_or_else(|p| p.into_inner())
    }

    /// Never under the lock: the clock may be the author's.
    fn now(&self) -> Time {
        let read = |clock: &dyn LeaseClock| Time {
            wall: clock.wall_ms(),
            mono: whole_ms(clock.monotonic()),
        };
        let mut t = None;
        self.set.fail().guard_callback("route lease clock", || t = Some(read(&*self.clock)));
        // A failed instance has still to give back what it holds, for which any time does.
        t.unwrap_or_else(|| read(&SystemClock(Instant::now())))
    }

    /// Wakes whatever waits for a change, on a thread or in a future.
    fn notify(&self, mut g: MutexGuard<'_, State>) {
        let wakers = std::mem::take(&mut g.wakers);
        self.changed.notify_all();
        let done = g.is_done() && !g.telling && g.posted == 0;
        drop(g);
        if done {
            self.set.forget_lease(self);
        }
        wakers.into_iter().for_each(|w| self.set.fail().wake(w));
    }

    fn start_helper(self: &Arc<Self>, body: impl FnOnce(&Arc<Self>) + Send + 'static) -> bool {
        let me = Arc::clone(self);
        self.set.fail().bindings.start_helper("lcn-lease", move || body(&me)).is_ok()
    }

    // One replacement --------------------------------------------------------------------------

    /// The job's next Runtime Control call: whether it is an open, and its request. [ROUTE-LEASE R4; G339] The first
    /// open has the caller's key, if it gave one. Everything else has a fresh one [SPEC RUNTIME l.3320-3330].
    fn next_call(&self) -> Result<(bool, Vec<u8>), Failure> {
        let (reopen, key, route) = {
            let mut g = self.lock();
            let reopen = g.job.as_ref().is_some_and(|j| j.reopen);
            (reopen, if reopen { g.first_key.take() } else { None }, g.route.clone())
        };
        let request_key = key.unwrap_or_else(fresh_request_key);
        let bytes = if reopen {
            encode_checked_request(&self.request.establish(request_key), false)?
        } else {
            let route = route_id(&route.unwrap_or_default())?;
            encode_checked_request(&RenewRouteRequest { request_key, route }, false)?
        };
        Ok((reopen, bytes))
    }

    /// Reads the answer to the job's call. After [`Do::Open`] the job is an open.
    fn read(&self, reopen: bool, raw: RawCallResult) -> Plan {
        let t = self.now();
        let mut plan = if reopen {
            let answer = raw.and_then(|b| decode_checked_response(&b, false));
            answer.map_or_else(Plan::failed, |r: EstablishRouteResponse| read_open(&r, t))
        } else {
            let answer = raw.and_then(|b| decode_checked_response(&b, false));
            self.read_renewed(answer, t)
        };
        let g = self.lock();
        if g.is_dead() && plan.what == Do::Make {
            // No handle for a lease that is closed or over. A new route is still to be closed.
            plan.what = Do::Keep;
            plan.failure = Some(g.dead_failure());
        }
        plan
    }

    fn read_renewed(&self, answer: Result<RenewRouteResponse, Failure>, t: Time) -> Plan {
        let mut g = self.lock();
        let g = &mut *g;
        // The handle may have ended since the renewal was asked for.
        let ended = g.usable(None).is_none();
        let Some(job) = &mut g.job else { return Plan::default() };
        let gone = job.gone || ended;
        let failure = match answer {
            Ok(answer) => {
                let at = RenewalContext {
                    gone,
                    after_descriptor: g.after_descriptor,
                    revision: g.revision,
                    start: job.start,
                    now: t,
                };
                let plan = read_renewal(&answer, &at);
                return Plan { route: g.route.clone().unwrap_or_default(), ..plan };
            }
            Err(failure) => failure,
        };
        // [ROUTE-LEASE R4; G1408; SPEC RUNTIME l.2850] A refusal alone does not say that the route ended.
        // [ROUTE-LEASE R7; G1413] Nor does a call that this SDK refused in a handler of the route: that handle lives.
        let (code, asked) = (failure.code(), failure.why_refused_here().is_none());
        let refused = asked && matches!(code, ErrorCode::NotAuthorised | ErrorCode::NotReady);
        let gone = if job.in_handler { ended } else { gone };
        let dead = g.closed || g.over.is_some();
        if refused && !dead && (gone || g.term.left(t) <= 0) {
            g.refusal = Some(code);
            job.reopen = true;
            return Plan { what: Do::Open, ..Plan::default() };
        }
        Plan::failed(failure)
    }

    /// Makes the handle that a plan asks for. It takes as long as a connection takes [SPEC RUNTIME l.741].
    fn make(&self, route: &str) -> Result<(), Failure> {
        let rc = self.set.begin_use()?;
        let made =
            self.set.make_handle(&rc, route, &self.request.root, &self.request.schema, None)?;
        // While the use lasts, so that a stop finds it.
        self.lock().fresh = Some(made);
        Ok(())
    }

    /// The whole of it on this thread.
    fn run(self: &Arc<Self>) {
        loop {
            let plan = match self.next_call() {
                Err(f) => Plan::failed(f),
                Ok((reopen, params)) => {
                    let method = if reopen { "establish_route" } else { "renew_route" };
                    self.read(reopen, self.set.call_rc(method, &params, false))
                }
            };
            if plan.what == Do::Open {
                continue;
            }
            let made = if plan.what == Do::Make { self.make(&plan.route) } else { Ok(()) };
            return self.settle(plan, made, true);
        }
    }

    /// [ROUTE-LEASE R8] The same in the background, up to its next answer, which goes on with it on its own thread.
    fn submit(self: &Arc<Self>) {
        let (reopen, params) = match self.next_call() {
            Ok(call) => call,
            Err(f) => return self.settle(Plan::default(), Err(f), false),
        };
        let me = Arc::clone(self);
        let on_done = OnDone::Own(Box::new(move |raw| me.answered(reopen, raw)));
        let method = if reopen { "establish_route" } else { "renew_route" };
        let calls = self.set.fail().bindings.lease_calls();
        let call = match self.set.prepare_rc(method, &params, None, calls, on_done) {
            Ok(call) => call,
            Err(f) => return self.settle(Plan::failed(f), Ok(()), false),
        };
        let id = call.id();
        if let Some(job) = &mut self.lock().job {
            job.call = Some(call);
        }
        calls.submit_id(id);
    }

    fn answered(self: &Arc<Self>, reopen: bool, raw: RawCallResult) {
        let call = self.lock().job.as_mut().and_then(|job| job.call.take());
        // Without one this is the end of a call that was not prepared, of which `submit` hears.
        let Some(call) = call else { return };
        let plan = self.read(reopen, raw);
        // Not released before this completion has returned.
        drop(call);
        match plan.what {
            Do::Open => self.submit(),
            Do::Keep => self.settle(plan, Ok(()), false),
            Do::Make => {
                if let Some(job) = &mut self.lock().job {
                    job.plan = Some(plan);
                }
                // Never on this thread instead.
                if !self.start_helper(Self::make_planned) {
                    let failure = not_ready("no thread for the route lease's new handle");
                    let plan = self.take_plan();
                    self.settle(plan, Err(failure), false);
                }
            }
        }
    }

    fn take_plan(&self) -> Plan {
        self.lock().job.as_mut().and_then(|job| job.plan.take()).unwrap_or_default()
    }

    fn make_planned(self: &Arc<Self>) {
        let plan = self.take_plan();
        let made = self.make(&plan.route);
        self.settle(plan, made, true);
    }

    /// The end of a replacement, in either form: what it changed, then what there is to tell, then the uses that wait.
    /// `may_try`: as in [`tell`](Self::tell).
    fn settle(self: &Arc<Self>, mut plan: Plan, made: Result<(), Failure>, may_try: bool) {
        let t = self.now();
        if let Err(f) = made {
            plan.failure = Some(f);
        }
        {
            let mut g = self.lock();
            let Some(job) = g.job.take() else { return };
            g.settled = job.serial;
            g.last = Last { renewed: plan.renewed, failure: plan.failure.clone() };
            if g.is_dead() {
                g.last = Last { renewed: false, failure: Some(g.dead_failure()) };
                if plan.reopened {
                    // Nobody else knows this route.
                    g.route = Some(plan.route);
                    g.route_closed = false;
                }
                let fresh = g.fresh.take();
                g.to_release.extend(fresh);
                if g.closed {
                    g.drop_all();
                }
            } else {
                g.apply(plan, &job, t);
            }
            // The blocked uses. The others are woken below.
            self.changed.notify_all();
        }
        // [ROUTE-LEASE R12] First, so that a callback's task is queued before the uses that wait go on.
        self.tell(may_try);
        self.notify(self.lock());
        self.clean(At::Settled);
    }

    // The uses ---------------------------------------------------------------------------------

    /// What every use answers once the lease is over or closed.
    fn refusal(&self, g: &State) -> Option<Failure> {
        if g.is_dead() {
            return Some(g.dead_failure());
        }
        // The binding's release has begun, and will come to this lease.
        self.set.is_released().then(|| over_failure(ErrorCode::NotReady))
    }

    /// [ROUTE-LEASE R6] Inside the replacement callback: the new handle, and no renewal.
    fn in_hook(&self) -> Option<Result<Held, Failure>> {
        HOOKS.with(|c| c.has(self.id)).then(|| {
            let g = self.lock();
            if g.is_dead() {
                return Err(g.dead_failure());
            }
            g.current
                .as_ref()
                .map(Held::new)
                .ok_or_else(|| not_ready("the route lease has no handle"))
        })
    }

    /// A handle for one use. On a confined module's thread it does not wait.
    fn take(self: &Arc<Self>, need: &Need) -> Result<Held, Failure> {
        if let Some(r) = self.in_hook() {
            return r;
        }
        if is_on_any_module_thread() {
            return match self.poll_take(need, &mut 0, None) {
                Poll::Ready(r) => r,
                Poll::Pending => Err(not_ready("the route lease is renewing its route")),
            };
        }
        let r = self.take_blocking(need);
        self.carry_if_due();
        self.tell(true);
        self.clean(At::Use);
        r
    }

    /// [ROUTE-LEASE R2, R4, R7] It may block on a renewal or an open.
    fn take_blocking(self: &Arc<Self>, need: &Need) -> Result<Held, Failure> {
        // The replacement that this use waited for or made.
        let mut waited = 0;
        let mut ran = false;
        loop {
            let t = self.now();
            let mut g = self.lock();
            if let Some(f) = self.refusal(&g) {
                return Err(f);
            }
            if waited != 0 && (ran || !g.left_the_refuser(need)) {
                return g.after(need, t);
            }
            if g.job.is_some() {
                // [G348] Rather than take a handle that may end first.
                g.join(need);
                waited = g.started;
                let waits = |g: &mut State| g.settled < waited && !g.is_dead();
                drop(self.changed.wait_while(g, waits));
                continue;
            }
            if need.kind != NeedKind::Now && g.term.next(t, need.ms) != Step::Renew {
                if let Some(h) = g.live(need.refused, t) {
                    return Ok(Held::new(h));
                }
            }
            g.begin(need, t);
            waited = g.started;
            ran = true;
            drop(g);
            self.run();
        }
    }

    /// [ROUTE-LEASE R8] Without waiting: the current handle while it has the time left, with the replacement begun in
    /// the background when one is due. Pending while the use has to wait for that one, which `waited` then names, and
    /// whose end wakes `waker`.
    fn poll_take(
        self: &Arc<Self>,
        need: &Need,
        waited: &mut u64,
        waker: Option<&Waker>,
    ) -> Poll<Result<Held, Failure>> {
        if let Some(r) = self.in_hook() {
            return Poll::Ready(r);
        }
        let t = self.now();
        let waker = waker.cloned();
        let (r, begins) = {
            let mut g = self.lock();
            let began = g.started;
            let r = self.poll_locked(&mut g, need, waited, t);
            if let (Poll::Pending, Some(w)) = (&r, waker) {
                if !g.wakers.iter().any(|x| x.will_wake(&w)) {
                    g.wakers.push(w);
                }
            }
            (r, g.started != began)
        };
        self.carry_if_due();
        self.tell(false);
        self.clean(At::Use);
        if begins {
            self.submit();
        }
        r
    }

    fn poll_locked(
        &self,
        g: &mut State,
        need: &Need,
        waited: &mut u64,
        t: Time,
    ) -> Poll<Result<Held, Failure>> {
        if let Some(f) = self.refusal(g) {
            return Poll::Ready(Err(f));
        }
        if *waited != 0 {
            if g.settled < *waited {
                return Poll::Pending;
            }
            if !g.left_the_refuser(need) {
                return Poll::Ready(g.answer(need, t));
            }
        }
        let lives = g.live(need.refused, t).is_some();
        let step =
            if lives && need.kind != NeedKind::Now { g.term.next(t, need.ms) } else { Step::Renew };
        if g.job.is_some() {
            g.join(need);
        } else if step == Step::Renew {
            g.begin(need, t);
        }
        let enough = match need.kind {
            NeedKind::Handle => g.term.fits(t, need.ms),
            NeedKind::Due => step != Step::Renew,
            NeedKind::Now => false,
        };
        if let Some(h) = g.live(need.refused, t).filter(|_| enough) {
            return Poll::Ready(Ok(Held::new(h)));
        }
        if g.job.is_some() {
            *waited = g.started;
            return Poll::Pending;
        }
        Poll::Ready(Err(short()))
    }

    // What the consumer is told (R6, R11, R12) -------------------------------------------------

    /// Has the consumer told, on this thread when it may wait or has nothing to wait for, else on one of the lease's.
    ///
    /// [ROUTE-LEASE R6, R8; G1417] A refused resubscription is not tried again here without `may_try`, whoever has queued
    /// that: it may take its time at the binding, and a use in the form that does not block has none to give.
    fn tell(self: &Arc<Self>, may_try: bool) {
        let here = may_wait_here();
        {
            let mut g = self.lock();
            if g.tells.is_empty() || g.telling {
                return;
            }
            // Then a confined module's thread is only given its task.
            let posts = self.set.poster().is_some() && g.subs.iter().all(|s| s.sub.has_ended());
            if !here && !posts {
                if std::mem::replace(&mut g.teller, true) {
                    return;
                }
                drop(g);
                return self.tell_on_helper();
            }
        }
        self.run_tells(false, may_try);
    }

    /// With `teller` set. Without a thread the next use tells it.
    fn tell_on_helper(self: &Arc<Self>) {
        let started = self.start_helper(|me| {
            me.lock().teller = false;
            me.run_tells(true, true);
            me.clean(At::End);
        });
        if !started {
            self.lock().teller = false;
        }
    }

    /// One at a time and in their order. A thread that finds another one at it leaves its own to that one. A close
    /// stops the rest. `may_wait`: for another thread's handler or call. `may_try`: as in [`tell`](Self::tell).
    fn run_tells(self: &Arc<Self>, may_wait: bool, may_try: bool) {
        {
            let mut g = self.lock();
            if g.telling || g.tells.is_empty() {
                return;
            }
            g.telling = true;
        }
        loop {
            let mut g = self.lock();
            let Some(tell) = g.tells.pop_front() else {
                g.telling = false;
                return self.notify(g);
            };
            drop(g);
            if self.tell_one(&tell, may_wait, may_try) {
                continue;
            }
            let mut g = self.lock();
            g.telling = false;
            let hands_on = !g.closed;
            if hands_on {
                g.tells.push_front(tell);
            }
            let hands_on = hands_on && !std::mem::replace(&mut g.teller, true);
            self.notify(g);
            if hands_on {
                self.tell_on_helper();
            }
            return;
        }
    }

    /// One of the lease's subscriptions that `which` asks for. None once the lease was closed.
    fn next_sub(&self, which: impl Fn(&Carried) -> bool) -> Option<Arc<Carried>> {
        self.lock().subs.iter().find(|s| which(s)).cloned()
    }

    /// False when the rest of it needs a thread that may wait.
    fn tell_one(self: &Arc<Self>, tell: &Tell, may_wait: bool, may_try: bool) -> bool {
        if !self.may_call() {
            return true;
        }
        match tell {
            Tell::Moved(to) => return may_try && self.move_subs(to, may_wait),
            Tell::Replaced(what) => {
                if !self.move_subs(&what.new, may_wait) {
                    return false;
                }
                let what = what.clone();
                self.call_back(move |me| me.run_hook(&what));
            }
            Tell::Over(code) => {
                // Each subscription's end handler has returned first, also one that its own end has begun. A close in
                // one of them stops the rest.
                while let Some(s) = self.next_sub(|s| !s.sub.worker().is_finished()) {
                    if !self.may_call() {
                        return true;
                    }
                    if !may_wait && s.sub.is_running() {
                        return false;
                    }
                    s.sub.finish(*code);
                }
                let code = *code;
                self.call_back(move |me| me.run_end(code));
            }
        }
        true
    }

    /// False when the rest needs a thread that may wait.
    fn move_subs(&self, to: &Route, may_wait: bool) -> bool {
        let id = to.id();
        let untried = |s: &Carried| {
            !s.sub.has_ended() && s.tried.load(Ordering::SeqCst) != id && s.sub.route_id() != id
        };
        while let Some(s) = self.next_sub(untried) {
            if !may_wait && s.sub.would_wait(to) {
                return false;
            }
            s.tried.store(id, Ordering::SeqCst);
            let stays = s.sub.carry(s.event, to, || {
                let t = self.now().mono;
                let before = s.refused.fetch_add(1, Ordering::SeqCst);
                if before == 0 {
                    s.refused_at.store(t, Ordering::SeqCst);
                }
                let first = s.refused_at.load(Ordering::SeqCst);
                before + 1 >= CARRY_REFUSALS && t >= first.saturating_add(CARRY_END)
            });
            if stays {
                self.lock().carry_refused = true;
            } else {
                s.refused.store(0, Ordering::SeqCst);
            }
        }
        let behind = self.next_sub(|s| !s.sub.has_ended() && s.sub.route_id() != id).is_some();
        let t = if behind { self.now().mono } else { 0 };
        let mut g = self.lock();
        let pause = g.carry_again.map_or(CARRY_PAUSE, |c| c.pause);
        let grows = std::mem::take(&mut g.carry_refused);
        g.carry_again = behind.then(|| CarryAgain {
            at: t.saturating_add(pause),
            pause: if grows { CARRY_PAUSE_MAX.min(2 * pause) } else { pause },
        });
        true
    }

    /// [ROUTE-LEASE R6; G1417] A use tries again what is not on the current handle, once its pause is over: a renewal
    /// that keeps the handle makes no replacement, so that alone would leave it silent.
    /// Not in a lease that is over, or whose binding's release has begun and will come to it: it holds its handle still
    /// while that waits for a renewal, and refuses the use (R11).
    fn carry_if_due(&self) {
        let Some(due) = self.lock().carry_again else { return };
        if self.now().mono < due.at {
            return;
        }
        let mut g = self.lock();
        let over = g.is_dead() || self.set.is_released();
        let Some(to) = g.usable(None).filter(|_| !over).cloned() else { return };
        // Another use came first.
        let Some(due) = g.carry_again.as_mut().filter(|c| c.at == due.at) else { return };
        due.at = u64::MAX;
        for s in &g.subs {
            s.tried.store(s.sub.route_id(), Ordering::SeqCst);
        }
        g.tells.push_back(Tell::Moved(to));
    }

    /// Runs one of the lease's callbacks: as a task of a confined module's thread, else here.
    fn call_back(self: &Arc<Self>, f: impl FnOnce(&Arc<Self>) + Send + 'static) {
        let Some(poster) = self.set.poster() else {
            return f(self);
        };
        self.lock().posted += 1;
        let posted = Posted(Arc::clone(self));
        // A module thread that has ended drops it.
        poster.post_internal(move || f(&posted.0));
    }

    /// [ROUTE-LEASE R11, R12] No callback begins once the module's own destroy has run, or once its remote binding's
    /// release has silenced it.
    fn may_call(&self) -> bool {
        !self.set.is_silent() && !self.set.fail().bindings.module_gone()
    }

    fn run_hook(&self, what: &Replacement) {
        let hook = {
            let g = self.lock();
            g.on_replaced.clone().filter(|_| !g.closed)
        };
        if let Some(hook) = hook.filter(|_| self.may_call()) {
            let _inside = InCallback::enter(self.id, true);
            self.set.fail().guard_callback("route replacement handler", || hook(what));
        }
    }

    fn run_end(&self, code: ErrorCode) {
        let (hook, on_end) = {
            let mut g = self.lock();
            (g.on_replaced.take(), g.on_end.take())
        };
        panic::drop_quietly(hook);
        if let Some(on_end) = on_end.filter(|_| self.may_call()) {
            let _inside = InCallback::enter(self.id, false);
            self.set.fail().guard_callback("route lease end handler", move || on_end(code));
        }
    }

    // Letting go (R4, R5, R11) -----------------------------------------------------------------

    /// Releases the handles that the lease is done with, then closes the routes. What this thread may not do goes to
    /// one of the lease's.
    fn clean(self: &Arc<Self>, at: At) {
        let here = may_wait_here();
        let (mut handles, mut routes) = (Vec::new(), Vec::new());
        let helps = {
            let mut g = self.lock();
            if at == At::Use && g.closed {
                return;
            }
            g.sweep();
            if here {
                // The release of a handle waits for the handlers that its consumer has on it.
                let waits = |h: &Route| at != At::End && h.has_own_subs();
                (g.to_release, handles) =
                    std::mem::take(&mut g.to_release).into_iter().partition(waits);
                routes = std::mem::take(&mut g.to_close);
            }
            g.cleaning += usize::from(!handles.is_empty() || !routes.is_empty());
            let left = !g.to_release.is_empty() || !g.to_close.is_empty();
            left && !std::mem::replace(&mut g.cleaner, true)
        };
        // Without a thread they wait for the next use, the close, or the instance's destroy.
        if helps && !self.start_helper(Self::clean_on_helper) {
            self.lock().cleaner = false;
        }
        if handles.is_empty() && routes.is_empty() {
            return;
        }
        handles.into_iter().for_each(|h| h.release_unlisted());
        routes.into_iter().for_each(|r| self.close_route(&r));
        let mut g = self.lock();
        g.cleaning -= 1;
        self.notify(g);
    }

    fn clean_on_helper(self: &Arc<Self>) {
        self.lock().cleaner = false;
        self.clean(At::End);
    }

    /// [ROUTE-LEASE R11] Until its route is closed by name, that keeps an admission alive [SPEC RUNTIME l.2997].
    fn close_route(&self, route: &str) {
        let request = route_id(route).map(|route| CloseRouteRequest { reason: None, route });
        if let Ok(params) = request.and_then(|r| encode_checked_request(&r, false)) {
            let _ = self.set.call_rc("close_route", &params, true);
        }
    }

    fn cancel(&self, call: Option<u64>) {
        if let Some(id) = call {
            self.set.fail().bindings.lease_calls().cancel_id(id);
        }
    }

    /// Closes the lease, once, and waits for nothing. What it has at the Runtime is left to [`clean`](Self::clean).
    pub(crate) fn shut(self: &Arc<Self>) {
        let (subs, callbacks, tells, renewal);
        {
            let mut g = self.lock();
            if g.closed {
                return;
            }
            g.closed = true;
            // [ROUTE-LEASE R12] They are the consumer's again, here and now.
            callbacks = (g.on_replaced.take(), g.on_end.take());
            tells = std::mem::take(&mut g.tells);
            subs = std::mem::take(&mut g.subs);
            // An open that was asked for goes on: its answer names the route that is to be closed.
            renewal = g.renewal_call(false);
            g.drop_all();
            self.notify(g);
        }
        for s in &subs {
            s.sub.finish_unheard();
            self.set.releases().keep_worker(s.sub.worker());
        }
        self.cancel(renewal);
        panic::drop_quietly((callbacks, tells, subs));
    }

    fn close(self: &Arc<Self>) {
        self.shut();
        self.clean(At::End);
        // Nothing may have been left to clean.
        self.notify(self.lock());
    }

    /// Whether this thread is inside an operation on one of the lease's handles.
    pub(crate) fn operates_here(&self) -> bool {
        let g = self.lock();
        let mut handles = g.current.iter().chain(&g.retired).chain(&g.to_release).chain(&g.fresh);
        handles.any(Route::in_operation)
    }

    /// The set's close, after [`shut`](Self::shut). Where it may wait it does, for a callback that runs elsewhere too:
    /// whoever closes the set may go on to free what that one uses. It does not wait for a replacement.
    pub(crate) fn end_with_set(self: &Arc<Self>) {
        self.clean(At::End);
        if may_wait_here() {
            drop(self.wait_while(|g| g.cleaning > 0 || g.telling || g.posted > 0));
        }
        self.notify(self.lock());
    }

    /// Destroy's, while the binding may still be used.
    pub(crate) fn stop(self: &Arc<Self>) {
        let call = self.lock().renewal_call(true);
        self.cancel(call);
        self.close();
    }

    /// [ROUTE-LEASE R11] Its remote binding is released where nothing may wait, or the module's own destroy has run: no
    /// callback begins any more.
    pub(crate) fn be_silent(&self) {
        let taken = {
            let mut g = self.lock();
            if !g.closed {
                g.over.get_or_insert(ErrorCode::NotReady);
            }
            let taken = (g.on_replaced.take(), g.on_end.take(), std::mem::take(&mut g.tells));
            // For a release on another thread, which waits until nothing is left to tell.
            self.notify(g);
            taken
        };
        panic::drop_quietly(taken);
    }

    /// [ROUTE-LEASE R11; G1409] Its remote binding is released, on this thread, which may wait. In order: no use begins
    /// and none is left; the route is closed by its name; the handles are released; the consumer is told, if `tells`;
    /// and the lease is closed.
    pub(crate) fn wind_down(self: &Arc<Self>, tells: bool, at_stop: bool) {
        let (tells, call) = {
            let mut g = self.lock();
            let ends = !g.is_dead();
            if ends {
                g.over = Some(ErrorCode::NotReady);
            }
            let call = g.renewal_call(at_stop);
            self.notify(g);
            (tells && ends, call)
        };
        self.cancel(call);
        let (handles, routes) = {
            let mut g = self.wait_while(|g| g.job.is_some());
            g.drop_all();
            g.cleaning += 1;
            (std::mem::take(&mut g.to_release), std::mem::take(&mut g.to_close))
        };
        routes.into_iter().for_each(|r| self.close_route(&r));
        handles.into_iter().for_each(|h| h.release_unlisted());
        {
            let mut g = self.lock();
            g.cleaning -= 1;
            if tells && !g.closed {
                g.tells.push_back(Tell::Over(ErrorCode::NotReady));
            }
            self.notify(g);
        }
        self.run_tells(true, true);
        drop(self.wait_while(|g| g.telling || !g.tells.is_empty() || g.posted > 0));
        self.close();
        drop(self.wait_while(|g| g.cleaning > 0));
    }
}

/// A callback that a confined module's thread has to run. Its end, or its drop where that thread has gone.
struct Posted(Arc<LeaseCore>);

impl Drop for Posted {
    fn drop(&mut self) {
        let mut g = self.0.lock();
        g.posted -= 1;
        self.0.notify(g);
    }
}

impl State {
    /// [ROUTE-LEASE R2, R4] Takes what a replacement gave, in a lease that goes on.
    fn apply(&mut self, plan: Plan, job: &Job, t: Time) {
        let fresh = self.fresh.take();
        let made = fresh.is_some();
        if plan.reopened {
            self.route = Some(plan.route);
            self.route_closed = false;
            self.refusal = None;
            // The route is open: the next use renews it, and tries for a handle again.
            self.stale = !made;
        }
        let failed = plan.failure.as_ref().map(Failure::code);
        let mut gained = false;
        if failed.is_none() {
            self.revision = plan.revision;
            self.after_descriptor = plan.after_descriptor;
            gained = plan.moves && self.term.take(plan.end, t, made);
        }
        if let Some(new) = fresh {
            self.stale = false;
            if let Some(old) = self.current.replace(new.clone()) {
                self.retired.push(old.clone());
                let what = Replacement { old, new, reopened: plan.reopened };
                self.tells.push_back(Tell::Replaced(what));
            }
        }
        // [G1402, G1411] A renewal on demand begins no pause, and only a gain ends one.
        if gained {
            self.term.end_pause();
        } else if !job.on_demand {
            self.term.pause(t, failed.is_some());
        }
        // [ROUTE-LEASE R11; SPEC RUNTIME l.2850, l.3009] An admission that ends closes its sessions. So the renewal and
        // the open were both refused, and the handle has reported its end. The two refusals alone prove nothing.
        let no = Some(ErrorCode::NotAuthorised);
        let both = job.reopen && !plan.renewed && failed == no && self.refusal == no;
        let ended = self.current.as_ref().is_some_and(|h| h.ended().is_some());
        if self.admitted && both && ended {
            self.end(ErrorCode::NotAuthorised);
        }
    }
}

fn route_id(route: &str) -> Result<RouteId, Failure> {
    BoundedText::new(route).map(RouteId).map_err(|_| invalid("invalid route_id"))
}

// The lease ----------------------------------------------------------------------------------------

/// The clones of a [`RouteLease`] and its subscriptions. The last one closes it.
struct LeaseHandle(Arc<LeaseCore>);

impl Drop for LeaseHandle {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// One route's lease [ROUTE-LEASE], from [`RouteSet::lease`]. Its clones share it, on any thread.
///
/// The generated client on it, `Client::new(lease.clone())`, asks it for the handle at each call, makes a refused call
/// once more where [`retry_is_safe`] allows that, and has it carry the subscriptions.
///
/// **On a confined module's thread** nothing here blocks. Use the asynchronous forms there: [`route_for`](Self::route_for)
/// answers `NOT_READY` while a renewal or an open runs in the background, the first open included. A client's blocking
/// calls are refused there, as a route's are, and start nothing.
///
/// Nothing renews from a timer [ROUTE-LEASE R3]. A module that only listens calls
/// [`renew_if_due`](Self::renew_if_due) from a thread or a timer of its own.
///
/// Dropping the last clone, and the last subscription made through it, closes the lease.
#[derive(Clone)]
pub struct RouteLease {
    handle: Arc<LeaseHandle>,
}

impl std::fmt::Debug for RouteLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RouteLease").field("id", &self.core().id).finish()
    }
}

impl RouteLease {
    fn core(&self) -> &Arc<LeaseCore> {
        &self.handle.0
    }

    /// The handle for a call that takes `needs`, or for any call when that is zero. It renews first when a renewal is
    /// due or the handle's end was reported, and opens a new route when a refused renewal finds the handle gone. After
    /// a renewal that failed it answers the current handle while that has the time left.
    ///
    /// Take it for each call anew. One that is kept goes on until its own end, and then refuses its calls.
    pub fn route_for(&self, needs: Duration) -> Result<Route, Failure> {
        self.core().take(&Need::handle(needed_ms(needs))).map(|held| held.route)
    }

    /// [ROUTE-LEASE R8] The same for any thread: a handle once one has the time left, or the failure of the renewal or
    /// the open. It begins when it is polled.
    pub fn route_async(&self, needs: Duration) -> LeaseFuture<Route> {
        LeaseFuture { take: self.later(Need::handle(needed_ms(needs))), give: |held| held.route }
    }

    /// [ROUTE-LEASE R7] Runs `f` on the handle, and once more on another one when `f` failed as [`retry_is_safe`]
    /// says. When there is no other handle the first failure stands.
    ///
    /// A call inside a handler of the lease's own route is refused by the route [SPEC INTERFACE l.1935]. The lease then
    /// takes another handle for the same route: each such call costs a renewal, a handle and a move of the
    /// subscriptions. Better make the call after the handler, with the asynchronous form.
    ///
    /// It takes the handle before it runs `f`, on a confined module's thread too, and so may begin a renewal that is
    /// due.
    pub fn call<T>(
        &self,
        needs: Duration,
        mut f: impl FnMut(&Route) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let ms = needed_ms(needs);
        let held = self.core().take(&Need::handle(ms))?;
        let failure = match f(&held.route) {
            Err(f) if retry_is_safe(&f) => f,
            r => return r,
        };
        let need = Need::instead(ms, &held.route, held.route.in_own_handler());
        // The lease may let go of it now.
        drop(held);
        match self.core().take(&need) {
            Ok(other) if Some(other.route.id()) != need.refused => f(&other.route),
            _ => Err(failure),
        }
    }

    /// [ROUTE-LEASE R6] Renews when a renewal is due, and opens the route again when it had ended. A consumer that only
    /// listens never uses the lease for a call, so it calls this from a loop or a timer, at most half of
    /// `max(validity / 10, 5 s)` apart: once a second is a good default. Act on a failure: nothing else tells a listener
    /// that the lease has nothing for it.
    ///
    /// On a confined module's thread the renewal runs in the background, and only a lease that is closed or over is
    /// refused.
    pub fn renew_if_due(&self) -> Result<(), Failure> {
        match self.core().take(&Need::of(NeedKind::Due)) {
            Err(f) if !is_on_any_module_thread() || self.core().lock().is_dead() => Err(f),
            _ => Ok(()),
        }
    }

    /// [`renew_if_due`](Self::renew_if_due) for any thread, with its answer. It begins when it is polled.
    pub fn renew_if_due_async(&self) -> LeaseFuture<()> {
        LeaseFuture { take: self.later(Need::of(NeedKind::Due)), give: drop }
    }

    /// [ROUTE-LEASE R2; G1411] One renewal although none is due. For a listener whose provider ends an admission that
    /// had no traffic for a while. OK when the Runtime renewed the route and the lease has a handle, also when nothing
    /// was gained. While a renewal runs it takes the answer of that one.
    ///
    /// Refused on a confined module's thread, where it starts nothing: use [`renew_now_async`](Self::renew_now_async).
    pub fn renew_now(&self) -> Result<(), Failure> {
        if is_on_any_module_thread() && self.core().in_hook().is_none() {
            return Err(may_not_block("renewal of a route lease"));
        }
        self.core().take(&Need::of(NeedKind::Now)).map(drop)
    }

    /// [`renew_now`](Self::renew_now) for any thread. It begins when it is polled.
    pub fn renew_now_async(&self) -> LeaseFuture<()> {
        LeaseFuture { take: self.later(Need::of(NeedKind::Now)), give: drop }
    }

    /// [IMPL] The failure of the last renewal or open, until one succeeds. [`renew_if_due`](Self::renew_if_due) alone does
    /// not tell it: in the pause after a failed renewal that answers OK. Of a lease that is closed or over, what every use
    /// of it answers. It asks the Runtime nothing.
    pub fn renewal_failure(&self) -> Option<Failure> {
        let g = self.core().lock();
        self.core().refusal(&g).or_else(|| g.last.failure.clone())
    }

    /// [ROUTE-LEASE R2; G1411] How long the current handle still lives as far as the lease knows: [`Duration::MAX`] when
    /// it has no known end, `None` when there is no live handle. It asks the Runtime nothing.
    pub fn left(&self) -> Option<Duration> {
        let t = self.core().now();
        let g = self.core().lock();
        if g.is_dead() || g.live(None, t).is_none() {
            return None;
        }
        Some(match g.term.left(t) {
            NO_END => Duration::MAX,
            ms => Duration::from_millis(u64::try_from(ms).unwrap_or(0)),
        })
    }

    /// The end that the lease counts to, in Unix milliseconds: the route's `expires_at`, or the earlier end of a remote
    /// session. `None` when it knows none.
    pub fn expires_at(&self) -> Option<u64> {
        self.core().lock().term.limit().map(|end| end.wall)
    }

    /// The Runtime's identifier of the current route. `None` before the first open.
    pub fn route_id(&self) -> Option<String> {
        self.core().lock().route.clone()
    }

    /// [ROUTE-LEASE R6] A subscription that the lease carries. It stays on its handle across each renewal that keeps
    /// the handle, and moves with the lease to each new one, before the replacement callback runs.
    ///
    /// - `on_end` hears the subscription's own end, once: the Runtime's (`NOT_AUTHORISED` when the consumer may no
    ///   longer receive the event), this SDK's (`MODULE_ERROR`), a resubscription that was refused with a contract error,
    ///   or the lease's end. A closed lease ends it without `on_end`. Close the lease in it if you like, and never the
    ///   route set.
    /// - A resubscription refused with `NOT_AUTHORISED`, `NOT_READY` or `TRANSPORT_ERROR` is tried again [G1417]: at the
    ///   next replacement, and at a use of the lease after a pause of 1 s, doubled each time up to 30 s. The old one goes
    ///   on until its handle ends. After that a refusal ends the subscription when it is at least the fifth in a row and
    ///   comes 15 s or more after the first: `on_end` hears its code, with a use each second after about 15 s.
    /// - An event may come twice at a replacement. Nothing is replayed, and a gap is possible when the old session ended
    ///   before the new subscription was made: read the state again where that matters.
    ///
    /// The handlers run one at a time on a thread of the subscription's own, in a confined module too, as those of a
    /// [`Route`]'s subscription do.
    pub fn subscribe<E: Event + 'static>(
        &self,
        on_event: impl Fn(E) + Send + Sync + 'static,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<LeaseSubscription, Failure> {
        let core = self.core();
        let held = core.take(&Need::handle(0))?;
        let deliver = deliver_typed(on_event);
        let sub = held.route.subscribe_carried(E::EVENT_ID, deliver, on_end)?;
        let tried = AtomicU64::new(held.route.id());
        let (refused, refused_at) = Default::default();
        let carried = Arc::new(Carried { event: E::EVENT_ID, sub, tried, refused, refused_at });
        let mut ended = Vec::new();
        let refusal = {
            let mut g = core.lock();
            if g.is_dead() {
                Some(g.dead_failure())
            } else {
                (ended, g.subs) = std::mem::take(&mut g.subs)
                    .into_iter()
                    .partition(|s| s.sub.worker().is_finished());
                g.subs.push(Arc::clone(&carried));
                g.catch_up(held.route.id());
                None
            }
        };
        ended.iter().for_each(|s| s.sub.worker().join());
        drop(held);
        if let Some(f) = refusal {
            carried.sub.finish_unheard();
            core.set.releases().keep_worker(carried.sub.worker());
            return Err(f);
        }
        core.tell(true);
        Ok(LeaseSubscription { lease: self.clone(), carried })
    }

    /// Closes the lease: it releases its handles and closes its route at the Runtime. It opens nothing any more and
    /// calls no callback. Every clone is closed, and the subscriptions end without their `on_end`.
    ///
    /// From anywhere, its own callbacks included. In those, in a handler and on a confined module's thread, what cannot
    /// end at once ends in the background, and [`close_async`](Self::close_async) tells when. A callback that another
    /// thread has begun may still run when this returns, but not when the set's close does.
    pub fn close(&self) {
        self.core().close();
    }

    /// Closes the lease, now. The future ends when nothing of it runs any more and its route was closed at the Runtime.
    pub fn close_async(&self) -> LeaseClosed {
        self.close();
        LeaseClosed(self.clone())
    }

    fn later(&self, need: Need) -> Take {
        Take { lease: self.clone(), need, waited: 0 }
    }
}

impl State {
    /// A subscription is on the handle `on`, which the lease has replaced meanwhile: it moves as it would have then.
    fn catch_up(&mut self, on: u64) {
        let to = self.current.clone().filter(|c| c.id() != on);
        self.tells.extend(to.map(Tell::Moved));
    }
}

/// A use that waits without a thread.
struct Take {
    lease: RouteLease,
    need: Need,
    /// The replacement that it waits for.
    waited: u64,
}

impl Take {
    fn poll(&mut self, waker: Option<&Waker>) -> Poll<Result<Held, Failure>> {
        self.lease.core().poll_take(&self.need, &mut self.waited, waker)
    }
}

/// A use of a [`RouteLease`] on any thread. Dropped, it changes nothing: a renewal that it began goes on.
pub struct LeaseFuture<T> {
    take: Take,
    give: fn(Held) -> T,
}

impl<T> std::fmt::Debug for LeaseFuture<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LeaseFuture").field("lease", &self.take.lease).finish()
    }
}

impl<T> Future for LeaseFuture<T> {
    type Output = Result<T, Failure>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let give = self.give;
        self.take.poll(Some(cx.waker())).map(|r| r.map(give))
    }
}

/// The end of a [`RouteLease::close_async`].
#[derive(Debug)]
pub struct LeaseClosed(RouteLease);

impl Future for LeaseClosed {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let waker = cx.waker().clone();
        let mut g = self.0.core().lock();
        if g.is_done() {
            drop(g);
            return Poll::Ready(());
        }
        if !g.wakers.iter().any(|w| w.will_wake(&waker)) {
            g.wakers.push(waker);
        }
        Poll::Pending
    }
}

/// A subscription that a lease carries, from [`RouteLease::subscribe`]: the same one for as long as the lease does. It
/// keeps the lease open. Dropping it does not end it.
#[derive(Clone)]
pub struct LeaseSubscription {
    lease: RouteLease,
    carried: Arc<Carried>,
}

impl std::fmt::Debug for LeaseSubscription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LeaseSubscription").field("lease", &self.lease).finish()
    }
}

impl LeaseSubscription {
    /// Ends it, and the lease carries it no more. As [`Subscription::unsubscribe`](crate::consumer::Subscription), which
    /// says when it waits for a handler: after an OK no handler of it begins, and after a failure it goes on.
    pub fn unsubscribe(&self) -> Result<(), Failure> {
        let core = self.lease.core();
        let answer = self.carried.sub.unsubscribe();
        let mut g = core.lock();
        if answer.is_ok() {
            let i = g.subs.iter().position(|s| Arc::ptr_eq(s, &self.carried));
            let taken = i.map(|i| g.subs.swap_remove(i));
            drop(g);
            if taken.is_some() {
                // In its own handler nobody has waited for that.
                core.set.releases().keep_worker(self.carried.sub.worker());
            }
        } else {
            // A replacement meanwhile has passed it by.
            let on = self.carried.sub.route_id();
            self.carried.tried.store(on, Ordering::SeqCst);
            g.catch_up(on);
            drop(g);
            core.tell(true);
        }
        answer
    }
}

// The generated client's calls (R7, R9) ------------------------------------------------------------

/// A call's request or answer, encoded. A marked one is wiped at its end.
pub(crate) struct Payload {
    pub(crate) bytes: Vec<u8>,
    pub(crate) marked: bool,
}

/// The marked ones that are not erased yet.
#[cfg(test)]
pub(crate) static MARKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Payload {
    pub(crate) fn new(bytes: Vec<u8>, marked: bool) -> Self {
        #[cfg(test)]
        MARKED.fetch_add(usize::from(marked), Ordering::SeqCst);
        Payload { bytes, marked }
    }

    pub(crate) fn of<Req: Typed>(request: &Req, marked: bool) -> Result<Self, Failure> {
        Ok(Payload::new(encode_checked_request(request, marked)?, marked))
    }
}

impl Drop for Payload {
    fn drop(&mut self) {
        if self.marked {
            self.bytes.wipe();
            #[cfg(test)]
            MARKED.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// An [`AsyncCall`] through a lease: what it needs for its next attempt.
pub(crate) struct LeasedCall {
    take: Take,
    method: String,
    /// For both attempts.
    params: Payload,
    timeout_ms: Option<u64>,
    marked: bool,
    /// The handle of the attempt that runs.
    on: Option<Route>,
    /// The refusal of the first attempt.
    first: Option<Failure>,
    cancelled: AtomicBool,
}

impl LeasedCall {
    /// Takes a handle, and submits the call on it. Without a waker, as the call is made, not in a handler of its route:
    /// polled after that handler it needs no other handle [ROUTE-LEASE R7].
    pub(crate) fn begin(&mut self, waker: Option<&Waker>) -> Poll<Result<Submitted, Failure>> {
        loop {
            if self.cancelled.load(Ordering::SeqCst) {
                return Poll::Ready(Err(Failure::bare(ErrorCode::Cancelled)));
            }
            let held = match ready!(self.take.poll(waker)) {
                Ok(held) if Some(held.route.id()) != self.take.need.refused => held,
                Ok(_) => return Poll::Ready(Err(self.first.take().unwrap_or_else(short))),
                Err(f) => return Poll::Ready(Err(self.first.take().unwrap_or(f))),
            };
            let route = &held.route;
            if waker.is_none() && route.in_own_handler() {
                return Poll::Pending;
            }
            let begun =
                route.submit_async(&self.method, &self.params.bytes, self.timeout_ms, self.marked);
            self.on = Some(route.clone());
            match begun {
                Err(f) if self.try_again(&f, held.route.in_own_handler()) => {}
                begun => return Poll::Ready(begun),
            }
        }
    }

    /// Whether the call that has just failed is made once more. [`begin`](Self::begin) does that.
    pub(crate) fn tries_again(&mut self, failure: &Failure) -> bool {
        self.try_again(failure, false)
    }

    fn try_again(&mut self, failure: &Failure, in_handler: bool) -> bool {
        let first = self.first.is_none() && !self.cancelled.load(Ordering::SeqCst);
        let Some(on) = self.on.take().filter(|_| first && retry_is_safe(failure)) else {
            return false;
        };
        self.first = Some(failure.clone());
        self.take.need = Need::instead(self.take.need.ms, &on, in_handler);
        self.take.waited = 0;
        true
    }

    /// A call that waits for its handle is not made any more.
    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

impl RouteLease {
    fn call_async<Req: Typed, Resp>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
        marked: bool,
        decode: fn(&[u8]) -> Result<Resp, Failure>,
    ) -> AsyncCall<Resp> {
        match Payload::of(request, sensitive_req) {
            Ok(params) => self.call_encoded(method, params, timeout_ms, marked, decode),
            Err(f) => AsyncCall::immediate_err(f),
        }
    }

    /// The same of a request that is encoded already. `marked`: the response is.
    pub(crate) fn call_encoded<Resp>(
        &self,
        method: &str,
        params: Payload,
        timeout_ms: Option<u64>,
        marked: bool,
        decode: fn(&[u8]) -> Result<Resp, Failure>,
    ) -> AsyncCall<Resp> {
        let mut leased = Box::new(LeasedCall {
            take: self.later(Need::handle(timeout_ms.unwrap_or(0))),
            method: method.to_owned(),
            params,
            timeout_ms,
            marked,
            on: None,
            first: None,
            cancelled: AtomicBool::new(false),
        });
        // Now where it can be, as a route's.
        match leased.begin(None) {
            Poll::Ready(Err(f)) => AsyncCall::immediate_err(f),
            Poll::Ready(Ok(begun)) => AsyncCall::begun(Some(begun), Some(leased), decode, marked),
            Poll::Pending => AsyncCall::begun(None, Some(leased), decode, marked),
        }
    }
}

impl crate::consumer::sealed::Sealed for RouteLease {}

/// Each call asks the lease for the handle, and is made once more as [`RouteLease::call`] says. Its deadline is what the
/// handle must have left. An [`AsyncCall`] that has to wait for a handle, or that is made in a handler of the route, goes
/// on when it is polled.
impl Callee for RouteLease {
    type Subscription = LeaseSubscription;

    fn call_typed<Req: Typed, Resp: Typed>(
        &self,
        method: &str,
        request: &Req,
        sensitive_req: bool,
        sensitive_resp: bool,
    ) -> Result<Resp, Failure> {
        // [ROUTE-LEASE R7] Before the lease looks at its end: here it starts nothing.
        if is_on_any_module_thread() {
            return Err(may_not_block("call through a route lease"));
        }
        let params = Payload::of(request, sensitive_req)?;
        let mut answer =
            self.call(Duration::ZERO, |route| route.call_raw(method, &params.bytes))?;
        let decoded = decode_checked_response(&answer, sensitive_resp);
        if sensitive_resp {
            answer.wipe();
        }
        decoded
    }

    fn call_async_typed<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
        sensitive_resp: bool,
    ) -> AsyncCall<Resp> {
        let decode = decode_as::<Resp>(sensitive_resp);
        self.call_async(method, request, timeout_ms, sensitive_req, sensitive_resp, decode)
    }

    fn call_async_sensitive<Req: Typed, Resp: Typed + Wipe + 'static>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
    ) -> AsyncCall<Sensitive<Resp>> {
        let decode = decode_sensitive::<Resp>;
        self.call_async(method, request, timeout_ms, sensitive_req, true, decode)
    }

    /// One call on one handle, which is not made again. The lease keeps the handle until the call is released.
    fn prepare_typed<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
        sensitive_resp: bool,
        on_done: impl FnOnce(Result<Resp, Failure>) + Send + 'static,
    ) -> Result<PreparedCall, Failure> {
        let held = self.core().take(&Need::handle(timeout_ms.unwrap_or(0)))?;
        let (sreq, sresp) = (sensitive_req, sensitive_resp);
        held.route.prepare_typed(method, request, timeout_ms, sreq, sresp, on_done)
    }

    fn subscribe<E: Event + 'static>(
        &self,
        on_event: impl Fn(E) + Send + Sync + 'static,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<LeaseSubscription, Failure> {
        RouteLease::subscribe(self, on_event, on_end)
    }
}

#[cfg(test)]
use crate::{self as sdk, tests::leak};
#[cfg(test)]
#[path = "lease_mock.rs"]
pub(crate) mod mock;
#[cfg(test)]
#[path = "lease_tests.rs"]
mod tests;
