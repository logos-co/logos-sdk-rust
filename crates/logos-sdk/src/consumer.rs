//! Consumer runtime: Runtime Control client, `RouteSet`, `Route`, `Subscription`, general
//! `PreparedCall` and runtime-neutral `AsyncCall` futures
//! [SPEC INTERFACE §2.5, §2.7, §2.8, §2.9.1, §5.2; RUNTIME §9.3; DECISIONS G339, G464]
//! (stepSDK-plan §3.5, §7.1 R5).

use crate::abi::{
    LOGOS_ASYNC_CALL_ABI_VERSION, LOGOS_ROUTE_VTABLE_ABI_VERSION, LogosAsyncCall,
    LogosAsyncCallVtable, LogosAsyncCallbacks, LogosAsyncOptions, LogosErrorCode,
    LogosResponseOwner, LogosResult, LogosRouteHandle, LogosRouteVtable,
    LogosRuntimeControlBinding, LogosSubscriptionId,
};
use crate::async_provider::ConfinedServices;
use crate::bindings::BindingUse;
use crate::cbor::{self, DecodeOptions};
use crate::executor::{Poster, is_on_any_module_thread};
use crate::failure::{ErrorCode, Failure, RefusedHere};
use crate::lease::{LeaseCore, LeasedCall, RouteRequest};
use crate::panic::{self, FAILED_MESSAGE, FailState};
use crate::provider::{
    Event, Services, check_runtime_control, check_runtime_control_with_root, read_status,
};
use crate::report::{CallbackState, HandoffFn, Hold, ReleaseSet, swept};
use crate::runtime_control::logos::runtime::RouteId;
use crate::runtime_control::logos::runtime_control::{
    CloseRouteRequest, CloseRouteResponse, EstablishRouteResponse, ProviderRequirementCardinality,
    Reason, RenewRouteRequest, RenewRouteResponse, RouteRecord, RouteState,
};
use crate::schema;
use crate::service::{
    CompletionGuard, InOperation, Marks, ServiceThread, is_in_any_completion, is_in_any_operation,
    is_in_completion, is_in_rc_end_callback,
};
use crate::threads::{self, Worker};
use crate::typed::{self, BoundedText, Typed};
use crate::wipe::{Sensitive, Wipe};
use std::cell::Cell;
use std::collections::{BTreeMap, VecDeque};
use std::ffi::{CStr, CString, c_char, c_void};
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::task::{Context, Poll, Waker, ready};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// [DECISIONS G339] Default subscription delivery queue bound (1024 waiting events).
pub const MAX_SUBSCRIPTION_DELIVERIES: usize = 1024;

static NEXT_REQ_KEY: AtomicU64 = AtomicU64::new(1);
static NEXT_HANDLE_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// The routes whose event handlers or end callbacks this thread is inside (IF l.1934-1940).
    static ACTIVE_ROUTES: Marks = const { Marks::new() };

    /// The subscription whose handler this thread is executing, which may unsubscribe it (IF
    /// l.1934-1940), or null: the innermost handler's alone. Only its address says which one it is:
    /// identifiers are the Runtime's, any value is one, and two routes may have equal ones.
    static ACTIVE_SUB: Cell<*const SubShared> = const { Cell::new(std::ptr::null()) };
}

struct RouteCallbackGuard {
    route_id: u64,
    prev_sub: *const SubShared,
}

impl RouteCallbackGuard {
    /// The route's end handler.
    fn enter(route_id: u64) -> Self {
        Self::mark(route_id, std::ptr::null())
    }

    /// One of the subscription's handlers, for what came on the route `route_id`.
    fn enter_subscription(sub: &SubShared, route_id: u64) -> Self {
        Self::mark(route_id, sub)
    }

    fn mark(route_id: u64, sub: *const SubShared) -> Self {
        ACTIVE_ROUTES.with(|c| c.enter(route_id));
        let prev_sub = ACTIVE_SUB.with(|c| c.replace(sub));
        RouteCallbackGuard { route_id, prev_sub }
    }
}

impl Drop for RouteCallbackGuard {
    fn drop(&mut self) {
        ACTIVE_ROUTES.with(|c| c.leave(self.route_id));
        ACTIVE_SUB.with(|c| c.set(self.prev_sub));
    }
}

fn is_in_route_handler(route_id: u64) -> bool {
    ACTIVE_ROUTES.with(|c| c.has(route_id))
}

/// NOT_READY, before the binding is asked.
pub(crate) fn refused(message: impl Into<String>) -> Failure {
    Failure::refused_here(RefusedHere::Other, message)
}

/// The same on a confined module's thread, where nothing may block.
pub(crate) fn may_not_block(what: &str) -> Failure {
    let message = format!("synchronous {what} refused on confined module thread");
    Failure::refused_here(RefusedHere::MayNotBlock, message)
}

/// [DECISIONS G339] A fresh `request_key` (R l.3072): 128 random bits from the operating system,
/// as hex, as the Nim kit's `freshKey`. A module that restarts in a new process is the same
/// authenticated consumer, so a key its old process used would replay that process's retained,
/// closed route (R l.3072-3082). Without system randomness (a sandbox that refuses the call): a
/// counter and the wall clock, unique within this process and, unless the clock goes back, across
/// its restarts.
pub(crate) fn fresh_request_key() -> BoundedText<1, 128> {
    let mut b = [0u8; 16];
    if !system_random(&mut b) {
        let n = NEXT_REQ_KEY.fetch_add(1, Ordering::Relaxed);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| {
            d.as_secs().wrapping_mul(1_000_000_000).wrapping_add(u64::from(d.subsec_nanos()))
        });
        b[..8].copy_from_slice(&n.to_le_bytes());
        b[8..].copy_from_slice(&t.to_le_bytes());
    }
    BoundedText::<1, 128>::new(request_key_text(&b)).expect("35 ASCII bytes")
}

/// `rs-` and the 16 bytes as lower-case hex.
fn request_key_text(b: &[u8; 16]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(3 + 32);
    s.push_str("rs-");
    for x in b {
        s.push(char::from(HEX[usize::from(x >> 4)]));
        s.push(char::from(HEX[usize::from(x & 0xf)]));
    }
    s
}

/// Fills `buf` from the operating system's random source (`arc4random_buf`, which cannot fail).
#[cfg(any(
    target_vendor = "apple",
    target_os = "android",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn system_random(buf: &mut [u8; 16]) -> bool {
    unsafe extern "C" {
        fn arc4random_buf(buf: *mut c_void, nbytes: usize);
    }
    // SAFETY: `buf` is 16 writable bytes.
    unsafe { arc4random_buf(buf.as_mut_ptr().cast(), buf.len()) };
    true
}

/// Fills `buf` from the operating system's random source (`getentropy`, glibc 2.25 and musl);
/// `false` when the call is refused.
#[cfg(target_os = "linux")]
fn system_random(buf: &mut [u8; 16]) -> bool {
    unsafe extern "C" {
        fn getentropy(buf: *mut c_void, length: usize) -> std::ffi::c_int;
    }
    // SAFETY: `buf` is 16 writable bytes, within `getentropy`'s 256.
    unsafe { getentropy(buf.as_mut_ptr().cast(), buf.len()) == 0 }
}

/// No system random source is used on other targets.
#[cfg(not(any(
    target_vendor = "apple",
    target_os = "android",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
    target_os = "linux"
)))]
fn system_random(_buf: &mut [u8; 16]) -> bool {
    false
}

/// Set once a remote binding is released where nothing may wait, or is dropped: no handler and no callback of the
/// module begins any more for what was made over it [ROUTE-LEASE R11]. None for the module's own binding.
pub(crate) type Silence = Option<Arc<AtomicBool>>;

fn is_silent(silence: &Silence) -> bool {
    silence.as_ref().is_some_and(|s| s.load(Ordering::SeqCst))
}

/// Validates a `LogosRouteHandle` returned by `materialize_route` (I66 order).
unsafe fn check_route_handle(h: &LogosRouteHandle) -> Result<(), Failure> {
    if h.vtable.is_null() {
        return Err(Failure::module("route handle: null vtable"));
    }
    if h.state.is_null() {
        return Err(Failure::module("route handle: null state"));
    }
    // SAFETY: `h.vtable` is non-null.
    let (ver, size) = unsafe { ((*h.vtable).abi_version, (*h.vtable).struct_size) };
    if ver != LOGOS_ROUTE_VTABLE_ABI_VERSION {
        return Err(Failure::new(
            ErrorCode::VersionMismatch,
            format!("route handle: unsupported version {ver}"),
        ));
    }
    if size < size_of::<LogosRouteVtable>() {
        return Err(Failure::new(
            ErrorCode::VersionMismatch,
            format!("route handle: struct_size {size} below {}", size_of::<LogosRouteVtable>()),
        ));
    }
    // SAFETY: extent covers `LogosRouteVtable`.
    let vt = unsafe { &*h.vtable };
    if vt.call.is_none()
        || vt.release_response.is_none()
        || vt.subscribe.is_none()
        || vt.unsubscribe.is_none()
        || vt.release.is_none()
        || vt.prepare_call.is_none()
        || vt.observe_end.is_none()
        || vt.observe_subscription_end.is_none()
    {
        return Err(Failure::module("route handle: missing required vtable op"));
    }
    Ok(())
}

unsafe fn check_async_call_vtable(c: &LogosAsyncCall) -> Result<(), Failure> {
    if c.vtable.is_null() || c.state.is_null() {
        return Err(Failure::module("prepared call: null vtable or state"));
    }
    // SAFETY: `c.vtable` is non-null.
    let (ver, size) = unsafe { ((*c.vtable).abi_version, (*c.vtable).struct_size) };
    if ver != LOGOS_ASYNC_CALL_ABI_VERSION || size < size_of::<LogosAsyncCallVtable>() {
        return Err(Failure::new(
            ErrorCode::VersionMismatch,
            format!("prepared call: unsupported vtable version {ver} / size {size}"),
        ));
    }
    // SAFETY: extent covers `LogosAsyncCallVtable`.
    let vt = unsafe { &*c.vtable };
    if vt.submit.is_none() || vt.cancel.is_none() || vt.release.is_none() {
        return Err(Failure::module("prepared call: missing vtable op"));
    }
    Ok(())
}

/// Encodes and validates an outbound request `Req` against `Req::schema()`.
pub fn encode_checked_request<Req: Typed>(req: &Req, marked: bool) -> Result<Vec<u8>, Failure> {
    let mut bytes = typed::to_cbor(req);
    let mut v = match cbor::decode(&bytes, &DecodeOptions::PAYLOAD) {
        Ok(v) => v,
        Err(_) => {
            bytes.wipe();
            return Err(Failure::new(
                ErrorCode::InvalidParams,
                "the request does not encode as Logos CBOR",
            ));
        }
    };
    let ok = schema::validate(Req::schema(), &v, marked).is_ok();
    if marked {
        v.wipe();
    }
    if !ok {
        bytes.wipe();
        return Err(Failure::new(
            ErrorCode::InvalidParams,
            "the request does not match its schema",
        ));
    }
    Ok(bytes)
}

/// Decodes and validates a provider response `Resp` against `Resp::schema()`.
pub fn decode_checked_response<Resp: Typed>(bytes: &[u8], marked: bool) -> Result<Resp, Failure> {
    let mut v = cbor::decode(bytes, &DecodeOptions::PAYLOAD)
        .map_err(|_| Failure::module("provider response is not Logos deterministic CBOR"))?;
    let valid = schema::validate(Resp::schema(), &v, marked).is_ok();
    let parsed = if valid { Resp::from_valid(&v) } else { None };
    if marked {
        v.wipe();
    }
    parsed.ok_or_else(|| Failure::module("provider response does not match its schema"))
}

// General PreparedCall & AsyncCall (stepSDK-plan §3.5 Cases 1-4) -------------------------------

/// Raw prepared-call outcome delivered from the Runtime completion callback.
pub type RawCallResult = Result<Vec<u8>, Failure>;

struct PreparedCallInner {
    call_id: u64,
    releases: Arc<ReleaseSet>,
    handoff: HandoffFn,
    released: AtomicBool,
}

/// A prepared asynchronous call on a [`Route`] or Runtime Control binding
/// [SPEC INTERFACE §2.9.1] (stepSDK-plan §3.5).
///
/// Tracks its underlying C handle inside the owning [`RouteSet`]'s [`ReleaseSet`] so:
/// - releasing from inside its own completion callback hands off release to the module/service
///   thread (Case 1, IF l.2043);
/// - active `submit` and `cancel` calls complete before `release` runs (Case 4, IF l.2039);
/// - even a forgotten `PreparedCall` is released during `RouteSet::close()` / destroy (Case 3,
///   IF l.2005).
///
/// Dropping it releases it, and the release of a submitted call cancels the call if it has no outcome
/// yet (IF l.2041): the provider may never get it. Keep it until its completion ran, or until `destroy`.
/// The release of a call that was never submitted drops its handler unrun.
pub struct PreparedCall {
    inner: Arc<PreparedCallInner>,
}

impl std::fmt::Debug for PreparedCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreparedCall").field("id", &self.inner.call_id).finish()
    }
}

impl PreparedCall {
    pub(crate) fn id(&self) -> u64 {
        self.inner.call_id
    }

    /// Submits this prepared call once (INTERFACE §2.9.1). Calling a second time is a no-op.
    ///
    /// Returning says nothing about the outcome, and dropping the call before its completion ran cancels
    /// it (IF l.2041).
    pub fn submit(&self) {
        #[cfg(test)]
        tests::before_submit();
        self.inner.releases.submit_id(self.inner.call_id);
    }

    /// Requests local cancellation of this prepared call (safe before or after `submit`).
    pub fn cancel(&self) {
        self.inner.releases.cancel_id(self.inner.call_id);
    }

    /// Releases this prepared call explicitly, as dropping it does. That cancels a submitted call that has
    /// no outcome yet (IF l.2041).
    ///
    /// If called from inside the call's own completion callback (Case 1), hands the release off
    /// to the instance's module/service thread so it never deadlocks on IF l.2043.
    ///
    /// Anywhere else the call's completion callback has returned when this returns, also where another thread's
    /// release or a close came first (IF l.2041, l.2045). Only where somebody may be waiting for this thread, it
    /// does not wait for that one: inside another call's completion, a route's handler, or an operation that
    /// re-entered the module.
    pub fn release(&self) {
        let again = self.inner.released.swap(true, Ordering::SeqCst);
        let (id, releases) = (self.inner.call_id, &self.inner.releases);
        if is_in_completion(id) {
            if !again {
                let releases = Arc::clone(releases);
                let _ = (self.inner.handoff)(Box::new(move || {
                    releases.release_id(id);
                }));
            }
        } else if !releases.release_id(id) && !may_be_waited_for() {
            releases.wait_for_release(id);
        }
    }
}

/// Whether a release, a close or `destroy` may be waiting for this thread, of whatever set or instance: the
/// completion that a release waits for may close another set.
pub(crate) fn may_be_waited_for() -> bool {
    ACTIVE_ROUTES.with(Marks::any) || is_in_any_completion() || is_in_any_operation()
}

impl Drop for PreparedCall {
    fn drop(&mut self) {
        self.release();
    }
}

/// Who gets a prepared call's outcome.
pub(crate) enum OnDone {
    /// An author's handler, which a failed instance does not run.
    Handler(Box<dyn FnOnce(RawCallResult) + Send + 'static>),
    /// The [`AsyncCall`] of a task, which wakes whatever became of the instance.
    Task(Arc<AsyncWaiter>),
    /// The SDK's own, which runs whatever became of the instance and of the call.
    Own(Box<dyn FnOnce(RawCallResult) + Send + 'static>),
}

struct CompletionBox {
    call_id: u64,
    fail: Arc<FailState>,
    /// The completion takes it.
    on_done: Option<OnDone>,
}

/// No completion ran, for the call was released unsubmitted [SPEC INTERFACE l.2040]. A handler is dropped with
/// this. A task would wait for ever, so it ends as one whose preparation came after the sweep: NOT_READY [IMPL].
/// CANCELLED is the outcome of a submitted call [SPEC INTERFACE l.2024, l.2041], which a provider may have seen.
impl Drop for CompletionBox {
    fn drop(&mut self) {
        match self.on_done.take() {
            Some(OnDone::Task(waiter)) => {
                let failed = self.fail.is_failed();
                let f = if failed { Failure::module(FAILED_MESSAGE) } else { swept() };
                waiter.complete(Err(f), &self.fail);
            }
            Some(OnDone::Own(f)) => f(Err(swept())),
            Some(OnDone::Handler(_)) | None => {}
        }
    }
}

unsafe extern "C" fn consumer_complete_trampoline(
    user_data: *mut c_void,
    result: LogosResult,
    response_cbor: *const u8,
    response_cbor_len: usize,
    mut owner: LogosResponseOwner,
) {
    let _ = panic::catch(|| {
        if user_data.is_null() {
            // SAFETY: clearing Runtime-provided owner.
            unsafe { owner.clear() };
            return;
        }
        // SAFETY: `user_data` came from `Box::into_raw(Box::new(CompletionBox))`; `complete` runs
        // at most once per prepared call.
        let mut cb = unsafe { Box::from_raw(user_data.cast::<CompletionBox>()) };
        let outcome = if result.code == ErrorCode::Ok.raw() {
            if response_cbor_len == 0 {
                Ok(Vec::new())
            } else if response_cbor.is_null() {
                Err(Failure::module("async call completed OK with null response buffer"))
            } else {
                // SAFETY: `response_cbor` is valid until `owner.clear()` below.
                let slice = unsafe { std::slice::from_raw_parts(response_cbor, response_cbor_len) };
                Ok(slice.to_vec())
            }
        } else {
            // SAFETY: `result` diagnostics stay valid until `owner.clear()` below.
            match unsafe { read_status(result) } {
                Ok(()) => Err(Failure::module("async call failed with unknown status")),
                Err(f) => Err(f),
            }
        };
        // Clear owner IMMEDIATELY after copying bytes / diagnostics (IF §2.7.1, §2.9.1).
        // SAFETY: `owner` is owned by this completion callback.
        unsafe { owner.clear() };

        let _guard = CompletionGuard::enter(cb.call_id);
        // Wiped if nobody takes it, marked or not.
        let outcome = outcome.map(Sensitive::new);
        match cb.on_done.take() {
            Some(OnDone::Handler(f)) => cb
                .fail
                .guard_callback("completion handler", || f(outcome.map(Sensitive::into_inner))),
            Some(OnDone::Task(waiter)) if cb.fail.is_failed() => {
                waiter.complete(Err(Failure::module(FAILED_MESSAGE)), &cb.fail);
            }
            Some(OnDone::Task(waiter)) => {
                waiter.complete(outcome.map(Sensitive::into_inner), &cb.fail);
            }
            Some(OnDone::Own(f)) => f(outcome.map(Sensitive::into_inner)),
            None => {}
        }
    });
}

/// A call that was submitted, and what gets its answer.
pub(crate) type Submitted = (PreparedCall, Arc<AsyncWaiter>);

/// Shared waiter state behind [`AsyncCall`].
pub(crate) struct AsyncWaiter {
    marked: bool,
    state: Mutex<AsyncWaiterState>,
}

struct AsyncWaiterState {
    result: Option<RawCallResult>,
    waker: Option<Waker>,
}

impl AsyncWaiter {
    fn new(marked: bool) -> Arc<Self> {
        Arc::new(AsyncWaiter {
            marked,
            state: Mutex::new(AsyncWaiterState { result: None, waker: None }),
        })
    }

    fn complete(&self, outcome: RawCallResult, fail: &FailState) {
        let waker = {
            let mut g = self.state.lock().unwrap_or_else(|p| p.into_inner());
            g.result = Some(outcome);
            g.waker.take()
        };
        if let Some(w) = waker {
            fail.wake(w);
        }
    }
}

impl Drop for AsyncWaiter {
    fn drop(&mut self) {
        // Case 2 (stepSDK-plan §3.5): a stored result never taken is wiped on drop when marked.
        if self.marked {
            let mut g = self.state.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(Ok(ref mut bytes)) = g.result {
                bytes.wipe();
            }
        }
    }
}

/// Runtime-neutral future for an asynchronous typed provider call (stepSDK-plan §3.5).
///
/// Works on the SDK's confined executor, `tokio`, or any `std::task::Waker`-based executor.
/// Dropping the future cancels and releases the underlying prepared call (handing off release
/// automatically if dropped inside its own completion callback, Case 1).
pub struct AsyncCall<Resp> {
    call: Option<PreparedCall>,
    waiter: Option<Arc<AsyncWaiter>>,
    /// Through a route lease: what may still get a handle for it.
    leased: Option<Box<LeasedCall>>,
    immediate: Option<Result<Resp, Failure>>,
    decode: fn(&[u8]) -> Result<Resp, Failure>,
    marked: bool,
    _marker: PhantomData<fn() -> Resp>,
}

impl<Resp> std::fmt::Debug for AsyncCall<Resp> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AsyncCall").finish()
    }
}

impl<Resp> AsyncCall<Resp> {
    /// Creates an immediately-failing future (e.g. request encoding or `prepare_call` failed).
    pub fn immediate_err(f: Failure) -> Self {
        AsyncCall {
            call: None,
            waiter: None,
            leased: None,
            immediate: Some(Err(f)),
            decode: |_| Err(Failure::module("unreachable")),
            marked: false,
            _marker: PhantomData,
        }
    }

    /// Of a call that was submitted, or of one that waits for a handle of its lease.
    pub(crate) fn begun(
        begun: Option<Submitted>,
        leased: Option<Box<LeasedCall>>,
        decode: fn(&[u8]) -> Result<Resp, Failure>,
        marked: bool,
    ) -> Self {
        let (call, waiter) = begun.unzip();
        AsyncCall { call, waiter, leased, immediate: None, decode, marked, _marker: PhantomData }
    }

    /// Requests cancellation of this in-flight async call (`&self` so Drop waits for active
    /// `cancel`, Case 4).
    pub fn cancel(&self) {
        if let Some(l) = &self.leased {
            l.cancel();
        }
        if let Some(c) = &self.call {
            c.cancel();
        }
    }
}

impl<Resp> Unpin for AsyncCall<Resp> {}

impl<Resp> Future for AsyncCall<Resp> {
    type Output = Result<Resp, Failure>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if let Some(res) = self.immediate.take() {
            return Poll::Ready(res);
        }
        let raw = loop {
            if self.waiter.is_none() {
                if let Some(leased) = &mut self.leased {
                    match ready!(leased.begin(Some(cx.waker()))) {
                        Ok((call, waiter)) => (self.call, self.waiter) = (Some(call), Some(waiter)),
                        Err(f) => {
                            self.leased = None;
                            return Poll::Ready(Err(f));
                        }
                    }
                }
            }
            let Some(waiter) = &self.waiter else {
                return Poll::Ready(Err(Failure::module("AsyncCall polled after completion")));
            };
            // Cloned and dropped outside the lock, for either runs the author's code. The old one may be the last of
            // a task that holds the route set: its close waits for this call's completion, which takes the lock.
            let waker = cx.waker().clone();
            let (raw, old) = {
                let mut g = waiter.state.lock().unwrap_or_else(|p| p.into_inner());
                match g.result.take() {
                    Some(r) => (Some(r), None),
                    None => (None, g.waker.replace(waker)),
                }
            };
            drop(old);
            let Some(raw) = raw else {
                return Poll::Pending;
            };
            // [ROUTE-LEASE R7] Once more, on another handle.
            let again = match (&raw, &mut self.leased) {
                (Err(f), Some(leased)) => leased.tries_again(f),
                _ => false,
            };
            if !again {
                break raw;
            }
            self.waiter = None;
            self.call = None;
        };
        let out = match raw {
            Ok(mut bytes) => {
                let decoded = (self.decode)(&bytes);
                if self.marked {
                    bytes.wipe();
                }
                decoded
            }
            Err(f) => Err(f),
        };
        Poll::Ready(out)
    }
}

pub(crate) fn decode_as<Resp: Typed>(marked: bool) -> fn(&[u8]) -> Result<Resp, Failure> {
    if marked {
        |b| decode_checked_response(b, true)
    } else {
        |b| decode_checked_response(b, false)
    }
}

pub(crate) fn decode_sensitive<Resp: Typed + Wipe>(b: &[u8]) -> Result<Sensitive<Resp>, Failure> {
    decode_checked_response(b, true).map(Sensitive::new)
}

// Subscriptions with G339 1024 delivery bound --------------------------------------------------

/// Callback invoked for each delivered event payload.
pub type EventCallback = Box<dyn Fn(Vec<u8>) + Send + Sync + 'static>;

/// Delivers one event to the author's handler, or names the event that does not decode.
pub(crate) type Deliver = Box<dyn Fn(Vec<u8>) -> Result<(), &'static CStr> + Send + Sync + 'static>;

pub(crate) fn deliver_typed<E: Event + 'static>(
    on_event: impl Fn(E) + Send + Sync + 'static,
) -> Deliver {
    Box::new(move |bytes| {
        let event = decode_checked_response::<E>(&bytes, false).map_err(|_| E::EVENT_ID)?;
        on_event(event);
        Ok(())
    })
}

/// Callback invoked once when a subscription ends (by Runtime, G339 overflow, or a typed event that
/// does not decode).
pub type SubscriptionEndCallback = Box<dyn FnOnce(ErrorCode) + Send + 'static>;

/// Callback invoked when a route ends.
pub type RouteEndCallback = Box<dyn Fn(ErrorCode) + Send + Sync + 'static>;

/// Where a subscription is at the Runtime.
struct Part {
    route_id: u64,
    route: Weak<RouteInner>,
    sub_id: LogosSubscriptionId,
}

/// A carried subscription's move to another handle of its lease. What comes on that one meanwhile waits behind
/// what the old one had received [ROUTE-LEASE R6; G1412].
struct Move {
    route_id: u64,
    events: VecDeque<Vec<u8>>,
    end: Option<ErrorCode>,
}

struct SubQueue {
    part: Part,
    moving: Option<Move>,
    /// The Runtime has the subscription, and its id is known. Nothing is delivered before that.
    admitted: bool,
    events: VecDeque<Vec<u8>>,
    /// The worker runs a handler, or what follows one.
    running: bool,
    overflowed: bool,
    runtime_end: Option<ErrorCode>,
    closed: bool,
    unsubscription: Unsubscription,
}

impl SubQueue {
    /// Takes no event any more, and drops those that wait (IF l.1408). No event is marked [SPEC INTERFACE
    /// §1.2.1], so none is wiped.
    fn close(&mut self) {
        self.closed = true;
        self.events.clear();
    }

    /// Its unsubscription, or the close of the lease that carries it: no handler of it begins any more, its end
    /// handler included.
    fn end_unheard(&mut self) {
        self.unsubscription = Unsubscription::Done;
        self.overflowed = false;
        self.runtime_end = None;
        self.close();
    }

    /// Whether it takes no event any more.
    fn is_over(&self) -> bool {
        self.closed || self.overflowed || self.runtime_end.is_some()
    }
}

/// How far the subscription's unsubscription at the Runtime is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unsubscription {
    /// None was made, or the last one failed.
    Open,
    /// One waits for the Runtime's answer. No other begins.
    Running,
    /// The Runtime answered OK.
    Done,
}

pub(crate) struct SubShared {
    fail: Arc<FailState>,
    silence: Silence,
    delivery_bound: usize,
    /// A route lease's, which moves it from handle to handle: no handle's release ends it.
    carried: bool,
    deliver: Deliver,
    on_end: Mutex<Option<SubscriptionEndCallback>>,
    end_fired: AtomicBool,
    queue: Mutex<SubQueue>,
    cv: Condvar,
    worker: Arc<Worker>,
}

impl SubShared {
    /// Subscribes to `event_id` on `route`, with a worker thread that runs the handlers.
    fn start(
        route: &Route,
        event_id: &CStr,
        delivery_bound: usize,
        carried: bool,
        deliver: Deliver,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<Arc<SubShared>, Failure> {
        route.check_usable()?;
        let route_id = route.inner.id;
        let sub = Arc::new(SubShared {
            fail: Arc::clone(&route.inner.fail),
            silence: route.inner.silence.clone(),
            delivery_bound,
            carried,
            deliver,
            on_end: Mutex::new(on_end),
            end_fired: AtomicBool::new(false),
            queue: Mutex::new(SubQueue {
                part: Part { route_id, route: Arc::downgrade(&route.inner), sub_id: 0 },
                moving: None,
                admitted: false,
                events: VecDeque::new(),
                running: false,
                overflowed: false,
                runtime_end: None,
                closed: false,
                unsubscription: Unsubscription::Open,
            }),
            cv: Condvar::new(),
            worker: Arc::default(),
        });
        // The worker comes first, so a failure to start it leaves nothing to undo at the Runtime.
        let for_loop = Arc::clone(&sub);
        let handle = threads::start(format!("lcn-sub-{route_id}"), move || {
            subscription_delivery_loop(for_loop);
        })?;
        sub.worker.set(handle);
        match route.attach(&sub, event_id) {
            Ok(sub_id) => {
                let mut g = sub.lock_queue();
                g.part.sub_id = sub_id;
                g.admitted = true;
                sub.cv.notify_all();
                drop(g);
                Ok(sub)
            }
            Err(f) => {
                // It was not admitted, so this stops the worker and calls no one.
                sub.stop();
                Err(f)
            }
        }
    }

    /// [ROUTE-LEASE R6; G1412] Moves a carried subscription to the handle `to`: subscribes there, ends it on the
    /// old handle, and puts what came on the new one meanwhile behind what the old one had received.
    ///
    /// A refusal that may not come again leaves it where it is: then this is true. Any other ends it, with that code.
    /// [G1417] So does one that may not come again if `is_last` says so of it, and nothing comes from the old handle any
    /// more: that one's end was reported, or it was released.
    pub(crate) fn carry(
        self: &Arc<Self>,
        event_id: &CStr,
        to: &Route,
        is_last: impl FnOnce() -> bool,
    ) -> bool {
        let (old, old_id) = {
            let mut g = self.lock_queue();
            if g.is_over()
                || g.unsubscription != Unsubscription::Open
                || g.part.route_id == to.inner.id
            {
                return false;
            }
            g.moving = Some(Move { route_id: to.inner.id, events: VecDeque::new(), end: None });
            (g.part.route.upgrade(), g.part.sub_id)
        };
        let next = to.attach(self, event_id);
        let again = matches!(&next, Err(f) if matches!(f.code(),
            ErrorCode::NotAuthorised | ErrorCode::NotReady | ErrorCode::Transport));
        let cut_off = || old.as_ref().is_none_or(|old| old.is_over());
        if again && !(is_last() && cut_off()) {
            let mut g = self.lock_queue();
            g.moving = None;
            if !g.closed {
                return true;
            }
        }
        if let Some(old) = old.filter(|old| old.has_sub(old_id, self)) {
            let _ = old.raw_unsubscribe(old_id);
            old.forget_sub(old_id, self);
        }
        let mut g = self.lock_queue();
        let moved = g.moving.take();
        match next {
            Ok(sub_id) if !g.is_over() => {
                g.part = Part { route_id: to.inner.id, route: Arc::downgrade(&to.inner), sub_id };
                if let Some(m) = moved {
                    g.events.extend(m.events);
                    g.runtime_end = m.end;
                }
            }
            Ok(sub_id) => {
                // It ended meanwhile, and so does the new part.
                drop(g);
                let _ = to.inner.raw_unsubscribe(sub_id);
                to.inner.forget_sub(sub_id, self);
                return false;
            }
            Err(f) if !g.is_over() => g.runtime_end = Some(f.code()),
            Err(_) => {}
        }
        self.cv.notify_all();
        false
    }

    /// Whether [`carry`](Self::carry) to `to` would wait for another thread's operation on one of the handles.
    pub(crate) fn would_wait(&self, to: &Route) -> bool {
        let on = self.lock_queue().part.route.upgrade();
        to.inner.is_busy() || on.is_some_and(|on| on.is_busy())
    }

    /// [ROUTE-LEASE R11, R12] Ends a carried one with its lease, unless it has ended: no handler of it begins any
    /// more but the end's, for which this waits.
    pub(crate) fn finish(&self, code: ErrorCode) {
        {
            let mut g = self.lock_queue();
            if !g.is_over() {
                g.runtime_end = Some(code);
            }
            g.events.clear();
            self.cv.notify_all();
        }
        self.worker.join();
    }

    /// [ROUTE-LEASE R6] Ends a carried one with the close of its lease, which it does not hear.
    pub(crate) fn finish_unheard(&self) {
        self.lock_queue().end_unheard();
        self.cv.notify_all();
        drop(self.on_end.lock().unwrap_or_else(|p| p.into_inner()).take());
    }

    /// Whether it has ended for its consumer.
    pub(crate) fn has_ended(&self) -> bool {
        self.lock_queue().closed || self.end_fired.load(Ordering::SeqCst)
    }

    /// Whether [`finish`](Self::finish) would wait for a handler that runs now, its end handler included.
    pub(crate) fn is_running(&self) -> bool {
        self.lock_queue().running
    }

    pub(crate) fn worker(&self) -> Arc<Worker> {
        Arc::clone(&self.worker)
    }

    pub(crate) fn route_id(&self) -> u64 {
        self.lock_queue().part.route_id
    }

    fn id(&self) -> LogosSubscriptionId {
        self.lock_queue().part.sub_id
    }

    /// Whether this thread is executing one of this subscription's handlers.
    fn in_own_handler(&self) -> bool {
        ACTIVE_SUB.with(|c| std::ptr::eq(c.get(), self))
    }

    fn lock_queue(&self) -> MutexGuard<'_, SubQueue> {
        self.queue.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Asks the Runtime to unsubscribe, after the caller made the state `Running`. The subscription closes
    /// when the answer is OK. After a failure the next unsubscription asks again. True: the route's release
    /// has begun, and it answered for the Runtime.
    ///
    /// After an OK no handler of the subscription begins, its end handler included (A428-SR-11 (b)): an
    /// end that the worker has not taken yet, past the bound or reported by the Runtime, is forgotten. One
    /// the worker has already taken still runs, and an author's unsubscription waits for it as for an
    /// event's handler.
    fn ask_runtime(&self) -> Result<bool, Failure> {
        let (route, id) = {
            let g = self.lock_queue();
            (g.part.route.upgrade(), g.part.sub_id)
        };
        let answer = route.map_or(Ok(true), |route| {
            // Whoever moved a carried one has ended it there.
            if self.carried && !route.has_sub(id, self) {
                return Ok(true);
            }
            let answer = route.raw_unsubscribe(id)?;
            if self.carried {
                route.forget_sub(id, self);
            }
            Ok(answer)
        });
        let mut g = self.lock_queue();
        g.unsubscription = Unsubscription::Open;
        if answer.is_ok() {
            g.end_unheard();
        }
        self.cv.notify_all();
        answer
    }

    /// The author's unsubscription. Until the Runtime answered OK the subscription is the author's, and
    /// the SDK promises them that it loses no event without an end [IMPL]: nothing changes before that.
    ///
    /// It waits for the handler that runs, also when it comes second: after another unsubscription's OK or
    /// the route's release. A second one does not wait where the first may be waiting for this thread [IMPL]
    /// (Fable R1): the handler that the first waits for may itself wait for this thread, in the release of a
    /// call whose completion this is (IF l.2041). A first one waits there too: that is the author's to avoid.
    pub(crate) fn unsubscribe(&self) -> Result<(), Failure> {
        let route_id = self.route_id();
        if is_in_route_handler(route_id) && !self.in_own_handler() {
            return Err(refused(
                "unsubscribe refused inside another handler on its route (INTERFACE l.1937)",
            ));
        }
        let asks = {
            let mut g = self.lock_queue();
            if g.moving.is_some() && !g.closed {
                // The thread that moves it ends it on both handles.
                g.end_unheard();
                self.cv.notify_all();
            }
            match g.unsubscription {
                Unsubscription::Running => {
                    return Err(refused(
                        "another unsubscription of this subscription is in progress",
                    ));
                }
                Unsubscription::Done => false,
                Unsubscription::Open => {
                    g.unsubscription = Unsubscription::Running;
                    true
                }
            }
        };
        let second = !asks || self.ask_runtime()?;
        if !second || !may_be_waited_for() {
            self.worker.join();
        }
        Ok(())
    }

    /// Ends the subscription without the Runtime's answer: its route's release ends it there (IF l.1961),
    /// or it was never admitted.
    fn stop(&self) {
        self.lock_queue().close();
        self.cv.notify_all();
        self.worker.join();
    }

    /// Ends the subscription past its bound: at the Runtime too, unless the author asks it already.
    fn end_overflowed(&self) {
        {
            let mut g = self.lock_queue();
            if g.unsubscription != Unsubscription::Open {
                return;
            }
            g.unsubscription = Unsubscription::Running;
        }
        let _ = self.ask_runtime();
    }

    /// Ends the subscription at an event that does not decode: it cannot be delivered, and neither may
    /// those behind it (IF l.1472). Not after the author's own unsubscription, whose answer decides when
    /// one is in progress, nor after the route's release.
    fn end_undecodable(&self, event: &CStr) {
        {
            let mut g = self.lock_queue();
            while g.unsubscription == Unsubscription::Running && !g.closed {
                g = self.cv.wait(g).unwrap_or_else(|p| p.into_inner());
            }
            if g.closed {
                return;
            }
            g.close();
            g.unsubscription = Unsubscription::Running;
        }
        // The subscription stays ended if this fails.
        let _ = self.ask_runtime();
        let event = event.to_string_lossy();
        panic::log_line(&format!("the event {event} does not decode: its subscription ends"));
        self.fire_end_once(ErrorCode::Module);
    }

    fn fire_end_once(&self, reason: ErrorCode) {
        if self.end_fired.swap(true, Ordering::SeqCst) {
            return;
        }
        let cb = self.on_end.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(f) = cb.filter(|_| !is_silent(&self.silence)) {
            let _guard = RouteCallbackGuard::enter_subscription(self, self.route_id());
            self.fail.guard_callback("subscription end handler", move || f(reason));
        }
    }

    /// Takes an event that came on the route `route_id`.
    fn push_from(&self, route_id: u64, bytes: Vec<u8>) {
        let mut g = self.lock_queue();
        if g.is_over() {
            return;
        }
        let apart = g.moving.as_ref().map_or(0, |m| m.events.len());
        if g.events.len() + apart >= self.delivery_bound {
            // [G339] Exceeded delivery bound: stop accepting, let already-queued events drain,
            // then end subscription MODULE_ERROR.
            g.overflowed = true;
            self.cv.notify_all();
            return;
        }
        if let Some(m) = g.moving.as_mut().filter(|m| m.route_id == route_id) {
            m.events.push_back(bytes);
        } else if g.part.route_id == route_id {
            g.events.push_back(bytes);
            self.cv.notify_one();
        }
    }

    /// Records an end that the Runtime reports on the route `route_id`. False when the subscription had ended
    /// before: the report is another one's, which has got the identifier since.
    fn end_from(&self, route_id: u64, reason: ErrorCode) -> bool {
        let mut g = self.lock_queue();
        if g.is_over() {
            return false;
        }
        if let Some(m) = g.moving.as_mut().filter(|m| m.route_id == route_id) {
            return m.end.replace(reason).is_none();
        }
        if g.part.route_id != route_id {
            return false;
        }
        g.runtime_end = Some(reason);
        self.cv.notify_all();
        true
    }

    #[cfg(test)]
    fn push_event(&self, bytes: Vec<u8>) {
        self.push_from(self.route_id(), bytes);
    }

    #[cfg(test)]
    fn signal_runtime_end(&self, reason: ErrorCode) -> bool {
        self.end_from(self.route_id(), reason)
    }
}

fn subscription_delivery_loop(sub: Arc<SubShared>) {
    panic::guard_thread();
    loop {
        let (route_id, step) = {
            let mut g = sub.lock_queue();
            g.running = false;
            while !g.closed
                && (!g.admitted
                    || (g.events.is_empty() && !g.overflowed && g.runtime_end.is_none()))
            {
                g = sub.cv.wait(g).unwrap_or_else(|p| p.into_inner());
            }
            let step = if let Some(ev) = g.events.pop_front() {
                Ok(ev)
            } else if g.overflowed {
                Err(Some(ErrorCode::Module))
            } else if let Some(rc) = g.runtime_end {
                Err(Some(rc))
            } else {
                Err(None)
            };
            g.running = true;
            (g.part.route_id, step)
        };
        match step {
            Ok(_) if is_silent(&sub.silence) => {}
            Ok(bytes) => {
                let mut delivered = Ok(());
                {
                    let _guard = RouteCallbackGuard::enter_subscription(&sub, route_id);
                    sub.fail.guard_callback("event handler", || delivered = (sub.deliver)(bytes));
                }
                if let Err(event) = delivered {
                    sub.end_undecodable(event);
                    break;
                }
            }
            Err(Some(reason)) => {
                if reason == ErrorCode::Module {
                    sub.end_overflowed();
                }
                sub.fire_end_once(reason);
                break;
            }
            Err(None) => break,
        }
    }
    sub.lock_queue().running = false;
}

/// Active event subscription on a [`Route`]. Unsubscribes on [`Subscription::unsubscribe`] or
/// [`RouteSet::close`].
#[derive(Clone)]
pub struct Subscription {
    inner: Arc<SubShared>,
}

impl std::fmt::Debug for Subscription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Subscription").field("sub_id", &self.inner.id()).finish()
    }
}

impl Subscription {
    /// Subscription identifier assigned by the Runtime.
    pub fn id(&self) -> LogosSubscriptionId {
        self.inner.id()
    }

    /// Unsubscribes from the event. After a success no handler of the subscription begins, the events that
    /// still wait are dropped, and another call answers OK. **After a failure nothing has changed**: events
    /// go on reaching the handler, and the next call asks the Runtime again.
    ///
    /// It is refused with `NOT_READY` while another unsubscription of the same subscription waits for the
    /// Runtime's answer. A handler on the same route may unsubscribe its own subscription only; for another
    /// one it is refused with `NOT_READY` too (IF l.1934-1940).
    ///
    /// An OK comes after the handler that runs has returned (IF l.1416-1419), also when the route's release
    /// or another unsubscription came first, except in the subscription's own handler. One that comes second
    /// does not wait where the first may be waiting for this thread [IMPL]: in a call's completion, a route's
    /// handler, or an operation that re-entered the module. A first one waits there too: in a call's
    /// completion, do not unsubscribe the subscription whose handler drops that call.
    pub fn unsubscribe(&self) -> Result<(), Failure> {
        self.inner.unsubscribe()
    }
}

// Route ----------------------------------------------------------------------------------------

struct RouteInner {
    id: u64,
    raw: *mut LogosRouteHandle,
    /// The operation in progress on `raw`. Every use of the handle holds it, so the handle's
    /// operations are serialized whatever threads they come from [SPEC INTERFACE §2.8].
    operation: Mutex<Operation>,
    operation_done: Condvar,
    /// The release has begun; nothing else begins.
    released: AtomicBool,
    releases: Arc<ReleaseSet>,
    handoff: HandoffFn,
    /// The instance's: a panic in one of the route's handlers fails it.
    fail: Arc<FailState>,
    silence: Silence,
    /// The end that the Runtime reported.
    ended: OnceLock<ErrorCode>,
    on_end: Option<RouteEndCallback>,
    /// What keeps the lease that made the handle from releasing it: its open prepared calls, and the uses that
    /// the lease has given it to.
    holds: Arc<AtomicUsize>,
    subs: Mutex<RouteSubs>,
    /// Keeps raw user_data pointer for `observe_end` / `observe_subscription_end` alive until
    /// `raw_release` returns (so the Runtime finishes all end callbacks before we free it!).
    cb_state: Mutex<Option<usize>>,
}

/// Making it cannot panic, and must not: the Runtime's handle has no owner that releases it before its
/// [`RouteInner`] exists.
#[derive(Default)]
struct RouteSubs {
    /// Every subscription until the release, which waits for their handlers. The identifier of one that
    /// is gone may be another's later. A carried one is taken out where it leaves the handle.
    all: Vec<(LogosSubscriptionId, Arc<SubShared>)>,
    /// The ends reported for none of `all` while a `subscribe` runs: one may be that of the subscription
    /// it makes, which is not in `all` yet. `None` otherwise.
    early_ends: Option<BTreeMap<LogosSubscriptionId, ErrorCode>>,
}

#[derive(Default)]
struct Operation {
    /// The thread it runs on.
    thread: Option<ThreadId>,
    /// `vtable.release` has returned, and `raw` is freed.
    freed: bool,
}

/// The right to one operation on a route handle, given up when dropped. The operation is a use of the
/// instance's [`Bindings`](crate::bindings::Bindings), which ends after it. A release is not one: destroy makes
/// it too.
struct OperationGuard<'a> {
    route: &'a RouteInner,
    _binding: Option<BindingUse<'a>>,
}

impl Drop for OperationGuard<'_> {
    fn drop(&mut self) {
        let mut g = self.route.operation.lock().unwrap_or_else(|p| p.into_inner());
        g.thread = None;
        self.route.operation_done.notify_all();
    }
}

// SAFETY: a route handle is not thread-safe (IF §2.8), but may be used from any thread: `raw` is
// heap-pinned and only used under an `OperationGuard`, one at a time, until `release_once` frees
// it after `vtable.release` returned (which waits for all handlers/end callbacks).
unsafe impl Send for RouteInner {}
// SAFETY: As above.
unsafe impl Sync for RouteInner {}

struct RouteCbState {
    route_id: u64,
    inner: Weak<RouteInner>,
}

unsafe extern "C" fn route_end_trampoline(reason: LogosErrorCode, user_data: *mut c_void) {
    let _ = panic::catch(|| {
        if user_data.is_null() {
            return;
        }
        // SAFETY: `user_data` points to `RouteCbState` which lives until `vtable.release` returns.
        let st = unsafe { &*user_data.cast::<RouteCbState>() };
        if let Some(inner) = st.inner.upgrade() {
            let code = ErrorCode::from_raw(reason).unwrap_or(ErrorCode::Module);
            let _ = inner.ended.set(code);
            let _guard = RouteCallbackGuard::enter(st.route_id);
            if let Some(cb) = &inner.on_end {
                if !is_silent(&inner.silence) {
                    inner.fail.guard_callback("route end handler", || cb(code));
                }
            }
        }
    });
}

unsafe extern "C" fn route_sub_end_trampoline(
    sub_id: LogosSubscriptionId,
    reason: LogosErrorCode,
    user_data: *mut c_void,
) {
    let _ = panic::catch(|| {
        if user_data.is_null() {
            return;
        }
        // SAFETY: `user_data` points to `RouteCbState` which lives until `vtable.release` returns.
        let st = unsafe { &*user_data.cast::<RouteCbState>() };
        if let Some(inner) = st.inner.upgrade() {
            let code = ErrorCode::from_raw(reason).unwrap_or(ErrorCode::Module);
            let mut subs = inner.subs.lock().unwrap_or_else(|p| p.into_inner());
            if !subs.all.iter().any(|(id, s)| *id == sub_id && s.end_from(st.route_id, code)) {
                if let Some(ends) = &mut subs.early_ends {
                    ends.entry(sub_id).or_insert(code);
                }
            }
        }
    });
}

struct SubEventCbState {
    sub: Weak<SubShared>,
    route_id: u64,
}

unsafe extern "C" fn sub_event_trampoline(
    _event_name: *const c_char,
    cbor_data: *const u8,
    cbor_data_len: usize,
    user_data: *mut c_void,
) {
    let _ = panic::catch(|| {
        if user_data.is_null() {
            return;
        }
        // SAFETY: `user_data` points to `SubEventCbState` kept alive until unsubscribe/release.
        let st = unsafe { &*user_data.cast::<SubEventCbState>() };
        let Some(sub) = st.sub.upgrade() else {
            return;
        };
        let bytes = if cbor_data_len == 0 || cbor_data.is_null() {
            Vec::new()
        } else {
            // SAFETY: `cbor_data` holds `cbor_data_len` bytes for the duration of this callback.
            unsafe { std::slice::from_raw_parts(cbor_data, cbor_data_len) }.to_vec()
        };
        sub.push_from(st.route_id, bytes);
    });
}

impl RouteInner {
    fn new(
        handle: LogosRouteHandle,
        releases: Arc<ReleaseSet>,
        handoff: HandoffFn,
        fail: Arc<FailState>,
        on_end: Option<RouteEndCallback>,
    ) -> Self {
        RouteInner {
            id: NEXT_HANDLE_ID.fetch_add(1, Ordering::Relaxed),
            raw: Box::into_raw(Box::new(handle)),
            operation: Mutex::default(),
            operation_done: Condvar::new(),
            released: AtomicBool::new(false),
            releases,
            handoff,
            fail,
            silence: None,
            ended: OnceLock::new(),
            on_end,
            holds: Arc::default(),
            subs: Mutex::default(),
            cb_state: Mutex::new(None),
        }
    }

    fn lock_subs(&self) -> MutexGuard<'_, RouteSubs> {
        self.subs.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Nothing comes from it any more: its end was reported [SPEC INTERFACE l.1435], or it was released.
    fn is_over(&self) -> bool {
        self.ended.get().is_some() || self.released.load(Ordering::SeqCst)
    }

    fn has_sub(&self, id: LogosSubscriptionId, sub: &SubShared) -> bool {
        self.lock_subs().all.iter().any(|(i, s)| *i == id && std::ptr::eq(&raw const **s, sub))
    }

    /// Takes a carried subscription out, which has left this handle.
    fn forget_sub(&self, id: LogosSubscriptionId, sub: &SubShared) {
        let mut taken = None;
        let mut g = self.lock_subs();
        if let Some(i) =
            g.all.iter().position(|(i, s)| *i == id && std::ptr::eq(&raw const **s, sub))
        {
            taken = Some(g.all.swap_remove(i));
        }
        drop(g);
        drop(taken);
    }

    /// Waits for the handle's other operations and begins one. Refused once the release has begun,
    /// on a thread whose own operation is still in progress (a call that re-entered the module), which
    /// could only wait for itself, and once destroy has ended the instance's uses of its routes.
    fn begin_operation(&self) -> Result<OperationGuard<'_>, Failure> {
        let mut g = self.operation.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            if self.released.load(Ordering::SeqCst) {
                return Err(refused("route handle has been released"));
            }
            match g.thread {
                None => {
                    g.thread = Some(std::thread::current().id());
                    drop(g);
                    let mut operation = OperationGuard { route: self, _binding: None };
                    operation._binding = Some(self.fail.bindings.begin_use()?);
                    return Ok(operation);
                }
                Some(t) if t == std::thread::current().id() => {
                    return Err(refused(
                        "route operation refused inside another operation on its handle \
                         (INTERFACE l.1935)",
                    ));
                }
                Some(_) => {
                    g = self.operation_done.wait(g).unwrap_or_else(|p| p.into_inner());
                }
            }
        }
    }

    /// Whether this thread is inside an operation on the handle.
    fn in_operation(&self) -> bool {
        let g = self.operation.lock().unwrap_or_else(|p| p.into_inner());
        g.thread == Some(std::thread::current().id())
    }

    /// Whether an operation is in progress, which another one would wait for.
    fn is_busy(&self) -> bool {
        self.operation.lock().unwrap_or_else(|p| p.into_inner()).thread.is_some()
    }

    /// Unsubscribes at the Runtime. True: the release has begun, which ends every subscription (IF l.1961)
    /// and waits for their handlers (IF l.1434), and it answers OK for it.
    fn raw_unsubscribe(&self, sub_id: LogosSubscriptionId) -> Result<bool, Failure> {
        let _operation = match self.begin_operation() {
            Ok(g) => g,
            Err(_) if self.released.load(Ordering::SeqCst) => return Ok(true),
            Err(f) => return Err(f),
        };
        // SAFETY: `self.raw` passed `check_route_handle` and stays alive until `release_once`.
        let r = unsafe {
            let vt = &*(*self.raw).vtable;
            let unsub = vt.unsubscribe.expect("checked");
            unsub(self.raw, sub_id)
        };
        // SAFETY: `r` is the status returned by `unsubscribe`.
        unsafe { read_status(r) }.map(|()| false)
    }

    /// Releases the handle, waiting for the operation in progress. Another thread's release is
    /// waited for as well: whoever called may go on to free what the handle's callbacks use. Only the
    /// author's `release` passes `second_waits` false, where the first release may wait for this thread.
    fn release_once(&self, second_waits: bool) {
        let me = std::thread::current().id();
        let first = !self.released.swap(true, Ordering::SeqCst);
        if !first && !second_waits {
            return;
        }
        {
            let mut g = self.operation.lock().unwrap_or_else(|p| p.into_inner());
            // Operations that wait are refused now: a subscription's worker may be one of them,
            // and it is joined below.
            self.operation_done.notify_all();
            while g.thread.is_some() && !g.freed {
                if g.thread == Some(me) {
                    if !first {
                        return;
                    }
                    panic::fatal("a route was released inside an operation on its handle");
                }
                g = self.operation_done.wait(g).unwrap_or_else(|p| p.into_inner());
            }
            if g.freed {
                return;
            }
            g.thread = Some(me);
        }
        let _operation = OperationGuard { route: self, _binding: None };
        let _inside = InOperation::enter();
        // Every subscription's handlers return before the route handle's release (IF §2.5), which ends the
        // subscription at the Runtime (IF l.1961), whatever became of an unsubscription.
        let subs = std::mem::take(&mut self.lock_subs().all);
        for (_, s) in subs {
            if s.carried {
                continue;
            }
            s.stop();
            if s.worker.is_current() {
                // A set closed by the subscription's own handler: a later close waits for it.
                self.releases.keep_worker(Arc::clone(&s.worker));
            }
        }
        // SAFETY: `self.raw` is pinned and `release` waits for all active handlers/end callbacks.
        let release_fn = unsafe { (*(*self.raw).vtable).release };
        if let Some(f) = release_fn {
            let _ = panic::catch(|| {
                // SAFETY: called once per route handle.
                unsafe { f(self.raw) };
            });
        }
        // Now that `release` returned, no end callback can run again; free `RouteCbState` & `raw`.
        if let Some(addr) = self.cb_state.lock().unwrap_or_else(|p| p.into_inner()).take() {
            // SAFETY: allocated by `Box::into_raw(Box::new(RouteCbState))`.
            unsafe { drop(Box::from_raw(addr as *mut RouteCbState)) };
        }
        // SAFETY: allocated by `Box::into_raw(Box::new(LogosRouteHandle))`.
        unsafe { drop(Box::from_raw(self.raw)) };
        self.operation.lock().unwrap_or_else(|p| p.into_inner()).freed = true;
    }
}

/// A materialized route's handle is gone by now: its [`RouteSet`] holds it until it has released it. So
/// the references that the callbacks above take are never the last to a handle in use, whatever the
/// module drops meanwhile, and no release runs inside one [SPEC INTERFACE §2.5].
impl Drop for RouteInner {
    fn drop(&mut self) {
        self.release_once(true);
    }
}

/// Materialized route to a provider module [SPEC INTERFACE §2.5, §2.8, §2.9.1].
///
/// It may be shared between threads. Its operations are serialized, as §2.8 asks of one handle's
/// caller: one waits for another thread's, a synchronous call's whole duration included. Submitting
/// or cancelling a prepared call is no operation of the route. Work that must not wait for a
/// blocking call elsewhere (the module thread's) uses a route of its own.
#[derive(Clone)]
pub struct Route {
    inner: Arc<RouteInner>,
    /// Keep `SubEventCbState` boxes alive for the route's lifetime so late events before
    /// `vtable.release` returns never see freed `user_data`.
    sub_cbs: Arc<Mutex<Vec<usize>>>,
}

impl std::fmt::Debug for Route {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Route").field("id", &self.inner.id).finish()
    }
}

/// For the lease that holds the handle.
impl Route {
    pub(crate) fn id(&self) -> u64 {
        self.inner.id
    }

    /// The end that the Runtime reported.
    pub(crate) fn ended(&self) -> Option<ErrorCode> {
        self.inner.ended.get().copied()
    }

    /// Keeps the lease from releasing the handle until dropped.
    pub(crate) fn hold(&self) -> Hold {
        Hold::new(&self.inner.holds)
    }

    /// Whether nothing uses the handle: no operation, and no prepared call that is not released.
    pub(crate) fn is_idle(&self) -> bool {
        self.inner.holds.load(Ordering::SeqCst) == 0 && !self.inner.is_busy()
    }

    /// Whether this thread is inside an operation on the handle.
    pub(crate) fn in_operation(&self) -> bool {
        self.inner.in_operation()
    }

    /// Whether the handle has had a subscription that its consumer made on it, for whose handler its release waits.
    pub(crate) fn has_own_subs(&self) -> bool {
        self.inner.lock_subs().all.iter().any(|(_, s)| !s.carried)
    }

    /// Whether this thread runs a handler of the route, where the handle takes no call.
    pub(crate) fn in_own_handler(&self) -> bool {
        is_in_route_handler(self.inner.id)
    }

    /// Releases a handle that no route set holds.
    pub(crate) fn release_unlisted(&self) {
        self.inner.release_once(true);
        free_sub_cbs(&self.sub_cbs);
    }

    /// A subscription that a lease carries.
    pub(crate) fn subscribe_carried(
        &self,
        event_id: &CStr,
        deliver: Deliver,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<Arc<SubShared>, Failure> {
        SubShared::start(self, event_id, MAX_SUBSCRIPTION_DELIVERIES, true, deliver, on_end)
    }
}

/// Frees the `SubEventCbState`s of a route whose `vtable.release` has returned.
fn free_sub_cbs(list: &Mutex<Vec<usize>>) {
    for addr in std::mem::take(&mut *list.lock().unwrap_or_else(|p| p.into_inner())) {
        // SAFETY: allocated by `Box::into_raw(Box::new(SubEventCbState))` and unreachable
        // now that `vtable.release` has returned.
        unsafe { drop(Box::from_raw(addr as *mut SubEventCbState)) };
    }
}

impl Route {
    fn check_usable(&self) -> Result<(), Failure> {
        if is_in_route_handler(self.inner.id) {
            return Err(refused(
                "route operation refused inside its own handler (INTERFACE l.1935)",
            ));
        }
        if self.inner.released.load(Ordering::SeqCst) {
            return Err(refused("route handle has been released"));
        }
        Ok(())
    }

    /// Synchronous blocking call on this route.
    ///
    /// Refused with `ErrorCode::NotReady` if called from inside this route's own handler OR from
    /// a confined module thread (stepSDK-plan §3.3).
    ///
    /// The response is a copy the caller owns: a marked one is the caller's to wipe, as
    /// [`call_typed`](Route::call_typed) does [SPEC INTERFACE §1.4.1].
    pub fn call_raw(&self, method: &str, params: &[u8]) -> Result<Vec<u8>, Failure> {
        self.check_usable()?;
        if is_on_any_module_thread() {
            return Err(may_not_block("route call"));
        }
        let c_method = CString::new(method)
            .map_err(|_| Failure::new(ErrorCode::InvalidParams, "method contains NUL"))?;
        let _operation = self.inner.begin_operation()?;
        let mut out_ptr: *mut u8 = std::ptr::null_mut();
        let mut out_len: usize = 0;
        // SAFETY: `self.inner.raw` passed `check_route_handle`.
        let r = unsafe {
            let vt = &*(*self.inner.raw).vtable;
            let call = vt.call.expect("checked");
            call(
                self.inner.raw,
                c_method.as_ptr(),
                params.as_ptr(),
                params.len(),
                &mut out_ptr,
                &mut out_len,
            )
        };
        if r.code != ErrorCode::Ok.raw() {
            // SAFETY: `r` is the status returned by `vtable.call`.
            return match unsafe { read_status(r) } {
                Ok(()) => Err(Failure::module("route call failed")),
                Err(f) => Err(f),
            };
        }
        let bytes = if out_len == 0 {
            Vec::new()
        } else if out_ptr.is_null() {
            return Err(Failure::module("route call returned null buffer with nonzero length"));
        } else {
            // SAFETY: `out_ptr` has `out_len` readable bytes until `release_response`.
            unsafe { std::slice::from_raw_parts(out_ptr, out_len) }.to_vec()
        };
        if !out_ptr.is_null() {
            // SAFETY: releasing Runtime-allocated response buffer via `release_response`.
            unsafe {
                let vt = &*(*self.inner.raw).vtable;
                let rel = vt.release_response.expect("checked");
                rel(self.inner.raw, out_ptr, out_len);
            }
        }
        Ok(bytes)
    }

    /// Synchronous typed call on this route.
    pub fn call_typed<Req: Typed, Resp: Typed>(
        &self,
        method: &str,
        req: &Req,
        sensitive_req: bool,
        sensitive_resp: bool,
    ) -> Result<Resp, Failure> {
        let mut req_bytes = encode_checked_request(req, sensitive_req)?;
        let res = self.call_raw(method, &req_bytes);
        if sensitive_req {
            req_bytes.wipe();
        }
        let mut resp_bytes = res?;
        let out = decode_checked_response::<Resp>(&resp_bytes, sensitive_resp);
        if sensitive_resp {
            resp_bytes.wipe();
        }
        out
    }

    /// Prepares an asynchronous raw CBOR call on this route (callback form). `on_done` owns the
    /// response it gets: a marked one is its to wipe. A failed instance does not run it.
    pub fn prepare_raw(
        &self,
        method: &str,
        params: &[u8],
        timeout_ms: Option<u64>,
        marked: bool,
        on_done: impl FnOnce(RawCallResult) + Send + 'static,
    ) -> Result<PreparedCall, Failure> {
        // A response that `on_done` does not get is wiped either way.
        let _ = marked;
        let silence = self.inner.silence.clone();
        let handler = Box::new(move |outcome: RawCallResult| match outcome {
            Ok(mut bytes) if is_silent(&silence) => bytes.wipe(),
            Err(_) if is_silent(&silence) => {}
            outcome => on_done(outcome),
        });
        self.prepare(method, params, timeout_ms, OnDone::Handler(handler))
    }

    fn prepare(
        &self,
        method: &str,
        params: &[u8],
        timeout_ms: Option<u64>,
        on_done: OnDone,
    ) -> Result<PreparedCall, Failure> {
        self.check_usable()?;
        let c_method = CString::new(method)
            .map_err(|_| Failure::new(ErrorCode::InvalidParams, "method contains NUL"))?;
        // Before the operation, so that a failed preparation drops what the handler captured after it: that may
        // be the last reference to the route set, or close it, and no close waits for it.
        let mut callback = None;
        let _operation = self.inner.begin_operation()?;
        let preparing = self.inner.releases.prepare()?;
        let call_id = preparing.id;
        let state =
            CompletionBox { call_id, fail: Arc::clone(&self.inner.fail), on_done: Some(on_done) };
        let user_data = callback.insert(CallbackState::new(state)).user_data();
        let opts = LogosAsyncOptions {
            abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
            struct_size: size_of::<LogosAsyncOptions>(),
            has_timeout: timeout_ms.is_some(),
            timeout_ms: timeout_ms.unwrap_or(0),
        };
        let callbacks = LogosAsyncCallbacks {
            abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
            struct_size: size_of::<LogosAsyncCallbacks>(),
            complete: Some(consumer_complete_trampoline),
            user_data,
        };
        let mut raw_call = LogosAsyncCall { vtable: std::ptr::null(), state: std::ptr::null_mut() };
        // SAFETY: `self.inner.raw` passed `check_route_handle`.
        let r = unsafe {
            let vt = &*(*self.inner.raw).vtable;
            let prep = vt.prepare_call.expect("checked");
            prep(
                self.inner.raw,
                c_method.as_ptr(),
                params.as_ptr(),
                params.len(),
                &opts,
                &callbacks,
                &mut raw_call,
            )
        };
        if r.code != ErrorCode::Ok.raw() {
            // SAFETY: reading returned status.
            return match unsafe { read_status(r) } {
                Ok(()) => Err(Failure::module("prepare_call failed")),
                Err(f) => Err(f),
            };
        }
        // SAFETY: validating returned `raw_call`.
        unsafe { check_async_call_vtable(&raw_call)? };
        preparing.register(raw_call, &mut callback, Some(self.hold()))?;
        Ok(PreparedCall {
            inner: Arc::new(PreparedCallInner {
                call_id,
                releases: Arc::clone(&self.inner.releases),
                handoff: Arc::clone(&self.inner.handoff),
                released: AtomicBool::new(false),
            }),
        })
    }

    /// Prepares an asynchronous typed call on this route (callback form).
    pub fn prepare_typed<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &str,
        req: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
        sensitive_resp: bool,
        on_done: impl FnOnce(Result<Resp, Failure>) + Send + 'static,
    ) -> Result<PreparedCall, Failure> {
        let mut req_bytes = encode_checked_request(req, sensitive_req)?;
        let res = self.prepare_raw(method, &req_bytes, timeout_ms, sensitive_resp, move |raw| {
            let decoded = match raw {
                Ok(mut b) => {
                    let r = decode_checked_response::<Resp>(&b, sensitive_resp);
                    if sensitive_resp {
                        b.wipe();
                    }
                    r
                }
                Err(f) => Err(f),
            };
            on_done(decoded);
        });
        if sensitive_req {
            req_bytes.wipe();
        }
        res
    }

    /// Starts an asynchronous typed call on this route, returning a runtime-neutral [`AsyncCall`]
    /// future.
    pub fn call_async_typed<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &str,
        req: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
        sensitive_resp: bool,
    ) -> AsyncCall<Resp> {
        let mut req_bytes = match encode_checked_request(req, sensitive_req) {
            Ok(b) => b,
            Err(f) => return AsyncCall::immediate_err(f),
        };
        let begun = self.submit_async(method, &req_bytes, timeout_ms, sensitive_resp);
        if sensitive_req {
            req_bytes.wipe();
        }
        match begun {
            Ok(b) => {
                AsyncCall::begun(Some(b), None, decode_as::<Resp>(sensitive_resp), sensitive_resp)
            }
            Err(f) => AsyncCall::immediate_err(f),
        }
    }

    /// Prepares and submits a call for an [`AsyncCall`].
    pub(crate) fn submit_async(
        &self,
        method: &str,
        params: &[u8],
        timeout_ms: Option<u64>,
        marked: bool,
    ) -> Result<Submitted, Failure> {
        let waiter = AsyncWaiter::new(marked);
        let on_done = OnDone::Task(Arc::clone(&waiter));
        let call = self.prepare(method, params, timeout_ms, on_done)?;
        call.submit();
        Ok((call, waiter))
    }

    /// Starts an asynchronous sensitive-response call, wrapping the response in [`Sensitive<Resp>`].
    pub fn call_async_sensitive<Req: Typed, Resp: Typed + Wipe + 'static>(
        &self,
        method: &str,
        req: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
    ) -> AsyncCall<Sensitive<Resp>> {
        let mut req_bytes = match encode_checked_request(req, sensitive_req) {
            Ok(b) => b,
            Err(f) => return AsyncCall::immediate_err(f),
        };
        let begun = self.submit_async(method, &req_bytes, timeout_ms, true);
        if sensitive_req {
            req_bytes.wipe();
        }
        match begun {
            Ok(b) => AsyncCall::begun(Some(b), None, decode_sensitive::<Resp>, true),
            Err(f) => AsyncCall::immediate_err(f),
        }
    }

    /// Subscribes to raw CBOR event `event_id` with G339's 1024-event delivery bound.
    pub fn subscribe_raw(
        &self,
        event_id: &CStr,
        on_event: EventCallback,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<Subscription, Failure> {
        self.subscribe_raw_bounded(event_id, MAX_SUBSCRIPTION_DELIVERIES, on_event, on_end)
    }

    /// Subscribes to raw CBOR event `event_id` with an explicit delivery bound.
    pub fn subscribe_raw_bounded(
        &self,
        event_id: &CStr,
        delivery_bound: usize,
        on_event: EventCallback,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<Subscription, Failure> {
        let deliver: Deliver = Box::new(move |bytes| {
            on_event(bytes);
            Ok(())
        });
        self.subscribe_deliver(event_id, delivery_bound, deliver, on_end)
    }

    fn subscribe_deliver(
        &self,
        event_id: &CStr,
        delivery_bound: usize,
        deliver: Deliver,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<Subscription, Failure> {
        let bound = delivery_bound.max(1);
        let inner = SubShared::start(self, event_id, bound, false, deliver, on_end)?;
        Ok(Subscription { inner })
    }

    /// Subscribes `sub` to `event_id` on this handle, whose release then ends it.
    fn attach(
        &self,
        sub: &Arc<SubShared>,
        event_id: &CStr,
    ) -> Result<LogosSubscriptionId, Failure> {
        self.check_usable()?;
        // Held until the subscription is recorded, so a release finds it.
        let _operation = self.inner.begin_operation()?;
        // An event that arrives inside `subscribe` already reaches the queue. The worker begins with
        // it once the id is known.
        let state = SubEventCbState { sub: Arc::downgrade(sub), route_id: self.inner.id };
        let cb_ptr = Box::into_raw(Box::new(state));
        let mut sub_id: LogosSubscriptionId = 0;
        // The binding may end the subscription before it is recorded below (IF l.1478).
        self.inner.lock_subs().early_ends = Some(BTreeMap::new());
        // SAFETY: `self.inner.raw` passed `check_route_handle`; `event_id` is NUL-terminated.
        let r = unsafe {
            let vt = &*(*self.inner.raw).vtable;
            let sub_fn = vt.subscribe.expect("checked");
            sub_fn(
                self.inner.raw,
                event_id.as_ptr(),
                Some(sub_event_trampoline),
                cb_ptr.cast::<c_void>(),
                &mut sub_id,
            )
        };
        if r.code != ErrorCode::Ok.raw() {
            // The status first, before anything else runs on this thread (IF l.1786-1787).
            // SAFETY: reading returned status.
            let failure = unsafe { read_status(r) }
                .err()
                .unwrap_or_else(|| Failure::module("subscribe failed"));
            self.inner.lock_subs().early_ends = None;
            // SAFETY: a failed `subscribe` does not invoke the handler (INTERFACE §2.5).
            unsafe { drop(Box::from_raw(cb_ptr)) };
            return Err(failure);
        }
        // `sub_cbs` keeps the handler's state until the route's release has returned [SPEC INTERFACE
        // §2.5]. No path from here on frees it earlier.
        self.sub_cbs.lock().unwrap_or_else(|p| p.into_inner()).push(cb_ptr as usize);
        let mut subs = self.inner.lock_subs();
        subs.all.push((sub_id, Arc::clone(sub)));
        if let Some(reason) = subs.early_ends.take().and_then(|mut ends| ends.remove(&sub_id)) {
            sub.end_from(self.inner.id, reason);
        }
        Ok(sub_id)
    }

    /// Subscribes to a typed [`Event`] on this route. An event that does not decode ends the
    /// subscription with `MODULE_ERROR`: neither it nor the events behind it are delivered [G339].
    pub fn subscribe<E: Event + 'static>(
        &self,
        on_event: impl Fn(E) + Send + Sync + 'static,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<Subscription, Failure> {
        let deliver = deliver_typed(on_event);
        self.subscribe_deliver(E::EVENT_ID, MAX_SUBSCRIPTION_DELIVERIES, deliver, on_end)
    }

    /// Releases this route handle explicitly, after the operation in progress on another thread
    /// (defers if called from inside its own handler, or inside its own operation).
    ///
    /// When it returns the route's handlers have returned (IF l.1434), also when another thread's release
    /// came first. A second release does not wait for that one where it may be waiting for this thread
    /// [IMPL] (Fable R1): in a call's completion, a handler of another route, or an operation that re-entered
    /// the module. A first release waits there too: in a call's completion, do not release the route whose
    /// handler drops that call.
    pub fn release(&self) {
        if is_in_route_handler(self.inner.id) || self.inner.in_operation() {
            let inner = Arc::clone(&self.inner);
            let _ = (self.inner.handoff)(Box::new(move || {
                inner.release_once(true);
            }));
        } else {
            self.inner.release_once(!may_be_waited_for());
        }
    }
}

// What a generated client calls through ---------------------------------------------------------

pub(crate) mod sealed {
    pub trait Sealed {}
}

/// What a generated client makes its calls through: a [`Route`], or a [`RouteLease`](crate::lease::RouteLease). The
/// arguments are what the generator knows of a method: its name, and whether its request and its response are marked.
pub trait Callee: sealed::Sealed + Clone {
    /// What a subscription made through it is.
    type Subscription;

    /// A blocking call.
    fn call_typed<Req: Typed, Resp: Typed>(
        &self,
        method: &str,
        request: &Req,
        sensitive_req: bool,
        sensitive_resp: bool,
    ) -> Result<Resp, Failure>;

    /// The same as a future.
    fn call_async_typed<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
        sensitive_resp: bool,
    ) -> AsyncCall<Resp>;

    /// The same with a marked response.
    fn call_async_sensitive<Req: Typed, Resp: Typed + Wipe + 'static>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
    ) -> AsyncCall<Sensitive<Resp>>;

    /// A call for [`PreparedCall::submit`], with a completion handler.
    fn prepare_typed<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
        sensitive_resp: bool,
        on_done: impl FnOnce(Result<Resp, Failure>) + Send + 'static,
    ) -> Result<PreparedCall, Failure>;

    /// A subscription.
    fn subscribe<E: Event + 'static>(
        &self,
        on_event: impl Fn(E) + Send + Sync + 'static,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<Self::Subscription, Failure>;
}

impl sealed::Sealed for Route {}

impl Callee for Route {
    type Subscription = Subscription;

    fn call_typed<Req: Typed, Resp: Typed>(
        &self,
        method: &str,
        request: &Req,
        sensitive_req: bool,
        sensitive_resp: bool,
    ) -> Result<Resp, Failure> {
        Route::call_typed(self, method, request, sensitive_req, sensitive_resp)
    }

    fn call_async_typed<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
        sensitive_resp: bool,
    ) -> AsyncCall<Resp> {
        Route::call_async_typed(self, method, request, timeout_ms, sensitive_req, sensitive_resp)
    }

    fn call_async_sensitive<Req: Typed, Resp: Typed + Wipe + 'static>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
    ) -> AsyncCall<Sensitive<Resp>> {
        Route::call_async_sensitive(self, method, request, timeout_ms, sensitive_req)
    }

    fn prepare_typed<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &str,
        request: &Req,
        timeout_ms: Option<u64>,
        sensitive_req: bool,
        sensitive_resp: bool,
        on_done: impl FnOnce(Result<Resp, Failure>) + Send + 'static,
    ) -> Result<PreparedCall, Failure> {
        let (sreq, sresp) = (sensitive_req, sensitive_resp);
        Route::prepare_typed(self, method, request, timeout_ms, sreq, sresp, on_done)
    }

    fn subscribe<E: Event + 'static>(
        &self,
        on_event: impl Fn(E) + Send + Sync + 'static,
        on_end: Option<SubscriptionEndCallback>,
    ) -> Result<Subscription, Failure> {
        Route::subscribe(self, on_event, on_end)
    }
}

// RouteSet -------------------------------------------------------------------------------------

/// One opened route returned by [`RouteSet::open_route`].
#[derive(Debug)]
pub struct OpenedRoute {
    /// Route record returned by Runtime Control `establish_route`.
    pub record: RouteRecord,
    /// Materialized route handle (or the materialization failure for this route).
    pub handle: Result<Route, Failure>,
}

/// Hands a release over to a confined module's thread, else to the set's service thread.
fn handoff_to(poster: Option<&Poster>, service: &Arc<ServiceThread>) -> HandoffFn {
    if let Some(poster) = poster {
        let poster = poster.clone();
        return Arc::new(move |task| poster.post_internal(task));
    }
    let service = Arc::clone(service);
    Arc::new(move |task| service.post(task).is_ok())
}

fn released_binding() -> Failure {
    refused("remote Runtime Control binding has been released")
}

fn closed_set() -> Failure {
    Failure::new(ErrorCode::InvalidParams, "route set already closed")
}

/// Result of [`RouteSet::open_route`].
#[derive(Debug)]
pub struct OpenedRoutes {
    /// Whether Runtime Control reported partial route establishment.
    pub partial: bool,
    /// Materialized routes in the order returned by `establish_route`.
    pub routes: Vec<OpenedRoute>,
}

/// Per-instance consumer set managing routes, prepared calls, and Runtime Control calls
/// (stepSDK-plan §3.5; G339, G464).
///
/// Closing the set (or dropping it) releases every adopted prepared call, unsubscribes every
/// subscription, and releases every materialized route handle before `_MODULE_destroy` returns
/// (IF l.2005).
pub struct RouteSet {
    core: Arc<SetCore>,
}

/// The Runtime Control binding that a route set is over.
pub(crate) enum RcSource {
    /// The module's own: its address.
    Own(usize),
    /// One that [`RouteSet::connect_remote`] gave. Each operation holds it only while it runs.
    Remote(Arc<RemoteBindingCore>),
}

/// One use of a set's Runtime Control binding.
pub(crate) struct RcUse<'a> {
    raw: *const LogosRuntimeControlBinding,
    // In this order: the instance's use is the last to end.
    _remote: Option<RemoteUseGuard<'a>>,
    _binding: BindingUse<'a>,
}

/// What a set's close needs. The instance has it too, until that close is all done: the set may be gone by
/// then, or be held by a detached lane's job.
pub(crate) struct SetCore {
    rc: RcSource,
    /// A confined module's thread, where a lease's callbacks run.
    poster: Option<Poster>,
    handoff: HandoffFn,
    releases: Arc<ReleaseSet>,
    service: Arc<ServiceThread>,
    fail: Arc<FailState>,
    routes: Mutex<Vec<Route>>,
    sub_cbs_all: Mutex<Vec<Arc<Mutex<Vec<usize>>>>>,
    leases: Mutex<Vec<Arc<LeaseCore>>>,
    closing: Mutex<Closing>,
    closing_done: Condvar,
}

/// How far a route set's close is.
#[derive(Default)]
struct Closing {
    /// The thread of the first close, once that has begun.
    closer: Option<ThreadId>,
    /// The first close is over.
    done: bool,
    #[cfg(test)]
    waiting: usize,
}

/// The first close, over when dropped: whoever waits for it goes on whatever became of it.
struct FirstClose<'a>(&'a SetCore);

impl Drop for FirstClose<'_> {
    fn drop(&mut self) {
        self.0.lock_closing().done = true;
        self.0.closing_done.notify_all();
    }
}

impl std::fmt::Debug for RouteSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RouteSet").finish()
    }
}

impl RouteSet {
    /// Creates a `RouteSet` over a shared-mode module's [`Services`].
    pub fn new(services: Services) -> Result<Self, Failure> {
        let fail = services.fail_state();
        let binding = fail.bindings.begin_use()?;
        let rc = services.runtime_control_in(&binding);
        // SAFETY: validating Runtime Control binding.
        unsafe { check_runtime_control(rc)? };
        let service = Arc::new(ServiceThread::new("routeset"));
        let handoff = handoff_to(None, &service);
        Ok(Self::with(RcSource::Own(rc as usize), None, service, handoff, Arc::clone(fail)))
    }

    /// Creates a `RouteSet` over a confined-mode module's [`ConfinedServices`].
    pub fn new_confined(services: &ConfinedServices) -> Result<Self, Failure> {
        let fail = services.fail_state();
        let binding = fail.bindings.begin_use()?;
        let rc = services.runtime_control_in(&binding);
        // SAFETY: validating Runtime Control binding.
        unsafe { check_runtime_control(rc)? };
        let poster: Poster = services.poster();
        let service = Arc::new(ServiceThread::new("routeset-confined"));
        let handoff = handoff_to(Some(&poster), &service);
        let own = RcSource::Own(rc as usize);
        Ok(Self::with(own, Some(poster), service, handoff, Arc::clone(fail)))
    }

    /// [IMPL] For a host app's bridge, a confined module whose routes are used on threads of its own: what their leases
    /// have to tell is told on the thread that found it, and not on the module's.
    pub(crate) fn new_for_host(services: &ConfinedServices) -> Result<Self, Failure> {
        let fail = services.fail_state();
        let binding = fail.bindings.begin_use()?;
        let rc = services.runtime_control_in(&binding);
        // SAFETY: validating Runtime Control binding.
        unsafe { check_runtime_control(rc)? };
        let service = Arc::new(ServiceThread::new("routeset-host"));
        let handoff = handoff_to(None, &service);
        Ok(Self::with(RcSource::Own(rc as usize), None, service, handoff, Arc::clone(fail)))
    }

    /// Creates a `RouteSet` over a remote Runtime Control binding [ROUTE-LEASE R11]. Each operation holds the
    /// binding only while it runs. The binding's release closes the set, which from then on answers `NOT_READY`.
    pub fn over(binding: &RemoteBinding) -> Result<Self, Failure> {
        let remote = &binding.core;
        let service = Arc::new(ServiceThread::new("routeset-remote"));
        let handoff = handoff_to(remote.poster.as_ref(), &service);
        let source = RcSource::Remote(Arc::clone(remote));
        let fail = Arc::clone(&remote.fail);
        let set = Self::with(source, remote.poster.clone(), service, handoff, fail);
        // On a refusal the drop closes the set, which has nothing yet.
        remote.add_set(&set.core)?;
        Ok(set)
    }

    pub(crate) fn with(
        rc: RcSource,
        poster: Option<Poster>,
        service: Arc<ServiceThread>,
        handoff: HandoffFn,
        fail: Arc<FailState>,
    ) -> Self {
        let core = Arc::new(SetCore {
            rc,
            poster,
            handoff,
            releases: Arc::new(ReleaseSet::new()),
            service,
            fail,
            routes: Mutex::default(),
            sub_cbs_all: Mutex::default(),
            leases: Mutex::default(),
            closing: Mutex::default(),
            closing_done: Condvar::new(),
        });
        core.fail.bindings.add_set(Arc::clone(&core));
        RouteSet { core }
    }

    pub(crate) fn core(&self) -> &Arc<SetCore> {
        &self.core
    }

    /// Synchronous raw Runtime Control call (refused on a confined module thread per §3.3).
    pub fn call_rc_raw(&self, method: &str, params: &[u8]) -> Result<Vec<u8>, Failure> {
        self.core.call_rc(method, params, false)
    }

    /// Synchronous typed Runtime Control call.
    pub fn call_rc_typed<Req: Typed, Resp: Typed>(
        &self,
        method: &str,
        req: &Req,
    ) -> Result<Resp, Failure> {
        let req_bytes = encode_checked_request(req, false)?;
        let resp_bytes = self.call_rc_raw(method, &req_bytes)?;
        decode_checked_response::<Resp>(&resp_bytes, false)
    }

    /// An asynchronous Runtime Control call of a request that is encoded already, submitted. `marked`: the response is.
    pub(crate) fn call_rc_encoded<Resp>(
        &self,
        method: &str,
        params: &[u8],
        timeout_ms: Option<u64>,
        marked: bool,
        decode: fn(&[u8]) -> Result<Resp, Failure>,
    ) -> AsyncCall<Resp> {
        let waiter = AsyncWaiter::new(marked);
        let on_done = OnDone::Task(Arc::clone(&waiter));
        let core = &self.core;
        match core.prepare_rc(method, params, timeout_ms, &core.releases, on_done) {
            Ok(call) => {
                call.submit();
                AsyncCall::begun(Some((call, waiter)), None, decode, marked)
            }
            Err(f) => AsyncCall::immediate_err(f),
        }
    }

    /// Prepares an asynchronous raw Runtime Control call, tracked by this `RouteSet`.
    pub fn prepare_rc_raw(
        &self,
        method: &str,
        params: &[u8],
        timeout_ms: Option<u64>,
        on_done: impl FnOnce(RawCallResult) + Send + 'static,
    ) -> Result<PreparedCall, Failure> {
        let handler = OnDone::Handler(Box::new(on_done));
        self.core.prepare_rc(method, params, timeout_ms, &self.core.releases, handler)
    }

    /// Prepares an asynchronous typed Runtime Control call.
    pub fn prepare_rc_typed<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &str,
        req: &Req,
        timeout_ms: Option<u64>,
        on_done: impl FnOnce(Result<Resp, Failure>) + Send + 'static,
    ) -> Result<PreparedCall, Failure> {
        let req_bytes = encode_checked_request(req, false)?;
        self.prepare_rc_raw(method, &req_bytes, timeout_ms, move |raw| {
            let decoded = match raw {
                Ok(b) => decode_checked_response::<Resp>(&b, false),
                Err(f) => Err(f),
            };
            on_done(decoded);
        })
    }

    /// Materializes a ready route by its Runtime Control `route_id` and installs `observe_end` and
    /// `observe_subscription_end`.
    pub fn materialize(
        &self,
        route_id: &str,
        contract_root: [u8; 32],
        schema_cbor: &[u8],
        on_route_end: Option<RouteEndCallback>,
    ) -> Result<Route, Failure> {
        let core = &self.core;
        let rc = core.begin_use()?;
        let route = core.make_handle(&rc, route_id, &contract_root, schema_cbor, on_route_end)?;
        {
            let mut g = core.routes.lock().unwrap_or_else(|p| p.into_inner());
            // `close` marks the set before it takes this lock, so it takes every route added here.
            if !core.is_closed() {
                g.push(route.clone());
                let mut lists = core.sub_cbs_all.lock().unwrap_or_else(|p| p.into_inner());
                lists.push(Arc::clone(&route.sub_cbs));
                return Ok(route);
            }
        }
        route.inner.release_once(true);
        Err(closed_set())
    }

    /// Establishes and materializes routes to `contract_root` via Runtime Control
    /// `establish_route` + `materialize_route` (RUNTIME §9.3). [`open`](Self::open) takes the whole request.
    pub fn open_route(
        &self,
        contract_root: [u8; 32],
        schema_cbor: &[u8],
        cardinality: ProviderRequirementCardinality,
        on_route_end: Option<RouteEndCallback>,
    ) -> Result<OpenedRoutes, Failure> {
        let request = RouteRequest::new(contract_root, schema_cbor).cardinality(cardinality);
        self.open(&request, on_route_end)
    }

    /// Establishes the routes that `request` asks for and makes their handles. They are the caller's to renew. A
    /// [`lease`](Self::lease) renews one.
    pub fn open(
        &self,
        request: &RouteRequest,
        on_route_end: Option<RouteEndCallback>,
    ) -> Result<OpenedRoutes, Failure> {
        self.core.begin_use()?;
        let req = request.establish(request.key()?.unwrap_or_else(fresh_request_key));
        let (contract_root, schema_cbor) = (request.root, &request.schema);
        let resp: EstablishRouteResponse = self.call_rc_typed("establish_route", &req)?;
        if !resp.continuations.is_empty() {
            return Err(Failure::module(
                "establish_route returned continuations to a module's own binding (RUNTIME l.3030)",
            ));
        }
        for rec in &resp.routes {
            if rec.state != RouteState::Ready {
                return Err(Failure::module(format!(
                    "establish_route returned route {} in non-ready state",
                    rec.route.0.as_str()
                )));
            }
        }
        let shared_end: Option<Arc<RouteEndCallback>> = on_route_end.map(Arc::new);
        let mut opened = OpenedRoutes { partial: resp.partial, routes: Vec::new() };
        for mut rec in resp.routes {
            let cb: Option<RouteEndCallback> = shared_end.as_ref().map(|arc| {
                let a = Arc::clone(arc);
                Box::new(move |code| a(code)) as RouteEndCallback
            });
            let handle = self.materialize(rec.route.0.as_str(), contract_root, schema_cbor, cb);
            rec.invocation = None;
            opened.routes.push(OpenedRoute { record: rec, handle });
        }
        Ok(opened)
    }

    /// Renews a route by its `route_id` via Runtime Control `renew_route`, returning the full
    /// [`RenewRouteResponse`] (including optional `session` renewal outcome for remote routes).
    pub fn renew_route_response(&self, route_id: &str) -> Result<RenewRouteResponse, Failure> {
        self.core.begin_use()?;
        let rid = RouteId(
            BoundedText::<1, 128>::new(route_id)
                .map_err(|_| Failure::new(ErrorCode::InvalidParams, "invalid route_id"))?,
        );
        let req = RenewRouteRequest { request_key: fresh_request_key(), route: rid };
        self.call_rc_typed("renew_route", &req)
    }

    /// Renews a route by its `route_id` via Runtime Control `renew_route`.
    pub fn renew_route(&self, route_id: &str) -> Result<RouteRecord, Failure> {
        self.renew_route_response(route_id).map(|resp| resp.route)
    }

    /// [SPEC INTERFACE §2.5, §5.2] Acquires a remote Runtime Control binding through `connect_remote`.
    /// `endpoint_cbor` must encode `logos.capability_authority.remote_binding_input`.
    ///
    /// It waits up to five seconds for the release of another remote binding of this instance that has begun
    /// [ROUTE-LEASE R11]: until its end the new binding could share the old one's admission. Inside a handler or a
    /// callback it does not wait: connect there when the future of [`RemoteBinding::release_async`] has ended.
    pub fn connect_remote(
        &self,
        endpoint_cbor: &[u8],
        expected_contract_root: [u8; 32],
    ) -> Result<RemoteBinding, Failure> {
        if is_on_any_module_thread() {
            return Err(may_not_block("connect_remote"));
        }
        if may_wait_here() {
            self.core.fail.bindings.wait_for_releases(REMOTE_RELEASE_WAIT);
        }
        let rc = self.core.begin_use()?;
        if endpoint_cbor.is_empty() {
            return Err(Failure::new(
                ErrorCode::InvalidParams,
                "connect_remote: no endpoint bytes",
            ));
        }
        let mut out_binding =
            LogosRuntimeControlBinding { vtable: std::ptr::null(), state: std::ptr::null_mut() };
        // SAFETY: `rc.raw` passed `check_runtime_control`; all outputs are initialized per
        // INTERFACE §2.5 and §5.2.
        let r = unsafe {
            let vt = &*(*rc.raw).vtable;
            let conn = vt.connect_remote.expect("checked");
            conn(
                rc.raw,
                endpoint_cbor.as_ptr(),
                endpoint_cbor.len(),
                &expected_contract_root,
                &mut out_binding,
            )
        };
        if r.code != ErrorCode::Ok.raw() {
            if !out_binding.vtable.is_null() || !out_binding.state.is_null() {
                return Err(Failure::module("connect_remote failed but modified outputs"));
            }
            // SAFETY: reading returned failure status.
            return match unsafe { read_status(r) } {
                Ok(()) => Err(Failure::module("connect_remote failed")),
                Err(f) => Err(f),
            };
        }
        // SAFETY: verifying `LOGOS_OK` carries no message or detail.
        unsafe { read_status(r)? };
        // SAFETY: validating the returned remote Runtime Control binding and matching
        // `schema_root == expected_contract_root` without invoking `release` on rejection.
        unsafe { check_runtime_control_with_root(&out_binding, Some(&expected_contract_root))? };
        let core = RemoteBindingCore::new(out_binding, asks_admission(endpoint_cbor), &self.core);
        // Register while `rc` (its `BindingUse`) is still held so `Bindings::end()` cannot
        // finish draining before seeing `core` in `remotes`.
        if !self.core.fail.bindings.add_remote(Arc::clone(&core)) {
            core.release_on_end();
            return Err(refused("module instance is being destroyed"));
        }
        Ok(RemoteBinding { core, released: false })
    }

    /// Closes a route by its `route_id` via Runtime Control `close_route`.
    pub fn close_route(
        &self,
        route_id: &str,
        reason: Option<&str>,
    ) -> Result<CloseRouteResponse, Failure> {
        self.core.begin_use()?;
        let rid = RouteId(
            BoundedText::<1, 128>::new(route_id)
                .map_err(|_| Failure::new(ErrorCode::InvalidParams, "invalid route_id"))?,
        );
        let reason_opt = match reason {
            Some(s) => Some(Reason(
                BoundedText::<0, 512>::new(s)
                    .map_err(|_| Failure::new(ErrorCode::InvalidParams, "invalid reason"))?,
            )),
            None => None,
        };
        let req = CloseRouteRequest { reason: reason_opt, route: rid };
        self.call_rc_typed("close_route", &req)
    }

    /// Releases every prepared call, ends every subscription, releases every route handle, and joins
    /// the service thread before returning (IF l.1956-1961, l.2005). Idempotent: a later close waits for
    /// the first one's end. It does not where the first may wait for it, which is on the first one's own
    /// thread, in an event, end or completion handler, and on the set's service thread.
    ///
    /// Inside an event handler or a subscription's end handler it does not wait for the handler it runs
    /// in. A later close from outside does.
    ///
    /// **Inside a completion handler of one of the set's own calls the first close is refused**, with a
    /// line on standard error, and changes nothing: that call cannot be released there (IF l.2043). Nor can a
    /// route inside an operation on it, a call that re-entered the module for one (IF l.1935). Close the set
    /// from outside. A drop there leaves the close to the instance's `destroy`.
    pub fn close(&self) {
        self.core.close();
    }
}

impl SetCore {
    /// Begins a use of the Runtime Control binding.
    pub(crate) fn begin_use(&self) -> Result<RcUse<'_>, Failure> {
        let binding = self.fail.bindings.begin_use()?;
        if self.is_closed() && !self.is_released() {
            return Err(closed_set());
        }
        self.enter_rc(binding, false)
    }

    /// The same for a lease's `close_route`, which its set's close and its binding's release still make.
    pub(crate) fn begin_own_use(&self) -> Result<RcUse<'_>, Failure> {
        self.enter_rc(self.fail.bindings.begin_use()?, true)
    }

    fn enter_rc<'a>(&'a self, binding: BindingUse<'a>, own: bool) -> Result<RcUse<'a>, Failure> {
        if is_in_rc_end_callback() {
            return Err(refused(
                "Runtime Control operation refused inside its own end callback (INTERFACE l.1480)",
            ));
        }
        let (raw, remote) = match &self.rc {
            RcSource::Own(address) => (*address as *const LogosRuntimeControlBinding, None),
            RcSource::Remote(remote) => {
                let (raw, guard) = remote.begin(own)?;
                (raw, Some(guard))
            }
        };
        Ok(RcUse { raw, _remote: remote, _binding: binding })
    }

    /// Whether the release of the set's remote binding has begun.
    pub(crate) fn is_released(&self) -> bool {
        matches!(&self.rc, RcSource::Remote(remote) if !remote.is_open())
    }

    /// Whether the set's routes are under Open Admission.
    pub(crate) fn is_admitted(&self) -> bool {
        matches!(&self.rc, RcSource::Remote(remote) if remote.admission)
    }

    pub(crate) fn is_silent(&self) -> bool {
        is_silent(&self.silence())
    }

    fn silence(&self) -> Silence {
        match &self.rc {
            RcSource::Own(_) => None,
            RcSource::Remote(remote) => Some(Arc::clone(&remote.silence)),
        }
    }

    pub(crate) fn poster(&self) -> Option<&Poster> {
        self.poster.as_ref()
    }

    pub(crate) fn fail(&self) -> &Arc<FailState> {
        &self.fail
    }

    pub(crate) fn releases(&self) -> &Arc<ReleaseSet> {
        &self.releases
    }

    /// [`RouteSet::call_rc_raw`]. `own`: a lease's `close_route`, which its set's close and its binding's release
    /// still make.
    pub(crate) fn call_rc(
        &self,
        method: &str,
        params: &[u8],
        own: bool,
    ) -> Result<Vec<u8>, Failure> {
        let rc = if own { self.begin_own_use()? } else { self.begin_use()? };
        if is_on_any_module_thread() {
            return Err(may_not_block("Runtime Control call"));
        }
        let c_method = CString::new(method)
            .map_err(|_| Failure::new(ErrorCode::InvalidParams, "method contains NUL"))?;
        let mut out_ptr: *mut u8 = std::ptr::null_mut();
        let mut out_len: usize = 0;
        // SAFETY: `rc.raw` passed `check_runtime_control`.
        let r = unsafe {
            let vt = &*(*rc.raw).vtable;
            let call = vt.call.expect("checked");
            call(
                rc.raw,
                c_method.as_ptr(),
                params.as_ptr(),
                params.len(),
                &mut out_ptr,
                &mut out_len,
            )
        };
        if r.code != ErrorCode::Ok.raw() {
            // SAFETY: reading returned status.
            return match unsafe { read_status(r) } {
                Ok(()) => Err(Failure::module("Runtime Control call failed")),
                Err(f) => Err(f),
            };
        }
        let bytes = if out_len == 0 {
            Vec::new()
        } else if out_ptr.is_null() {
            return Err(Failure::module("Runtime Control call returned null buffer"));
        } else {
            // SAFETY: `out_ptr` has `out_len` readable bytes until `release_response`.
            unsafe { std::slice::from_raw_parts(out_ptr, out_len) }.to_vec()
        };
        if !out_ptr.is_null() {
            // SAFETY: releasing Runtime Control response buffer.
            unsafe {
                let vt = &*(*rc.raw).vtable;
                let rel = vt.release_response.expect("checked");
                rel(rc.raw, out_ptr, out_len);
            }
        }
        Ok(bytes)
    }

    /// Prepares a Runtime Control call that `releases` tracks.
    pub(crate) fn prepare_rc(
        &self,
        method: &str,
        params: &[u8],
        timeout_ms: Option<u64>,
        releases: &Arc<ReleaseSet>,
        on_done: OnDone,
    ) -> Result<PreparedCall, Failure> {
        // Dropped after the use, as in `Route::prepare`.
        let mut callback = None;
        let rc = self.begin_use()?;
        let c_method = CString::new(method)
            .map_err(|_| Failure::new(ErrorCode::InvalidParams, "method contains NUL"))?;
        let preparing = releases.prepare()?;
        let call_id = preparing.id;
        let state = CompletionBox { call_id, fail: Arc::clone(&self.fail), on_done: Some(on_done) };
        let user_data = callback.insert(CallbackState::new(state)).user_data();
        let opts = LogosAsyncOptions {
            abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
            struct_size: size_of::<LogosAsyncOptions>(),
            has_timeout: timeout_ms.is_some(),
            timeout_ms: timeout_ms.unwrap_or(0),
        };
        let callbacks = LogosAsyncCallbacks {
            abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
            struct_size: size_of::<LogosAsyncCallbacks>(),
            complete: Some(consumer_complete_trampoline),
            user_data,
        };
        let mut raw_call = LogosAsyncCall { vtable: std::ptr::null(), state: std::ptr::null_mut() };
        // SAFETY: `rc.raw` passed `check_runtime_control`.
        let r = unsafe {
            let vt = &*(*rc.raw).vtable;
            let prep = vt.prepare_call.expect("checked");
            prep(
                rc.raw,
                c_method.as_ptr(),
                params.as_ptr(),
                params.len(),
                &opts,
                &callbacks,
                &mut raw_call,
            )
        };
        if r.code != ErrorCode::Ok.raw() {
            // SAFETY: reading returned status.
            return match unsafe { read_status(r) } {
                Ok(()) => Err(Failure::module("Runtime Control prepare_call failed")),
                Err(f) => Err(f),
            };
        }
        // SAFETY: validating returned `raw_call`.
        unsafe { check_async_call_vtable(&raw_call)? };
        preparing.register(raw_call, &mut callback, None)?;
        Ok(PreparedCall {
            inner: Arc::new(PreparedCallInner {
                call_id,
                releases: Arc::clone(releases),
                handoff: Arc::clone(&self.handoff),
                released: AtomicBool::new(false),
            }),
        })
    }

    /// Makes a handle on a ready route. Nobody holds it yet: whoever asked releases it.
    pub(crate) fn make_handle(
        &self,
        rc: &RcUse<'_>,
        route_id: &str,
        contract_root: &[u8; 32],
        schema_cbor: &[u8],
        on_route_end: Option<RouteEndCallback>,
    ) -> Result<Route, Failure> {
        if schema_cbor.is_empty() {
            return Err(Failure::new(ErrorCode::InvalidParams, "an empty schema"));
        }
        let c_route = CString::new(route_id)
            .map_err(|_| Failure::new(ErrorCode::InvalidParams, "route_id contains NUL"))?;
        let mut raw = LogosRouteHandle { vtable: std::ptr::null(), state: std::ptr::null_mut() };
        // SAFETY: `rc.raw` passed `check_runtime_control`.
        let r = unsafe {
            let vt = &*(*rc.raw).vtable;
            let mat = vt.materialize_route.expect("checked");
            mat(
                rc.raw,
                c_route.as_ptr(),
                contract_root,
                schema_cbor.as_ptr(),
                schema_cbor.len(),
                &mut raw,
            )
        };
        if r.code != ErrorCode::Ok.raw() {
            // SAFETY: reading returned status.
            return match unsafe { read_status(r) } {
                Ok(()) => Err(Failure::module("materialize_route failed")),
                Err(f) => Err(f),
            };
        }
        // SAFETY: validating returned route handle.
        unsafe { check_route_handle(&raw)? };

        let mut inner = RouteInner::new(
            raw,
            Arc::clone(&self.releases),
            Arc::clone(&self.handoff),
            Arc::clone(&self.fail),
            on_route_end,
        );
        inner.silence = self.silence();
        let inner = Arc::new(inner);
        let (id, raw_ptr) = (inner.id, inner.raw);
        let cb_state_ptr =
            Box::into_raw(Box::new(RouteCbState { route_id: id, inner: Arc::downgrade(&inner) }));
        *inner.cb_state.lock().unwrap_or_else(|p| p.into_inner()) = Some(cb_state_ptr as usize);

        // Register `observe_end` and `observe_subscription_end` right away (IF §2.5, §2.8).
        // SAFETY: `raw_ptr` passed `check_route_handle`; `cb_state_ptr` lives until `release`.
        let r_end = unsafe {
            let vt = &*(*raw_ptr).vtable;
            let obs = vt.observe_end.expect("checked");
            obs(raw_ptr, Some(route_end_trampoline), cb_state_ptr.cast::<c_void>())
        };
        if r_end.code != ErrorCode::Ok.raw() {
            // The status is read before the release: its diagnostics last until the next call into
            // the binding on this thread, or its release (IF l.1786-1787; A428-SR-13).
            // SAFETY: reading returned status.
            let failure = unsafe { read_status(r_end) }
                .err()
                .unwrap_or_else(|| Failure::module("observe_end failed"));
            inner.release_once(true);
            return Err(failure);
        }
        // SAFETY: `raw_ptr` passed `check_route_handle`.
        let r_sub = unsafe {
            let vt = &*(*raw_ptr).vtable;
            let obs = vt.observe_subscription_end.expect("checked");
            obs(raw_ptr, Some(route_sub_end_trampoline), cb_state_ptr.cast::<c_void>())
        };
        if r_sub.code != ErrorCode::Ok.raw() {
            // As for `observe_end`: read before the release.
            // SAFETY: reading returned status.
            let failure = unsafe { read_status(r_sub) }
                .err()
                .unwrap_or_else(|| Failure::module("observe_subscription_end failed"));
            inner.release_once(true);
            return Err(failure);
        }

        Ok(Route { inner, sub_cbs: Arc::default() })
    }

    fn lock_leases(&self) -> MutexGuard<'_, Vec<Arc<LeaseCore>>> {
        self.leases.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn leases(&self) -> Vec<Arc<LeaseCore>> {
        self.lock_leases().clone()
    }

    /// Holds a new lease. Refused once the set's close, or its binding's release, has begun.
    pub(crate) fn add_lease(&self, lease: Arc<LeaseCore>) -> Result<(), Failure> {
        {
            let mut g = self.lock_leases();
            // Both mark themselves before they take this lock.
            if !self.is_closed() && !self.is_released() {
                g.push(lease);
                return Ok(());
            }
        }
        Err(if self.is_released() { released_binding() } else { closed_set() })
    }

    /// Destroy's: ends the leases while the binding may still be used.
    pub(crate) fn end_leases(&self) {
        self.leases().iter().for_each(|lease| lease.stop());
    }

    /// Destroy's last: whatever a lease has left is on no thread of the SDK's any more.
    pub(crate) fn drop_leases(&self) {
        let leases = std::mem::take(&mut *self.lock_leases());
        drop(leases);
    }

    /// Lets go of a closed lease that has nothing left to do.
    pub(crate) fn forget_lease(&self, lease: &LeaseCore) {
        let mut g = self.lock_leases();
        let i = g.iter().position(|l| std::ptr::eq(&raw const **l, lease));
        let removed = i.map(|i| g.swap_remove(i));
        drop(g);
        drop(removed);
    }

    /// Whether a close has begun.
    fn is_closed(&self) -> bool {
        self.lock_closing().closer.is_some()
    }

    fn lock_closing(&self) -> MutexGuard<'_, Closing> {
        self.closing.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Whether the set's close may be waiting for this thread: for a callback of one of its leases, which may
    /// close the set too [ROUTE-LEASE R12], or for what [`works_here`](Self::works_here) asks.
    fn may_be_waited_for(&self) -> bool {
        self.works_here() || crate::lease::in_callback()
    }

    /// Whether this thread runs a handler of one of the set's routes, a completion of one of its calls, an
    /// operation that re-entered the module, or the set's service thread. Which set the handler, completion or
    /// operation belongs to is not asked: the first close has taken the routes by then, and `destroy` never
    /// runs inside one.
    ///
    /// It asks this instance's uses and this set's service thread, so it is narrower than the thread-wide rule of a
    /// call's release ([`may_be_waited_for`]): a completion can wait for a thread through any set or route.
    fn works_here(&self) -> bool {
        ACTIVE_ROUTES.with(Marks::any)
            || is_in_any_completion()
            || self.fail.bindings.in_use()
            || self.service.is_current()
    }

    #[cfg(test)]
    fn waiting_closers(&self) -> usize {
        self.lock_closing().waiting
    }

    /// What this thread is inside that the first close cannot run in, and the rule: it could neither make a
    /// release there nor wait for one. A call is not released in its own completion callback, and a route's
    /// release waits for the operation on it.
    ///
    /// An operation on the Runtime Control binding is not asked. A close releases nothing of that, so the first
    /// one goes on inside it.
    fn inside(&self) -> Option<[&'static str; 2]> {
        if self.releases.completes_here() {
            return Some(["a completion handler of one of its own calls", "INTERFACE l.2054"]);
        }
        let operates = {
            let routes = self.routes.lock().unwrap_or_else(|p| p.into_inner());
            routes.iter().any(|r| r.inner.in_operation())
        };
        let operates = operates || self.leases().iter().any(|l| l.operates_here());
        operates.then_some(["an operation on one of its own routes", "INTERFACE l.1935"])
    }

    /// [`RouteSet::close`].
    pub(crate) fn close(&self) {
        let me = std::thread::current().id();
        // Asked before the lock: `materialize` takes the two in the other order. It does not change meanwhile.
        let inside = self.inside();
        let first = {
            let mut g = self.lock_closing();
            match (g.closer, inside) {
                (None, Some([place, rule])) => {
                    drop(g);
                    panic::log_line(&format!(
                        "a route set's close inside {place} is refused, and the set stays open ({rule}): close \
                         it from outside"
                    ));
                    return;
                }
                (None, None) => {
                    g.closer = Some(me);
                    true
                }
                (Some(closer), _) => {
                    if !g.done && (closer == me || self.may_be_waited_for()) {
                        return;
                    }
                    #[cfg(test)]
                    {
                        g.waiting += 1;
                    }
                    while !g.done {
                        g = self.closing_done.wait(g).unwrap_or_else(|p| p.into_inner());
                    }
                    false
                }
            }
        };
        if first {
            self.close_first();
        } else {
            self.leases().iter().for_each(|lease| lease.end_with_set());
        }
        // A lease with something left keeps the set known to the instance, whose destroy comes here again: one whose
        // callback this is, too. That one may wait for a handler, so the workers are joined in it.
        let ended = !self.works_here() && self.releases.join_workers();
        if ended && self.lock_leases().is_empty() {
            self.fail.bindings.remove_set(self);
            if let RcSource::Remote(remote) = &self.rc {
                remote.remove_set(self);
            }
        }
    }

    fn close_first(&self) {
        let _first = FirstClose(self);
        // [ROUTE-LEASE R4, R8] Its leases close with it. On a confined module's thread this waits for none of
        // their threads.
        let leases = self.leases();
        leases.iter().for_each(|lease| lease.shut());
        // 1. Drain handed-off releases on service thread, then sweep remaining prepared calls.
        self.service.shutdown_and_join();
        self.releases.sweep();
        leases.iter().for_each(|lease| lease.end_with_set());
        // 2. Release every materialized route handle (each unsubscribes its subscriptions first
        //    and waits for running handlers & end callbacks).
        let routes: Vec<Route> = {
            let mut g = self.routes.lock().unwrap_or_else(|p| p.into_inner());
            std::mem::take(&mut *g)
        };
        for r in routes {
            r.inner.release_once(true);
        }
        // 3. Now that all routes have finished `vtable.release`, free every `SubEventCbState`.
        let cb_lists: Vec<Arc<Mutex<Vec<usize>>>> = {
            let mut g = self.sub_cbs_all.lock().unwrap_or_else(|p| p.into_inner());
            std::mem::take(&mut *g)
        };
        for list in cb_lists {
            free_sub_cbs(&list);
        }
    }
}

/// How long [`RouteSet::connect_remote`] waits for the end of a remote binding's release that has begun.
const REMOTE_RELEASE_WAIT: Duration = Duration::from_secs(5);

/// Whether a release or a close may wait on this thread: it is no confined module's, and nothing that such a wait
/// may be for is below it on the stack.
pub(crate) fn may_wait_here() -> bool {
    !is_on_any_module_thread()
        && !may_be_waited_for()
        && !is_in_rc_end_callback()
        && !crate::lease::in_callback()
}

/// How far a remote binding's release is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Release {
    /// None has begun.
    No,
    /// One has begun, and no thread is at it yet: only destroy will be, if none could be started.
    Begun,
    /// A thread is at it.
    Running,
    /// The Runtime's release has returned.
    Done,
}

struct RemoteBindingState {
    raw: *mut LogosRuntimeControlBinding,
    release: Release,
    uses: Vec<ThreadId>,
    /// The route sets over it.
    sets: Vec<Arc<SetCore>>,
    wakers: Vec<Waker>,
}

/// What a remote binding's release does with the module's handlers and callbacks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Voice {
    /// Its leases tell their end.
    Tells,
    /// None begins any more.
    Silent,
}

/// [IMPL] Whether the endpoint asks for Open Admission: its `admission` is absent for Mutual Runtime Enrollment
/// [SPEC RUNTIME l.2818]. Bytes that do not decode ask for nothing; the Runtime refuses them.
fn asks_admission(endpoint_cbor: &[u8]) -> bool {
    crate::cbor::decode(endpoint_cbor, &crate::cbor::DecodeOptions::default())
        .is_ok_and(|v| v.get("admission").is_some())
}

/// Shared tracking core for an acquired remote Runtime Control binding so `Bindings::end()`
/// releases every surviving binding before `_MODULE_destroy()` or failed `_MODULE_init()` returns
/// [SPEC INTERFACE §5.2, IFC-0503/0504/0506/0507].
pub(crate) struct RemoteBindingCore {
    state: Mutex<RemoteBindingState>,
    done: Condvar,
    fail: Arc<FailState>,
    poster: Option<Poster>,
    silence: Arc<AtomicBool>,
    /// Its endpoint asked for Open Admission, and not for Mutual Runtime Enrollment.
    admission: bool,
}

// SAFETY: Runtime Control bindings are thread-safe per INTERFACE §2.5 and §2.8; `raw` is
// heap-pinned via `Box::into_raw`, all accesses are serialized against `release` via `state`,
// `vtable.release` runs at most once after active uses drain, and `raw` is freed only in `Drop`.
unsafe impl Send for RemoteBindingCore {}
// SAFETY: As above.
unsafe impl Sync for RemoteBindingCore {}

struct RemoteUseGuard<'a>(&'a RemoteBindingCore);

impl Drop for RemoteUseGuard<'_> {
    fn drop(&mut self) {
        let me = std::thread::current().id();
        let mut g = self.0.lock();
        if let Some(i) = g.uses.iter().position(|t| *t == me) {
            g.uses.swap_remove(i);
        }
        self.0.done.notify_all();
    }
}

impl RemoteBindingCore {
    /// Of a binding that `by` acquired.
    fn new(raw: LogosRuntimeControlBinding, admission: bool, by: &SetCore) -> Arc<Self> {
        Arc::new(RemoteBindingCore {
            state: Mutex::new(RemoteBindingState {
                raw: Box::into_raw(Box::new(raw)),
                release: Release::No,
                uses: Vec::new(),
                sets: Vec::new(),
                wakers: Vec::new(),
            }),
            done: Condvar::new(),
            fail: Arc::clone(&by.fail),
            poster: by.poster.clone(),
            silence: Arc::default(),
            admission,
        })
    }

    fn lock(&self) -> MutexGuard<'_, RemoteBindingState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn is_open(&self) -> bool {
        self.lock().release == Release::No
    }

    /// Begins a use of the binding. Refused once its release has begun, but for a lease's `own` `close_route`, which
    /// that release waits for.
    fn begin(
        &self,
        own: bool,
    ) -> Result<(*const LogosRuntimeControlBinding, RemoteUseGuard<'_>), Failure> {
        let mut g = self.lock();
        let open = g.release == Release::No || (own && g.release != Release::Done);
        if !open || g.raw.is_null() {
            return Err(released_binding());
        }
        g.uses.push(std::thread::current().id());
        Ok((g.raw, RemoteUseGuard(self)))
    }

    fn with_raw<T>(
        &self,
        f: impl FnOnce(*const LogosRuntimeControlBinding) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let _binding_use = self.fail.bindings.begin_use()?;
        let (raw, _guard) = self.begin(false)?;
        f(raw)
    }

    fn add_set(&self, set: &Arc<SetCore>) -> Result<(), Failure> {
        let mut g = self.lock();
        if g.release != Release::No {
            return Err(released_binding());
        }
        g.sets.push(Arc::clone(set));
        Ok(())
    }

    /// Takes out a set that is closed.
    fn remove_set(&self, set: &SetCore) {
        let mut g = self.lock();
        let i = g.sets.iter().position(|s| std::ptr::eq(&raw const **s, set));
        let removed = i.map(|i| g.sets.swap_remove(i));
        drop(g);
        drop(removed);
    }

    /// [ROUTE-LEASE R11; G1409] The binding's release. Where this thread may wait, all of it has happened when this
    /// returns. Elsewhere it goes on in the background, [`Voice::Silent`].
    fn release_here(self: &Arc<Self>, voice: Voice) {
        let waits = may_wait_here();
        {
            let mut g = self.lock();
            if g.release != Release::No {
                while waits && g.release == Release::Running {
                    g = self.done.wait(g).unwrap_or_else(|p| p.into_inner());
                }
                return;
            }
            g.release = if waits { Release::Running } else { Release::Begun };
        }
        if waits {
            self.wind_down(voice, false);
            return;
        }
        if voice == Voice::Tells {
            panic::log_line(
                "a remote Runtime Control binding was released where nothing may wait (a confined module's \
                 thread, or inside a callback): its release ends in the background, and no handler or callback \
                 begins any more for what was made over it. One that runs on another thread may still end. Use \
                 `release_async` there",
            );
        }
        self.be_silent();
        // Without a thread destroy releases it.
        let _ = self.release_on_helper(Voice::Silent);
    }

    fn release_on_helper(self: &Arc<Self>, voice: Voice) -> Result<(), Failure> {
        let me = Arc::clone(self);
        self.fail.bindings.start_helper("lcn-release", move || me.release_if_begun(voice))
    }

    /// What the release's thread runs: nothing, when destroy has taken the release over before.
    fn release_if_begun(self: &Arc<Self>, voice: Voice) {
        {
            let mut g = self.lock();
            if g.release != Release::Begun {
                return;
            }
            g.release = Release::Running;
        }
        self.wind_down(voice, false);
    }

    fn be_silent(&self) {
        self.silence.store(true, Ordering::SeqCst);
        let sets = self.lock().sets.clone();
        for lease in sets.iter().flat_map(|set| set.leases()) {
            lease.be_silent();
        }
    }

    /// Once its release has begun: the module's own destroy has run.
    pub(crate) fn be_silent_if_begun(&self) {
        if !self.is_open() {
            self.be_silent();
        }
    }

    /// Destroy's: whatever another thread left, on this one, and a release that no thread has come to yet. It waits
    /// for one that is at it.
    pub(crate) fn release_on_end(self: &Arc<Self>) {
        {
            let mut g = self.lock();
            while g.release == Release::Running {
                g = self.done.wait(g).unwrap_or_else(|p| p.into_inner());
            }
            if g.release == Release::Done {
                return;
            }
            g.release = Release::Running;
        }
        self.wind_down(Voice::Silent, true);
    }

    /// The whole of it, in order, once, on a thread that may wait: the leases over the binding end, with their
    /// routes closed by name; its route sets close; what still runs ends [SPEC INTERFACE l.3953]; then the
    /// Runtime's release, never inside a callback of the binding [SPEC INTERFACE l.3954].
    fn wind_down(self: &Arc<Self>, voice: Voice, at_stop: bool) {
        // Also when the release began after the module's own destroy. It has marked itself before.
        let voice = if self.fail.bindings.module_gone() { Voice::Silent } else { voice };
        if voice == Voice::Silent {
            self.be_silent();
        }
        let sets = self.lock().sets.clone();
        for lease in sets.iter().flat_map(|set| set.leases()) {
            lease.wind_down(voice == Voice::Tells, at_stop);
        }
        sets.iter().for_each(|set| set.close());
        let me = std::thread::current().id();
        let raw = {
            let mut g = self.lock();
            while g.uses.iter().any(|t| *t != me) {
                g = self.done.wait(g).unwrap_or_else(|p| p.into_inner());
            }
            g.raw
        };
        if !raw.is_null() {
            let _inside = InOperation::enter();
            // SAFETY: `raw` passed `check_runtime_control_with_root`; the release came to `Running` once, no use begins
            // any more but a closed lease's, and all of them have finished.
            unsafe {
                if let Some(rel) = (*(*raw).vtable).release {
                    let _ = panic::catch(|| rel(raw));
                }
            }
        }
        let (sets, wakers) = {
            let mut g = self.lock();
            g.release = Release::Done;
            (std::mem::take(&mut g.sets), std::mem::take(&mut g.wakers))
        };
        self.done.notify_all();
        drop(sets);
        self.fail.bindings.remove_remote(self);
        wakers.into_iter().for_each(|w| self.fail.wake(w));
    }

    /// Waits until `until` for the end of a release that has begun, also before a thread is at it.
    pub(crate) fn wait_release(&self, until: Instant) {
        let mut g = self.lock();
        while matches!(g.release, Release::Begun | Release::Running) {
            let Some(left) = until.checked_duration_since(Instant::now()) else {
                return;
            };
            g = self.done.wait_timeout(g, left).unwrap_or_else(|p| p.into_inner()).0;
        }
    }
}

impl Drop for RemoteBindingCore {
    fn drop(&mut self) {
        let raw = self.state.get_mut().unwrap_or_else(|p| p.into_inner()).raw;
        if !raw.is_null() {
            // SAFETY: allocated by `Box::into_raw(Box::new(binding))` in `RemoteBindingCore::new`
            // and no remaining references exist.
            unsafe { drop(Box::from_raw(raw)) };
        }
    }
}

/// An acquired remote Runtime Control binding returned by [`RouteSet::connect_remote`]
/// [SPEC INTERFACE §2.5, §5.2]. [`RouteSet::over`] makes a route set over it.
///
/// Its release does all of this, in order [ROUTE-LEASE R11; G1409]: nothing new begins over the binding; the route
/// of each lease over it is closed by its name, and its handles are released; the leases' end callbacks run; the
/// route sets over it close; what still runs ends; and the Runtime's release runs, at most once. Any binding that
/// survives is released before `_MODULE_destroy()` or a failed `_MODULE_init()` returns.
///
/// Dropping it does the same and calls no handler and no callback any more: its owner may be half destroyed.
pub struct RemoteBinding {
    core: Arc<RemoteBindingCore>,
    /// Its release has begun by name, so the drop has nothing to do.
    released: bool,
}

impl std::fmt::Debug for RemoteBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteBinding").field("open_admission", &self.core.admission).finish()
    }
}

impl RemoteBinding {
    /// Runs `f` with a pointer to the acquired remote Runtime Control binding while holding an
    /// active binding use. Returns `ErrorCode::NotReady` once the binding has been released or the
    /// module instance is being destroyed [SPEC INTERFACE §2.5, §5.2].
    pub fn with_raw<T>(
        &self,
        f: impl FnOnce(*const LogosRuntimeControlBinding) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        self.core.with_raw(f)
    }

    /// Releases the binding. All of it has happened when this returns.
    ///
    /// **On a confined module's thread use [`release_async`](Self::release_async).** There, and inside a handler, a
    /// completion or another callback, this cannot wait: the release goes on in the background, no handler and no
    /// callback of the module begins any more for what was made over the binding, and one line on standard error says
    /// so. A handler that another thread has begun may still run then.
    pub fn release(mut self) {
        self.released = true;
        self.core.release_here(Voice::Tells);
    }

    /// [`release`](Self::release) in the background, from any thread, with the leases' callbacks. It begins at once.
    /// The future ends when the Runtime's release has returned. Dropping it changes nothing.
    ///
    /// When destroy finds it unfinished, all of it has still happened before destroy returns, but no callback begins
    /// any more once the module's own `destroy` has run. The future ends then too.
    pub fn release_async(mut self) -> RemoteRelease {
        self.released = true;
        let core = Arc::clone(&self.core);
        let first = {
            let mut g = core.lock();
            let first = g.release == Release::No;
            if first {
                g.release = Release::Begun;
            }
            first
        };
        let started = if first { core.release_on_helper(Voice::Tells) } else { Ok(()) };
        if started.is_err() {
            core.be_silent();
        }
        RemoteRelease { core, failed: started.err() }
    }
}

impl Drop for RemoteBinding {
    fn drop(&mut self) {
        if !self.released {
            self.core.release_here(Voice::Silent);
        }
    }
}

/// The end of a [`RemoteBinding::release_async`]. A failure says that no thread could be started: destroy releases
/// the binding then, and no callback runs.
pub struct RemoteRelease {
    core: Arc<RemoteBindingCore>,
    failed: Option<Failure>,
}

impl std::fmt::Debug for RemoteRelease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteRelease").finish()
    }
}

impl Future for RemoteRelease {
    type Output = Result<(), Failure>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if let Some(f) = self.failed.take() {
            return Poll::Ready(Err(f));
        }
        let waker = cx.waker().clone();
        let mut g = self.core.lock();
        if g.release == Release::Done {
            drop(g);
            return Poll::Ready(Ok(()));
        }
        // Another poll of the same task has left one that wakes the same.
        if !g.wakers.iter().any(|w| w.will_wake(&waker)) {
            g.wakers.push(waker);
        }
        Poll::Pending
    }
}

impl Drop for RouteSet {
    fn drop(&mut self) {
        match self.core.inside() {
            // A close would wait for what this is inside.
            Some([place, rule]) if !self.core.is_closed() => panic::log_line(&format!(
                "a route set was dropped inside {place} ({rule}): it stays open until `destroy` closes it"
            )),
            _ => self.core.close(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi::{
        LOGOS_RUNTIME_CONTROL_VTABLE_ABI_VERSION, LogosEventHandler, LogosRuntimeControlVtable,
        LogosSubscriptionEndHandler,
    };
    use crate::provider::EXPECTED_RC_SCHEMA_ROOT;
    use crate::runtime_control::logos::runtime::{
        ConsumerReference, ModuleInstanceAddress, ModuleInstanceId, ModuleName,
        ModuleProviderAddress, ModuleProviderId, RuntimeInstanceId,
    };
    use crate::runtime_control::logos::runtime_control::RouteAccess;
    use crate::runtime_control::logos::runtime_control::{
        InventoryChangedEvent, InventoryCollection, RenewalSessionContinued,
        RenewalSessionNotContinued, RenewalSessionOutcome, RenewalSessionUnconfirmed,
    };
    use crate::tests::leak;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicPtr, AtomicU8, AtomicUsize};

    #[test]
    fn release_cases_1_to_4_work_without_deadlock_or_leak() {
        static IN_COMPLETION_RELEASED: AtomicBool = AtomicBool::new(false);
        static CASE_1: AtomicU64 = AtomicU64::new(0);
        static RELEASE_COUNT: AtomicUsize = AtomicUsize::new(0);
        static CANCEL_COUNT: AtomicUsize = AtomicUsize::new(0);
        static SUBMIT_COUNT: AtomicUsize = AtomicUsize::new(0);

        struct MockCall {
            cb: LogosAsyncCallbacks,
            complete_inline_on_submit: bool,
        }

        unsafe extern "C" fn m_submit(call: *mut LogosAsyncCall) {
            SUBMIT_COUNT.fetch_add(1, Ordering::SeqCst);
            // SAFETY: mock state allocated in `prepare_mock`.
            let mc = unsafe { &*(*call).state.cast::<MockCall>() };
            if mc.complete_inline_on_submit {
                if let Some(f) = mc.cb.complete {
                    let payload = [0xA0u8];
                    // SAFETY: invoking completion callback with empty owner.
                    unsafe {
                        f(
                            mc.cb.user_data,
                            LogosResult::OK,
                            payload.as_ptr(),
                            payload.len(),
                            LogosResponseOwner::EMPTY,
                        );
                    }
                }
            }
        }

        unsafe extern "C" fn m_cancel(_: *mut LogosAsyncCall) {
            CANCEL_COUNT.fetch_add(1, Ordering::SeqCst);
        }

        unsafe extern "C" fn m_release(call: *mut LogosAsyncCall) {
            // Case 1 witness: release MUST NEVER run while inside its own completion callback!
            if is_in_completion(CASE_1.load(Ordering::SeqCst)) {
                IN_COMPLETION_RELEASED.store(true, Ordering::SeqCst);
            }
            RELEASE_COUNT.fetch_add(1, Ordering::SeqCst);
            // SAFETY: freeing mock state once.
            unsafe { drop(Box::from_raw((*call).state.cast::<MockCall>())) };
        }

        static M_VT: LogosAsyncCallVtable = LogosAsyncCallVtable {
            abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
            struct_size: size_of::<LogosAsyncCallVtable>(),
            submit: Some(m_submit),
            cancel: Some(m_cancel),
            release: Some(m_release),
        };

        IN_COMPLETION_RELEASED.store(false, Ordering::SeqCst);
        RELEASE_COUNT.store(0, Ordering::SeqCst);
        CANCEL_COUNT.store(0, Ordering::SeqCst);
        SUBMIT_COUNT.store(0, Ordering::SeqCst);

        let svc = Arc::new(ServiceThread::new("cases"));
        let rels = Arc::new(ReleaseSet::new());
        let svc_ho = Arc::clone(&svc);
        let ho: HandoffFn = Arc::new(move |t| svc_ho.post(t).is_ok());

        // Case 1: drop/release inside completion callback (simulating in-place-polling executor!).
        let holder: Arc<Mutex<Option<PreparedCall>>> = Arc::new(Mutex::new(None));
        let holder_cb = Arc::clone(&holder);
        let preparing = rels.prepare().unwrap();
        let id1 = preparing.id;
        CASE_1.store(id1, Ordering::SeqCst);
        let callback = CallbackState::new(CompletionBox {
            fail: Arc::new(FailState::new()),
            call_id: id1,
            on_done: Some(OnDone::Handler(Box::new(move |_res| {
                // Dropping the PreparedCall INSIDE its own completion must hand off release!
                let _ = holder_cb.lock().unwrap().take();
            }))),
        });
        let raw1 = LogosAsyncCall {
            vtable: &M_VT,
            state: Box::into_raw(Box::new(MockCall {
                cb: LogosAsyncCallbacks {
                    abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
                    struct_size: size_of::<LogosAsyncCallbacks>(),
                    complete: Some(consumer_complete_trampoline),
                    user_data: callback.user_data(),
                },
                complete_inline_on_submit: true,
            }))
            .cast::<c_void>(),
        };
        preparing.register(raw1, &mut Some(callback), None).unwrap();
        let pc1 = PreparedCall {
            inner: Arc::new(PreparedCallInner {
                call_id: id1,
                releases: Arc::clone(&rels),
                handoff: Arc::clone(&ho),
                released: AtomicBool::new(false),
            }),
        };
        *holder.lock().unwrap() = Some(pc1);
        // Submit (triggers inline completion -> drops PreparedCall inside completion -> hands off!).
        rels.submit_id(id1);

        // Case 3 & 4: forgotten call + cancel -> swept cleanly by `ReleaseSet::sweep()`.
        let preparing = rels.prepare().unwrap();
        let id2 = preparing.id;
        let raw2 = LogosAsyncCall {
            vtable: &M_VT,
            state: Box::into_raw(Box::new(MockCall {
                cb: LogosAsyncCallbacks {
                    abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
                    struct_size: size_of::<LogosAsyncCallbacks>(),
                    complete: None,
                    user_data: std::ptr::null_mut(),
                },
                complete_inline_on_submit: false,
            }))
            .cast::<c_void>(),
        };
        preparing.register(raw2, &mut Some(CallbackState::new(())), None).unwrap();
        let pc2 = PreparedCall {
            inner: Arc::new(PreparedCallInner {
                call_id: id2,
                releases: Arc::clone(&rels),
                handoff: Arc::clone(&ho),
                released: AtomicBool::new(false),
            }),
        };
        pc2.cancel();
        leak(pc2);

        svc.shutdown_and_join();
        rels.sweep();

        assert!(
            !IN_COMPLETION_RELEASED.load(Ordering::SeqCst),
            "Case 1 violated: released inside completion"
        );
        assert_eq!(
            RELEASE_COUNT.load(Ordering::SeqCst),
            2,
            "both Case 1 and Case 3 calls must be released"
        );
        assert_eq!(CANCEL_COUNT.load(Ordering::SeqCst), 1);
    }

    type InSubscribe = Box<dyn Fn(LogosSubscriptionId) + Send>;

    // One route handle's Runtime side, which counts operations that overlap.
    struct MockRoute {
        in_use: AtomicUsize,
        overlaps: AtomicUsize,
        operations: AtomicUsize,
        released: AtomicUsize,
        /// The events that `subscribe` delivers before it returns.
        early_events: AtomicUsize,
        /// `subscribe` answers the identifier 0.
        zero_ids: AtomicBool,
        /// What `subscribe` runs with the identifier before it returns.
        in_subscribe: Mutex<Option<InSubscribe>>,
        /// What `unsubscribe` runs before it answers, and the failures it answers first.
        in_unsubscribe: Mutex<Option<Box<dyn Fn() + Send>>>,
        unsubscribe_failures: AtomicUsize,
        /// What `unsubscribe` was called with.
        unsubscribed: Mutex<Vec<LogosSubscriptionId>>,
        /// `subscribe` is refused.
        refuses_subscribe: AtomicBool,
        /// `observe_end` (1) or `observe_subscription_end` (2) is refused with `message`, which the
        /// release overwrites: the diagnostics last until then (IF l.1786-1787).
        refuses_observe: AtomicUsize,
        message: Mutex<Vec<u8>>,
        /// What a call runs while it is in progress, and what the release runs.
        in_call: Box<dyn Fn() + Send + Sync>,
        in_release: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        prepares: MockPrepares,
        /// The route's state, which the Runtime has until the release.
        observer: AtomicPtr<c_void>,
    }

    impl MockRoute {
        fn refusal(&self) -> LogosResult {
            let message = self.message.lock().unwrap().as_ptr().cast();
            LogosResult { code: ErrorCode::NotReady.raw(), message, ..LogosResult::OK }
        }

        fn during(&self, f: impl FnOnce()) {
            if self.in_use.fetch_add(1, Ordering::SeqCst) > 0 {
                self.overlaps.fetch_add(1, Ordering::SeqCst);
            }
            self.operations.fetch_add(1, Ordering::SeqCst);
            f();
            self.in_use.fetch_sub(1, Ordering::SeqCst);
        }
    }

    unsafe fn mock(route: *mut LogosRouteHandle) -> &'static MockRoute {
        // SAFETY: the handle's state is the test's leaked `MockRoute`.
        unsafe { &*(*route).state.cast::<MockRoute>() }
    }

    fn refused() -> LogosResult {
        LogosResult { code: ErrorCode::NotReady.raw(), ..LogosResult::OK }
    }

    fn pause() {
        std::thread::sleep(std::time::Duration::from_micros(50));
    }

    unsafe extern "C" fn mock_call(
        route: *mut LogosRouteHandle,
        _: *const c_char,
        _: *const u8,
        _: usize,
        out: *mut *mut u8,
        out_len: *mut usize,
    ) -> LogosResult {
        // SAFETY: a test's handle, and the SDK's output pointers.
        unsafe {
            let m = mock(route);
            m.during(&m.in_call);
            *out = Box::into_raw(Box::new([0xA0u8])).cast();
            *out_len = 1;
        }
        LogosResult::OK
    }

    unsafe extern "C" fn mock_release_response(route: *mut LogosRouteHandle, p: *mut u8, _: usize) {
        // SAFETY: a test's handle, and the response `mock_call` made.
        unsafe {
            mock(route).during(pause);
            drop(Box::from_raw(p.cast::<[u8; 1]>()));
        }
    }

    unsafe extern "C" fn mock_subscribe(
        route: *mut LogosRouteHandle,
        _: *const c_char,
        handler: Option<crate::abi::LogosEventHandler>,
        user_data: *mut c_void,
        out: *mut LogosSubscriptionId,
    ) -> LogosResult {
        // SAFETY: a test's handle, and the SDK's output pointer.
        unsafe {
            let m = mock(route);
            m.during(pause);
            let early = m.early_events.load(Ordering::SeqCst);
            for _ in 0..early {
                handler.unwrap()(c"a.b_event".as_ptr(), [0xA0u8].as_ptr(), 1, user_data);
            }
            if early > 0 {
                // Time for a worker that would not wait for the id.
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            *out = match m.zero_ids.load(Ordering::SeqCst) {
                true => 0,
                false => NEXT_HANDLE_ID.fetch_add(1, Ordering::Relaxed),
            };
            if let Some(f) = &*m.in_subscribe.lock().unwrap() {
                f(*out);
            }
            if m.refuses_subscribe.load(Ordering::SeqCst) {
                return refused();
            }
        }
        LogosResult::OK
    }

    unsafe extern "C" fn mock_unsubscribe(
        route: *mut LogosRouteHandle,
        id: LogosSubscriptionId,
    ) -> LogosResult {
        // SAFETY: a test's handle.
        let m = unsafe { mock(route) };
        m.during(pause);
        m.unsubscribed.lock().unwrap().push(id);
        if let Some(f) = &*m.in_unsubscribe.lock().unwrap() {
            f();
        }
        let left = m.unsubscribe_failures.load(Ordering::SeqCst);
        m.unsubscribe_failures.store(left.saturating_sub(1), Ordering::SeqCst);
        if left > 0 { refused() } else { LogosResult::OK }
    }

    unsafe extern "C" fn mock_release(route: *mut LogosRouteHandle) {
        // SAFETY: a test's handle.
        let m = unsafe { mock(route) };
        m.during(pause);
        if let Some(f) = m.in_release.lock().unwrap().take() {
            f();
        }
        m.observer.store(std::ptr::null_mut(), Ordering::SeqCst);
        for b in m.message.lock().unwrap().iter_mut().filter(|b| **b != 0) {
            *b = b'x';
        }
        m.released.fetch_add(1, Ordering::SeqCst);
    }

    unsafe extern "C" fn mock_prepare(
        route: *mut LogosRouteHandle,
        _: *const c_char,
        _: *const u8,
        _: usize,
        _: *const LogosAsyncOptions,
        callbacks: *const LogosAsyncCallbacks,
        out: *mut LogosAsyncCall,
    ) -> LogosResult {
        // SAFETY: a test's handle.
        let m = unsafe { mock(route) };
        m.during(pause);
        // SAFETY: the SDK's pointers.
        unsafe { m.prepares.prepare(callbacks, out) }
    }

    unsafe extern "C" fn mock_observe_end(
        route: *mut LogosRouteHandle,
        _: Option<crate::abi::LogosRouteEndHandler>,
        user_data: *mut c_void,
    ) -> LogosResult {
        // SAFETY: a test's handle.
        let m = unsafe { mock(route) };
        m.observer.store(user_data, Ordering::SeqCst);
        if m.refuses_observe.load(Ordering::SeqCst) == 1 {
            return m.refusal();
        }
        LogosResult::OK
    }

    unsafe extern "C" fn mock_observe_subscription_end(
        route: *mut LogosRouteHandle,
        _: Option<crate::abi::LogosSubscriptionEndHandler>,
        _: *mut c_void,
    ) -> LogosResult {
        // SAFETY: a test's handle.
        let m = unsafe { mock(route) };
        if m.refuses_observe.load(Ordering::SeqCst) == 2 {
            return m.refusal();
        }
        LogosResult::OK
    }

    static MOCK_ROUTE: LogosRouteVtable = LogosRouteVtable {
        abi_version: LOGOS_ROUTE_VTABLE_ABI_VERSION,
        struct_size: size_of::<LogosRouteVtable>(),
        call: Some(mock_call),
        release_response: Some(mock_release_response),
        subscribe: Some(mock_subscribe),
        unsubscribe: Some(mock_unsubscribe),
        release: Some(mock_release),
        prepare_call: Some(mock_prepare),
        observe_end: Some(mock_observe_end),
        observe_subscription_end: Some(mock_observe_subscription_end),
    };

    /// A route without a set. Its handlers' states are freed after its release, as a set's close does.
    fn new_route(handle: LogosRouteHandle, on_end: Option<RouteEndCallback>) -> Route {
        struct States(Arc<Mutex<Vec<usize>>>);
        impl Drop for States {
            fn drop(&mut self) {
                for addr in self.0.lock().unwrap().drain(..) {
                    // SAFETY: made by `Box::into_raw`, and the route is released.
                    unsafe { drop(Box::from_raw(addr as *mut SubEventCbState)) };
                }
            }
        }
        let sub_cbs = Arc::<Mutex<Vec<usize>>>::default();
        let states = States(Arc::clone(&sub_cbs));
        // `RouteInner`'s drop releases the route before this is dropped.
        let handoff: HandoffFn = Arc::new(move |_| {
            let _states = &states;
            false
        });
        let (releases, fail) = (Arc::new(ReleaseSet::new()), Arc::new(FailState::new()));
        let inner = RouteInner::new(handle, releases, handoff, fail, on_end);
        Route { inner: Arc::new(inner), sub_cbs }
    }

    fn mock_route(in_call: impl Fn() + Send + Sync + 'static) -> (Route, &'static MockRoute) {
        let (handle, m) = mock_handle(in_call);
        (new_route(handle, None), m)
    }

    fn mock_handle(
        in_call: impl Fn() + Send + Sync + 'static,
    ) -> (LogosRouteHandle, &'static MockRoute) {
        let m: &'static MockRoute = leak(MockRoute {
            in_use: AtomicUsize::new(0),
            overlaps: AtomicUsize::new(0),
            operations: AtomicUsize::new(0),
            released: AtomicUsize::new(0),
            early_events: AtomicUsize::new(0),
            zero_ids: AtomicBool::new(false),
            in_subscribe: Mutex::default(),
            in_unsubscribe: Mutex::default(),
            unsubscribe_failures: AtomicUsize::new(0),
            unsubscribed: Mutex::default(),
            refuses_subscribe: AtomicBool::new(false),
            refuses_observe: AtomicUsize::new(0),
            message: Mutex::new(b"the binding refused it\0".to_vec()),
            in_call: Box::new(in_call),
            in_release: Mutex::default(),
            prepares: MockPrepares::default(),
            observer: AtomicPtr::default(),
        });
        let handle = LogosRouteHandle {
            vtable: &MOCK_ROUTE,
            state: (&raw const *m).cast_mut().cast::<c_void>(),
        };
        (handle, m)
    }

    const HUNG: std::time::Duration = std::time::Duration::from_secs(10);

    /// [SPEC INTERFACE §2.8] "A caller MUST externally serialize operations on one route handle."
    #[test]
    fn operations_on_one_route_are_serialized() {
        let (route, m) = mock_route(pause);
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let route = route.clone();
                std::thread::spawn(move || {
                    for _ in 0..50 {
                        assert_eq!(route.call_raw("ping", &[0xA0]), Ok(vec![0xA0]));
                        let r = route.prepare_raw("ping", &[0xA0], None, false, |_| {});
                        assert_eq!(r.unwrap_err().code(), ErrorCode::NotReady);
                        let s = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), None);
                        s.unwrap().unsubscribe().unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        route.release();
        // A call is two operations: the call, and its response's release.
        assert_eq!(m.operations.load(Ordering::SeqCst), 4 * 50 * 5 + 1);
        assert_eq!(m.overlaps.load(Ordering::SeqCst), 0);
        assert_eq!(m.released.load(Ordering::SeqCst), 1);
    }

    /// [SPEC INTERFACE §2.8] "Operations through distinct route handles MAY execute concurrently."
    #[test]
    fn distinct_routes_are_concurrent() {
        let both = Arc::new(std::sync::Barrier::new(2));
        let (tx, rx) = std::sync::mpsc::channel();
        for _ in 0..2 {
            let (both, tx) = (Arc::clone(&both), tx.clone());
            std::thread::spawn(move || {
                let (route, _) = mock_route(move || {
                    both.wait();
                });
                tx.send(route.call_raw("ping", &[0xA0])).unwrap();
            });
        }
        for _ in 0..2 {
            assert_eq!(
                rx.recv_timeout(HUNG),
                Ok(Ok(vec![0xA0])),
                "the calls waited for each other"
            );
        }
    }

    /// A release waits for the call in progress, and an operation that waits for it is refused.
    /// Every releaser returns after the handle is gone.
    #[test]
    fn release_does_not_race_a_call() {
        let (entered_tx, entered) = std::sync::mpsc::channel();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let g = Arc::clone(&gate);
        let (route, m) = mock_route(move || {
            entered_tx.send(()).unwrap();
            let mut open = g.0.lock().unwrap();
            while !*open {
                open = g.1.wait(open).unwrap();
            }
        });
        let spawn = |f: fn(&Route) -> Option<ErrorCode>| {
            let (tx, rx) = std::sync::mpsc::channel();
            let route = route.clone();
            std::thread::spawn(move || tx.send((f(&route), m.released.load(Ordering::SeqCst))));
            rx
        };
        let call: fn(&Route) -> Option<ErrorCode> =
            |r| r.call_raw("ping", &[0xA0]).err().map(|f| f.code());
        let release: fn(&Route) -> Option<ErrorCode> = |r| {
            r.release();
            None
        };
        let first = spawn(call);
        entered.recv_timeout(HUNG).unwrap();
        let waiting = spawn(call);
        std::thread::sleep(std::time::Duration::from_millis(50));
        let releases = [spawn(release), spawn(release)];
        assert_eq!(waiting.recv_timeout(HUNG), Ok((Some(ErrorCode::NotReady), 0)));
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(releases.iter().all(|r| r.try_recv().is_err()), "released during a call");
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        assert_eq!(first.recv_timeout(HUNG).unwrap().0, None);
        for r in releases {
            assert_eq!(r.recv_timeout(HUNG), Ok((None, 1)));
        }
        assert_eq!(m.overlaps.load(Ordering::SeqCst), 0);
    }

    /// A call that re-enters the module on its own thread cannot wait for itself: an operation on
    /// the same handle is refused there, and a release is handed off.
    #[test]
    fn a_route_re_entered_by_its_call_refuses() {
        let cell: Arc<Mutex<Option<Route>>> = Arc::default();
        let c = Arc::clone(&cell);
        let (route, m) = mock_route(move || {
            let route = c.lock().unwrap().take().unwrap();
            assert_eq!(route.call_raw("ping", &[]).unwrap_err().code(), ErrorCode::NotReady);
            route.release();
        });
        *cell.lock().unwrap() = Some(route.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(route.call_raw("ping", &[0xA0])));
        assert_eq!(rx.recv_timeout(HUNG), Ok(Ok(vec![0xA0])), "the call waited for itself");
        assert_eq!(m.overlaps.load(Ordering::SeqCst), 0);
    }

    /// The worker starts before `subscribe`: its failure leaves no subscription behind. Nor does a
    /// worker deliver an event before the subscription has its id.
    #[test]
    fn a_subscriptions_worker_starts_first() {
        let (route, m) = mock_route(|| {});
        crate::threads::fail_start(1);
        let f = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), None).unwrap_err();
        assert_eq!(f.code(), ErrorCode::Module);
        assert_eq!(m.operations.load(Ordering::SeqCst), 0, "subscribed without a worker");

        m.early_events.store(1, Ordering::SeqCst);
        let (tx, rx) = std::sync::mpsc::channel();
        // SAFETY: the subscription outlives its handler.
        let on_event: EventCallback =
            Box::new(move |_| tx.send(unsafe { &*ACTIVE_SUB.with(Cell::get) }.id()).unwrap());
        let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        assert_eq!(rx.recv_timeout(HUNG), Ok(sub.id()));
    }

    /// [SPEC INTERFACE §2.8] A handler may unsubscribe its own subscription, and nothing else on its
    /// route. Two handlers that ended each other's would wait for each other.
    #[test]
    fn a_handler_unsubscribes_only_its_own_subscription() {
        type Subs = Arc<Mutex<Vec<Subscription>>>;
        let subs: Subs = Arc::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let code = |r: Result<(), Failure>| r.map_err(|f| f.code());
        let (s, t) = (Arc::clone(&subs), tx.clone());
        let on_end: RouteEndCallback = Box::new(move |_| {
            t.send(s.lock().unwrap().iter().map(|s| code(s.unsubscribe())).collect()).unwrap();
        });
        let (handle, m) = mock_handle(|| {});
        let route = new_route(handle, Some(on_end));
        let s = Arc::clone(&subs);
        let on_event: EventCallback = Box::new(move |_| {
            let subs = s.lock().unwrap().clone();
            // The other one first.
            let answers: Vec<_> = subs.iter().rev().map(|s| code(s.unsubscribe())).collect();
            tx.send(answers).unwrap();
        });
        let own = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        let other = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), None).unwrap();
        subs.lock().unwrap().extend([own.clone(), other.clone()]);

        let refused = Err(ErrorCode::NotReady);
        let st = RouteCbState { route_id: route.inner.id, inner: Arc::downgrade(&route.inner) };
        // SAFETY: the call's user data is `st`.
        unsafe {
            route_end_trampoline(ErrorCode::NotReady.raw(), (&raw const st).cast_mut().cast())
        };
        assert_eq!(rx.recv_timeout(HUNG), Ok(vec![refused, refused]), "the route's end handler");
        own.inner.push_event(vec![0xA0]);
        assert_eq!(rx.recv_timeout(HUNG), Ok(vec![refused, Ok(())]), "an event handler");
        assert_eq!(m.operations.load(Ordering::SeqCst), 3, "subscribed twice, unsubscribed once");
        assert_eq!(other.unsubscribe(), Ok(()));
        assert_eq!(m.operations.load(Ordering::SeqCst), 4);
        subs.lock().unwrap().clear();
    }

    /// [SPEC INTERFACE l.1934-1940] A handler is still running while another route's end handler runs inside
    /// it: its own route is refused there too, and after it.
    #[test]
    fn a_nested_handler_hides_no_route() {
        let (tx, rx) = std::sync::mpsc::channel();
        let outer: Arc<Mutex<Option<Route>>> = Arc::default();
        let o = Arc::clone(&outer);
        let calls = move || {
            let route = o.lock().unwrap().clone().unwrap();
            let answer = route.call_raw("ping", &[0xA0]);
            tx.send(answer.map_err(|f| f.code())).unwrap();
        };
        let in_end = calls.clone();
        let nested = new_route(mock_handle(|| {}).0, Some(Box::new(move |_| in_end())));
        let st = RouteCbState { route_id: nested.inner.id, inner: Arc::downgrade(&nested.inner) };
        let on_event: EventCallback = Box::new(move |_| {
            // SAFETY: the call's user data is `st`.
            unsafe {
                route_end_trampoline(ErrorCode::NotReady.raw(), (&raw const st).cast_mut().cast());
            }
            calls();
        });
        let (route, _) = mock_route(|| {});
        *outer.lock().unwrap() = Some(route.clone());
        let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        sub.inner.push_event(vec![0xA0]);
        assert_eq!(rx.recv_timeout(HUNG), Ok(Err(ErrorCode::NotReady)), "in the nested handler");
        assert_eq!(rx.recv_timeout(HUNG), Ok(Err(ErrorCode::NotReady)), "after it");
        sub.unsubscribe().unwrap();
        assert_eq!(route.call_raw("ping", &[0xA0]), Ok(vec![0xA0]));
        // The route has the handler, and the handler has the route.
        *outer.lock().unwrap() = None;
    }

    /// [SPEC INTERFACE §2.5] `subscribe` writes "an identifier scoped to that route": 0 is one, and
    /// another subscription may have an equal one.
    #[test]
    fn a_subscription_identifier_may_be_zero() {
        let (tx, rx) = std::sync::mpsc::channel();
        let zero_route = || {
            let t = tx.clone();
            let on_end: RouteEndCallback = Box::new(move |_| t.send(None).unwrap());
            let (handle, m) = mock_handle(|| {});
            m.zero_ids.store(true, Ordering::SeqCst);
            (new_route(handle, Some(on_end)), m)
        };
        let (route, m) = zero_route();
        let unsubscribed = || m.unsubscribed.lock().unwrap().len();
        let ends = || {
            let (tx, rx) = std::sync::mpsc::channel();
            let on_end: SubscriptionEndCallback = Box::new(move |code| tx.send(code).unwrap());
            (Some(on_end), rx)
        };

        // It delivers, and is unsubscribed.
        let t = tx.clone();
        let on_event: EventCallback = Box::new(move |bytes| t.send(Some(bytes)).unwrap());
        let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        assert_eq!(sub.id(), 0);
        sub.inner.push_event(vec![0xA0]);
        assert_eq!(rx.recv_timeout(HUNG), Ok(Some(vec![0xA0])));
        assert_eq!(sub.unsubscribe(), Ok(()));
        assert_eq!(unsubscribed(), 1, "unsubscribed at the Runtime");

        // It reports its end.
        let (on_end, ended) = ends();
        let sub = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), on_end).unwrap();
        let st = RouteCbState { route_id: route.inner.id, inner: Arc::downgrade(&route.inner) };
        let user_data = (&raw const st).cast_mut().cast::<c_void>();
        // SAFETY: the call's user data is `st`.
        unsafe { route_sub_end_trampoline(0, ErrorCode::Transport.raw(), user_data) };
        assert_eq!(ended.recv_timeout(HUNG), Ok(ErrorCode::Transport));
        assert_eq!(sub.unsubscribe(), Ok(()));
        assert_eq!(unsubscribed(), 2);

        // Its own handler ends it, and no other subscription with that identifier on the route.
        let cell: Arc<Mutex<Vec<Subscription>>> = Arc::default();
        let (answers_tx, answers) = std::sync::mpsc::channel();
        let c = Arc::clone(&cell);
        let on_event: EventCallback = Box::new(move |_| {
            let subs = c.lock().unwrap().clone();
            let codes = subs.iter().map(|s| s.unsubscribe().map_err(|f| f.code()));
            answers_tx.send(codes.collect::<Vec<_>>()).unwrap();
        });
        let own = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        let same = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), None).unwrap();
        cell.lock().unwrap().extend([same.clone(), own.clone()]);
        own.inner.push_event(vec![0xA0]);
        let refused = Err(ErrorCode::NotReady);
        assert_eq!(answers.recv_timeout(HUNG), Ok(vec![refused, Ok(())]));
        assert_eq!(unsubscribed(), 3);
        cell.lock().unwrap().clear();
        assert_eq!(same.unsubscribe(), Ok(()));
        assert_eq!(unsubscribed(), 4);

        // For a handler of another route's it is no handler of its own either: it waits for the
        // handler that runs.
        let (other_route, o) = zero_route();
        let (entered_tx, entered) = std::sync::mpsc::channel();
        let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        let on_event: EventCallback = Box::new(move |_| {
            entered_tx.send(()).unwrap();
            gate.lock().unwrap().recv_timeout(HUNG).unwrap();
        });
        let other = other_route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        other.inner.push_event(vec![0xA0]);
        entered.recv_timeout(HUNG).unwrap();
        let (codes_tx, codes) = std::sync::mpsc::channel();
        let s = other.clone();
        let on_event: EventCallback =
            Box::new(move |_| codes_tx.send(s.unsubscribe().map_err(|f| f.code())).unwrap());
        let from = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        from.inner.push_event(vec![0xA0]);
        assert!(codes.recv_timeout(std::time::Duration::from_millis(100)).is_err(), "did not wait");
        gate_tx.send(()).unwrap();
        assert_eq!(codes.recv_timeout(HUNG), Ok(Ok(())));
        assert_eq!(*o.unsubscribed.lock().unwrap(), [0]);
        assert_eq!(from.unsubscribe(), Ok(()));
        assert_eq!(unsubscribed(), 5);

        // It is unsubscribed past its bound.
        let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        let on_event: EventCallback =
            Box::new(move |_| gate.lock().unwrap().recv_timeout(HUNG).unwrap());
        let (on_end, ended) = ends();
        let sub = route.subscribe_raw_bounded(c"a.b_event", 1, on_event, on_end).unwrap();
        for _ in 0..3 {
            sub.inner.push_event(vec![0xA0]);
        }
        for _ in 0..2 {
            let _ = gate_tx.send(());
        }
        assert_eq!(ended.recv_timeout(HUNG), Ok(ErrorCode::Module));
        assert_eq!(unsubscribed(), 6, "unsubscribed past its bound");
        assert_eq!(*m.unsubscribed.lock().unwrap(), [0; 6]);
    }

    /// A428-SR-11 (b): after the author's unsubscription is answered OK, no handler of the
    /// subscription begins, its end handler included. Here an end comes while a handler runs, the
    /// bound passed or one the Runtime reports, and the unsubscription comes before the worker
    /// takes that end.
    #[test]
    fn no_end_handler_after_a_successful_unsubscription() {
        for runtime in [false, true] {
            let (route, m) = mock_route(|| {});
            let (entered_tx, entered) = std::sync::mpsc::channel::<()>();
            let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
            let gate = Mutex::new(gate);
            let on_event: EventCallback = Box::new(move |_| {
                let _ = entered_tx.send(());
                gate.lock().unwrap().recv_timeout(HUNG).unwrap();
            });
            let (tx, ended) = std::sync::mpsc::channel();
            let on_end: SubscriptionEndCallback = Box::new(move |code| tx.send(code).unwrap());
            let sub = route.subscribe_raw_bounded(c"a.b_event", 1, on_event, Some(on_end)).unwrap();
            sub.inner.push_event(vec![0xA0]);
            entered.recv_timeout(HUNG).unwrap();
            if runtime {
                assert!(sub.inner.signal_runtime_end(ErrorCode::NotReady), "the Runtime's end");
                assert!(sub.inner.lock_queue().runtime_end.is_some());
            } else {
                sub.inner.push_event(vec![0xA0]);
                sub.inner.push_event(vec![0xA0]);
                assert!(sub.inner.lock_queue().overflowed, "the bound is passed");
            }
            // The handler returns once the unsubscription has been answered.
            let s = sub.clone();
            let released = on_a_thread(move || {
                until("unsubscribed", || s.inner.lock_queue().closed);
                gate_tx.send(()).unwrap();
            });
            assert_eq!(sub.unsubscribe(), Ok(()), "runtime {runtime}");
            released.recv_timeout(HUNG).unwrap();
            let none = ended.try_recv();
            assert_eq!(none, Err(std::sync::mpsc::TryRecvError::Empty), "runtime {runtime}");
            assert_eq!(*m.unsubscribed.lock().unwrap(), [sub.id()], "only the author's");
        }
    }

    /// [G339] A subscription that passes its bound before `subscribe` has returned is ended, and
    /// unsubscribed at the Runtime, as one that passes it later.
    #[test]
    fn a_bound_passed_inside_subscribe_unsubscribes() {
        for zero_ids in [false, true] {
            let (route, m) = mock_route(|| {});
            m.zero_ids.store(zero_ids, Ordering::SeqCst);
            m.early_events.store(3, Ordering::SeqCst);
            let seen = Arc::new(AtomicUsize::new(0));
            let s = Arc::clone(&seen);
            let on_event: EventCallback = Box::new(move |_| {
                s.fetch_add(1, Ordering::SeqCst);
            });
            let (tx, ended) = std::sync::mpsc::channel();
            let on_end: SubscriptionEndCallback = Box::new(move |code| tx.send(code).unwrap());
            let sub = route.subscribe_raw_bounded(c"a.b_event", 1, on_event, Some(on_end)).unwrap();
            assert_eq!(ended.recv_timeout(HUNG), Ok(ErrorCode::Module));
            assert_eq!(seen.load(Ordering::SeqCst), 1, "what the bound admitted");
            assert_eq!(*m.unsubscribed.lock().unwrap(), [sub.id()]);
        }
    }

    /// [G339, SPEC INTERFACE §2.5] "A binding MUST NOT discard an individual event admitted to an
    /// active subscription; it delivers every such event in order or ends the subscription." A typed
    /// event that does not decode cannot be delivered, so it ends it.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no processes")]
    fn an_event_that_does_not_decode_ends_its_subscription() {
        const SECRET: &[u8] = b"\x6Ca-planted-ev";
        const CHILD: &str = "LCN_UNDECODABLE_EVENT_CHILD";
        const NAME: &str = "an_event_that_does_not_decode_ends_its_subscription";
        if std::env::var_os(CHILD).is_none() {
            // What it leaves on standard error is read from a child process.
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", &format!("consumer::tests::{NAME}"), "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{err}");
            let line = "logos-sdk: the event logos.runtime_control.inventory_changed_event does not \
                        decode: its subscription ends";
            assert!(!err.contains("a-planted"), "the payload is on standard error: {err}");
            let lines: Vec<_> = err.lines().filter(|l| l.starts_with("logos-sdk")).collect();
            assert_eq!(lines, [line; 5], "one line for each subscription that ended");
            return;
        }

        let good =
            || typed::to_cbor(&InventoryChangedEvent { collection: InventoryCollection::Modules });
        type Runs = std::sync::mpsc::Receiver<()>;
        type Ends = std::sync::mpsc::Receiver<ErrorCode>;
        // `queue` is in the queue before the worker looks at it.
        let subscribe =
            |route: &Route, queue: &[Vec<u8>], own: bool| -> (Subscription, Runs, Ends) {
                let (tx, runs) = std::sync::mpsc::channel();
                let (end_tx, ends) = std::sync::mpsc::channel();
                let cell: Arc<Mutex<Option<Subscription>>> = Arc::default();
                let c = Arc::clone(&cell);
                let on_event = move |_: InventoryChangedEvent| {
                    tx.send(()).unwrap();
                    if own {
                        c.lock().unwrap().take().unwrap().unsubscribe().unwrap();
                    }
                };
                let on_end: SubscriptionEndCallback =
                    Box::new(move |code| end_tx.send(code).unwrap());
                let sub = route.subscribe(on_event, Some(on_end)).unwrap();
                *cell.lock().unwrap() = Some(sub.clone());
                sub.inner.queue.lock().unwrap().events.extend(queue.iter().cloned());
                sub.inner.cv.notify_all();
                (sub, runs, ends)
            };
        let quiet = std::time::Duration::from_millis(100);
        let unsubscribed = |m: &MockRoute| m.unsubscribed.lock().unwrap().clone();

        // Not CBOR, no event's map, and no bytes. One that decodes is behind it, and one is before
        // the last.
        for (bad, before) in [(&[0xFFu8][..], 0), (SECRET, 0), (&[], 0), (SECRET, 1)] {
            let (route, m) = mock_route(|| {});
            let mut queue = vec![good(); before];
            queue.extend([bad.to_vec(), good()]);
            let (sub, runs, ends) = subscribe(&route, &queue, false);
            assert_eq!(ends.recv_timeout(HUNG), Ok(ErrorCode::Module));
            assert_eq!(unsubscribed(m), [sub.id()], "unsubscribed at the Runtime");
            sub.inner.push_event(good());
            assert!(sub.inner.queue.lock().unwrap().events.is_empty(), "still accepts events");
            assert_eq!(sub.unsubscribe(), Ok(()));
            route.release();
            assert_eq!(runs.try_iter().count(), before, "only what came before it is delivered");
            assert_eq!(ends.try_iter().count(), 0, "ended once");
            assert_eq!(unsubscribed(m), [sub.id()], "unsubscribed once");
        }

        // After the author's own unsubscription there is nothing to end.
        let (route, m) = mock_route(|| {});
        let (sub, runs, ends) = subscribe(&route, &[good(), SECRET.to_vec()], true);
        assert_eq!(runs.recv_timeout(HUNG), Ok(()));
        assert!(ends.recv_timeout(quiet).is_err(), "ended after the author's unsubscription");
        route.release();
        assert_eq!(unsubscribed(m), [sub.id()]);
        assert_eq!(ends.try_iter().count(), 0);

        // Nor once it has begun, when the worker got to the event first. If the Runtime refuses it, the
        // subscription is still the author's and has lost an event, so it ends.
        for fails in [0, 1] {
            let (route, m) = mock_route(|| {});
            m.unsubscribe_failures.store(fails, Ordering::SeqCst);
            let (sub, _runs, ends) = subscribe(&route, &[], false);
            let s = sub.clone();
            *m.in_unsubscribe.lock().unwrap() = Some(Box::new(move || {
                let queue = || s.inner.queue.lock().unwrap();
                if s.inner.queue.lock().unwrap().closed {
                    return;
                }
                queue().events.push_back(SECRET.to_vec());
                s.inner.cv.notify_all();
                while !queue().events.is_empty() {
                    std::thread::yield_now();
                }
                // Time for a worker that would not wait for the answer.
                let until = std::time::Instant::now() + quiet;
                while !queue().closed && std::time::Instant::now() < until {
                    std::thread::yield_now();
                }
            }));
            let answer = sub.unsubscribe().map_err(|f| f.code());
            *m.in_unsubscribe.lock().unwrap() = None;
            if fails > 0 {
                assert_eq!(answer, Err(ErrorCode::NotReady));
                assert_eq!(
                    ends.recv_timeout(HUNG),
                    Ok(ErrorCode::Module),
                    "lost an event silently"
                );
                assert_eq!(unsubscribed(m), [sub.id(); 2], "unsubscribed at the Runtime");
            } else {
                assert_eq!(answer, Ok(()));
                assert!(ends.recv_timeout(quiet).is_err(), "ended by the author's unsubscription");
                assert_eq!(unsubscribed(m), [sub.id()]);
            }
            route.release();
            assert_eq!(ends.try_iter().count(), 0);
        }

        // A failed instance starts no handler, so it decodes nothing.
        let (route, _) = mock_route(|| {});
        route.inner.fail.fail("failed".to_owned());
        let (_sub, runs, ends) = subscribe(&route, &[SECRET.to_vec()], false);
        assert!(ends.recv_timeout(quiet).is_err(), "ended on a failed instance");
        route.release();
        assert_eq!((runs.try_iter().count(), ends.try_iter().count()), (0, 0));

        // A raw subscription gets the bytes as they are.
        let (route, m) = mock_route(|| {});
        let (tx, raw) = std::sync::mpsc::channel();
        let on_event: EventCallback = Box::new(move |bytes| tx.send(bytes).unwrap());
        let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        for bytes in [SECRET, &[], &[0xA0]] {
            sub.inner.push_event(bytes.to_vec());
            assert_eq!(raw.recv_timeout(HUNG), Ok(bytes.to_vec()));
        }
        assert_eq!(unsubscribed(m), []);
    }

    /// [SPEC INTERFACE §2.5] "Deactivation of the subscription discards its queued deliveries" (l.1408):
    /// those in the SDK's queue too.
    #[test]
    fn an_unsubscription_discards_the_queue() {
        for own in [true, false] {
            let (route, m) = mock_route(|| {});
            let cell: Arc<Mutex<Option<Subscription>>> = Arc::default();
            let (entered_tx, entered) = std::sync::mpsc::channel();
            let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
            let (c, gate) = (Arc::clone(&cell), Mutex::new(gate));
            let on_event: EventCallback = Box::new(move |_| {
                entered_tx.send(()).unwrap();
                if own {
                    c.lock().unwrap().as_ref().unwrap().unsubscribe().unwrap();
                } else {
                    let _ = gate.lock().unwrap().recv_timeout(HUNG);
                }
            });
            let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
            *cell.lock().unwrap() = Some(sub.clone());
            sub.inner.queue.lock().unwrap().events.extend(vec![vec![0xA0]; 3]);
            sub.inner.cv.notify_all();
            entered.recv_timeout(HUNG).unwrap();
            if own {
                // No release before the worker has ended by itself: one would empty the queue.
                sub.inner.worker.join();
            } else {
                let s = sub.clone();
                let unsubscribes = std::thread::spawn(move || s.unsubscribe());
                while !sub.inner.queue.lock().unwrap().closed {
                    std::thread::yield_now();
                }
                drop(gate_tx);
                assert_eq!(unsubscribes.join().unwrap(), Ok(()));
            }
            assert_eq!(entered.try_iter().count(), 0, "a handler began after the unsubscription");
            assert_eq!(*m.unsubscribed.lock().unwrap(), [sub.id()]);
            cell.lock().unwrap().take();
            route.release();
        }
    }

    /// [IMPL] The SDK's promise to the author: a subscription that is still theirs loses no event without
    /// an end. After a failed unsubscription nothing has changed, and the next one asks the Runtime again.
    #[test]
    fn a_failed_unsubscription_changes_nothing() {
        let code = |r: Result<(), Failure>| r.map_err(|f| f.code());
        // Another thread's, while the handler runs and an event waits.
        let (route, m) = mock_route(|| {});
        m.unsubscribe_failures.store(1, Ordering::SeqCst);
        let (tx, events) = std::sync::mpsc::channel();
        let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        let on_event: EventCallback = Box::new(move |bytes| {
            tx.send(bytes).unwrap();
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        });
        let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        sub.inner.push_event(vec![1]);
        assert_eq!(events.recv_timeout(HUNG), Ok(vec![1]));
        sub.inner.push_event(vec![2]);
        drop(gate_tx);
        assert_eq!(code(sub.unsubscribe()), Err(ErrorCode::NotReady));
        assert_eq!(events.recv_timeout(HUNG), Ok(vec![2]), "a waiting event was lost");
        sub.inner.push_event(vec![3]);
        assert_eq!(events.recv_timeout(HUNG), Ok(vec![3]), "a later event was lost");
        assert_eq!(sub.unsubscribe(), Ok(()));
        assert_eq!(
            *m.unsubscribed.lock().unwrap(),
            [sub.id(); 2],
            "the Runtime was not asked again"
        );
        sub.inner.push_event(vec![4]);
        assert_eq!(sub.unsubscribe(), Ok(()), "after a success it stays OK, unasked");
        assert_eq!(m.unsubscribed.lock().unwrap().len(), 2);
        route.release();
        assert_eq!(events.try_iter().count(), 0, "delivered after the unsubscription");

        // The handler's own.
        let (route, m) = mock_route(|| {});
        m.unsubscribe_failures.store(1, Ordering::SeqCst);
        let (tx, answers) = std::sync::mpsc::channel();
        let cell: Arc<Mutex<Option<Subscription>>> = Arc::default();
        let c = Arc::clone(&cell);
        let on_event: EventCallback = Box::new(move |bytes| {
            let sub = c.lock().unwrap().clone().unwrap();
            tx.send((bytes[0], code(sub.unsubscribe()))).unwrap();
        });
        let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        *cell.lock().unwrap() = Some(sub.clone());
        sub.inner.queue.lock().unwrap().events.extend([vec![1], vec![2], vec![3]]);
        sub.inner.cv.notify_all();
        assert_eq!(answers.recv_timeout(HUNG), Ok((1, Err(ErrorCode::NotReady))));
        assert_eq!(answers.recv_timeout(HUNG), Ok((2, Ok(()))), "a waiting event was lost");
        cell.lock().unwrap().take();
        assert_eq!(sub.unsubscribe(), Ok(()), "its worker has ended");
        assert_eq!(answers.try_iter().count(), 0, "delivered after the unsubscription");
        assert_eq!(*m.unsubscribed.lock().unwrap(), [sub.id(); 2]);
        route.release();
    }

    /// [IMPL] One unsubscription of a subscription at a time: another cannot know its answer yet.
    #[test]
    fn a_second_unsubscription_meanwhile_is_refused() {
        for fails in [0, 1] {
            let (route, m) = mock_route(|| {});
            m.unsubscribe_failures.store(fails, Ordering::SeqCst);
            let sub = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), None).unwrap();
            let (tx, second) = std::sync::mpsc::channel();
            let s = sub.clone();
            *m.in_unsubscribe.lock().unwrap() = Some(Box::new(move || {
                // While the first is inside the Runtime.
                let (s, tx) = (s.clone(), tx.clone());
                let answer = std::thread::spawn(move || s.unsubscribe().map_err(|f| f.code()));
                tx.send(answer.join().unwrap()).unwrap();
            }));
            let first = sub.unsubscribe().map_err(|f| f.code());
            *m.in_unsubscribe.lock().unwrap() = None;
            assert_eq!(second.try_recv(), Ok(Err(ErrorCode::NotReady)));
            assert_eq!(first, if fails > 0 { Err(ErrorCode::NotReady) } else { Ok(()) });
            assert_eq!(sub.unsubscribe(), Ok(()));
            assert_eq!(m.unsubscribed.lock().unwrap().len(), 1 + fails);
            route.release();
        }
    }

    /// [G339] A subscription that the SDK ended stays ended whatever the Runtime answered. If that was a
    /// failure, the author's unsubscription asks again.
    #[test]
    fn an_ended_subscription_is_unsubscribed_later() {
        let (route, m) = mock_route(|| {});
        m.unsubscribe_failures.store(1, Ordering::SeqCst);
        m.early_events.store(2, Ordering::SeqCst);
        let (tx, ends) = std::sync::mpsc::channel();
        let on_end: SubscriptionEndCallback = Box::new(move |code| tx.send(code).unwrap());
        let sub = route.subscribe_raw_bounded(c"a.b_event", 1, Box::new(|_| {}), Some(on_end));
        let sub = sub.unwrap();
        assert_eq!(ends.recv_timeout(HUNG), Ok(ErrorCode::Module));
        assert_eq!(m.unsubscribed.lock().unwrap().len(), 1);
        for _ in 0..2 {
            assert_eq!(sub.unsubscribe(), Ok(()));
            assert_eq!(*m.unsubscribed.lock().unwrap(), [sub.id(); 2], "the Runtime still has it");
        }
        route.release();
        assert_eq!(ends.try_iter().count(), 0);
    }

    /// [SPEC INTERFACE §2.5] The binding reports an end "exactly once" (l.1478), so one that comes before
    /// the SDK has recorded the subscription is kept for it. It is that subscription's only: not an
    /// earlier one's that had the identifier, and not from before its `subscribe` began.
    #[test]
    fn an_end_inside_subscribe_is_reported_once() {
        let quiet = std::time::Duration::from_millis(100);
        for zero_ids in [false, true] {
            let (route, m) = mock_route(|| {});
            m.zero_ids.store(zero_ids, Ordering::SeqCst);
            let st = RouteCbState { route_id: route.inner.id, inner: Arc::downgrade(&route.inner) };
            let st = Box::into_raw(Box::new(st)) as usize;
            // SAFETY: the call's user data is `st`, which is freed below.
            let end = move |id| unsafe {
                route_sub_end_trampoline(id, ErrorCode::Transport.raw(), st as *mut c_void)
            };
            let subscribe = || {
                let (tx, ends) = std::sync::mpsc::channel();
                let on_end: SubscriptionEndCallback = Box::new(move |code| tx.send(code).unwrap());
                (route.subscribe_raw(c"a.b_event", Box::new(|_| {}), Some(on_end)).unwrap(), ends)
            };

            // The identifier had a subscription that ended, one that was unsubscribed, and an end that
            // came late.
            let (ended, ended_ends) = subscribe();
            end(ended.id());
            assert_eq!(ended_ends.recv_timeout(HUNG), Ok(ErrorCode::Transport));
            let (gone, gone_ends) = subscribe();
            gone.unsubscribe().unwrap();
            end(gone.id());

            *m.in_subscribe.lock().unwrap() = Some(Box::new(end));
            let (sub, ends) = subscribe();
            assert_eq!(ends.recv_timeout(HUNG), Ok(ErrorCode::Transport), "the end was lost");
            assert_eq!(sub.unsubscribe(), Ok(()));
            assert!(gone_ends.try_recv().is_err() && ended_ends.try_recv().is_err());

            *m.in_subscribe.lock().unwrap() = None;
            end(0);
            let (later, later_ends) = subscribe();
            assert!(later_ends.recv_timeout(quiet).is_err(), "another one's end was reported");
            end(later.id());
            assert_eq!(later_ends.recv_timeout(HUNG), Ok(ErrorCode::Transport));
            route.release();
            for ends in [ends, ended_ends, gone_ends, later_ends] {
                assert_eq!(ends.try_iter().count(), 0, "reported again");
            }
            // SAFETY: made above, and no end comes any more.
            unsafe { drop(Box::from_raw(st as *mut RouteCbState)) };
        }
    }

    /// [SPEC INTERFACE §2.5] The release waits for every handler, that of a subscription whose identifier
    /// another one has got since included.
    #[test]
    fn a_release_waits_for_a_handler_whose_identifier_was_reused() {
        let (route, m) = mock_route(|| {});
        m.zero_ids.store(true, Ordering::SeqCst);
        let cell: Arc<Mutex<Option<Subscription>>> = Arc::default();
        let (entered_tx, entered) = std::sync::mpsc::channel();
        let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
        let returned = Arc::new(AtomicBool::new(false));
        let (c, gate, done) = (Arc::clone(&cell), Mutex::new(gate), Arc::clone(&returned));
        let on_event: EventCallback = Box::new(move |_| {
            c.lock().unwrap().take().unwrap().unsubscribe().unwrap();
            entered_tx.send(()).unwrap();
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
            std::thread::sleep(std::time::Duration::from_millis(50));
            done.store(true, Ordering::SeqCst);
        });
        let first = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        *cell.lock().unwrap() = Some(first.clone());
        first.inner.push_event(vec![0xA0]);
        entered.recv_timeout(HUNG).unwrap();
        let second = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), None).unwrap();
        assert_eq!(first.id(), second.id());
        drop(gate_tx);
        route.release();
        assert!(returned.load(Ordering::SeqCst), "released while a handler ran");
    }

    // A Runtime Control binding that materializes one route, after it ran its state, and prepares calls.
    struct MockControl(LogosRouteHandle, Box<dyn Fn()>, MockPrepares);

    unsafe extern "C" fn mock_rc_prepare(
        rc: *const LogosRuntimeControlBinding,
        _: *const c_char,
        _: *const u8,
        _: usize,
        _: *const LogosAsyncOptions,
        callbacks: *const LogosAsyncCallbacks,
        out: *mut LogosAsyncCall,
    ) -> LogosResult {
        // SAFETY: the binding's state is the test's `MockControl`, and the rest is the SDK's.
        unsafe { (*(*rc).state.cast::<MockControl>()).2.prepare(callbacks, out) }
    }

    unsafe extern "C" fn mock_materialize(
        rc: *const LogosRuntimeControlBinding,
        _: *const c_char,
        _: *const [u8; 32],
        _: *const u8,
        _: usize,
        out: *mut LogosRouteHandle,
    ) -> LogosResult {
        // SAFETY: the binding's state is the test's `MockControl`, and `out` is the SDK's.
        unsafe {
            let control = &*(*rc).state.cast::<MockControl>();
            (control.1)();
            *out = LogosRouteHandle { vtable: control.0.vtable, state: control.0.state };
        }
        LogosResult::OK
    }

    static MOCK_CONTROL: crate::abi::LogosRuntimeControlVtable =
        crate::abi::LogosRuntimeControlVtable {
            abi_version: crate::abi::LOGOS_RUNTIME_CONTROL_VTABLE_ABI_VERSION,
            struct_size: size_of::<crate::abi::LogosRuntimeControlVtable>(),
            schema_root: EXPECTED_RC_SCHEMA_ROOT,
            call: None,
            release_response: None,
            subscribe: None,
            unsubscribe: None,
            materialize_route: Some(mock_materialize),
            connect_remote: None,
            release: None,
            prepare_call: Some(mock_rc_prepare),
            observe_subscription_end: None,
        };

    fn mock_set(rc: &LogosRuntimeControlBinding) -> RouteSet {
        let service = Arc::new(ServiceThread::new("mock"));
        let svc = Arc::clone(&service);
        let handoff: HandoffFn = Arc::new(move |t| svc.post(t).is_ok());
        RouteSet::with(
            RcSource::Own(&raw const *rc as usize),
            None,
            service,
            handoff,
            Arc::default(),
        )
    }

    /// [SPEC INTERFACE §2.5] "It MUST NOT be invoked from an event or terminal callback for that
    /// handle": a route's set holds it until the set has released it, so a callback's reference to
    /// it is never the last one. A set that is closed meanwhile takes no route.
    #[test]
    fn a_set_releases_its_routes() {
        let (handle, m) = mock_handle(|| {});
        let held: Arc<Mutex<Option<Route>>> = Arc::default();
        let set: Arc<std::sync::OnceLock<RouteSet>> = Arc::default();
        let (h, s) = (Arc::clone(&held), Arc::clone(&set));
        let closes = AtomicBool::new(false);
        let mut control = MockControl(
            handle,
            Box::new(move || {
                if closes.swap(true, Ordering::SeqCst) {
                    s.get().unwrap().close();
                }
            }),
            MockPrepares::default(),
        );
        let rc = LogosRuntimeControlBinding {
            vtable: &MOCK_CONTROL,
            state: (&raw mut control).cast::<c_void>(),
        };
        let set = set.get_or_init(|| mock_set(&rc));
        let on_end: RouteEndCallback = Box::new(move |_| drop(h.lock().unwrap().take()));
        let route = set.materialize("r", [0; 32], &[0xA0], Some(on_end)).unwrap();
        let st = RouteCbState { route_id: route.inner.id, inner: Arc::downgrade(&route.inner) };
        *held.lock().unwrap() = Some(route);
        // SAFETY: the call's user data is `st`.
        unsafe {
            route_end_trampoline(ErrorCode::NotReady.raw(), (&raw const st).cast_mut().cast())
        };
        assert!(held.lock().unwrap().is_none(), "the module's last route is dropped");
        assert_eq!(m.released.load(Ordering::SeqCst), 0, "released in its own callback");

        let f = set.materialize("r", [0; 32], &[0xA0], None).unwrap_err();
        assert_eq!(f.code(), ErrorCode::InvalidParams, "{f:?}");
        assert_eq!(m.released.load(Ordering::SeqCst), 2, "both routes");
        assert!(set.core.routes.lock().unwrap().is_empty());
    }

    /// A428-SR-13: a refused `observe_end` or `observe_subscription_end` is read before the route's
    /// release, after which its diagnostics need not be there (IF l.1786-1787).
    #[test]
    fn a_refused_observation_is_read_before_the_release() {
        for which in [1, 2] {
            let (handle, m) = mock_handle(|| {});
            m.refuses_observe.store(which, Ordering::SeqCst);
            let control = MockControl(handle, Box::new(|| {}), MockPrepares::default());
            let state = (&raw const *leak(control)).cast_mut().cast::<c_void>();
            let rc = leak(LogosRuntimeControlBinding { vtable: &MOCK_CONTROL, state });
            let set = mock_set(rc);
            let f = set.materialize("r", [0; 32], &[0xA0], None).unwrap_err();
            assert_eq!(
                (f.code(), f.message()),
                (ErrorCode::NotReady, Some("the binding refused it"))
            );
            assert_eq!(m.released.load(Ordering::SeqCst), 1, "the route is released");
        }
    }

    /// A set over a binding that materializes one route, which lives as long as the test.
    fn owned_set() -> (RouteSet, Route, &'static MockRoute) {
        owned_set_with(|| {})
    }

    fn owned_set_with(
        in_call: impl Fn() + Send + Sync + 'static,
    ) -> (RouteSet, Route, &'static MockRoute) {
        let (handle, m) = mock_handle(in_call);
        let control = MockControl(handle, Box::new(|| {}), MockPrepares::default());
        let state = (&raw const *leak(control)).cast_mut().cast::<c_void>();
        let rc = leak(LogosRuntimeControlBinding { vtable: &MOCK_CONTROL, state });
        let set = mock_set(rc);
        let route = set.materialize("r", [0; 32], &[0xA0], None).unwrap();
        (set, route, m)
    }

    fn leaked_set() -> (&'static RouteSet, Route, &'static MockRoute) {
        let (set, route, m) = owned_set();
        (leak(set), route, m)
    }

    /// A prepared call whose Runtime side releases it as INTERFACE §2.9.1 says: the release waits for the
    /// completion callback.
    #[derive(Default)]
    struct MockCall {
        callbacks: Mutex<Option<LogosAsyncCallbacks>>,
        completing: Mutex<bool>,
        completed: Condvar,
        /// The completion runs inside `submit`.
        inline: AtomicBool,
        /// The release of a submitted call that has no outcome makes its completion (IF l.2041).
        completes_in_release: AtomicBool,
        submissions: AtomicUsize,
        in_submit: AtomicBool,
        /// The release began inside a submission.
        overlapped: AtomicBool,
        releases_begun: AtomicUsize,
        released: AtomicUsize,
        /// What a release runs before it returns.
        in_release: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        /// What a submission or a cancellation does, outside the completion.
        in_operation: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    }

    // SAFETY: the callbacks' user data is a `CompletionBox`, which may go to any thread.
    unsafe impl Send for MockCall {}
    // SAFETY: As above.
    unsafe impl Sync for MockCall {}

    impl MockCall {
        /// The Runtime completes the call, on this thread.
        fn complete(&self) {
            let callbacks = {
                let mut completing = self.completing.lock().unwrap();
                let Some(callbacks) = self.callbacks.lock().unwrap().take() else {
                    return;
                };
                *completing = true;
                callbacks
            };
            // SAFETY: the call's one completion.
            unsafe {
                callbacks.complete.unwrap()(
                    callbacks.user_data,
                    LogosResult::OK,
                    [0xA0u8].as_ptr(),
                    1,
                    LogosResponseOwner::EMPTY,
                );
            }
            *self.completing.lock().unwrap() = false;
            self.completed.notify_all();
        }

        fn operate(&self) {
            let operation = self.in_operation.lock().unwrap().take();
            if let Some(f) = operation {
                f();
            }
        }
    }

    unsafe fn mock_call_state(call: *mut LogosAsyncCall) -> &'static MockCall {
        // SAFETY: the call's state is the test's leaked `MockCall`.
        unsafe { &*(*call).state.cast::<MockCall>() }
    }

    unsafe extern "C" fn mock_submit(call: *mut LogosAsyncCall) {
        // SAFETY: a test's call.
        let c = unsafe { mock_call_state(call) };
        c.submissions.fetch_add(1, Ordering::SeqCst);
        c.in_submit.store(true, Ordering::SeqCst);
        if c.inline.load(Ordering::SeqCst) {
            c.complete();
        }
        c.operate();
        (0..20).for_each(|_| std::thread::yield_now());
        c.in_submit.store(false, Ordering::SeqCst);
    }

    unsafe extern "C" fn mock_cancel(call: *mut LogosAsyncCall) {
        // SAFETY: a test's call.
        unsafe { mock_call_state(call) }.operate();
    }

    unsafe extern "C" fn mock_release_call(call: *mut LogosAsyncCall) {
        // SAFETY: a test's call.
        let c = unsafe { mock_call_state(call) };
        c.releases_begun.fetch_add(1, Ordering::SeqCst);
        c.overlapped.fetch_or(c.in_submit.load(Ordering::SeqCst), Ordering::SeqCst);
        if let Some(f) = c.in_release.lock().unwrap().take() {
            f();
        }
        let submitted = c.submissions.load(Ordering::SeqCst) > 0;
        if submitted && c.completes_in_release.load(Ordering::SeqCst) {
            c.complete();
        }
        let mut g = c.completing.lock().unwrap();
        while *g {
            g = c.completed.wait(g).unwrap();
        }
        c.released.fetch_add(1, Ordering::SeqCst);
    }

    static MOCK_CALL: LogosAsyncCallVtable = LogosAsyncCallVtable {
        abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
        struct_size: size_of::<LogosAsyncCallVtable>(),
        submit: Some(mock_submit),
        cancel: Some(mock_cancel),
        release: Some(mock_release_call),
    };

    /// A binding's or route's `prepare_call`: refused until a test sets what it runs.
    #[derive(Default)]
    struct MockPrepares {
        during: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        /// It answers OK with no call.
        malformed: AtomicBool,
        made: Mutex<Vec<&'static MockCall>>,
    }

    impl MockPrepares {
        unsafe fn prepare(
            &self,
            callbacks: *const LogosAsyncCallbacks,
            out: *mut LogosAsyncCall,
        ) -> LogosResult {
            let Some(during) = self.during.lock().unwrap().take() else {
                return refused();
            };
            during();
            if self.malformed.load(Ordering::SeqCst) {
                return LogosResult::OK;
            }
            let c: &'static MockCall = leak(MockCall::default());
            self.made.lock().unwrap().push(c);
            let state = (&raw const *c).cast_mut().cast::<c_void>();
            // SAFETY: the SDK's pointers, per caller contract.
            unsafe {
                *c.callbacks.lock().unwrap() = Some(callbacks.read());
                out.write(LogosAsyncCall { vtable: &MOCK_CALL, state });
            }
            LogosResult::OK
        }
    }

    /// The `prepare_call`s of the set's binding.
    fn rc_prepares(set: &RouteSet) -> &'static MockPrepares {
        // SAFETY: the set is of `owned_set`, whose binding and state are leaked.
        unsafe { &(*(*set.core.begin_use().unwrap().raw).state.cast::<MockControl>()).2 }
    }

    fn mock_prepare_on(
        set: &RouteSet,
        on_done: impl FnOnce(RawCallResult) + Send + 'static,
    ) -> (PreparedCall, &'static MockCall) {
        let c: &'static MockCall = leak(MockCall::default());
        let preparing = set.core.releases.prepare().unwrap();
        let call_id = preparing.id;
        let callback = CallbackState::new(CompletionBox {
            call_id,
            fail: Arc::clone(&set.core.fail),
            on_done: Some(OnDone::Handler(Box::new(on_done))),
        });
        *c.callbacks.lock().unwrap() = Some(LogosAsyncCallbacks {
            abi_version: LOGOS_ASYNC_CALL_ABI_VERSION,
            struct_size: size_of::<LogosAsyncCallbacks>(),
            complete: Some(consumer_complete_trampoline),
            user_data: callback.user_data(),
        });
        let state = (&raw const *c).cast_mut().cast::<c_void>();
        let call = LogosAsyncCall { vtable: &MOCK_CALL, state };
        preparing.register(call, &mut Some(callback), None).unwrap();
        let inner = PreparedCallInner {
            call_id,
            releases: Arc::clone(&set.core.releases),
            handoff: Arc::clone(&set.core.handoff),
            released: AtomicBool::new(false),
        };
        (PreparedCall { inner: Arc::new(inner) }, c)
    }

    /// Runs `f` on a thread of its own and gives what it answered.
    fn on_a_thread<T: Send + 'static>(
        f: impl FnOnce() -> T + Send + 'static,
    ) -> std::sync::mpsc::Receiver<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(f()));
        rx
    }

    fn until(what: &str, done: impl Fn() -> bool) {
        let until = std::time::Instant::now() + HUNG;
        while !done() {
            assert!(std::time::Instant::now() < until, "{what}");
            std::thread::yield_now();
        }
    }

    /// [SPEC INTERFACE §2.8, l.1956-1961] A close that returned before the first one's end would let
    /// `_MODULE_destroy` return while the module still uses its routes.
    #[test]
    fn a_second_close_waits_for_the_first() {
        let (set, route, m) = leaked_set();
        let (entered_tx, entered) = std::sync::mpsc::channel();
        let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        let on_event: EventCallback = Box::new(move |_| {
            entered_tx.send(()).unwrap();
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        });
        let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        sub.inner.push_event(vec![0xA0]);
        entered.recv_timeout(HUNG).unwrap();
        // The first one waits for the handler.
        let first = on_a_thread(|| set.close());
        until("the first close did not begin", || set.core.is_closed());
        let second = on_a_thread(move || {
            set.close();
            m.released.load(Ordering::SeqCst)
        });
        let released = loop {
            match second.try_recv() {
                Ok(n) => break Ok(n),
                Err(_) if set.core.waiting_closers() > 0 => break Err(()),
                Err(_) => std::thread::yield_now(),
            }
        };
        assert_eq!(released, Err(()), "it returned before the route was released");
        drop(gate_tx);
        assert_eq!(second.recv_timeout(HUNG), Ok(1));
        assert_eq!(first.recv_timeout(HUNG), Ok(()));
        set.close();
        assert_eq!(m.released.load(Ordering::SeqCst), 1);
    }

    /// Where the first close waits for this thread, a second one does not wait for the first: in a handler,
    /// in a completion, on the set's service thread and on the closer's own thread.
    #[test]
    fn a_second_close_does_not_wait_where_the_first_waits_for_it() {
        let closes_again = |set: &'static RouteSet| {
            until("the first close did not begin", || set.core.is_closed());
            set.close();
        };

        // An event handler, and the handler of the subscription's end.
        for in_end in [false, true] {
            let (set, route, m) = leaked_set();
            let (tx, entered) = std::sync::mpsc::channel();
            let again = move || {
                tx.send(()).unwrap();
                closes_again(set);
            };
            let sub = if in_end {
                let on_end: SubscriptionEndCallback = Box::new(move |_| again());
                let sub = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), Some(on_end));
                let sub = sub.unwrap();
                sub.inner.signal_runtime_end(ErrorCode::NotReady);
                sub
            } else {
                let on_event: EventCallback = Box::new(move |_| again());
                let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
                sub.inner.push_event(vec![0xA0]);
                sub
            };
            entered.recv_timeout(HUNG).unwrap();
            let first = on_a_thread(|| set.close());
            assert_eq!(first.recv_timeout(HUNG), Ok(()), "stopped in a handler");
            assert_eq!(m.released.load(Ordering::SeqCst), 1);
            drop(sub);
        }

        // A completion handler.
        let (set, _route, _) = leaked_set();
        let (tx, entered) = std::sync::mpsc::channel();
        let (call, c) = mock_prepare_on(set, move |_| {
            tx.send(()).unwrap();
            closes_again(set);
        });
        call.submit();
        std::thread::spawn(|| c.complete());
        entered.recv_timeout(HUNG).unwrap();
        let first = on_a_thread(|| set.close());
        assert_eq!(first.recv_timeout(HUNG), Ok(()), "stopped in a completion handler");
        assert_eq!(c.released.load(Ordering::SeqCst), 1);

        // The set's service thread, and the closer's own thread in the Runtime's release.
        let (set, _route, _) = leaked_set();
        let (call, c) = mock_prepare_on(set, |_| ());
        *c.in_release.lock().unwrap() = Some(Box::new(|| set.close()));
        assert!((set.core.handoff)(Box::new(move || closes_again(set))));
        let first = on_a_thread(|| set.close());
        assert_eq!(
            first.recv_timeout(HUNG),
            Ok(()),
            "stopped on the service or the closer's thread"
        );
        assert_eq!(c.released.load(Ordering::SeqCst), 1);
        drop(call);
    }

    /// [SPEC INTERFACE l.2005, l.1956-1961] A release that runs on another thread, a detached lane's job for
    /// one, has taken the call out of the set. The close waits for it all the same, and not for one on its
    /// own thread.
    #[test]
    fn a_close_waits_for_a_release_on_another_thread() {
        let (set, _route, _) = leaked_set();
        let (call, c) = mock_prepare_on(set, |_| ());
        let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
        *c.in_release.lock().unwrap() = Some(Box::new(move || {
            let _ = gate.recv_timeout(HUNG);
        }));
        let release = on_a_thread(|| drop(call));
        until("no release", || c.releases_begun.load(Ordering::SeqCst) > 0);
        let close = on_a_thread(move || {
            set.close();
            c.released.load(Ordering::SeqCst)
        });
        let released = loop {
            match close.try_recv() {
                Ok(n) => break Ok(n),
                Err(_) if set.core.releases.waiting_sweeps() > 0 => break Err(()),
                Err(_) => std::thread::yield_now(),
            }
        };
        assert_eq!(released, Err(()), "it returned before the call was released");
        drop(gate_tx);
        assert_eq!(close.recv_timeout(HUNG), Ok(1));
        assert_eq!(release.recv_timeout(HUNG), Ok(()));

        let (set, _route, m) = leaked_set();
        let (call, c) = mock_prepare_on(set, |_| ());
        *c.in_release.lock().unwrap() = Some(Box::new(|| set.close()));
        let release = on_a_thread(|| drop(call));
        assert_eq!(release.recv_timeout(HUNG), Ok(()), "it waited for its own thread");
        assert_eq!(m.released.load(Ordering::SeqCst), 1);
    }

    /// [SPEC INTERFACE l.2041, l.2045] When a release returns, the call's completion has, whoever was first: the
    /// set's close, another thread's release of the same handle, or one that the completion handed off.
    #[test]
    fn a_release_waits_for_the_one_on_another_thread() {
        for (first, drops) in [
            ("a close", false),
            ("a close", true),
            ("a release", false),
            ("a handed-off release", false),
            ("a handed-off release", true),
        ] {
            let (set, _route, _) = leaked_set();
            let own = Arc::new(std::sync::OnceLock::<Weak<PreparedCall>>::new());
            let completed = Arc::<AtomicBool>::default();
            let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
            let (o, done) = (Arc::clone(&own), Arc::clone(&completed));
            let (call, c) = mock_prepare_on(set, move |_| {
                if first == "a handed-off release" {
                    o.get().unwrap().upgrade().unwrap().release();
                }
                let _ = gate.recv_timeout(HUNG);
                done.store(true, Ordering::SeqCst);
            });
            let call = Arc::new(call);
            own.set(Arc::downgrade(&call)).unwrap();
            call.submit();
            let completion = on_a_thread(|| c.complete());
            until("no completion", || *c.completing.lock().unwrap());
            let released = match first {
                "a close" => on_a_thread(|| set.close()),
                "a release" => {
                    let call = Arc::clone(&call);
                    on_a_thread(move || call.release())
                }
                _ => on_a_thread(|| ()),
            };
            until("no first release", || c.releases_begun.load(Ordering::SeqCst) == 1);
            let second = on_a_thread(move || {
                match drops {
                    true => drop(Arc::into_inner(call).unwrap()),
                    false => call.release(),
                }
                completed.load(Ordering::SeqCst)
            });
            let returned = loop {
                match second.try_recv() {
                    Ok(completed) => break Some(completed),
                    Err(_) if set.core.releases.waiting_releases() > 0 => break None,
                    Err(_) => std::thread::yield_now(),
                }
            };
            assert_eq!(returned, None, "{first}, drops {drops}: it returned in the completion");
            drop(gate_tx);
            assert_eq!(second.recv_timeout(HUNG), Ok(true), "{first}");
            assert_eq!(completion.recv_timeout(HUNG), Ok(()));
            assert_eq!(released.recv_timeout(HUNG), Ok(()));
            assert_eq!(c.releases_begun.load(Ordering::SeqCst), 1, "{first}");
            // It ends the service thread.
            set.close();
        }
    }

    /// It does not inside a completion, a `submit`, a `cancel` or a release of a call that the first one is about
    /// to release too. A sweep takes every call before it releases one, and begins with any: so each of the two
    /// calls releases both inside its own.
    #[test]
    fn a_release_does_not_wait_for_a_sweep_that_waits_for_it() {
        for place in ["completion", "submit", "cancel", "release"] {
            let (set, _route, _) = leaked_set();
            let calls = Arc::new(std::sync::OnceLock::<[PreparedCall; 2]>::new());
            let entered = Arc::<AtomicUsize>::default();
            let releases_both = || {
                let (calls, entered) = (Arc::clone(&calls), Arc::clone(&entered));
                move || {
                    entered.fetch_add(1, Ordering::SeqCst);
                    until("no sweep", || set.core.releases.is_empty());
                    calls.get().unwrap().iter().for_each(PreparedCall::release);
                }
            };
            let [a, b] = [0, 1].map(|_| {
                let f = releases_both();
                if place == "completion" {
                    return mock_prepare_on(set, move |_| f());
                }
                let (call, c) = mock_prepare_on(set, |_| {});
                let hook = if place == "release" { &c.in_release } else { &c.in_operation };
                *hook.lock().unwrap() = Some(Box::new(f));
                (call, c)
            });
            calls.set([a.0, b.0]).unwrap();
            let threads = [a.1, b.1].into_iter().enumerate().map(|(i, c)| {
                let calls = Arc::clone(&calls);
                on_a_thread(move || {
                    let call = &calls.get().unwrap()[i];
                    match place {
                        "completion" => {
                            call.submit();
                            c.complete();
                        }
                        "submit" => call.submit(),
                        "cancel" => call.cancel(),
                        _ => {}
                    }
                })
            });
            let threads: Vec<_> = threads.collect();
            until("not inside", || place == "release" || entered.load(Ordering::SeqCst) == 2);
            let closed = on_a_thread(|| set.close());
            assert_eq!(
                closed.recv_timeout(HUNG),
                Ok(()),
                "a release in a {place} waited for the close"
            );
            threads.iter().for_each(|t| t.recv_timeout(HUNG).unwrap());
            assert_eq!(entered.load(Ordering::SeqCst), 2, "{place}");
            assert_eq!([a.1, b.1].map(|c| c.released.load(Ordering::SeqCst)), [1, 1], "{place}");
        }
    }

    /// Nor inside a handler of a route, an operation on one, or a service thread's work, that a close of their set
    /// waits for: the call's completion may be what closes it.
    #[test]
    fn a_release_does_not_wait_where_a_close_waits_for_it() {
        for place in ["handler", "operation", "route's release", "service thread"] {
            let inside = Arc::new(std::sync::OnceLock::<Box<dyn Fn() + Send + Sync>>::new());
            let i = Arc::clone(&inside);
            let (set, route, m) = owned_set_with(move || i.get().unwrap()());
            let set: &'static RouteSet = leak(set);
            let (other, _other_route, _) = leaked_set();
            let (entered_tx, entered) = std::sync::mpsc::channel();
            let (closes_tx, closes) = std::sync::mpsc::channel::<()>();
            let (call, c) = mock_prepare_on(other, move |_| {
                closes_tx.send(()).unwrap();
                set.close();
            });
            let call = Arc::new(call);
            let (own, closes) = (Arc::clone(&call), Mutex::new(closes));
            let releases = move || {
                entered_tx.send(()).unwrap();
                closes.lock().unwrap().recv_timeout(HUNG).unwrap();
                until("no close", || set.core.is_closed());
                own.release();
            };
            inside.set(Box::new(releases)).ok().unwrap();
            let i = Arc::clone(&inside);
            match place {
                "handler" => {
                    let on_event: EventCallback = Box::new(move |_| i.get().unwrap()());
                    let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
                    sub.inner.push_event(vec![0xA0]);
                    leak(sub);
                }
                "operation" => {
                    std::thread::spawn(move || route.call_raw("ping", &[0xA0]).map(drop));
                }
                "route's release" => {
                    *m.in_release.lock().unwrap() = Some(Box::new(move || i.get().unwrap()()));
                    std::thread::spawn(move || route.release());
                }
                _ => assert!(set.core.service.post(Box::new(move || i.get().unwrap()())).is_ok()),
            }
            entered.recv_timeout(HUNG).unwrap();
            call.submit();
            *c.completing.lock().unwrap() = true;
            let first = on_a_thread(move || call.release());
            until("no first release", || c.releases_begun.load(Ordering::SeqCst) == 1);
            let completed = on_a_thread(|| c.complete());
            assert_eq!(completed.recv_timeout(HUNG), Ok(()), "a release in a {place} waited");
            assert_eq!(first.recv_timeout(HUNG), Ok(()), "{place}");
        }
    }

    /// (Fable R1) An end of a subscription that comes second does not wait where the first one may be waiting for
    /// this thread. The handler drops a call while the call's completion runs, so it waits in the call's release
    /// for that completion (IF l.2041). The first end, the route's release or another unsubscription, waits for
    /// the handler. The completion ends the subscription second, by `unsubscribe` or by releasing the route: if
    /// it waited for the handler or for the first end, each would wait for the other for ever.
    #[test]
    fn a_second_end_does_not_wait_where_the_first_waits_for_it() {
        let mut waited = Vec::new();
        for (first, then) in [
            ("the route's release", "unsubscribes"),
            ("another unsubscription", "unsubscribes"),
            ("the route's release", "releases the route"),
        ] {
            let (set, route, m) = leaked_set();
            let held: Arc<Mutex<Option<PreparedCall>>> = Arc::default();
            let (entered_tx, entered) = std::sync::mpsc::channel();
            let (completing_tx, completing) = std::sync::mpsc::channel::<()>();
            let (dropped_tx, dropped) = std::sync::mpsc::channel();
            let (h, completing) = (Arc::clone(&held), Mutex::new(completing));
            let on_event: EventCallback = Box::new(move |_| {
                entered_tx.send(()).unwrap();
                let _ = completing.lock().unwrap().recv_timeout(HUNG);
                drop(h.lock().unwrap().take());
                dropped_tx.send(()).unwrap();
            });
            let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
            let (go_tx, go) = std::sync::mpsc::channel::<()>();
            let (answer_tx, answer) = std::sync::mpsc::channel();
            let (s, r) = (sub.clone(), route.clone());
            let (call, c) = mock_prepare_on(set, move |_| {
                completing_tx.send(()).unwrap();
                let _ = go.recv_timeout(HUNG);
                let answered = match then {
                    "unsubscribes" => s.unsubscribe(),
                    _ => {
                        r.release();
                        Ok(())
                    }
                };
                answer_tx.send(answered).unwrap();
            });
            call.submit();
            *held.lock().unwrap() = Some(call);
            sub.inner.push_event(vec![0xA0]);
            entered.recv_timeout(HUNG).unwrap();
            let completed = on_a_thread(move || c.complete());
            let ended = match first {
                "the route's release" => {
                    let r = route.clone();
                    let ended = on_a_thread(move || r.release());
                    until("no release", || route.inner.released.load(Ordering::SeqCst));
                    ended
                }
                _ => {
                    let s = sub.clone();
                    let ended = on_a_thread(move || s.unsubscribe().unwrap());
                    until("no unsubscription", || {
                        sub.inner.lock_queue().unsubscription == Unsubscription::Done
                    });
                    ended
                }
            };
            go_tx.send(()).unwrap();
            let case = format!("after {first}, a completion that {then}");
            if completed.recv_timeout(HUNG).is_err() {
                // Its threads stay where they are: the set is leaked.
                waited.push(case);
                continue;
            }
            assert_eq!(answer.recv_timeout(HUNG), Ok(Ok(())), "{case}");
            assert_eq!(dropped.recv_timeout(HUNG), Ok(()), "{case}: the handler did not return");
            assert_eq!(ended.recv_timeout(HUNG), Ok(()), "{case}: the first end did not return");
            let asked = usize::from(first == "another unsubscription");
            assert_eq!(*m.unsubscribed.lock().unwrap(), vec![sub.id(); asked], "{case}");
            route.release();
            assert_eq!(m.released.load(Ordering::SeqCst), 1, "{case}");
            // It frees the subscription's event state, which Miri would count as leaked.
            set.close();
        }
        assert!(waited.is_empty(), "waited for the handler that waits for it: {waited:?}");
    }

    /// [SPEC INTERFACE l.2005, l.1956-1961] A prepare that the close meets in progress, a detached lane's job's
    /// for one: the close waits for it before it releases the routes, and its call is released and refused.
    #[test]
    fn a_close_releases_a_call_prepared_meanwhile() {
        for by_route in [true, false] {
            let (set, route, m) = leaked_set();
            let prepares = if by_route { &m.prepares } else { rc_prepares(set) };
            let (entered_tx, entered) = std::sync::mpsc::channel();
            let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
            let (released_tx, released) = std::sync::mpsc::channel();
            *prepares.during.lock().unwrap() = Some(Box::new(move || {
                entered_tx.send(()).unwrap();
                let _ = gate.recv_timeout(HUNG);
                released_tx.send(m.released.load(Ordering::SeqCst)).unwrap();
            }));
            let r = route.clone();
            let prepared = on_a_thread(move || match by_route {
                true => r.prepare_raw("ping", &[0xA0], None, false, |_| {}),
                false => set.prepare_rc_raw("ping", &[0xA0], None, |_| {}),
            });
            entered.recv_timeout(HUNG).unwrap();
            let close = on_a_thread(|| set.close());
            // It waits in the sweep, or went on to the route.
            until("the close did not begin", || {
                set.core.releases.waiting_sweeps() > 0
                    || m.released.load(Ordering::SeqCst) > 0
                    || (by_route && route.inner.released.load(Ordering::SeqCst))
            });
            drop(gate_tx);
            let prepared = prepared.recv_timeout(HUNG).unwrap();
            assert_eq!(close.recv_timeout(HUNG), Ok(()));
            let c = prepares.made.lock().unwrap()[0];
            assert_eq!(c.released.load(Ordering::SeqCst), 1, "the call was left behind");
            assert_eq!(released.recv_timeout(HUNG), Ok(0), "the route went first");
            assert_eq!(m.released.load(Ordering::SeqCst), 1);
            assert_eq!(prepared.map(drop).map_err(|f| f.code()), Err(ErrorCode::NotReady));
            assert_eq!(c.releases_begun.load(Ordering::SeqCst), 1);
        }
    }

    /// [SPEC INTERFACE l.2005] Nor is a call prepared between the sweep and the release of the routes.
    #[test]
    fn a_close_that_swept_lets_nobody_prepare() {
        let (set, first, _) = leaked_set();
        let route = set.materialize("r", [0; 32], &[0xA0], None).unwrap();
        let (entered_tx, entered) = std::sync::mpsc::channel();
        let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        // The release of the first route waits for this.
        let on_event: EventCallback = Box::new(move |_| {
            entered_tx.send(()).unwrap();
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
        });
        let sub = first.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        sub.inner.push_event(vec![0xA0]);
        entered.recv_timeout(HUNG).unwrap();
        let close = on_a_thread(|| set.close());
        until("no release", || first.inner.released.load(Ordering::SeqCst));
        // SAFETY: a test's handle.
        let m = unsafe { mock(route.inner.raw) };
        *m.prepares.during.lock().unwrap() = Some(Box::new(|| {}));
        let late = route.prepare_raw("ping", &[0xA0], None, false, |_| {});
        assert_eq!(late.map(drop).map_err(|f| f.code()), Err(ErrorCode::NotReady));
        assert!(m.prepares.made.lock().unwrap().is_empty(), "the Runtime was asked");
        drop(gate_tx);
        assert_eq!(close.recv_timeout(HUNG), Ok(()));
    }

    /// A close inside a prepare cannot wait for it: its call is released as soon as it is there, and nobody
    /// gets it.
    #[test]
    fn a_close_inside_a_prepare_discards_its_call() {
        let (set, _route, m) = leaked_set();
        let prepares = rc_prepares(set);
        *prepares.during.lock().unwrap() = Some(Box::new(|| set.close()));
        let state = Arc::new(());
        let held = Arc::clone(&state);
        let prepared = on_a_thread(move || {
            let r = set.prepare_rc_raw("ping", &[0xA0], None, move |_| drop(held));
            r.map(drop).map_err(|f| f.code())
        });
        assert_eq!(prepared.recv_timeout(HUNG), Ok(Err(ErrorCode::NotReady)));
        let c = prepares.made.lock().unwrap()[0];
        assert_eq!(c.released.load(Ordering::SeqCst), 1);
        assert_eq!(m.released.load(Ordering::SeqCst), 1);
        assert_eq!(Arc::strong_count(&state), 1, "the callback's state is still there");
    }

    /// A marked value that a completion handler captures. It counts how often it was erased, which the drop
    /// of the handler does.
    struct Captured(Arc<AtomicUsize>);

    impl Wipe for Captured {
        fn wipe(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// A call on the Runtime Control binding of a leaked set, whose handler holds a [`Captured`] and counts
    /// that it ran: the set, the call, the Runtime's side of it, the erased and the runs.
    type Counted =
        (&'static RouteSet, PreparedCall, &'static MockCall, Arc<AtomicUsize>, Arc<AtomicUsize>);

    fn counted_call() -> Counted {
        let (set, _route, _) = leaked_set();
        let prepares = rc_prepares(set);
        *prepares.during.lock().unwrap() = Some(Box::new(|| {}));
        let (erased, runs) = (Arc::<AtomicUsize>::default(), Arc::<AtomicUsize>::default());
        let (captured, ran) = (Sensitive::new(Captured(Arc::clone(&erased))), Arc::clone(&runs));
        let on_done = move |_| {
            let _captured = captured;
            ran.fetch_add(1, Ordering::SeqCst);
        };
        let call = set.prepare_rc_raw("ping", &[0xA0], None, on_done).unwrap();
        let c = prepares.made.lock().unwrap()[0];
        (set, call, c, erased, runs)
    }

    /// [SPEC INTERFACE l.2040, l.2045] The completion of a call that was never submitted does not run. The
    /// call's release frees the handler, and not before it returned.
    #[test]
    fn the_release_of_an_unsubmitted_call_frees_its_handler() {
        type Release = fn(&'static RouteSet, PreparedCall);
        let releases: [(&str, Release); 6] = [
            ("a drop", |_, call| drop(call)),
            ("release", |_, call| {
                call.release();
                call.release();
            }),
            ("a cancelled call's drop", |_, call| {
                call.cancel();
                drop(call);
            }),
            ("the release that a completion hands off", |set, call| {
                {
                    let _mark = CompletionGuard::enter(call.inner.call_id);
                    drop(call);
                }
                set.core.service.shutdown_and_join();
            }),
            ("a close's sweep", |set, call| {
                set.close();
                drop(call);
            }),
            ("destroy", |set, call| {
                end_the_instance(&set.core.fail);
                drop(call);
            }),
        ];
        for (path, release) in releases {
            let (set, call, c, erased, runs) = counted_call();
            let (at_release, e) = (Arc::<AtomicUsize>::default(), Arc::clone(&erased));
            let at = Arc::clone(&at_release);
            *c.in_release.lock().unwrap() =
                Some(Box::new(move || at.store(1 + e.load(Ordering::SeqCst), Ordering::SeqCst)));
            assert_eq!(erased.load(Ordering::SeqCst), 0, "{path}");
            release(set, call);
            assert_eq!(c.released.load(Ordering::SeqCst), 1, "{path}");
            assert_eq!(
                at_release.load(Ordering::SeqCst),
                1,
                "{path}: freed before the release returned"
            );
            assert_eq!(erased.load(Ordering::SeqCst), 1, "{path}: the handler was not freed once");
            assert_eq!(runs.load(Ordering::SeqCst), 0, "{path}");
        }
    }

    /// [SPEC INTERFACE l.2010] A submitted call's completion owns the handler, and no release frees it: not
    /// when the Runtime refused the call inside `submit`, and not when the release comes first.
    #[test]
    fn the_completion_of_a_submitted_call_frees_its_handler() {
        for inline in [true, false] {
            let (_set, call, c, erased, runs) = counted_call();
            c.inline.store(inline, Ordering::SeqCst);
            call.submit();
            call.submit();
            assert_eq!(c.submissions.load(Ordering::SeqCst), 1);
            assert_eq!(erased.load(Ordering::SeqCst), usize::from(inline));
            drop(call);
            assert_eq!(c.released.load(Ordering::SeqCst), 1);
            assert_eq!(erased.load(Ordering::SeqCst), usize::from(inline), "the release freed it");
            c.complete();
            assert_eq!(erased.load(Ordering::SeqCst), 1);
            assert_eq!(runs.load(Ordering::SeqCst), 1);
        }
    }

    /// [SPEC INTERFACE l.2010, l.2040] Whichever of a submission and a release comes first, the handler is freed
    /// once: by its completion when the Runtime got the call, else by the release.
    #[test]
    fn a_submission_and_a_release_at_once_free_the_handler_once() {
        for round in 0..if cfg!(miri) { 40 } else { 400 } {
            let (set, call, c, erased, runs) = counted_call();
            c.inline.store(round % 2 == 0, Ordering::SeqCst);
            c.completes_in_release.store(true, Ordering::SeqCst);
            let ready = AtomicUsize::new(0);
            let start = || {
                ready.fetch_add(1, Ordering::SeqCst);
                while ready.load(Ordering::SeqCst) < 2 {
                    std::hint::spin_loop();
                }
            };
            std::thread::scope(|s| {
                let submits = s.spawn(|| {
                    start();
                    call.submit();
                });
                let releases = s.spawn(|| {
                    start();
                    match round % 4 {
                        0 | 1 => call.release(),
                        _ => set.close(),
                    }
                });
                // ThreadSanitizer does not see the scope's own wait, which is inside the standard library.
                submits.join().unwrap();
                releases.join().unwrap();
            });
            assert_eq!(c.released.load(Ordering::SeqCst), 1);
            assert_eq!(erased.load(Ordering::SeqCst), 1);
            assert_eq!(runs.load(Ordering::SeqCst), c.submissions.load(Ordering::SeqCst));
            assert!(!c.overlapped.load(Ordering::SeqCst), "released inside the submission");
        }
    }

    /// How a preparation fails: the Runtime refuses it, it answers no call, or a close sweeps meanwhile.
    const REFUSALS: [&str; 3] = ["refused", "malformed", "swept"];

    /// Has the next preparation fail. What it answers ends with the sweeping close.
    fn refuse(
        refusal: &str,
        prepares: &MockPrepares,
        core: &Arc<SetCore>,
    ) -> std::sync::mpsc::Receiver<()> {
        let (tx, swept) = std::sync::mpsc::channel();
        let core = Arc::clone(core);
        prepares.malformed.store(refusal == "malformed", Ordering::SeqCst);
        *prepares.during.lock().unwrap() = match refusal {
            "refused" => None,
            "malformed" => Some(Box::new(|| {})),
            _ => Some(Box::new(move || {
                let closer = Arc::clone(&core);
                std::thread::spawn(move || {
                    closer.close();
                    let _ = tx.send(());
                });
                until("the close did not sweep", || core.releases.waiting_sweeps() > 0);
            })),
        };
        swept
    }

    /// The handler of a call whose preparation fails may hold the last reference to the route set, or close it:
    /// it is dropped after the operation on the route or on Runtime Control. In a child process, which an abort
    /// would end.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no processes")]
    fn a_refused_preparations_handler_may_close_the_set() {
        if let Some(lines) = lines_of_a_child("a_refused_preparations_handler_may_close_the_set") {
            assert!(lines.is_empty(), "{lines:?}");
            return;
        }
        struct Closes(Arc<SetCore>);
        impl Drop for Closes {
            fn drop(&mut self) {
                self.0.close();
            }
        }
        for refusal in REFUSALS {
            for how in ["a drop", "a close", "a close, on Runtime Control"] {
                eprintln!("{refusal}, {how}");
                let (set, route, m) = owned_set();
                let core = Arc::clone(&set.core);
                let on_control = how == "a close, on Runtime Control";
                let prepares = if on_control { rc_prepares(&set) } else { &m.prepares };
                let _swept = refuse(refusal, prepares, &core);
                let closes = Closes(core);
                let prepared = on_a_thread(move || {
                    let refused = match how {
                        "a drop" => {
                            std::mem::forget(closes);
                            route.prepare_raw("ping", &[0xA0], None, false, move |_| drop(set))
                        }
                        "a close" => {
                            let r = route
                                .prepare_raw("ping", &[0xA0], None, false, move |_| drop(closes));
                            drop(set);
                            r
                        }
                        _ => set.prepare_rc_raw("ping", &[0xA0], None, move |_| drop(closes)),
                    };
                    let closed = m.released.load(Ordering::SeqCst);
                    (refused.map(drop).map_err(|f| f.code()), closed)
                });
                let code = match refusal {
                    "malformed" => ErrorCode::Module,
                    _ => ErrorCode::NotReady,
                };
                assert_eq!(prepared.recv_timeout(HUNG), Ok((Err(code), 1)), "{refusal}, {how}");
            }
        }
    }

    /// No close and no destroy waits for what a refused handler captured, whose drop is on another thread.
    #[test]
    fn no_close_waits_for_what_a_refused_handler_captured() {
        struct Blocks(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>);
        impl Drop for Blocks {
            fn drop(&mut self) {
                self.0.send(()).unwrap();
                let _ = self.1.recv_timeout(4 * HUNG);
            }
        }
        let mut waited = Vec::new();
        for case in 0..12 {
            let (refusal, on_route, destroys) = (REFUSALS[case % 3], case % 2 == 0, case >= 6);
            if refusal == "swept" && destroys {
                // Destroy waits for the preparation's use before it sweeps.
                continue;
            }
            let (set, route, m) = leaked_set();
            let prepares = if on_route { &m.prepares } else { rc_prepares(set) };
            let swept = refuse(refusal, prepares, &set.core);
            let (dropping_tx, dropping) = std::sync::mpsc::channel();
            let (gate_tx, gate) = std::sync::mpsc::channel();
            let blocks = Blocks(dropping_tx, gate);
            let prepared = on_a_thread(move || {
                let r = match on_route {
                    true => route.prepare_raw("ping", &[0xA0], None, false, move |_| drop(blocks)),
                    false => set.prepare_rc_raw("ping", &[0xA0], None, move |_| drop(blocks)),
                };
                r.map(drop).is_err()
            });
            dropping.recv_timeout(HUNG).expect("the handler was not dropped");
            let over = match (refusal, destroys) {
                ("swept", _) => swept,
                (_, false) => on_a_thread(|| set.close()),
                _ => on_a_thread(|| {
                    set.core.fail.bindings.end(&ServiceThread::new("mock"), &ReleaseSet::new());
                }),
            };
            if over.recv_timeout(HUNG).is_err() {
                waited.push((
                    refusal,
                    ["Runtime Control", "a route"][usize::from(on_route)],
                    destroys,
                ));
            }
            drop(gate_tx);
            assert_eq!(prepared.recv_timeout(HUNG), Ok(true));
        }
        assert!(waited.is_empty(), "{waited:#?}");
    }

    thread_local! {
        /// What this thread's next [`PreparedCall::submit`] does first.
        static BEFORE_SUBMIT: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    }

    pub(super) fn before_submit() {
        if let Some(f) = BEFORE_SUBMIT.take() {
            f();
        }
    }

    /// `{}`, a request and a response.
    struct Empty;

    impl typed::Encode for Empty {
        fn encode(&self, s: &mut dyn cbor::Sink) {
            cbor::write_map_head(s, 0);
        }
    }

    impl typed::FromValid for Empty {
        fn from_valid(_: &cbor::Value) -> Option<Self> {
            Some(Empty)
        }
    }

    impl Typed for Empty {
        fn schema() -> &'static schema::Node {
            &schema::Node::Map(&[])
        }
    }

    impl Wipe for Empty {
        fn wipe(&mut self) {}
    }

    type Task = Pin<Box<dyn Future<Output = Result<(), ErrorCode>> + Send>>;

    /// A task that awaits one call on a route, which it starts at its first poll.
    fn task(route: Route, sensitive: bool) -> Task {
        Box::pin(async move {
            if sensitive {
                let call = route.call_async_sensitive::<Empty, Empty>("ping", &Empty, None, true);
                call.await.map(drop).map_err(|f| f.code())
            } else {
                let call =
                    route.call_async_typed::<Empty, Empty>("ping", &Empty, None, false, false);
                call.await.map(drop).map_err(|f| f.code())
            }
        })
    }

    /// An executor that polls its task inside the wake, as one may, and closes the set there.
    struct Inline {
        set: &'static RouteSet,
        task: Mutex<Option<Task>>,
        wakes: AtomicUsize,
        outcome: Mutex<Option<Result<(), ErrorCode>>>,
    }

    impl std::task::Wake for Inline {
        fn wake(self: Arc<Self>) {
            self.wakes.fetch_add(1, Ordering::SeqCst);
            let mut task = self.task.lock().unwrap().take().expect("woken before it was pending");
            if let Poll::Ready(r) = task.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                *self.outcome.lock().unwrap() = Some(r);
            }
            drop(task);
            self.set.close();
        }
    }

    /// [SPEC INTERFACE l.2040] A close or destroy may come between a call's preparation and its submission. The
    /// call gets no completion then, and the task that awaits it still ends: at its next poll, or by one wake
    /// outside every lock when the release outlasts the submission.
    #[test]
    fn a_task_ends_whose_call_is_swept_before_its_submission() {
        let mut hung = Vec::new();
        for case in 0..16 {
            let [sensitive, destroys, outlasts, fails] = [1, 2, 4, 8].map(|bit| case & bit != 0);
            let (set, route, m) = leaked_set();
            *m.prepares.during.lock().unwrap() = Some(Box::new(|| {}));
            let (polled_tx, polled) = std::sync::mpsc::channel::<()>();
            let (ended_tx, ended) = std::sync::mpsc::channel();
            BEFORE_SUBMIT.set(Some(Box::new(move || {
                let c = m.prepares.made.lock().unwrap()[0];
                let (begun_tx, begun) = std::sync::mpsc::channel();
                *c.in_release.lock().unwrap() = Some(Box::new(move || {
                    begun_tx.send(()).unwrap();
                    if outlasts {
                        let _ = polled.recv_timeout(HUNG);
                    }
                }));
                if fails {
                    set.core.fail.fail("a probe's failure".to_owned());
                }
                std::thread::spawn(move || {
                    if destroys {
                        set.core.fail.bindings.end(&ServiceThread::new("mock"), &ReleaseSet::new());
                    } else {
                        set.close();
                    }
                    let _ = ended_tx.send(());
                });
                begun.recv_timeout(HUNG).expect("the sweep did not release the call");
                if !outlasts {
                    until("the sweep did not end", || m.released.load(Ordering::SeqCst) == 1);
                }
            })));
            let mut task = task(route, sensitive);
            let inline = Arc::new(Inline {
                set,
                task: Mutex::default(),
                wakes: AtomicUsize::new(0),
                outcome: Mutex::default(),
            });
            match task.as_mut().poll(&mut Context::from_waker(&Waker::from(Arc::clone(&inline)))) {
                Poll::Ready(r) => *inline.outcome.lock().unwrap() = Some(r),
                Poll::Pending => *inline.task.lock().unwrap() = Some(task),
            }
            drop(polled_tx);
            let ended = ended.recv_timeout(HUNG);
            let c = m.prepares.made.lock().unwrap()[0];
            assert_eq!(c.submissions.load(Ordering::SeqCst), 0);
            assert_eq!(c.released.load(Ordering::SeqCst), 1);
            let code = if fails { ErrorCode::Module } else { ErrorCode::NotReady };
            let expected = (Ok(()), usize::from(outlasts), Some(Err(code)));
            // Not waited for: a wake under a lock leaves it locked.
            let outcome = inline.outcome.try_lock().map_or(None, |r| *r);
            let seen = (ended, inline.wakes.load(Ordering::SeqCst), outcome);
            if seen != expected {
                let case = [("sensitive", sensitive), ("destroy", destroys), ("failed", fails)];
                let case: Vec<_> = case.iter().filter(|c| c.1).map(|c| c.0).collect();
                hung.push(format!("{case:?}, wake {outlasts}: {seen:?}"));
            }
        }
        assert!(hung.is_empty(), "{hung:#?}");
    }

    /// Whichever of a task's submission and the sweep comes first, the task ends: with the call's completion
    /// when the Runtime got the call, else with NOT_READY.
    #[test]
    fn a_task_that_submits_at_a_close_ends() {
        for round in 0..if cfg!(miri) { 40 } else { 400 } {
            let (set, route, m) = leaked_set();
            *m.prepares.during.lock().unwrap() = Some(Box::new(|| {}));
            let ready = Arc::new(AtomicUsize::new(0));
            let start = |ready: &AtomicUsize| {
                ready.fetch_add(1, Ordering::SeqCst);
                while ready.load(Ordering::SeqCst) < 2 {
                    std::hint::spin_loop();
                }
            };
            let r = Arc::clone(&ready);
            let submits = std::thread::spawn(move || {
                BEFORE_SUBMIT.set(Some(Box::new(move || {
                    let c = m.prepares.made.lock().unwrap()[0];
                    c.inline.store(round % 2 == 0, Ordering::SeqCst);
                    c.completes_in_release.store(true, Ordering::SeqCst);
                    start(&r);
                    // Some rounds submit a little later into the close than others.
                    (0..round % 64 * 2).for_each(|_| std::hint::spin_loop());
                })));
                let mut task = task(route, round % 8 > 3);
                let polled = task.as_mut().poll(&mut Context::from_waker(Waker::noop()));
                (task, polled)
            });
            start(&ready);
            if round % 4 < 2 {
                set.close();
            } else {
                set.core.fail.bindings.end(&ServiceThread::new("mock"), &ReleaseSet::new());
            }
            let (mut task, mut polled) = submits.join().unwrap();
            if polled.is_pending() {
                polled = task.as_mut().poll(&mut Context::from_waker(Waker::noop()));
            }
            let c = m.prepares.made.lock().unwrap()[0];
            let submitted = c.submissions.load(Ordering::SeqCst);
            let expected = if submitted == 1 { Ok(()) } else { Err(ErrorCode::NotReady) };
            assert_eq!(polled, Poll::Ready(expected), "round {round}, {submitted} submissions");
            assert_eq!(c.released.load(Ordering::SeqCst), 1);
        }
    }

    /// The waker that a poll replaces may be the last of an abandoned task, which holds the last reference to the
    /// set. The close waits for the call's completion, and that hands over its outcome under the waiter's lock.
    #[test]
    fn a_poll_drops_the_old_waker_outside_the_lock() {
        struct Abandoned {
            _set: RouteSet,
        }

        impl std::task::Wake for Abandoned {
            fn wake(self: Arc<Self>) {
                panic!("the second poll replaced this");
            }
        }

        #[derive(Default)]
        struct Counts(AtomicUsize);

        impl std::task::Wake for Counts {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }

        for sensitive in [false, true] {
            let (set, route, m) = owned_set();
            *m.prepares.during.lock().unwrap() = Some(Box::new(|| {}));
            let mut task = task(route, sensitive);
            let abandoned = Waker::from(Arc::new(Abandoned { _set: set }));
            assert!(task.as_mut().poll(&mut Context::from_waker(&abandoned)).is_pending());
            drop(abandoned);
            let c = m.prepares.made.lock().unwrap()[0];
            // The release finds the completion begun, on a thread of the Runtime.
            *c.in_release.lock().unwrap() = Some(Box::new(move || {
                std::thread::spawn(|| c.complete());
                until("no completion", || c.callbacks.lock().unwrap().is_none());
            }));
            let counts = Arc::new(Counts::default());
            let waker = Waker::from(Arc::clone(&counts));
            let polled = on_a_thread(move || {
                let polled = task.as_mut().poll(&mut Context::from_waker(&waker));
                (task, polled)
            });
            let (mut task, polled) =
                polled.recv_timeout(HUNG).expect("the completion and the poll wait for each other");
            assert_eq!(polled, Poll::Pending);
            assert_eq!(m.released.load(Ordering::SeqCst), 1, "the set was not closed");
            assert_eq!(counts.0.load(Ordering::SeqCst), 1);
            let polled = task.as_mut().poll(&mut Context::from_waker(Waker::noop()));
            assert_eq!(polled, Poll::Ready(Ok(())));
        }
    }

    /// What the handler captures may hold the last reference to the route set, or close it. No close waits
    /// for that: it may be the one that this one waits for.
    #[test]
    fn a_freed_handler_may_close_the_set() {
        let (set, _route, m) = owned_set();
        let last = Arc::new(Mutex::new(None::<RouteSet>));
        let held = Arc::clone(&last);
        let (call, c) = mock_prepare_on(&set, move |_| drop(held));
        *last.lock().unwrap() = Some(set);
        drop(last);
        assert_eq!(on_a_thread(|| drop(call)).recv_timeout(HUNG), Ok(()), "it hangs");
        assert_eq!(c.released.load(Ordering::SeqCst), 1);
        assert_eq!(m.released.load(Ordering::SeqCst), 1, "the set is still open");

        struct Closes(&'static RouteSet, std::sync::mpsc::Sender<()>);
        impl Drop for Closes {
            fn drop(&mut self) {
                self.1.send(()).unwrap();
                until("the first close did not begin", || self.0.core.is_closed());
                self.0.close();
            }
        }
        let (set, _route, m) = leaked_set();
        let (freeing_tx, freeing) = std::sync::mpsc::channel();
        let closes = Closes(set, freeing_tx);
        let (call, _) = mock_prepare_on(set, move |_| drop(closes));
        let release = on_a_thread(|| drop(call));
        freeing.recv_timeout(HUNG).expect("the handler was not freed");
        let first = on_a_thread(|| set.close());
        assert_eq!(release.recv_timeout(HUNG), Ok(()), "the two wait for each other");
        assert_eq!(first.recv_timeout(HUNG), Ok(()));
        assert_eq!(m.released.load(Ordering::SeqCst), 1);
    }

    /// [SPEC INTERFACE l.1956-1961] A close inside a handler cannot wait for that handler. A later one from
    /// outside does, and so does one that comes while somebody else waits for it.
    #[test]
    fn a_later_close_waits_for_the_handler_that_closed() {
        for in_end in [false, true] {
            let (set, route, m) = leaked_set();
            let (closed_tx, closed) = std::sync::mpsc::channel();
            let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
            let returned = Arc::new(AtomicBool::new(false));
            let (gate, done) = (Mutex::new(gate), Arc::clone(&returned));
            let body = move || {
                set.close();
                closed_tx.send(m.released.load(Ordering::SeqCst)).unwrap();
                // One under a completion's mark waits for nobody: this handler may wait for it.
                let marked = on_a_thread(move || {
                    let _mark = CompletionGuard::enter(u64::MAX);
                    set.close();
                });
                marked.recv_timeout(HUNG).expect("it waited for the handler that waits for it");
                let _ = gate.lock().unwrap().recv_timeout(HUNG);
                done.store(true, Ordering::SeqCst);
            };
            let sub = if in_end {
                let on_end: SubscriptionEndCallback = Box::new(move |_| body());
                let sub = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), Some(on_end));
                let sub = sub.unwrap();
                sub.inner.signal_runtime_end(ErrorCode::NotReady);
                sub
            } else {
                let on_event: EventCallback = Box::new(move |_| body());
                let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
                sub.inner.push_event(vec![0xA0]);
                sub
            };
            assert_eq!(closed.recv_timeout(HUNG), Ok(1), "its close released the route");
            let closers = [(); 2].map(|()| {
                let returned = Arc::clone(&returned);
                on_a_thread(move || {
                    set.close();
                    returned.load(Ordering::SeqCst)
                })
            });
            let early = loop {
                match closers.iter().find_map(|c| c.try_recv().ok()) {
                    Some(returned) => break Some(returned),
                    None if sub.inner.worker.is_being_joined() => break None,
                    None => std::thread::yield_now(),
                }
            };
            assert_eq!(early, None, "it returned before the handler did");
            drop(gate_tx);
            for closer in closers {
                assert_eq!(closer.recv_timeout(HUNG), Ok(true));
            }
        }
    }

    /// The SDK's lines on standard error from this test, run in a child process. `None` is the child.
    fn lines_of_a_child(test: &str) -> Option<Vec<String>> {
        const CHILD: &str = "LCN_LINES_OF_A_CHILD";
        if std::env::var_os(CHILD).is_some() {
            return None;
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("consumer::tests::{test}"), "--nocapture"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{err}");
        Some(err.lines().filter(|l| l.starts_with("logos-sdk")).map(str::to_owned).collect())
    }

    /// [SPEC INTERFACE l.2052-2054] A close cannot release a call inside that call's own completion
    /// callback, and cannot wait there for somebody else's release of it. So it is refused, and a close from
    /// outside does it all. A close of another set goes on.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no processes")]
    fn a_close_in_an_own_completion_is_refused() {
        if let Some(lines) = lines_of_a_child("a_close_in_an_own_completion_is_refused") {
            let line = "logos-sdk: a route set's close inside a completion handler of one of its own calls \
                        is refused, and the set stays open (INTERFACE l.2054): close it from outside";
            assert_eq!(lines, [line; 4], "one line for each refusal");
            return;
        }
        for case in ["plain", "inside submit", "under another completion", "a release waits for it"]
        {
            let (set, _route, m) = leaked_set();
            let (other, _other_route, other_m) = leaked_set();
            let (_other_call, other_c) = mock_prepare_on(other, |_| {});
            let released_elsewhere = case == "a release waits for it";
            let own = Arc::new(std::sync::OnceLock::<(u64, &'static MockCall)>::new());
            let o = Arc::clone(&own);
            let (call, c) = mock_prepare_on(set, move |_| {
                let _inner =
                    (case == "under another completion").then(|| CompletionGuard::enter(u64::MAX));
                if released_elsewhere {
                    let (id, c) = *o.get().unwrap();
                    on_a_thread(move || set.core.releases.release_id(id));
                    until("no release", || c.releases_begun.load(Ordering::SeqCst) == 1);
                }
                other.close();
                set.close();
            });
            own.set((call.inner.call_id, c)).ok().unwrap();
            c.inline.store(case == "inside submit", Ordering::SeqCst);
            let completed = on_a_thread(move || {
                call.submit();
                c.complete();
                call
            });
            let call = completed.recv_timeout(HUNG).expect(case);
            let released = |c: &MockCall, m: &MockRoute| {
                (c.released.load(Ordering::SeqCst), m.released.load(Ordering::SeqCst))
            };
            assert_eq!(released(other_c, other_m), (1, 1), "the other set's close");
            assert!(!set.core.is_closed());
            assert_eq!(m.released.load(Ordering::SeqCst), 0, "the refused close changed something");
            assert_eq!(
                c.releases_begun.load(Ordering::SeqCst),
                usize::from(released_elsewhere),
                "{case}"
            );

            let closed = on_a_thread(move || set.close());
            closed.recv_timeout(HUNG).expect("the later close");
            drop(call);
            assert_eq!(released(c, m), (1, 1));
        }
    }

    /// [SPEC INTERFACE l.2054, l.2016] A drop cannot be refused: the set is left for destroy. It is not where
    /// another thread closes it already.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no processes")]
    fn a_set_dropped_in_an_own_completion_is_left_for_destroy() {
        if let Some(lines) =
            lines_of_a_child("a_set_dropped_in_an_own_completion_is_left_for_destroy")
        {
            let line = "logos-sdk: a route set was dropped inside a completion handler of one of its own \
                        calls (INTERFACE l.2054): it stays open until `destroy` closes it";
            assert_eq!(lines, [line]);
            return;
        }
        for closes in [false, true] {
            let (set, _route, m) = owned_set();
            let core = Arc::clone(&set.core);
            let last = Arc::new(Mutex::new(Some(set)));
            let (l, c) = (Arc::clone(&last), Arc::clone(&core));
            let drops = move |_| {
                let set = l.lock().unwrap().take();
                if closes {
                    let closer = Arc::clone(&c);
                    std::thread::spawn(move || closer.close());
                    until("the close did not begin", || c.is_closed());
                }
                drop(set);
            };
            let (call, mock) = mock_prepare_on(last.lock().unwrap().as_ref().unwrap(), drops);
            let completed = on_a_thread(move || {
                call.submit();
                mock.complete();
                call
            });
            let call = completed.recv_timeout(HUNG).expect("the drop waited for itself");
            let released =
                || [&mock.released, &m.released].map(|count| count.load(Ordering::SeqCst));
            if !closes {
                assert_eq!(released(), [0, 0]);
            }
            end_the_instance(&core.fail);
            assert_eq!(released(), [1, 1]);
            drop(call);
        }
    }

    /// [SPEC INTERFACE l.1935] Nor can a close release a route inside an operation on it, a call that re-entered
    /// the module for one. It is refused, and a close from outside does it all. A close of another set goes on.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no processes")]
    fn a_close_in_an_own_operation_is_refused() {
        if let Some(lines) = lines_of_a_child("a_close_in_an_own_operation_is_refused") {
            let line = "logos-sdk: a route set's close inside an operation on one of its own routes is \
                        refused, and the set stays open (INTERFACE l.1935): close it from outside";
            assert_eq!(lines, [line; 5], "one line for each refusal");
            return;
        }
        for operation in ["call", "prepare", "subscribe", "unsubscribe", "release"] {
            eprintln!("{operation}");
            let (other, _other_route, other_m) = leaked_set();
            let cell: Arc<std::sync::OnceLock<&'static RouteSet>> = Arc::default();
            let c = Arc::clone(&cell);
            let closes = Arc::new(move || {
                other.close();
                c.get().unwrap().close();
            });
            let in_call = Arc::clone(&closes);
            let (set, route, m) = owned_set_with(move || in_call());
            let set: &'static RouteSet = leak(set);
            cell.set(set).unwrap();
            let operated = on_a_thread(move || match operation {
                "call" => route.call_raw("ping", &[0xA0]).map(drop),
                "prepare" => {
                    *m.prepares.during.lock().unwrap() = Some(Box::new(move || closes()));
                    route.prepare_raw("ping", &[0xA0], None, false, |_| {}).map(drop)
                }
                "subscribe" => {
                    *m.in_subscribe.lock().unwrap() = Some(Box::new(move |_| closes()));
                    route.subscribe_raw(c"a.b_event", Box::new(|_| {}), None).map(drop)
                }
                "unsubscribe" => {
                    *m.in_unsubscribe.lock().unwrap() = Some(Box::new(move || closes()));
                    route.subscribe_raw(c"a.b_event", Box::new(|_| {}), None)?.unsubscribe()
                }
                _ => {
                    *m.in_release.lock().unwrap() = Some(Box::new(move || closes()));
                    route.release();
                    Ok(())
                }
            });
            assert_eq!(operated.recv_timeout(HUNG), Ok(Ok(())), "{operation}");
            assert_eq!(other_m.released.load(Ordering::SeqCst), 1, "the other set's close");
            assert!(!set.core.is_closed(), "{operation}: the refused close began");
            assert_eq!(m.released.load(Ordering::SeqCst), usize::from(operation == "release"));
            on_a_thread(|| set.close()).recv_timeout(HUNG).expect("the later close");
            assert_eq!(m.released.load(Ordering::SeqCst), 1, "{operation}");
        }
    }

    /// [SPEC INTERFACE l.1935, l.2005] A set whose last reference is dropped there is left for destroy. It is not
    /// where another thread closes it already.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no processes")]
    fn a_set_dropped_in_an_own_operation_is_left_for_destroy() {
        if let Some(lines) =
            lines_of_a_child("a_set_dropped_in_an_own_operation_is_left_for_destroy")
        {
            let line = "logos-sdk: a route set was dropped inside an operation on one of its own routes \
                        (INTERFACE l.1935): it stays open until `destroy` closes it";
            assert_eq!(lines, [line; 2]);
            return;
        }
        let cases = [
            "a call",
            "a call, closed elsewhere",
            "a refused subscription's handler",
            "a release that a handler hands off",
        ];
        for case in cases {
            eprintln!("{case}");
            let last = Arc::new(Mutex::new(None::<RouteSet>));
            let l = Arc::clone(&last);
            let (set, route, m) = owned_set_with(move || {
                let set = l.lock().unwrap().take().unwrap();
                if case == "a call, closed elsewhere" {
                    let core = Arc::clone(&set.core);
                    let closer = Arc::clone(&core);
                    std::thread::spawn(move || closer.close());
                    until("the close did not begin", || core.is_closed());
                }
                drop(set);
            });
            let core = Arc::clone(&set.core);
            let operated = on_a_thread(move || {
                if case == "a refused subscription's handler" {
                    m.refuses_subscribe.store(true, Ordering::SeqCst);
                    let on_event: EventCallback = Box::new(move |_| set.close());
                    route.subscribe_raw(c"a.b_event", on_event, None).is_err()
                } else if case == "a release that a handler hands off" {
                    // The set's service thread runs it, and frees the handler.
                    let own = route.clone();
                    let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
                    let gate = Mutex::new(gate);
                    let on_event: EventCallback = Box::new(move |_| {
                        let _last = &set;
                        let _ = gate.lock().unwrap().recv_timeout(HUNG);
                        own.release();
                    });
                    let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
                    sub.inner.push_event(vec![0xA0]);
                    let freed = Arc::downgrade(&sub.inner);
                    drop((sub, gate_tx));
                    until("the handler was not freed", || freed.strong_count() == 0);
                    until("no release", || m.released.load(Ordering::SeqCst) == 1);
                    true
                } else {
                    *last.lock().unwrap() = Some(set);
                    route.call_raw("ping", &[0xA0]).is_ok()
                }
            });
            assert_eq!(operated.recv_timeout(HUNG), Ok(true), "{case}");
            if case == "a refused subscription's handler" {
                // It is dropped after the operation.
                assert!(core.is_closed());
                assert_eq!(m.released.load(Ordering::SeqCst), 1);
            } else if case != "a call, closed elsewhere" {
                assert!(!core.is_closed());
                let handed_off = case == "a release that a handler hands off";
                assert_eq!(m.released.load(Ordering::SeqCst), usize::from(handed_off));
            }
            end_the_instance(&core.fail);
            assert_eq!(m.released.load(Ordering::SeqCst), 1, "{case}");
            until("the instance still has the set", || Arc::strong_count(&core) == 1);
        }
    }

    /// The end of `_MODULE_destroy`.
    fn end_the_instance(fail: &Arc<FailState>) {
        let fail = Arc::clone(fail);
        let ended = on_a_thread(move || {
            fail.bindings.end(&ServiceThread::new("mock"), &ReleaseSet::new());
        });
        ended.recv_timeout(HUNG).expect("destroy hung");
    }

    /// The instance keeps no set whose close is all done.
    #[test]
    fn the_instance_forgets_a_closed_set() {
        let (set, route, _) = owned_set();
        let core = Arc::downgrade(&set.core);
        drop((set, route));
        assert!(core.upgrade().is_none());
    }

    /// [SPEC INTERFACE l.1957] A handler that closed its set may hold the last reference to it. Its thread drops
    /// that after the handler, and destroy still waits for the thread.
    #[test]
    fn the_instance_keeps_a_set_that_its_worker_dropped() {
        let (set, route, _) = owned_set();
        let core = Arc::clone(&set.core);
        let (gate_tx, gate) = std::sync::mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        let on_event: EventCallback = Box::new(move |_| {
            let _ = gate.lock().unwrap().recv_timeout(HUNG);
            set.close();
        });
        let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        let worker = Arc::clone(&sub.inner.worker);
        sub.inner.push_event(vec![0xA0]);
        drop((sub, route));
        drop(gate_tx);
        worker.join();
        assert!(core.is_closed());
        assert_eq!(Arc::strong_count(&core), 2, "this test's and the instance's");
        end_the_instance(&core.fail);
        assert_eq!(Arc::strong_count(&core), 1);
    }

    /// A call that re-entered the module does not wait for the close that waits for the call.
    #[test]
    fn a_second_close_does_not_wait_inside_an_operation() {
        let cell: Arc<std::sync::OnceLock<&'static RouteSet>> = Arc::default();
        let c = Arc::clone(&cell);
        let (entered_tx, entered) = std::sync::mpsc::channel();
        let (set, route, m) = owned_set_with(move || {
            let set = c.get().unwrap();
            entered_tx.send(()).unwrap();
            until("the first close did not begin", || set.core.is_closed());
            set.close();
        });
        let set: &'static RouteSet = leak(set);
        cell.set(set).unwrap();
        let call = on_a_thread(move || route.call_raw("ping", &[0xA0]));
        entered.recv_timeout(HUNG).unwrap();
        let first = on_a_thread(|| set.close());
        assert_eq!(call.recv_timeout(HUNG), Ok(Ok(vec![0xA0])), "the two wait for each other");
        assert_eq!(first.recv_timeout(HUNG), Ok(()));
        assert_eq!(m.released.load(Ordering::SeqCst), 1);

        // Nor inside a Runtime Control call's prepare.
        let (set, _route, _) = leaked_set();
        let prepares = rc_prepares(set);
        let (entered_tx, entered) = std::sync::mpsc::channel();
        *prepares.during.lock().unwrap() = Some(Box::new(move || {
            entered_tx.send(()).unwrap();
            // Not only that it has begun: a call that is registered before its sweep is accepted.
            until("the first close did not sweep", || set.core.releases.prepare().is_err());
            set.close();
        }));
        let prepared = on_a_thread(move || {
            set.prepare_rc_raw("ping", &[0xA0], None, |_| {}).map(drop).map_err(|f| f.code())
        });
        entered.recv_timeout(HUNG).unwrap();
        let first = on_a_thread(|| set.close());
        let refused = prepared.recv_timeout(HUNG);
        assert_eq!(refused, Ok(Err(ErrorCode::NotReady)), "the two wait for each other");
        assert_eq!(first.recv_timeout(HUNG), Ok(()));
    }

    /// [G611, G612] A panic in any of a consumer's handlers fails the instance.
    #[test]
    fn a_handler_panic_fails_the_instance() {
        let handle = || mock_handle(|| {}).0;
        let reason = |route: &Route| {
            let until = std::time::Instant::now() + HUNG;
            while !route.inner.fail.is_failed() && std::time::Instant::now() < until {
                pause();
            }
            route.inner.fail.reason().map(str::to_owned)
        };

        let route = new_route(handle(), None);
        let on_event: EventCallback = Box::new(|_| panic!("a probe's panic"));
        let sub = route.subscribe_raw(c"a.b_event", on_event, None).unwrap();
        sub.inner.push_event(vec![0xA0]);
        assert_eq!(reason(&route).as_deref(), Some("panic in `event handler`"));

        let route = new_route(handle(), None);
        let on_end: SubscriptionEndCallback = Box::new(|_| panic!("a probe's panic"));
        let sub = route.subscribe_raw(c"a.b_event", Box::new(|_| {}), Some(on_end)).unwrap();
        sub.inner.signal_runtime_end(ErrorCode::NotReady);
        assert_eq!(reason(&route).as_deref(), Some("panic in `subscription end handler`"));

        let route = new_route(handle(), Some(Box::new(|_| panic!("a probe's panic"))));
        let st = RouteCbState { route_id: route.inner.id, inner: Arc::downgrade(&route.inner) };
        // SAFETY: the call's user data is `st`.
        unsafe {
            route_end_trampoline(ErrorCode::NotReady.raw(), (&raw const st).cast_mut().cast())
        };
        assert_eq!(reason(&route).as_deref(), Some("panic in `route end handler`"));

        let route = new_route(handle(), None);
        let cb = CompletionBox {
            call_id: route.inner.releases.alloc_id(),
            fail: Arc::clone(&route.inner.fail),
            on_done: Some(OnDone::Handler(Box::new(|_| panic!("a probe's panic")))),
        };
        // SAFETY: the call's one completion.
        unsafe { complete_ok(cb, &[]) };
        assert_eq!(reason(&route).as_deref(), Some("panic in `completion handler`"));
    }

    unsafe fn complete_ok(cb: CompletionBox, response: &[u8]) {
        let cb = Box::into_raw(Box::new(cb));
        // SAFETY: the call's one completion, whose user data is `cb`.
        unsafe {
            consumer_complete_trampoline(
                cb.cast(),
                LogosResult::OK,
                response.as_ptr(),
                response.len(),
                LogosResponseOwner::EMPTY,
            );
        }
    }

    /// [G612] (Fable P12) A failed instance starts no handler of the consumer's, but the SDK's own
    /// part of each goes on: a task that awaits a call wakes, with MODULE_ERROR for the result.
    #[test]
    fn a_failed_instance_starts_no_handler() {
        let ran = Arc::new(AtomicUsize::new(0));
        let count = || {
            let ran = Arc::clone(&ran);
            move || {
                ran.fetch_add(1, Ordering::SeqCst);
            }
        };
        let (event, sub_end, route_end, done) = (count(), count(), count(), count());
        let route = new_route(mock_handle(|| {}).0, Some(Box::new(move |_| route_end())));
        let on_end: SubscriptionEndCallback = Box::new(move |_| sub_end());
        let sub = route.subscribe_raw(c"a.b_event", Box::new(move |_| event()), Some(on_end));
        let sub = sub.unwrap();
        let fail = Arc::clone(&route.inner.fail);
        assert!(fail.fail("a probe's failure".to_owned()));

        sub.inner.push_event(vec![0xA0]);
        sub.inner.signal_runtime_end(ErrorCode::NotReady);
        sub.inner.worker.join();
        assert!(sub.inner.end_fired.load(Ordering::SeqCst), "the subscription ended");

        let st = RouteCbState { route_id: route.inner.id, inner: Arc::downgrade(&route.inner) };
        // SAFETY: the call's user data is `st`.
        unsafe {
            route_end_trampoline(ErrorCode::NotReady.raw(), (&raw const st).cast_mut().cast())
        };

        let call_id = route.inner.releases.alloc_id();
        let waiter = AsyncWaiter::new(false);
        for on_done in [OnDone::Handler(Box::new(move |_| done())), OnDone::Task(waiter.clone())] {
            let cb = CompletionBox { call_id, fail: Arc::clone(&fail), on_done: Some(on_done) };
            // SAFETY: each call's one completion.
            unsafe { complete_ok(cb, &[0xA0]) };
        }
        let result = waiter.state.lock().unwrap().result.take();
        assert_eq!(result, Some(Err(Failure::module(FAILED_MESSAGE))));
        assert_eq!(ran.load(Ordering::SeqCst), 0);
    }

    /// [SPEC INTERFACE §2.5, §5.2] `connect_remote` passes the endpoint and the root, rejects a
    /// mismatched `schema_root` without invoking `release`, and rejects a modified output on failure.
    /// What the endpoint asks for is known afterwards.
    #[test]
    fn connect_remote_checks_schema_root_and_failure_outputs() {
        const REMOTE_ROOT: [u8; 32] = [0x42; 32];
        const WRONG_ROOT: [u8; 32] = [0x99; 32];

        struct MockConnect {
            mode: AtomicU8,
            remote_releases: AtomicUsize,
            released_on: Mutex<Option<std::thread::ThreadId>>,
            saw_endpoint: Mutex<Vec<u8>>,
            saw_root: Mutex<[u8; 32]>,
        }

        unsafe extern "C" fn dummy_call(
            _: *const LogosRuntimeControlBinding,
            _: *const c_char,
            _: *const u8,
            _: usize,
            _: *mut *mut u8,
            _: *mut usize,
        ) -> LogosResult {
            LogosResult::OK
        }
        unsafe extern "C" fn dummy_release_response(
            _: *const LogosRuntimeControlBinding,
            _: *mut u8,
            _: usize,
        ) {
        }
        unsafe extern "C" fn dummy_subscribe(
            _: *const LogosRuntimeControlBinding,
            _: *const c_char,
            _: Option<LogosEventHandler>,
            _: *mut c_void,
            _: *mut LogosSubscriptionId,
        ) -> LogosResult {
            LogosResult::OK
        }
        unsafe extern "C" fn dummy_unsubscribe(
            _: *const LogosRuntimeControlBinding,
            _: LogosSubscriptionId,
        ) -> LogosResult {
            LogosResult::OK
        }
        unsafe extern "C" fn dummy_materialize(
            _: *const LogosRuntimeControlBinding,
            _: *const c_char,
            _: *const [u8; 32],
            _: *const u8,
            _: usize,
            _: *mut LogosRouteHandle,
        ) -> LogosResult {
            LogosResult::OK
        }
        unsafe extern "C" fn dummy_prepare(
            _: *const LogosRuntimeControlBinding,
            _: *const c_char,
            _: *const u8,
            _: usize,
            _: *const LogosAsyncOptions,
            _: *const LogosAsyncCallbacks,
            _: *mut LogosAsyncCall,
        ) -> LogosResult {
            LogosResult::OK
        }
        unsafe extern "C" fn dummy_observe(
            _: *const LogosRuntimeControlBinding,
            _: Option<LogosSubscriptionEndHandler>,
            _: *mut c_void,
        ) -> LogosResult {
            LogosResult::OK
        }
        unsafe extern "C" fn remote_release(binding: *mut LogosRuntimeControlBinding) {
            // SAFETY: `state` points to `MockConnect` for the test duration.
            let m = unsafe { &*(*binding).state.cast::<MockConnect>() };
            *m.released_on.lock().unwrap() = Some(std::thread::current().id());
            m.remote_releases.fetch_add(1, Ordering::SeqCst);
        }
        unsafe extern "C" fn mock_connect(
            binding: *const LogosRuntimeControlBinding,
            endpoint_cbor: *const u8,
            endpoint_cbor_len: usize,
            expected_contract_root: *const [u8; 32],
            out_binding: *mut LogosRuntimeControlBinding,
        ) -> LogosResult {
            // SAFETY: test-owned `MockConnect` and valid caller buffers.
            let m = unsafe { &*(*binding).state.cast::<MockConnect>() };
            // SAFETY: caller passes non-empty slice and non-null pointer.
            *m.saw_endpoint.lock().unwrap() =
                unsafe { std::slice::from_raw_parts(endpoint_cbor, endpoint_cbor_len) }.to_vec();
            // SAFETY: caller passes pointer to 32-byte root.
            *m.saw_root.lock().unwrap() = unsafe { *expected_contract_root };
            match m.mode.load(Ordering::SeqCst) {
                0 => {
                    // SAFETY: valid out_binding pointer.
                    unsafe {
                        (*out_binding).vtable = &REMOTE_VT_GOOD;
                        (*out_binding).state = (*binding).state;
                    }
                    LogosResult::OK
                }
                2 => {
                    // Mismatched schema_root: must be rejected WITHOUT calling release.
                    // SAFETY: valid out_binding pointer.
                    unsafe {
                        (*out_binding).vtable = &REMOTE_VT_WRONG;
                        (*out_binding).state = (*binding).state;
                    }
                    LogosResult::OK
                }
                3 => {
                    // A failure that improperly wrote half a binding.
                    // SAFETY: valid output pointer.
                    unsafe {
                        (*out_binding).state = (*binding).state;
                    }
                    LogosResult { code: ErrorCode::NotAuthorised.raw(), ..LogosResult::OK }
                }
                _ => LogosResult { code: ErrorCode::NotAuthorised.raw(), ..LogosResult::OK },
            }
        }

        static REMOTE_VT_GOOD: LogosRuntimeControlVtable = LogosRuntimeControlVtable {
            abi_version: LOGOS_RUNTIME_CONTROL_VTABLE_ABI_VERSION,
            struct_size: size_of::<LogosRuntimeControlVtable>(),
            schema_root: REMOTE_ROOT,
            call: Some(dummy_call),
            release_response: Some(dummy_release_response),
            subscribe: Some(dummy_subscribe),
            unsubscribe: Some(dummy_unsubscribe),
            materialize_route: Some(dummy_materialize),
            connect_remote: Some(mock_connect),
            release: Some(remote_release),
            prepare_call: Some(dummy_prepare),
            observe_subscription_end: Some(dummy_observe),
        };
        static REMOTE_VT_WRONG: LogosRuntimeControlVtable =
            LogosRuntimeControlVtable { schema_root: WRONG_ROOT, ..REMOTE_VT_GOOD };
        static LOCAL_VT: LogosRuntimeControlVtable =
            LogosRuntimeControlVtable { schema_root: EXPECTED_RC_SCHEMA_ROOT, ..REMOTE_VT_GOOD };

        // 0: Mutual Enrollment; dropping releases once.
        let st = MockConnect {
            mode: AtomicU8::new(0),
            remote_releases: AtomicUsize::new(0),
            released_on: Mutex::default(),
            saw_endpoint: Mutex::default(),
            saw_root: Mutex::new([0; 32]),
        };
        let rc = LogosRuntimeControlBinding {
            vtable: &LOCAL_VT,
            state: (&raw const st).cast_mut().cast::<c_void>(),
        };
        let set = mock_set(&rc);
        let remote = set.connect_remote(&[0xA0], REMOTE_ROOT).expect("mutual enrollment");
        assert!(!remote.core.admission);
        assert_eq!(*st.saw_endpoint.lock().unwrap(), vec![0xA0]);
        assert_eq!(*st.saw_root.lock().unwrap(), REMOTE_ROOT);
        drop(remote);
        assert_eq!(st.remote_releases.load(Ordering::SeqCst), 1);

        // 1: Open Admission, by the endpoint's `admission`. Both are whole here, as the stand-in has them.
        let at = b"\xA4\x64host\x6Fstandin.invalid\x64port\x19\x1B\x58\x67profile\x74logos.remote.tls-tcp\
            \x69transport\x67tls-tcp";
        let address = [b"\x67address", &at[..]].concat();
        let runtime = b"\x73runtime_instance_id\x69runtime-b";
        let admission =
            [b"\x69admission\xA2\x68listener", &at[..], b"\x68provider\x67standin"].concat();
        assert!(!asks_admission(&[b"\xA2", &address[..], runtime].concat()));
        let endpoint = [b"\xA3", &address[..], &admission, runtime].concat();
        let remote = set.connect_remote(&endpoint, REMOTE_ROOT).expect("open admission");
        assert!(remote.core.admission);
        remote.release();
        assert_eq!(st.remote_releases.load(Ordering::SeqCst), 2);

        // 2: Mismatched schema_root -> VersionMismatch, release NOT called.
        st.mode.store(2, Ordering::SeqCst);
        let err = set.connect_remote(&[0xA0], REMOTE_ROOT).unwrap_err();
        assert_eq!(err.code(), ErrorCode::VersionMismatch);
        assert_eq!(st.remote_releases.load(Ordering::SeqCst), 2);

        // 3: Failure with a modified output -> Module error.
        st.mode.store(3, Ordering::SeqCst);
        let err = set.connect_remote(&[0xA0], REMOTE_ROOT).unwrap_err();
        assert_eq!(err.code(), ErrorCode::Module);

        // 4: Clean failure preserves Runtime error code.
        st.mode.store(4, Ordering::SeqCst);
        let err = set.connect_remote(&[0xA0], REMOTE_ROOT).unwrap_err();
        assert_eq!(err.code(), ErrorCode::NotAuthorised);

        // 5: Surviving RemoteBindings are swept exactly once by `Bindings::end()` (IFC-0503/0504),
        // `with_raw` works while alive and fails with `NotReady` post-end (IFC-0507), and later
        // `Drop` does not double-release.
        st.mode.store(0, Ordering::SeqCst);
        let surviving_a = set.connect_remote(&[0xA0], REMOTE_ROOT).expect("surviving a");
        let surviving_b = set.connect_remote(&[0xA0], REMOTE_ROOT).expect("surviving b");
        let saw_vtable = surviving_a
            .with_raw(|raw| {
                // SAFETY: `raw` is live for the duration of `with_raw`.
                Ok(unsafe { (*raw).vtable })
            })
            .expect("with_raw while alive");
        assert!(std::ptr::eq(saw_vtable, &REMOTE_VT_GOOD));
        assert_eq!(st.remote_releases.load(Ordering::SeqCst), 2);

        end_the_instance(&set.core.fail);
        assert_eq!(
            st.remote_releases.load(Ordering::SeqCst),
            4,
            "Bindings::end() must release both surviving remote bindings before destroy returns"
        );
        let post_end = surviving_a.with_raw(|_| Ok(())).unwrap_err();
        assert_eq!(post_end.code(), ErrorCode::NotReady);
        let post_end_b = surviving_b.with_raw(|_| Ok(())).unwrap_err();
        assert_eq!(post_end_b.code(), ErrorCode::NotReady);
        drop(surviving_a);
        surviving_b.release();
        assert_eq!(
            st.remote_releases.load(Ordering::SeqCst),
            4,
            "subsequent Drop/release must not double-release"
        );

        // 6: A RemoteBinding released inside an RC end callback or an async completion callback (IFC-0506) is
        // released on another thread, once.
        let set_cb = mock_set(&rc);
        let cb_rc = set_cb.connect_remote(&[0xA0], REMOTE_ROOT).expect("cb rc");
        let cb_comp = set_cb.connect_remote(&[0xA0], REMOTE_ROOT).expect("cb comp");
        let elsewhere = |n: usize| {
            until("the release", || st.remote_releases.load(Ordering::SeqCst) == n);
            let on = st.released_on.lock().unwrap().take();
            assert_ne!(on, Some(std::thread::current().id()), "released inside a callback");
        };
        {
            let _g = crate::service::RcEndCallbackGuard::enter();
            drop(cb_rc);
            elsewhere(5);
        }
        {
            let _g = CompletionGuard::enter(99);
            cb_comp.release();
            elsewhere(6);
        }
        end_the_instance(&set_cb.core.fail);
        assert_eq!(st.remote_releases.load(Ordering::SeqCst), 6, "released again");

        // 7: [ROUTE-LEASE R11] A connect waits for a release whose thread has not come to it yet.
        let set = mock_set(&rc);
        let remote = set.connect_remote(&[0xA0], REMOTE_ROOT).expect("a binding");
        let core = Arc::clone(&remote.core);
        core.lock().release = Release::Begun;
        let waits = std::thread::spawn({
            let bindings = Arc::clone(&set.core.fail);
            move || bindings.bindings.wait_for_releases(Duration::from_secs(20))
        });
        std::thread::sleep(Duration::from_millis(50));
        assert!(!waits.is_finished(), "it did not wait");
        core.lock().release = Release::No;
        core.done.notify_all();
        waits.join().unwrap();
        drop(remote);
        assert_eq!(st.remote_releases.load(Ordering::SeqCst), 7);

        // 8: Destroy takes such a release over, and its thread, which comes later, does nothing: the Runtime's release
        // runs once [SPEC INTERFACE l.3951], and whoever waits for it hears the end once.
        struct Wakes(AtomicUsize);
        impl std::task::Wake for Wakes {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let remote = set.connect_remote(&[0xA0], REMOTE_ROOT).expect("a binding");
        let core = Arc::clone(&remote.core);
        core.lock().release = Release::Begun;
        let mut end = RemoteRelease { core: Arc::clone(&core), failed: None };
        let wakes = Arc::new(Wakes(AtomicUsize::new(0)));
        let waker = Waker::from(Arc::clone(&wakes));
        let mut cx = Context::from_waker(&waker);
        assert!(Pin::new(&mut end).poll(&mut cx).is_pending());
        core.release_on_end();
        core.release_if_begun(Voice::Tells);
        assert_eq!(st.remote_releases.load(Ordering::SeqCst), 8, "released twice");
        assert!(matches!(Pin::new(&mut end).poll(&mut cx), Poll::Ready(Ok(()))));
        assert_eq!(wakes.0.load(Ordering::SeqCst), 1);
        drop(remote);
        assert_eq!(st.remote_releases.load(Ordering::SeqCst), 8);
    }

    /// [SPEC RUNTIME §9.3.13] `renew_route_response` decodes optional `? session`
    /// (`RenewalSessionOutcome::Continued | NotContinued | Unconfirmed`) as well as absent
    /// `session`, and `renew_route` preserves backwards-compatible `RouteRecord` access.
    #[test]
    fn renew_route_response_decodes_optional_session_outcome() {
        struct MockRenew {
            response: Mutex<Vec<u8>>,
        }

        unsafe extern "C" fn renew_call(
            binding: *const LogosRuntimeControlBinding,
            _method: *const c_char,
            _params: *const u8,
            _params_len: usize,
            out_buf: *mut *mut u8,
            out_len: *mut usize,
        ) -> LogosResult {
            // SAFETY: test-owned `MockRenew` and non-null out pointers.
            let m = unsafe { &*(*binding).state.cast::<MockRenew>() };
            let bytes = m.response.lock().unwrap().clone();
            let len = bytes.len();
            let ptr = Box::into_raw(bytes.into_boxed_slice()).cast::<u8>();
            // SAFETY: valid out pointers.
            unsafe {
                *out_buf = ptr;
                *out_len = len;
            }
            LogosResult::OK
        }
        unsafe extern "C" fn renew_release_response(
            _: *const LogosRuntimeControlBinding,
            buf: *mut u8,
            len: usize,
        ) {
            if !buf.is_null() {
                // SAFETY: allocated by `Box::into_raw(bytes.into_boxed_slice())` in `renew_call`.
                unsafe { drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(buf, len))) };
            }
        }

        static RENEW_VT: LogosRuntimeControlVtable = LogosRuntimeControlVtable {
            call: Some(renew_call),
            release_response: Some(renew_release_response),
            ..MOCK_CONTROL
        };

        let sample_record = RouteRecord {
            access: RouteAccess { methods: None, publish_events: None, subscribe_events: None },
            consumer: ConsumerReference::LogosNsRuntimeModuleInstanceAddress(
                ModuleInstanceAddress {
                    module_instance_id: ModuleInstanceId(BoundedText::new("c1").unwrap()),
                    runtime_instance_id: RuntimeInstanceId(BoundedText::new("r1").unwrap()),
                },
            ),
            decision_id: None,
            expected_contract: None,
            expires_at: Some(999_000),
            failure: None,
            instance: None,
            invocation: None,
            module: ModuleName(BoundedText::new("meter").unwrap()),
            route: RouteId(BoundedText::new("route-1").unwrap()),
            state: RouteState::Ready,
            target_provider: ModuleProviderAddress {
                provider: ModuleProviderId(BoundedText::new("p1").unwrap()),
                runtime_instance_id: None,
            },
        };

        let mut st = MockRenew { response: Mutex::new(Vec::new()) };
        let rc =
            LogosRuntimeControlBinding { vtable: &RENEW_VT, state: (&raw mut st).cast::<c_void>() };
        let set = mock_set(&rc);

        let outcomes = [
            None,
            Some(RenewalSessionOutcome::LogosNsRuntimeControlRenewalSessionContinued(
                RenewalSessionContinued {
                    expires_at: 2_000_000,
                    revision: 3,
                    valid_for_ms: 60_000,
                },
            )),
            Some(RenewalSessionOutcome::LogosNsRuntimeControlRenewalSessionNotContinued(
                RenewalSessionNotContinued {},
            )),
            Some(RenewalSessionOutcome::LogosNsRuntimeControlRenewalSessionUnconfirmed(
                RenewalSessionUnconfirmed {},
            )),
        ];

        for expected_session in outcomes {
            let expected =
                RenewRouteResponse { route: sample_record.clone(), session: expected_session };
            *st.response.lock().unwrap() = typed::to_cbor(&expected);
            let got = set.renew_route_response("route-1").expect("renew_route_response");
            assert_eq!(got, expected);
            let got_rec = set.renew_route("route-1").expect("renew_route");
            assert_eq!(got_rec, sample_record);
        }
    }
}

#[cfg(test)]
mod request_key_tests {
    use super::{fresh_request_key, request_key_text, system_random};

    #[test]
    fn keys_are_128_random_bits_as_hex() {
        // [DECISIONS G339] Every supported host has a system random source.
        let mut b = [0u8; 16];
        assert!(system_random(&mut b));
        let a = fresh_request_key();
        let c = fresh_request_key();
        assert_ne!(a.as_str(), c.as_str());
        for k in [a.as_str(), c.as_str()] {
            assert_eq!(k.len(), 35);
            assert!(k.starts_with("rs-"));
            assert!(k[3..].bytes().all(|x| x.is_ascii_digit() || (b'a'..=b'f').contains(&x)));
        }
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..1000 {
            assert!(seen.insert(fresh_request_key().as_str().to_owned()));
        }
    }

    #[test]
    fn key_text_is_the_bytes_in_hex() {
        let mut b = [0u8; 16];
        b[0] = 0xab;
        b[15] = 0x01;
        assert_eq!(request_key_text(&b), "rs-ab000000000000000000000000000001");
    }
}
