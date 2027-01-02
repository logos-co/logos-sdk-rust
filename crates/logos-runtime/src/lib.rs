//! The Logos Core Runtime in an app that is written in Rust: the six Host Embedding functions of `liblogos_runtime`
//! [SPEC RUNTIME §13], so that the app needs no `unsafe`.
//!
//! An app calls modules through its bridge, which `logos-sdk-gen bridge` writes ([`logos_sdk::host`]). This crate starts
//! the Runtime with that bridge in it, and ends it. `docs/HOST-APP.md` is the guide.
//!
//! ```no_run
//! use logos_runtime::{Runtime, exit_at_once};
//! use logos_sdk::host::HostBridge;
//!
//! fn run<B: HostBridge>(bridge: &B, configuration: &[u8]) -> Result<(), logos_runtime::Error> {
//!     let mut runtime = Runtime::builder(configuration).bridge(bridge).start()?;
//!     // … the app …
//!     runtime.shutdown()
//! }
//!
//! fn end<B: HostBridge>(bridge: &B, configuration: &[u8]) {
//!     if let Err(e) = run(bridge, configuration) {
//!         eprintln!("{e}");
//!         if e.must_exit() {
//!             exit_at_once(1);
//!         }
//!     }
//! }
//! ```
//!
//! # What holds by itself
//!
//! - **The order at the end.** The Runtime holds a clone of each bridge until it is destroyed, and it is destroyed only
//!   after its shutdown has succeeded. If the shutdown did not succeed, code of a module may still run that nobody can end
//!   [SPEC RUNTIME l.4268]. Then nothing is freed, and [`Error::must_exit`] says that the process has to end.
//! - **No call of the six overlaps another that it may not.** Only [`Runtime::request_shutdown`] and
//!   [`Runtime::wait_for_shutdown`] take `&self`.
//! - **Nobody waits where the Runtime may wait for him.** Inside a callback of the bridge, on a module's thread and on a
//!   thread that is marked with [`no_wait_thread`](logos_sdk::host::no_wait_thread), what waits answers `NOT_READY`.
//!
//! # What does not
//!
//! - The Runtime's library must be found when the app starts: link with an rpath, or put it where the system looks.
//! - `SIGPIPE` must be ignored, as Rust's own `main` leaves it. An app whose `main` is in another language sees to that
//!   itself, before the start.
//! - A callback of another library, in which this crate cannot tell that the Runtime may be waiting for it: no shutdown
//!   may be waited for there.

#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod tests;

use logos_sdk::abi::LogosResult;
use logos_sdk::abi::host::{
    LOGOS_RUNTIME_HOST_ABI_VERSION, LogosRuntimeConfig, LogosRuntimeNativeBinding,
};
use logos_sdk::failure::{ErrorCode, Failure};
use logos_sdk::host::{HostBridge, NativeBinding, may_wait};
use logos_sdk::provider::read_status;
use std::any::Any;
use std::ffi::{CStr, c_int};
use std::fmt;
use std::mem::{self, ManuallyDrop};
use std::ptr::NonNull;
use std::thread;

mod ffi {
    use super::*;

    /// `logos_runtime_t`, which only the Runtime knows.
    #[repr(C)]
    pub struct LogosRuntime {
        _opaque: [u8; 0],
        _not_ours: std::marker::PhantomData<(*mut u8, std::marker::PhantomPinned)>,
    }

    // [SPEC RUNTIME §13.3] The tests have functions of their own with these names (`stand_in.rs`).
    #[cfg_attr(not(test), link(name = "logos_runtime"))]
    unsafe extern "C" {
        pub fn logos_runtime_create(
            config: *const LogosRuntimeConfig,
            out_runtime: *mut *mut LogosRuntime,
        ) -> LogosResult;
        pub fn logos_runtime_register_binding(
            runtime: *mut LogosRuntime,
            binding: *const LogosRuntimeNativeBinding,
        ) -> LogosResult;
        pub fn logos_runtime_start(runtime: *mut LogosRuntime) -> LogosResult;
        pub fn logos_runtime_request_shutdown(runtime: *mut LogosRuntime) -> LogosResult;
        pub fn logos_runtime_wait_for_shutdown(runtime: *mut LogosRuntime) -> LogosResult;
        pub fn logos_runtime_destroy(runtime: *mut LogosRuntime) -> LogosResult;
    }

    unsafe extern "C" {
        /// C's own end of a process without its `atexit` functions.
        pub fn _Exit(code: c_int) -> !;
    }
}

/// The configuration that Logos Core takes: `logos-core-nim.app-config.v1`, the output of the app's own generator
/// (`docs/HOST-APP.md`).
pub const APP_CONFIG_V1: &CStr = c"logos-core-nim.app-config.v1";

/// Ends the process with `code` now, without running anything more of it: what is to be done when [`Error::must_exit`]
/// says so. `std::process::exit` would run what C libraries registered for the end, beside code that still uses them.
///
/// It writes nothing that is still buffered. Rust's standard output writes each line as it ends.
pub fn exit_at_once(code: i32) -> ! {
    // SAFETY: it takes any number, and does not return.
    unsafe { ffi::_Exit(code) }
}

// Why not ------------------------------------------------------------------------------------------

/// Why the Runtime did not start, or did not end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    what: &'static str,
    failure: Failure,
    must_exit: bool,
}

impl Error {
    /// The Runtime's own answer, or `NOT_READY` from this crate where nothing may wait.
    pub fn failure(&self) -> &Failure {
        &self.failure
    }

    /// Its code.
    pub fn code(&self) -> ErrorCode {
        self.failure.code()
    }

    /// The Runtime did not end, and something in the process may still run that nobody can end. It and its bridges are
    /// kept as they are. The app saves what it has to, and calls [`exit_at_once`].
    ///
    /// After [`Runtime::shutdown`] and a start that failed, that is so for ever. After the two that take `&self` the drop
    /// of the [`Runtime`] still asks for the shutdown, as it always does, and waits. It frees the bridges only if the
    /// Runtime has ended then: after a request that failed it may, and a wait answers as the one before
    /// [SPEC RUNTIME l.4267].
    pub fn must_exit(&self) -> bool {
        self.must_exit
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what, self.code().name())?;
        if let Some(message) = self.failure.message() {
            write!(f, ": {message}")?;
        }
        if self.must_exit {
            f.write_str(" (the Runtime did not end, so the process must)")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

fn error(what: &'static str, must_exit: bool) -> impl Fn(Failure) -> Error {
    move |failure| Error { what, failure, must_exit }
}

// The six ------------------------------------------------------------------------------------------

/// A Runtime that has not been destroyed.
#[derive(Clone, Copy)]
struct Handle(NonNull<ffi::LogosRuntime>);

// SAFETY: any thread may call the six; what must not overlap is this module's to see to [SPEC RUNTIME §13.4].
unsafe impl Send for Handle {}
// SAFETY: as above.
unsafe impl Sync for Handle {}

impl Handle {
    /// One of the calls that take nothing but the handle.
    fn ask(
        self,
        f: unsafe extern "C" fn(*mut ffi::LogosRuntime) -> LogosResult,
    ) -> Result<(), Failure> {
        // SAFETY: a handle that is not destroyed. The answer's message is copied before this thread's next call.
        unsafe { read_status(f(self.0.as_ptr())) }
    }

    /// The shutdown to its end, and the handle's. What the Runtime may still use goes only then.
    fn end(self, keeps: ManuallyDrop<Keeps>) -> Result<(), Failure> {
        self.ask(ffi::logos_runtime_request_shutdown)?;
        self.ask(ffi::logos_runtime_wait_for_shutdown)?;
        self.ask(ffi::logos_runtime_destroy)?;
        drop(ManuallyDrop::into_inner(keeps));
        Ok(())
    }
}

/// The bridges that a Runtime has.
type Keeps = Vec<Box<dyn Any + Send + Sync>>;

/// What a Runtime is started with.
#[must_use = "it starts with `start`"]
pub struct Builder<'a> {
    format: &'a CStr,
    configuration: &'a [u8],
    bindings: Vec<&'static NativeBinding>,
    keeps: Keeps,
}

impl fmt::Debug for Builder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<_> = self.bindings.iter().map(|b| b.binding()).collect();
        f.debug_struct("Builder")
            .field("format", &self.format)
            .field("bindings", &names)
            .finish_non_exhaustive()
    }
}

impl<'a> Builder<'a> {
    /// Another format than [`APP_CONFIG_V1`], for another Runtime.
    pub fn format(mut self, format: &'a CStr) -> Self {
        self.format = format;
        self
    }

    /// The app's bridge. The Runtime holds a clone of it until it is destroyed.
    pub fn bridge<B: HostBridge>(mut self, bridge: &B) -> Self {
        self.bindings.push(B::native());
        self.keeps.push(Box::new(bridge.clone()));
        self
    }

    /// Another module that the app contains.
    pub fn native_binding(mut self, binding: &'static NativeBinding) -> Self {
        self.bindings.push(binding);
        self
    }

    /// Starts the Runtime, and waits until its authority and its orchestration are ready. The app's own modules, its
    /// bridge among them, may come later: [`Bridge::wait_ready`](logos_sdk::host::Bridge::wait_ready).
    ///
    /// A start that failed has ended the Runtime again, if [`Error::must_exit`] does not say otherwise. The bridges can
    /// be used for the next one.
    pub fn start(self) -> Result<Runtime, Error> {
        const WHAT: &str = "the start of the Runtime";
        may_wait(WHAT).map_err(error(WHAT, false))?;
        let config = LogosRuntimeConfig {
            abi_version: LOGOS_RUNTIME_HOST_ABI_VERSION,
            struct_size: size_of::<LogosRuntimeConfig>(),
            configuration_format: self.format.as_ptr(),
            configuration: self.configuration.as_ptr(),
            configuration_len: self.configuration.len(),
        };
        let mut raw = std::ptr::null_mut();
        // SAFETY: what the call reads and writes lasts for it. The message is copied before this thread's next call.
        unsafe { read_status(ffi::logos_runtime_create(&config, &mut raw)) }
            .map_err(error("the Runtime", false))?;
        let none = || Failure::module("a Runtime was created and there is none");
        let handle =
            Handle(NonNull::new(raw).ok_or_else(none).map_err(error("the Runtime", false))?);
        // From here on the bridges go when the Runtime has gone, and not before.
        let keeps = ManuallyDrop::new(self.keeps);
        for binding in self.bindings {
            // SAFETY: a handle that is not destroyed, and a table of `NativeBinding::new`, whose functions have their
            // symbols' signatures and stay.
            let registered = unsafe {
                read_status(ffi::logos_runtime_register_binding(
                    handle.0.as_ptr(),
                    binding.as_raw(),
                ))
            };
            if let Err(failure) = registered {
                // [SPEC RUNTIME §13.2] One that has not started may be destroyed directly.
                return Err(match handle.ask(ffi::logos_runtime_destroy) {
                    Ok(()) => {
                        drop(ManuallyDrop::into_inner(keeps));
                        error("the registration of a bridge", false)(failure)
                    }
                    Err(end) => error("the registration of a bridge", true)(both(failure, &end)),
                });
            }
        }
        match handle.ask(ffi::logos_runtime_start) {
            Ok(()) => Ok(Runtime { state: State::Runs(handle, keeps) }),
            Err(failure) => Err(match handle.end(keeps) {
                Ok(()) => error(WHAT, false)(failure),
                Err(end) => error(WHAT, true)(both(failure, &end)),
            }),
        }
    }
}

/// `first`, and in its message what came after it.
fn both(first: Failure, then: &Failure) -> Failure {
    let said = |f: &Failure| f.message().unwrap_or("no message").to_owned();
    let message = format!("{}; then its end: {}: {}", said(&first), then.code().name(), said(then));
    Failure::new(first.code(), message)
}

// The Runtime --------------------------------------------------------------------------------------

/// A Runtime that runs in this process. It makes its own progress: the app calls nothing for that.
///
/// Dropping it ends it, as [`shutdown`](Self::shutdown) does, and notes on standard error if that fails. Where nothing may
/// wait, a thread of its own does the waiting. So that the app's process does not end before it, an app with a window calls
/// `shutdown` on another thread than the window's, and waits for that one last.
#[must_use = "the Runtime ends when this is dropped"]
pub struct Runtime {
    state: State,
}

enum State {
    Runs(Handle, ManuallyDrop<Keeps>),
    /// It is destroyed.
    Ended,
    /// It did not end, and is kept.
    GivenUp(Error),
}

impl State {
    /// How a Runtime that does not run any more has ended: each time the same [SPEC RUNTIME §13.4].
    fn end(&self) -> Result<(), Error> {
        match self {
            State::GivenUp(e) => Err(e.clone()),
            State::Runs(..) | State::Ended => Ok(()),
        }
    }
}

impl fmt::Debug for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match &self.state {
            State::Runs(..) => "runs",
            State::Ended => "has ended",
            State::GivenUp(_) => "did not end",
        };
        f.debug_tuple("Runtime").field(&format_args!("{state}")).finish()
    }
}

const SHUTDOWN: &str = "the shutdown of the Runtime";

impl Runtime {
    /// A Runtime with this configuration, in the format [`APP_CONFIG_V1`].
    pub fn builder(configuration: &[u8]) -> Builder<'_> {
        Builder { format: APP_CONFIG_V1, configuration, bindings: Vec::new(), keeps: Vec::new() }
    }

    /// Asks for the shutdown, and does not wait for it. Any thread may, at any time and more than once: a handler of a
    /// signal's thread, or a callback.
    pub fn request_shutdown(&self) -> Result<(), Error> {
        let State::Runs(handle, _) = &self.state else { return self.state.end() };
        handle.ask(ffi::logos_runtime_request_shutdown).map_err(error(SHUTDOWN, true))
    }

    /// Waits until a shutdown is over that was asked for here, on another thread, or by a module through Runtime Control.
    /// It asks for none itself.
    ///
    /// `NOT_READY` at once where nothing may wait.
    pub fn wait_for_shutdown(&self) -> Result<(), Error> {
        let State::Runs(handle, _) = &self.state else { return self.state.end() };
        may_wait(SHUTDOWN).map_err(error(SHUTDOWN, false))?;
        handle.ask(ffi::logos_runtime_wait_for_shutdown).map_err(error(SHUTDOWN, true))
    }

    /// Ends the Runtime: the request, the wait, and the release of everything. Every call that is under way is answered
    /// before, or given up.
    ///
    /// `NOT_READY` at once where nothing may wait: the Runtime goes on then, and another thread can end it. After any
    /// other failure [`Error::must_exit`] is true, and nothing was freed. Asked again, it gives the same answer.
    pub fn shutdown(&mut self) -> Result<(), Error> {
        if !matches!(self.state, State::Runs(..)) {
            return self.state.end();
        }
        may_wait(SHUTDOWN).map_err(error(SHUTDOWN, false))?;
        if let State::Runs(handle, keeps) = mem::replace(&mut self.state, State::Ended) {
            if let Err(failure) = handle.end(keeps) {
                self.state = State::GivenUp(error(SHUTDOWN, true)(failure));
            }
        }
        self.state.end()
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let State::Runs(handle, keeps) = mem::replace(&mut self.state, State::Ended) else {
            return;
        };
        let end = move || {
            if let Err(failure) = handle.end(keeps) {
                eprintln!("logos-runtime: {}", error(SHUTDOWN, true)(failure));
            }
        };
        if may_wait(SHUTDOWN).is_ok() {
            return end();
        }
        // It is asked for now in any case. Without a thread nobody waits, and everything stays as it is.
        let _ = handle.ask(ffi::logos_runtime_request_shutdown);
        if let Err(e) = thread::Builder::new().name("lcn-runtime-end".into()).spawn(end) {
            eprintln!("logos-runtime: {SHUTDOWN} is not waited for: {e}");
        }
    }
}
