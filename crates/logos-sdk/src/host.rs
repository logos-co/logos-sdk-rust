//! What every host app's bridge has in common [IMPL].
//!
//! An app that contains the Runtime calls other modules through a small module of its own, its bridge. `logos-sdk-gen
//! bridge` writes one type for it from the app's `.bridge` file, with a method for everything that the file lists. The
//! rules that permit its calls are made from the same file (DECISIONS G1420). `docs/HOST-APP.md` is the guide for the
//! author of an app.
//!
//! # Threads
//!
//! - **The bridge's module runs on a thread of its own**, which waits for nothing: it makes every call, prepares it and
//!   hands on its answer. The app's threads give it work and never touch the Runtime.
//! - **Each route has a thread** that looks about once a second whether it is to be renewed. A binding with methods and
//!   events has two routes, one for each: an operation on a route holds up the next one on it [SPEC INTERFACE l.1946],
//!   and the Runtime's `subscribe` can wait for a provider on another Runtime.
//! - **Each binding with events has one more**, from the first subscription on, for what may wait: `subscribe` and
//!   `unsubscribe`.
//! - **One thread runs the app's callbacks**: `on_state`, and the answers of [`Call::start`], one after the other. An
//!   event handler runs on its subscription's own thread.
//!
//! Nothing that an app does with its bridge waits, but for what says so by its name: [`Call::wait`],
//! [`Bridge::wait_ready`] and [`Subscription::wait_made`]. Those are refused on a thread that is marked
//! ([`no_wait_thread`]) and inside every callback of the bridge.

mod call;
mod event;
mod run;
#[cfg(test)]
mod tests;

pub use call::{Call, CallFuture, Pending};
pub use event::Subscription;

use crate::abi::LogosResponseOwner;
use crate::abi::host::{
    LOGOS_RUNTIME_HOST_ABI_VERSION, LogosRuntimeNativeBinding, LogosRuntimeNativeSymbol,
};
use crate::async_provider::{
    CallTypedFuture, ConfinedHooks, ConfinedModuleInit, ConfinedRuntime, DispatchFuture, Invocation,
};
use crate::diag;
use crate::executor::is_on_any_module_thread;
use crate::failure::{ErrorCode, Failure, RefusedHere};
use crate::lease::LeaseClock;
use crate::panic;
use crate::provider::{ConfigurationRoots, Event};
use crate::typed::Typed;
use crate::wipe::{Sensitive, Wipe};
use run::{Run, Shared, Target};
use std::cell::Cell;
use std::ffi::{CStr, c_void};
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

// What the app is told -----------------------------------------------------------------------------

/// The state of one of the bridge's bindings, for [`Builder::on_state`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindingState {
    /// Calls can be made and events come.
    Ready {
        /// The run of the bridge's module, 1 for the first. On a new one the app reads the state that it shows again and
        /// subscribes again: its subscriptions ended with the run before. It subscribes nowhere else, or it might do so
        /// twice.
        count: u64,
        /// Events may have been lost since the last `Ready`. The subscriptions go on, and the app reads the state that
        /// it shows again.
        events_may_be_missing: bool,
    },
    /// A renewal or a new route failed. It ends nothing: calls may fail and events may stop while it lasts, and the next
    /// `Ready` says what was lost.
    Failing {
        /// As in `Ready`. 0 before the first one.
        count: u64,
        /// Why. Its code is another one than the last time, or the binding was ready then.
        failure: Failure,
    },
}

// Threads that may not wait ------------------------------------------------------------------------

thread_local! {
    static MAY_NOT_WAIT: Cell<usize> = const { Cell::new(0) };
}

/// Marks this thread as one that may not wait, until the value is dropped: the app's window thread, for as long as it
/// runs. There, what would wait for the Runtime answers `NOT_READY` at once.
///
/// ```
/// let _mark = logos_sdk::host::no_wait_thread();
/// assert!(logos_sdk::host::may_wait("the app's own wait").is_err());
/// ```
#[must_use = "the mark goes with this value"]
pub fn no_wait_thread() -> NoWait {
    MAY_NOT_WAIT.with(|n| n.set(n.get() + 1));
    NoWait(PhantomData)
}

/// The mark of [`no_wait_thread`]. It stays on its thread.
#[derive(Debug)]
pub struct NoWait(PhantomData<*const ()>);

impl Drop for NoWait {
    fn drop(&mut self) {
        MAY_NOT_WAIT.with(|n| n.set(n.get() - 1));
    }
}

/// `NOT_READY` where `what` must not wait for the Runtime: on a marked thread, a module's thread, and inside a callback
/// that the Runtime may itself be waiting for.
pub fn may_wait(what: &str) -> Result<(), Failure> {
    let why = if MAY_NOT_WAIT.with(Cell::get) > 0 {
        "this thread is marked as one that may not"
    } else if is_on_any_module_thread() {
        "this is a module's thread"
    } else if !crate::consumer::may_wait_here() {
        "the Runtime may wait for this thread"
    } else {
        return Ok(());
    };
    Err(Failure::refused_here(RefusedHere::Other, format!("{what} waits, and {why}")))
}

// What the generated code has ----------------------------------------------------------------------

/// A binding, as the `.bridge` file has it.
#[derive(Debug)]
pub struct BindingSpec {
    /// The app's name for it.
    pub alias: &'static str,
    /// The contract's schema root.
    pub contract: [u8; 32],
    /// The contract's schema response [SPEC INTERFACE §5.1].
    pub schema: &'static [u8],
    /// The roots of the methods, in ascending order.
    pub methods: &'static [[u8; 32]],
    /// The same of the events.
    pub events: &'static [[u8; 32]],
    /// The provider is on another Runtime, behind the facade.
    pub facade: bool,
}

/// What `logos-sdk-gen bridge` implements for an app's bridge. An app does not.
pub trait HostBridge: Clone + Send + Sync + 'static {
    /// The bindings, in the file's order.
    fn bindings() -> &'static [BindingSpec];
    /// Where the bridge's module finds the app's object.
    fn slot() -> &'static Slot;
    /// The module's symbols, for the Runtime.
    fn native() -> &'static NativeBinding;
    /// The typed bridge over `bridge`.
    fn of(bridge: Bridge) -> Self;
    /// What is under it.
    fn bridge(&self) -> &Bridge;
}

/// The one bridge of its kind in the process: a module's init is given nothing that could name the app's object.
#[derive(Debug, Default)]
pub struct Slot(Mutex<Weak<Shared>>);

impl Slot {
    /// An empty one.
    pub const fn new() -> Self {
        Slot(Mutex::new(Weak::new()))
    }

    fn take(&self, shared: &Arc<Shared>) -> Result<(), Failure> {
        let mut g = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if g.upgrade().is_some_and(|other| !other.is_closed()) {
            return Err(not_ready("the process has this bridge already"));
        }
        *g = Arc::downgrade(shared);
        Ok(())
    }

    fn get(&self) -> Option<Arc<Shared>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).upgrade()
    }
}

/// A function of a native module, by its symbol's name.
#[repr(transparent)]
#[derive(Debug)]
pub struct NativeSymbol(LogosRuntimeNativeSymbol);

// SAFETY: two addresses of static data and code, which nobody changes.
unsafe impl Sync for NativeSymbol {}

impl NativeSymbol {
    /// The symbol `name` at `address`.
    ///
    /// # Safety
    ///
    /// `address` is that of a function with the signature that this symbol has [SPEC INTERFACE §2.6], and it can be
    /// called for as long as the process lives.
    pub const unsafe fn new(name: &'static CStr, address: *const ()) -> Self {
        NativeSymbol(LogosRuntimeNativeSymbol { name: name.as_ptr(), address })
    }

    fn name(&self) -> &'static CStr {
        // SAFETY: of `new`, whose string is static.
        unsafe { CStr::from_ptr(self.0.name) }
    }
}

/// The symbols of a module that the app itself contains, as the Runtime takes them [SPEC RUNTIME §13.3].
#[repr(transparent)]
#[derive(Debug)]
pub struct NativeBinding(LogosRuntimeNativeBinding);

// SAFETY: as for `NativeSymbol`.
unsafe impl Sync for NativeBinding {}

impl NativeBinding {
    /// The module `binding` with these symbols.
    pub const fn new(binding: &'static CStr, symbols: &'static [NativeSymbol]) -> Self {
        NativeBinding(LogosRuntimeNativeBinding {
            abi_version: LOGOS_RUNTIME_HOST_ABI_VERSION,
            struct_size: size_of::<LogosRuntimeNativeBinding>(),
            binding: binding.as_ptr(),
            // One in the other's place: `NativeSymbol` is transparent.
            symbols: symbols.as_ptr().cast(),
            symbol_count: symbols.len(),
        })
    }

    /// For `logos_runtime_register_binding`.
    pub fn as_raw(&self) -> &LogosRuntimeNativeBinding {
        &self.0
    }

    /// The module's name.
    pub fn binding(&self) -> &'static CStr {
        // SAFETY: of `new`, whose string is static.
        unsafe { CStr::from_ptr(self.0.binding) }
    }

    /// The address of the symbol `name`, as a Runtime looks one up.
    pub fn symbol(&self, name: &CStr) -> Option<*const ()> {
        // SAFETY: of `new`, whose slice is static.
        let symbols: &'static [NativeSymbol] =
            unsafe { std::slice::from_raw_parts(self.0.symbols.cast(), self.0.symbol_count) };
        symbols.iter().find(|s| s.name() == name).map(|s| s.0.address)
    }
}

// The app's side -----------------------------------------------------------------------------------

type StateFn<B> = Box<dyn FnMut(&B, &str, &BindingState) + Send>;

/// What a bridge is made with.
pub struct Builder<B> {
    on_state: Option<StateFn<B>>,
    period: Duration,
    clock: Option<Arc<dyn LeaseClock>>,
}

impl<B> std::fmt::Debug for Builder<B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Builder").field("period", &self.period).finish_non_exhaustive()
    }
}

impl<B: HostBridge> Default for Builder<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: HostBridge> Builder<B> {
    /// One without a callback.
    pub fn new() -> Self {
        Builder { on_state: None, period: Duration::from_secs(1), clock: None }
    }

    /// `callback` hears the bridge, the alias of a binding and its state whenever that changes. It gets the bridge so
    /// that it may subscribe on a new count, and need not hold one: a callback that did would keep the bridge for ever.
    ///
    /// It runs on the thread of the bridge's callbacks, where nothing may wait. A panic in it is noted on standard error,
    /// and the bridge goes on.
    pub fn on_state(
        mut self,
        callback: impl FnMut(&B, &str, &BindingState) + Send + 'static,
    ) -> Self {
        self.on_state = Some(Box::new(callback));
        self
    }

    /// How often each route is looked at, for a test: a second, if nothing is said. At most half of `max(validity / 10,
    /// 5 s)` [ROUTE-LEASE R6].
    pub fn period(mut self, period: Duration) -> Self {
        self.period = period;
        self
    }

    /// The clocks of the routes' leases, for a test.
    pub fn clock(mut self, clock: impl LeaseClock + 'static) -> Self {
        self.clock = Some(Arc::new(clock));
        self
    }

    /// The bridge, before the Runtime starts. `NOT_READY` while the process has this bridge already.
    ///
    /// The first one of the process puts the SDK's panic hook before the app's. It keeps the message of a panic in the
    /// bridge's own callbacks from the output, and gives every other panic to the app's hook as it is. An app that sets
    /// its hook later sees them all.
    pub fn build(self) -> Result<B, Failure> {
        // Here, and not when a thread of the bridge comes to it: the app may set its own hook right after this.
        panic::install_hook();
        let on_state = self.on_state.map(|mut f| {
            Box::new(move |bridge: Bridge, alias: &str, state: &BindingState| {
                f(&B::of(bridge), alias, state);
            }) as run::StateFn
        });
        let owner = Arc::new_cyclic(|owner| Owner {
            shared: Shared::new(B::bindings(), on_state, self.period, self.clock, owner.clone()),
        });
        owner.shared.start_teller()?;
        B::slot().take(&owner.shared)?;
        Ok(B::of(Bridge { owner }))
    }
}

/// The app's object: the last clone of it ends the bridge.
struct Owner {
    shared: Arc<Shared>,
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.shared.end();
    }
}

/// What is under an app's own bridge type, which has a method for each binding. A clone is the same bridge, and any
/// thread may use it.
///
/// The Runtime keeps a clone of every bridge that was registered with it. Without one, when the last clone goes, the
/// bridge ends: no callback of its state begins any more, its calls are cancelled, and a module of it that still runs
/// keeps nothing at the Runtime. The drop waits for none of that.
#[derive(Clone)]
pub struct Bridge {
    owner: Arc<Owner>,
}

impl std::fmt::Debug for Bridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bridge").finish_non_exhaustive()
    }
}

impl Bridge {
    /// Waits until the bridge's module runs and every binding has a route.
    ///
    /// The failure is the last answer of a binding that has none, and its message begins with the alias.
    /// `NOT_AUTHORISED` ends the wait at once: refused, or no decision could be obtained. Any other code may mean
    /// "later", so it is tried again until `timeout`.
    ///
    /// `NOT_READY` at once where nothing may wait ([`may_wait`]).
    pub fn wait_ready(&self, timeout: Duration) -> Result<(), Failure> {
        self.owner.shared.wait_ready(timeout)
    }

    /// Looks at every route now: the app came to the front, or the network changed. It waits for nothing.
    pub fn wake(&self) {
        self.owner.shared.wake();
    }

    /// The binding `index`, for the generated code.
    pub fn bound(&self, index: usize) -> Bound {
        Bound { shared: Arc::clone(&self.owner.shared), index }
    }

    /// The Runtime's own methods, for the generated code.
    pub fn runtime_control(&self) -> BoundControl {
        BoundControl { shared: Arc::clone(&self.owner.shared) }
    }
}

/// One binding of a bridge, under its generated type. It stays usable for as long as the bridge: each use finds the
/// present run of the bridge's module, and answers `NOT_READY` while there is none. It does not keep the bridge.
#[derive(Clone)]
pub struct Bound {
    shared: Arc<Shared>,
    index: usize,
}

impl std::fmt::Debug for Bound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let alias = self.shared.spec(self.index).alias;
        f.debug_struct("Bound").field("alias", &alias).finish_non_exhaustive()
    }
}

impl Bound {
    /// A call, for the generated code. `marked`: the request is.
    pub fn call<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &'static str,
        request: &Req,
        marked: bool,
    ) -> Call<Resp> {
        Call::new(&self.shared, Target::Binding(self.index), method, request, marked)
    }

    /// The same with a marked response.
    pub fn call_sensitive<Req: Typed, Resp: Typed + Wipe + 'static>(
        &self,
        method: &'static str,
        request: &Req,
        marked: bool,
    ) -> Call<Sensitive<Resp>> {
        Call::new_sensitive(&self.shared, Target::Binding(self.index), method, request, marked)
    }

    /// A subscription, for the generated code.
    pub fn subscribe<E: Event + 'static>(
        &self,
        on_event: impl FnMut(E) + Send + 'static,
        on_end: impl FnOnce(ErrorCode) + Send + 'static,
    ) -> Subscription {
        event::subscribe(&self.shared, self.index, on_event, Box::new(on_end))
    }
}

/// The Runtime's own methods, under their generated type. As [`Bound`].
#[derive(Clone)]
pub struct BoundControl {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for BoundControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BoundControl").finish_non_exhaustive()
    }
}

impl BoundControl {
    /// A call, for the generated code. `marked`: the request is.
    pub fn call<Req: Typed, Resp: Typed + 'static>(
        &self,
        method: &'static str,
        request: &Req,
        marked: bool,
    ) -> Call<Resp> {
        Call::new(&self.shared, Target::Control, method, request, marked)
    }

    /// The same with a marked response.
    pub fn call_sensitive<Req: Typed, Resp: Typed + Wipe + 'static>(
        &self,
        method: &'static str,
        request: &Req,
        marked: bool,
    ) -> Call<Sensitive<Resp>> {
        Call::new_sensitive(&self.shared, Target::Control, method, request, marked)
    }
}

// The module's side --------------------------------------------------------------------------------

/// What the symbols of the module of the bridge `B` forward to.
pub type Hooks<B> = ConfinedHooks<Module<B>>;

/// The module that the Runtime starts for the bridge `B`, and may stop and start again. It has a lifecycle and nothing
/// else.
pub struct Module<B> {
    shared: Arc<Shared>,
    run: Arc<Run>,
    _bridge: PhantomData<fn() -> B>,
}

impl<B> std::fmt::Debug for Module<B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Module").finish_non_exhaustive()
    }
}

impl<B: HostBridge> ConfinedRuntime for Module<B> {
    const HAS_EVENTS: bool = false;
    const CONFIG_ROOTS: Option<ConfigurationRoots> = None;
    const CONFIG_LIVE: bool = false;

    fn init(init: ConfinedModuleInit) -> Result<Self, Failure> {
        let shared = B::slot().get().ok_or_else(|| {
            not_ready(
                "the app has no bridge: make it before the Runtime starts, and keep it until the Runtime's shutdown \
                 is over",
            )
        })?;
        let run = shared.begin(&init.services)?;
        Ok(Module { shared, run, _bridge: PhantomData })
    }

    fn destroy(&self) {
        self.shared.finish(&self.run);
    }

    fn dispatch_async(
        self: Rc<Self>,
        method: String,
        _params: Vec<u8>,
        _inv: Invocation,
    ) -> DispatchFuture {
        let unknown = format!("unknown method {method}");
        Box::pin(async { Err(Failure::new(ErrorCode::MethodNotFound, unknown)) })
    }

    unsafe fn call_typed(
        self: Rc<Self>,
        _method: usize,
        _inv: Invocation,
        _response_owner: *mut LogosResponseOwner,
        _params: &[*const c_void],
    ) -> CallTypedFuture {
        Box::pin(async { diag::fail(ErrorCode::Module, "a host app's bridge has no method") })
    }
}

/// On the module's thread, after its tasks: every call has its answer by now.
impl<B> Drop for Module<B> {
    fn drop(&mut self) {
        self.shared.finish(&self.run);
        // [SPEC INTERFACE l.2052] The app hears of each call before the module's stop is over.
        self.shared.flush();
    }
}

fn not_ready(message: &str) -> Failure {
    Failure::new(ErrorCode::NotReady, message)
}
