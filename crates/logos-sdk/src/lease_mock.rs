//! Test support for the lease: a Runtime Control binding on a clock that the test moves, the route handles that it
//! makes, and prepared calls that the test completes or that complete in `submit`.
//!
//! A route ends at its `expires_at`, after which a renewal is refused `NOT_AUTHORISED` [SPEC RUNTIME l.3342]. A closed
//! one is refused `NOT_READY`. Each `materialize_route` makes a handle of its own, which answers a call with its own
//! number, so that a test sees which handle served a call.
//!
//! A test of another crate includes this file too (`tests/host-bridge`), so it uses what the SDK shows, as `super::sdk`.

use super::leak;
use super::sdk::abi::*;
use super::sdk::consumer::decode_checked_response;
use super::sdk::failure::ErrorCode;
use super::sdk::lease::{LeaseClock, RouteRequest};
use super::sdk::provider::EXPECTED_RC_SCHEMA_ROOT;
use super::sdk::runtime_control::logos::runtime::{
    ConsumerReference, ModuleInstanceAddress, ModuleInstanceId, ModuleName, ModuleProviderAddress,
    ModuleProviderId, RouteId, RuntimeInstanceId,
};
use super::sdk::runtime_control::logos::runtime_control::{
    CloseRouteRequest, CloseRouteResponse, EstablishRouteRequest, EstablishRouteResponse,
    InvocationDescriptor, InvocationDescriptor_Arm0, Path, RenewRouteRequest, RenewRouteResponse,
    RenewalSessionContinued, RenewalSessionNotContinued, RenewalSessionOutcome,
    RenewalSessionUnconfirmed, RouteAccess, RouteRecord, RouteState,
};
use super::sdk::typed::{BoundedText, to_cbor};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::ThreadId;
use std::time::Duration;

/// 2026-01-01, Unix milliseconds.
pub(crate) const T0: u64 = 1_767_225_600_000;
pub(crate) const VALIDITY: u64 = 60_000;
pub(crate) const ROOT: [u8; 32] = [7; 32];

/// What a route's calls answer and its events carry: `revision` is the handle's number, or the event's.
pub(crate) type Reading = RenewalSessionContinued;

fn reading(n: usize) -> Vec<u8> {
    to_cbor(&Reading { expires_at: 0, revision: n as u64, valid_for_ms: 0 })
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Session {
    /// The renewed route only.
    #[default]
    None,
    /// The session goes on, until the route's new end.
    Continued,
    /// With a descriptor: one new handle [ROUTE-LEASE R2].
    NotContinued,
    Unconfirmed,
}

type Hook = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Default)]
struct Routes {
    opened: Vec<EstablishRouteRequest>,
    /// By route number: what it was opened with.
    request: Vec<usize>,
    /// By route number, from 1: `expires_at`, 0 for none.
    expiry: Vec<u64>,
    closed: Vec<usize>,
    revoked: Vec<usize>,
    revision: u64,
}

#[derive(Default)]
pub(crate) struct Mock {
    pub(crate) wall: AtomicU64,
    /// The monotonic clock is this and `wall - T0`.
    pub(crate) mono: AtomicU64,
    /// 0: routes without `expires_at`.
    pub(crate) validity: AtomicU64,
    /// Renewals do not move the end.
    pub(crate) stuck: AtomicBool,
    pub(crate) session: Mutex<Session>,
    pub(crate) establish_code: AtomicI32,
    pub(crate) renew_code: AtomicI32,
    /// What preparing a Runtime Control call answers, and a route's.
    pub(crate) prepare_code: AtomicI32,
    pub(crate) route_prepare_code: AtomicI32,
    pub(crate) materialize_code: AtomicI32,
    /// The contract whose handles are refused, if any.
    pub(crate) refused: Mutex<Option<[u8; 32]>>,
    /// The answer to a Runtime Control method that is no route's.
    pub(crate) other: Mutex<Option<Vec<u8>>>,
    /// What the calls and the `subscribe` of a new handle answer.
    pub(crate) handle_code: AtomicI32,
    pub(crate) subscribe_code: AtomicI32,
    pub(crate) opens: AtomicUsize,
    pub(crate) renews: AtomicUsize,
    pub(crate) closes: AtomicUsize,
    pub(crate) materializing: AtomicUsize,
    pub(crate) connects: AtomicUsize,
    pub(crate) releases: AtomicUsize,
    /// Operations after the release of the binding or of the route handle.
    pub(crate) late: AtomicUsize,
    /// Prepared calls wait for [`MockCall::finish`]. Else they complete in `submit`.
    pub(crate) manual: AtomicBool,
    /// Before a call is answered (its name), a handle made ("materialize"), a route's call answered ("route"), a
    /// subscription made or ended ("subscribe", "unsubscribe"), a prepared call released ("call release"), a handle
    /// released ("route release") and the binding released ("release").
    hook: Mutex<Option<Hook>>,
    /// What was closed and released, in order.
    log: Mutex<Vec<String>>,
    routes: Mutex<Routes>,
    pub(crate) handles: Mutex<Vec<&'static MockHandle>>,
    pub(crate) calls: Mutex<Vec<&'static MockCall>>,
    publishing: Publishing,
    /// Whose binding `connect_remote` gives.
    peer: Mutex<Option<&'static Mock>>,
}

/// While an event goes to the subscriptions there are, none of them ends. The thread that brings one may come again.
#[derive(Default)]
struct Publishing(Mutex<(Option<ThreadId>, usize)>, Condvar);

struct Publishes<'a>(&'a Publishing);

impl Publishing {
    fn begin(&self) -> Publishes<'_> {
        let me = std::thread::current().id();
        let g = self.0.lock().unwrap();
        let mut g = self.1.wait_while(g, |g| g.0.is_some_and(|by| by != me)).unwrap();
        *g = (Some(me), g.1 + 1);
        Publishes(self)
    }
}

impl Drop for Publishes<'_> {
    fn drop(&mut self) {
        let mut g = self.0.0.lock().unwrap();
        g.1 -= 1;
        if g.1 == 0 {
            g.0 = None;
            self.0.1.notify_all();
        }
    }
}

struct MockSub {
    id: u64,
    handler: LogosEventHandler,
    user: usize,
}

#[derive(Default)]
pub(crate) struct MockHandle {
    rc: Option<&'static Mock>,
    pub(crate) index: usize,
    /// The number of its route.
    pub(crate) route: usize,
    /// What its calls answer, and its `subscribe` and `unsubscribe`.
    pub(crate) code: AtomicI32,
    pub(crate) subscribe_code: AtomicI32,
    pub(crate) unsubscribe_code: AtomicI32,
    pub(crate) calls: AtomicUsize,
    pub(crate) released: AtomicUsize,
    /// How often one was asked for, and how many it ended.
    pub(crate) subscribes: AtomicUsize,
    /// The thread that asked last.
    pub(crate) subscribed_on: Mutex<Option<ThreadId>>,
    pub(crate) unsubscribes: AtomicUsize,
    subs: Mutex<Vec<MockSub>>,
    last_sub: AtomicU64,
    end: Mutex<Option<(LogosRouteEndHandler, usize)>>,
    sub_end: Mutex<Option<(LogosSubscriptionEndHandler, usize)>>,
}

#[derive(Default)]
pub(crate) struct MockCall {
    rc: Option<&'static Mock>,
    /// None: a Runtime Control call.
    pub(crate) handle: Option<&'static MockHandle>,
    pub(crate) name: String,
    pub(crate) params: Vec<u8>,
    /// Its deadline, as the SDK gave it.
    pub(crate) timeout_ms: Option<u64>,
    callbacks: Mutex<Option<(LogosAsyncCompleteFn, usize)>>,
    pub(crate) submitted: AtomicBool,
    pub(crate) completed: AtomicBool,
    pub(crate) released: AtomicBool,
    completing: Mutex<Option<ThreadId>>,
    done: Condvar,
}

fn answer(code: c_int) -> LogosResult {
    LogosResult { code: LogosErrorCode(code), ..LogosResult::OK }
}

fn text(p: *const c_char) -> String {
    // SAFETY: a NUL-terminated string of the caller's.
    unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_owned()
}

fn bytes(p: *const u8, n: usize) -> Vec<u8> {
    if n == 0 {
        return Vec::new();
    }
    // SAFETY: `n` readable bytes of the caller's.
    unsafe { std::slice::from_raw_parts(p, n) }.to_vec()
}

/// A response buffer, which [`free`] takes back.
fn give(b: Vec<u8>) -> (*mut u8, usize) {
    let n = b.len();
    (Box::into_raw(b.into_boxed_slice()).cast(), n)
}

unsafe fn free(p: *mut u8, n: usize) {
    // SAFETY: a buffer of `give`.
    let mut b = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n)) };
    // It may have been a marked one.
    b.fill(0);
    std::hint::black_box(&b);
}

fn number_of(route: &str) -> usize {
    route.strip_prefix("route-").unwrap().parse().unwrap()
}

impl Mock {
    pub(crate) fn new() -> &'static Mock {
        let m = Mock::default();
        m.wall.store(T0, SeqCst);
        m.validity.store(VALIDITY, SeqCst);
        leak(m)
    }

    fn state(&'static self) -> *mut c_void {
        (&raw const *self).cast_mut().cast()
    }

    pub(crate) fn binding(&'static self) -> LogosRuntimeControlBinding {
        LogosRuntimeControlBinding { vtable: &RC, state: self.state() }
    }

    pub(crate) fn on(&self, hook: impl Fn(&str) + Send + Sync + 'static) {
        *self.hook.lock().unwrap() = Some(Arc::new(hook));
    }

    pub(crate) fn off(&self) {
        *self.hook.lock().unwrap() = None;
    }

    fn at(&self, what: &str) {
        let hook = self.hook.lock().unwrap().clone();
        if let Some(hook) = hook {
            hook(what);
        }
    }

    pub(crate) fn note(&self, what: impl Into<String>) {
        self.log.lock().unwrap().push(what.into());
    }

    pub(crate) fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    /// The log of a lease whose first handle has ended. The lease releases that one as soon as it comes to it, so its
    /// release has no place of its own: once, and before the binding goes.
    pub(crate) fn log_with_an_ended_handle(&self) -> Vec<String> {
        let mut log = self.log();
        let at = log.iter().position(|l| l == "release 0").expect("the handle is released");
        assert!(at < log.len() - 1, "after the binding: {log:?}");
        log.remove(at);
        log
    }

    pub(crate) fn now(&self) -> u64 {
        self.wall.load(SeqCst)
    }

    pub(crate) fn advance(&self, ms: u64) {
        self.wall.fetch_add(ms, SeqCst);
    }

    pub(crate) fn set_session(&self, s: Session) {
        *self.session.lock().unwrap() = s;
    }

    /// `(opens, renewals, handles)`.
    pub(crate) fn counts(&self) -> (usize, usize, usize) {
        (self.opens.load(SeqCst), self.renews.load(SeqCst), self.handles.lock().unwrap().len())
    }

    pub(crate) fn handle(&self, i: usize) -> &'static MockHandle {
        self.handles.lock().unwrap()[i]
    }

    /// What every `subscribe` answers from now on.
    pub(crate) fn answer_subscribe(&self, code: Option<ErrorCode>) {
        let code = code.map_or(0, |c| c.raw().0);
        self.subscribe_code.store(code, SeqCst);
        self.handles.lock().unwrap().iter().for_each(|h| h.subscribe_code.store(code, SeqCst));
    }

    /// How often one was asked for, on all handles.
    pub(crate) fn subscribes(&self) -> usize {
        self.handles.lock().unwrap().iter().map(|h| h.subscribes.load(SeqCst)).sum()
    }

    pub(crate) fn opened(&self, i: usize) -> EstablishRouteRequest {
        self.routes.lock().unwrap().opened[i].clone()
    }

    /// What the route was opened with.
    pub(crate) fn request_of(&self, route: usize) -> EstablishRouteRequest {
        let g = self.routes.lock().unwrap();
        g.opened[g.request[route]].clone()
    }

    /// Ends the route at the Runtime.
    pub(crate) fn revoke(&self, route: usize) {
        self.routes.lock().unwrap().revoked.push(route);
    }

    pub(crate) fn a_provider(&self) -> ModuleProviderAddress {
        ModuleProviderAddress {
            provider: ModuleProviderId(text_of("meter")),
            runtime_instance_id: None,
        }
    }

    pub(crate) fn connects_to(&self, peer: &'static Mock) {
        *self.peer.lock().unwrap() = Some(peer);
    }

    /// (R11) The Runtime ends the admission: the route is revoked, its handle ends, and a renewal and an open are
    /// refused.
    pub(crate) fn end_admission(&self) {
        self.revoke(1);
        self.establish_code.store(ErrorCode::NotAuthorised.raw().0, SeqCst);
        self.handle(0).end(ErrorCode::NotAuthorised);
    }

    fn record(&self, routes: &Routes, n: usize, descriptor: bool) -> RouteRecord {
        let ticket = InvocationDescriptor_Arm0 { path: Path(text_of("/x")), ticket: [0; 32] };
        let consumer = ModuleInstanceAddress {
            runtime_instance_id: RuntimeInstanceId(text_of("rt")),
            module_instance_id: ModuleInstanceId(text_of("consumer")),
        };
        RouteRecord {
            access: RouteAccess { methods: None, publish_events: None, subscribe_events: None },
            consumer: ConsumerReference::LogosNsRuntimeModuleInstanceAddress(consumer),
            decision_id: None,
            expected_contract: None,
            expires_at: Some(routes.expiry[n]).filter(|e| *e > 0),
            failure: None,
            instance: None,
            invocation: descriptor.then_some(InvocationDescriptor::Arm0(ticket)),
            module: ModuleName(text_of("meter_module")),
            route: route_id(n),
            state: RouteState::Ready,
            target_provider: self.a_provider(),
        }
    }

    fn renewed(&self, routes: &mut Routes, n: usize) -> RenewRouteResponse {
        use RenewalSessionOutcome::{
            LogosNsRuntimeControlRenewalSessionContinued as Continued,
            LogosNsRuntimeControlRenewalSessionNotContinued as NotContinued,
            LogosNsRuntimeControlRenewalSessionUnconfirmed as Unconfirmed,
        };
        let s = *self.session.lock().unwrap();
        let session = match s {
            Session::None => None,
            Session::Continued => {
                routes.revision += 1;
                let expires_at = routes.expiry[n];
                Some(Continued(RenewalSessionContinued {
                    expires_at,
                    revision: routes.revision,
                    valid_for_ms: expires_at - self.now(),
                }))
            }
            Session::NotContinued => Some(NotContinued(RenewalSessionNotContinued {})),
            Session::Unconfirmed => Some(Unconfirmed(RenewalSessionUnconfirmed {})),
        };
        RenewRouteResponse { route: self.record(routes, n, s == Session::NotContinued), session }
    }

    /// The answer to a Runtime Control call now.
    fn answer(&self, name: &str, params: &[u8]) -> Result<Vec<u8>, c_int> {
        self.at(name);
        let refused = |code: &AtomicI32| match code.load(SeqCst) {
            0 => Ok(()),
            code => Err(code),
        };
        let expires = || match self.validity.load(SeqCst) {
            0 => 0,
            v => self.now() + v,
        };
        let mut g = self.routes.lock().unwrap();
        let g = &mut *g;
        match name {
            "establish_route" => {
                self.opens.fetch_add(1, SeqCst);
                g.opened.push(decode_checked_response(params, false).unwrap());
                refused(&self.establish_code)?;
                g.expiry.resize(g.expiry.len().max(1), 0);
                g.expiry.push(expires());
                g.request.resize(g.expiry.len() - 1, 0);
                g.request.push(g.opened.len() - 1);
                let routes = vec![self.record(g, g.expiry.len() - 1, false)];
                Ok(to_cbor(&EstablishRouteResponse {
                    continuations: Vec::new(),
                    partial: false,
                    routes,
                }))
            }
            "renew_route" => {
                let r: RenewRouteRequest = decode_checked_response(params, false).unwrap();
                let n = number_of(&r.route.0);
                self.renews.fetch_add(1, SeqCst);
                refused(&self.renew_code)?;
                let ended = g.expiry[n] > 0 && self.now() >= g.expiry[n];
                if g.revoked.contains(&n) || ended {
                    return Err(LOGOS_ERR_NOT_AUTHORISED.0);
                }
                if g.closed.contains(&n) {
                    return Err(LOGOS_ERR_NOT_READY.0);
                }
                if !self.stuck.load(SeqCst) {
                    g.expiry[n] = expires();
                }
                Ok(to_cbor(&self.renewed(g, n)))
            }
            "close_route" => {
                let r: CloseRouteRequest = decode_checked_response(params, false).unwrap();
                let n = number_of(&r.route.0);
                self.closes.fetch_add(1, SeqCst);
                self.note(format!("close {n}"));
                g.closed.push(n);
                Ok(to_cbor(&CloseRouteResponse { route: r.route, state: RouteState::Closed }))
            }
            _ => self.other.lock().unwrap().clone().ok_or(LOGOS_ERR_METHOD_NOT_FOUND.0),
        }
    }

    fn prepare(
        &'static self,
        handle: Option<&'static MockHandle>,
        name: String,
        params: Vec<u8>,
        options: Option<&LogosAsyncOptions>,
        callbacks: &LogosAsyncCallbacks,
    ) -> LogosAsyncCall {
        let timeout_ms = options.filter(|o| o.has_timeout).map(|o| o.timeout_ms);
        let to = (callbacks.complete.unwrap(), callbacks.user_data as usize);
        let c = leak(MockCall {
            rc: Some(self),
            handle,
            name,
            params,
            timeout_ms,
            callbacks: Mutex::new(Some(to)),
            ..MockCall::default()
        });
        self.calls.lock().unwrap().push(c);
        LogosAsyncCall { vtable: &CALL, state: (&raw const *c).cast_mut().cast() }
    }

    /// The oldest call of `name` that was submitted and has not completed.
    pub(crate) fn pending(&self, name: &str) -> Option<&'static MockCall> {
        let g = self.calls.lock().unwrap();
        g.iter()
            .copied()
            .find(|c| c.name == name && c.submitted.load(SeqCst) && !c.completed.load(SeqCst))
    }

    pub(crate) fn prepared(&self, name: &str) -> usize {
        self.calls.lock().unwrap().iter().filter(|c| c.name == name).count()
    }

    /// Nothing is left at the Runtime, and nothing was done after its release.
    #[track_caller]
    pub(crate) fn clean(&self) {
        assert_eq!(self.late.load(SeqCst), 0, "an operation after a release");
        for h in self.handles.lock().unwrap().iter() {
            assert_eq!(h.released.load(SeqCst), 1, "the releases of handle {}", h.index);
        }
        for c in self.calls.lock().unwrap().iter() {
            assert!(c.released.load(SeqCst), "a {} was not released", c.name);
        }
    }

    /// An event of the provider, to each subscription there is on any handle.
    pub(crate) fn publish(&self, value: usize) {
        let _one = self.publishing.begin();
        let handles = self.handles.lock().unwrap().clone();
        handles.iter().for_each(|h| h.deliver(value));
    }
}

fn route_id(n: usize) -> RouteId {
    RouteId(text_of(&format!("route-{n}")))
}

fn text_of<const MIN: u64, const MAX: u64>(s: &str) -> BoundedText<MIN, MAX> {
    BoundedText::new(s).unwrap()
}

impl MockCall {
    /// Completes the call on this thread, answered now, or with `code`.
    pub(crate) fn finish(&self, code: Option<ErrorCode>) {
        self.finish_with(|| match (code, self.handle) {
            (Some(code), _) => Err(code.raw().0),
            (None, None) => self.rc.unwrap().answer(&self.name, &self.params),
            (None, Some(h)) => h.answer(),
        });
    }

    /// The same with this answer, once.
    pub(crate) fn finish_with(&self, answered: impl FnOnce() -> Result<Vec<u8>, c_int>) {
        let (complete, user) = {
            let mut by = self.completing.lock().unwrap();
            let Some(to) = self.callbacks.lock().unwrap().take() else { return };
            *by = Some(std::thread::current().id());
            to
        };
        self.completed.store(true, SeqCst);
        let (result, buffer, n) = match answered() {
            Err(code) => (answer(code), std::ptr::null_mut(), 0),
            Ok(b) => {
                let (p, n) = give(b);
                (LogosResult::OK, p, n)
            }
        };
        // SAFETY: the SDK's callback, once, before the call's release, with a buffer that lasts for it.
        unsafe { complete(user as *mut c_void, result, buffer, n, LogosResponseOwner::EMPTY) };
        if !buffer.is_null() {
            // SAFETY: of `give`, and without an owner it is this side's again.
            unsafe { free(buffer, n) };
        }
        *self.completing.lock().unwrap() = None;
        self.done.notify_all();
    }

    unsafe fn of(call: *mut LogosAsyncCall) -> &'static MockCall {
        // SAFETY: made by `Mock::prepare`, and leaked.
        unsafe { &*(*call).state.cast::<MockCall>() }
    }
}

unsafe extern "C" fn call_submit(call: *mut LogosAsyncCall) {
    // SAFETY: the SDK's pointer to a call of this mock.
    let c = unsafe { MockCall::of(call) };
    c.submitted.store(true, SeqCst);
    if !c.rc.unwrap().manual.load(SeqCst) {
        c.finish(None);
    }
}

unsafe extern "C" fn call_cancel(call: *mut LogosAsyncCall) {
    // SAFETY: as in `call_submit`.
    let c = unsafe { MockCall::of(call) };
    if c.submitted.load(SeqCst) {
        c.finish(Some(ErrorCode::Cancelled));
    }
}

/// It cancels a submitted call without an outcome, and waits for the completion to return [SPEC INTERFACE l.2041].
unsafe extern "C" fn call_release(call: *mut LogosAsyncCall) {
    // SAFETY: as in `call_submit`.
    let c = unsafe { MockCall::of(call) };
    c.rc.unwrap().at("call release");
    if c.submitted.load(SeqCst) {
        c.finish(Some(ErrorCode::Cancelled));
    }
    let g = c.completing.lock().unwrap();
    c.callbacks.lock().unwrap().take();
    assert_ne!(*g, Some(std::thread::current().id()), "a call released in its own completion");
    drop(c.done.wait_while(g, |by| by.is_some()).unwrap());
    assert!(!c.released.swap(true, SeqCst), "a call released twice");
}

static CALL: LogosAsyncCallVtable = LogosAsyncCallVtable {
    abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
    struct_size: size_of::<LogosAsyncCallVtable>(),
    submit: Some(call_submit),
    cancel: Some(call_cancel),
    release: Some(call_release),
};

// Route handles ------------------------------------------------------------------------------------

impl MockHandle {
    fn answer(&self) -> Result<Vec<u8>, c_int> {
        match self.code.load(SeqCst) {
            0 => Ok(reading(self.index)),
            code => Err(code),
        }
    }

    pub(crate) fn subscriptions(&self) -> usize {
        self.subs.lock().unwrap().len()
    }

    /// An event to each subscription, on this thread, as the binding delivers one.
    pub(crate) fn deliver(&self, value: usize) {
        self.deliver_as(c"meter.changed_event", &reading(value));
    }

    pub(crate) fn deliver_as(&self, event: &CStr, b: &[u8]) {
        let _one = self.rc.unwrap().publishing.begin();
        let to: Vec<_> = self.subs.lock().unwrap().iter().map(|s| (s.handler, s.user)).collect();
        for (handler, user) in to {
            // SAFETY: the SDK's callback of a subscription that has not ended.
            unsafe { handler(event.as_ptr(), b.as_ptr(), b.len(), user as *mut c_void) };
        }
    }

    /// The handle's end, its own only [SPEC INTERFACE l.1477]: its subscriptions hear nothing more.
    pub(crate) fn end(&self, reason: ErrorCode) {
        self.subs.lock().unwrap().clear();
        let (handler, user) = self.end.lock().unwrap().unwrap();
        // SAFETY: the SDK's callback, before the handle's release.
        unsafe { handler(reason.raw(), user as *mut c_void) };
    }

    /// Each subscription's own end.
    pub(crate) fn end_subscriptions(&self, reason: ErrorCode) {
        let ended = std::mem::take(&mut *self.subs.lock().unwrap());
        let (handler, user) = self.sub_end.lock().unwrap().unwrap();
        for s in ended {
            // SAFETY: as in `end`.
            unsafe { handler(s.id, reason.raw(), user as *mut c_void) };
        }
    }

    unsafe fn of(route: *mut LogosRouteHandle) -> &'static MockHandle {
        // SAFETY: made by `rc_materialize`, and leaked.
        let h: &'static MockHandle = unsafe { &*(*route).state.cast::<MockHandle>() };
        h.rc.unwrap().late.fetch_add(h.released.load(SeqCst), SeqCst);
        h
    }
}

unsafe fn put(
    answered: Result<Vec<u8>, c_int>,
    out: *mut *mut u8,
    out_len: *mut usize,
) -> LogosResult {
    match answered {
        Err(code) => answer(code),
        Ok(b) => {
            let (p, n) = give(b);
            // SAFETY: the SDK's output pointers.
            unsafe { (*out, *out_len) = (p, n) };
            LogosResult::OK
        }
    }
}

unsafe extern "C" fn route_call(
    route: *mut LogosRouteHandle,
    _: *const c_char,
    _: *const u8,
    _: usize,
    out: *mut *mut u8,
    out_len: *mut usize,
) -> LogosResult {
    // SAFETY: a handle of this mock and the SDK's pointers.
    unsafe {
        let h = MockHandle::of(route);
        h.calls.fetch_add(1, SeqCst);
        h.rc.unwrap().at("route");
        put(h.answer(), out, out_len)
    }
}

unsafe extern "C" fn route_free(_: *mut LogosRouteHandle, p: *mut u8, n: usize) {
    // SAFETY: a response of `route_call`.
    unsafe { free(p, n) };
}

unsafe extern "C" fn route_subscribe(
    route: *mut LogosRouteHandle,
    _: *const c_char,
    handler: Option<LogosEventHandler>,
    user: *mut c_void,
    out: *mut u64,
) -> LogosResult {
    // SAFETY: as in `route_call`.
    let h = unsafe { MockHandle::of(route) };
    h.rc.unwrap().at("subscribe");
    *h.subscribed_on.lock().unwrap() = Some(std::thread::current().id());
    h.subscribes.fetch_add(1, SeqCst);
    let code = h.subscribe_code.load(SeqCst);
    if code == 0 {
        let id = h.last_sub.fetch_add(1, SeqCst) + 1;
        let sub = MockSub { id, handler: handler.unwrap(), user: user as usize };
        h.subs.lock().unwrap().push(sub);
        // SAFETY: the SDK's output pointer.
        unsafe { *out = id };
    }
    answer(code)
}

unsafe extern "C" fn route_unsubscribe(route: *mut LogosRouteHandle, id: u64) -> LogosResult {
    // SAFETY: as in `route_call`.
    let h = unsafe { MockHandle::of(route) };
    h.rc.unwrap().at("unsubscribe");
    let code = h.unsubscribe_code.load(SeqCst);
    if code == 0 {
        h.unsubscribes.fetch_add(1, SeqCst);
        let _none = h.rc.unwrap().publishing.begin();
        h.subs.lock().unwrap().retain(|s| s.id != id);
    }
    answer(code)
}

/// Its subscriptions end with it, and it waits for the events under way [SPEC INTERFACE l.1434].
unsafe extern "C" fn route_release(route: *mut LogosRouteHandle) {
    // SAFETY: as in `route_call`.
    let h = unsafe { MockHandle::of(route) };
    let rc = h.rc.unwrap();
    rc.at("route release");
    rc.late.fetch_add(rc.releases.load(SeqCst), SeqCst);
    let none = rc.publishing.begin();
    h.subs.lock().unwrap().clear();
    drop(none);
    rc.note(format!("release {}", h.index));
    h.released.fetch_add(1, SeqCst);
}

unsafe extern "C" fn route_prepare(
    route: *mut LogosRouteHandle,
    method: *const c_char,
    params: *const u8,
    params_len: usize,
    options: *const LogosAsyncOptions,
    callbacks: *const LogosAsyncCallbacks,
    out: *mut LogosAsyncCall,
) -> LogosResult {
    // SAFETY: as in `route_call`.
    unsafe {
        let h = MockHandle::of(route);
        let rc = h.rc.unwrap();
        let code = rc.route_prepare_code.load(SeqCst);
        if code != 0 {
            return answer(code);
        }
        let params = bytes(params, params_len);
        out.write(rc.prepare(Some(h), text(method), params, options.as_ref(), &*callbacks));
    }
    LogosResult::OK
}

unsafe extern "C" fn route_observe_end(
    route: *mut LogosRouteHandle,
    handler: Option<LogosRouteEndHandler>,
    user: *mut c_void,
) -> LogosResult {
    // SAFETY: as in `route_call`.
    let h = unsafe { MockHandle::of(route) };
    *h.end.lock().unwrap() = handler.map(|f| (f, user as usize));
    LogosResult::OK
}

unsafe extern "C" fn route_observe_subscription_end(
    route: *mut LogosRouteHandle,
    handler: Option<LogosSubscriptionEndHandler>,
    user: *mut c_void,
) -> LogosResult {
    // SAFETY: as in `route_call`.
    let h = unsafe { MockHandle::of(route) };
    *h.sub_end.lock().unwrap() = handler.map(|f| (f, user as usize));
    LogosResult::OK
}

static ROUTE: LogosRouteVtable = LogosRouteVtable {
    abi_version: LOGOS_ROUTE_VTABLE_ABI_VERSION,
    struct_size: size_of::<LogosRouteVtable>(),
    call: Some(route_call),
    release_response: Some(route_free),
    subscribe: Some(route_subscribe),
    unsubscribe: Some(route_unsubscribe),
    release: Some(route_release),
    prepare_call: Some(route_prepare),
    observe_end: Some(route_observe_end),
    observe_subscription_end: Some(route_observe_subscription_end),
};

// The Runtime Control binding ----------------------------------------------------------------------

impl Mock {
    unsafe fn of(binding: *const LogosRuntimeControlBinding) -> &'static Mock {
        // SAFETY: made by `Mock::binding`, and leaked.
        let m: &'static Mock = unsafe { &*(*binding).state.cast::<Mock>() };
        m.late.fetch_add(m.releases.load(SeqCst), SeqCst);
        m
    }
}

unsafe extern "C" fn rc_call(
    binding: *const LogosRuntimeControlBinding,
    method: *const c_char,
    params: *const u8,
    params_len: usize,
    out: *mut *mut u8,
    out_len: *mut usize,
) -> LogosResult {
    // SAFETY: a binding of this mock and the SDK's pointers.
    unsafe {
        let answered = Mock::of(binding).answer(&text(method), &bytes(params, params_len));
        put(answered, out, out_len)
    }
}

unsafe extern "C" fn rc_free(_: *const LogosRuntimeControlBinding, p: *mut u8, n: usize) {
    // SAFETY: a response of `rc_call`.
    unsafe { free(p, n) };
}

unsafe extern "C" fn rc_subscribe(
    _: *const LogosRuntimeControlBinding,
    _: *const c_char,
    _: Option<LogosEventHandler>,
    _: *mut c_void,
    _: *mut u64,
) -> LogosResult {
    answer(LOGOS_ERR_NOT_READY.0)
}

unsafe extern "C" fn rc_unsubscribe(_: *const LogosRuntimeControlBinding, _: u64) -> LogosResult {
    LogosResult::OK
}

unsafe extern "C" fn rc_materialize(
    binding: *const LogosRuntimeControlBinding,
    route: *const c_char,
    root: *const [u8; 32],
    _: *const u8,
    _: usize,
    out: *mut LogosRouteHandle,
) -> LogosResult {
    // SAFETY: as in `rc_call`.
    let (m, root, route) = unsafe { (Mock::of(binding), *root, number_of(&text(route))) };
    assert_eq!(root, m.request_of(route).contract.schema_root);
    m.materializing.fetch_add(1, SeqCst);
    m.at("materialize");
    let code = match *m.refused.lock().unwrap() {
        Some(refused) if refused == root => LOGOS_ERR_NOT_AUTHORISED.0,
        _ => m.materialize_code.load(SeqCst),
    };
    if code == 0 {
        let mut g = m.handles.lock().unwrap();
        let h = leak(MockHandle { rc: Some(m), index: g.len(), route, ..MockHandle::default() });
        h.code.store(m.handle_code.load(SeqCst), SeqCst);
        h.subscribe_code.store(m.subscribe_code.load(SeqCst), SeqCst);
        g.push(h);
        let state = (&raw const *h).cast_mut().cast();
        // SAFETY: the SDK's output pointer.
        unsafe { out.write(LogosRouteHandle { vtable: &ROUTE, state }) };
    }
    answer(code)
}

unsafe extern "C" fn rc_connect_remote(
    binding: *const LogosRuntimeControlBinding,
    _: *const u8,
    _: usize,
    _: *const [u8; 32],
    out: *mut LogosRuntimeControlBinding,
) -> LogosResult {
    // SAFETY: as in `rc_call`.
    let m = unsafe { Mock::of(binding) };
    m.connects.fetch_add(1, SeqCst);
    let Some(peer) = *m.peer.lock().unwrap() else {
        return answer(LOGOS_ERR_NOT_READY.0);
    };
    // SAFETY: the SDK's output pointers.
    unsafe { out.write(peer.binding()) };
    LogosResult::OK
}

unsafe extern "C" fn rc_release(binding: *mut LogosRuntimeControlBinding) {
    // SAFETY: as in `rc_call`.
    let m = unsafe { Mock::of(binding) };
    m.at("release");
    m.note("binding");
    m.releases.fetch_add(1, SeqCst);
}

unsafe extern "C" fn rc_prepare(
    binding: *const LogosRuntimeControlBinding,
    method: *const c_char,
    params: *const u8,
    params_len: usize,
    options: *const LogosAsyncOptions,
    callbacks: *const LogosAsyncCallbacks,
    out: *mut LogosAsyncCall,
) -> LogosResult {
    // SAFETY: as in `rc_call`.
    unsafe {
        let m = Mock::of(binding);
        let code = m.prepare_code.load(SeqCst);
        if code != 0 {
            return answer(code);
        }
        let params = bytes(params, params_len);
        out.write(m.prepare(None, text(method), params, options.as_ref(), &*callbacks));
    }
    LogosResult::OK
}

unsafe extern "C" fn rc_observe_end(
    _: *const LogosRuntimeControlBinding,
    _: Option<LogosSubscriptionEndHandler>,
    _: *mut c_void,
) -> LogosResult {
    LogosResult::OK
}

static RC: LogosRuntimeControlVtable = LogosRuntimeControlVtable {
    abi_version: LOGOS_RUNTIME_CONTROL_VTABLE_ABI_VERSION,
    struct_size: size_of::<LogosRuntimeControlVtable>(),
    schema_root: EXPECTED_RC_SCHEMA_ROOT,
    call: Some(rc_call),
    release_response: Some(rc_free),
    subscribe: Some(rc_subscribe),
    unsubscribe: Some(rc_unsubscribe),
    materialize_route: Some(rc_materialize),
    connect_remote: Some(rc_connect_remote),
    release: Some(rc_release),
    prepare_call: Some(rc_prepare),
    observe_subscription_end: Some(rc_observe_end),
};

// An instance over it ------------------------------------------------------------------------------

pub(crate) struct MockClock(pub(crate) &'static Mock);

impl LeaseClock for MockClock {
    fn wall_ms(&self) -> u64 {
        self.0.now()
    }

    fn monotonic(&self) -> Duration {
        Duration::from_millis(self.0.mono.load(SeqCst) + self.0.now() - T0)
    }
}

pub(crate) fn request() -> RouteRequest {
    RouteRequest::new(ROOT, [0xA0])
}
