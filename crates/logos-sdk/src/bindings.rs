//! What an instance has of its Runtime until `_MODULE_destroy` returns [SPEC INTERFACE l.1956-1962, l.2005]:
//! the uses in progress of its bindings, its route sets, and the threads of its route leases.
//!
//! A detached lane's job outlives the instance, and it may hold a route set. Destroy waits for the uses in
//! progress, lets no other begin, and closes the sets that are still open.

use crate::consumer::{RemoteBindingCore, SetCore};
use crate::failure::{Failure, RefusedHere};
use crate::panic;
use crate::report::ReleaseSet;
use crate::service::{InOperation, ServiceThread};
use crate::threads;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::{JoinHandle, ThreadId};
use std::time::{Duration, Instant};

/// One instance's, part of its [`FailState`](crate::panic::FailState), which every part of it has.
///
/// A use is one call into the Runtime: on the Runtime Control binding or a route, with its answer's release,
/// of the publish callback or the invocation access, or on an invocation. The wait for a prepared call's
/// outcome is none. It ends when destroy releases the call.
#[derive(Default)]
pub(crate) struct Bindings {
    state: Mutex<State>,
    /// A use is over.
    over: Condvar,
    /// The leases' Runtime Control calls, which outlive their set's close: an open that was asked for names a route
    /// that has to be closed [ROUTE-LEASE R8].
    lease_calls: OnceLock<Arc<ReleaseSet>>,
    /// The module's own destroy has run.
    module_gone: AtomicBool,
}

#[derive(Default)]
struct State {
    /// No use begins any more.
    ended: bool,
    /// The threads of the uses in progress, one entry for each.
    uses: Vec<ThreadId>,
    /// The route sets whose close is not all done.
    sets: Vec<Arc<SetCore>>,
    /// The acquired remote Runtime Control bindings whose release is not yet done
    /// [SPEC INTERFACE §5.2, IFC-0503/0504].
    remotes: Vec<Arc<RemoteBindingCore>>,
    /// Threads that work for a lease or a remote binding's release [ROUTE-LEASE R8].
    helpers: Vec<JoinHandle<()>>,
    #[cfg(test)]
    waits: bool,
}

fn ending() -> Failure {
    Failure::refused_here(RefusedHere::Other, "module instance is being destroyed")
}

/// One use, over when dropped. It is not `Send`, for it must be dropped on the thread that began it, whose entry
/// it takes out.
pub(crate) struct BindingUse<'a>(&'a Bindings, InOperation);

impl Drop for BindingUse<'_> {
    fn drop(&mut self) {
        let me = std::thread::current().id();
        let mut g = self.0.lock();
        if let Some(i) = g.uses.iter().position(|thread| *thread == me) {
            g.uses.swap_remove(i);
        }
        self.0.over.notify_all();
    }
}

impl Bindings {
    pub(crate) const fn new() -> Self {
        Bindings {
            state: Mutex::new(State {
                ended: false,
                uses: Vec::new(),
                sets: Vec::new(),
                remotes: Vec::new(),
                helpers: Vec::new(),
                #[cfg(test)]
                waits: false,
            }),
            over: Condvar::new(),
            lease_calls: OnceLock::new(),
            module_gone: AtomicBool::new(false),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Begins a use. Refused once destroy has ended them.
    pub(crate) fn begin_use(&self) -> Result<BindingUse<'_>, Failure> {
        let mut g = self.lock();
        if g.ended {
            return Err(ending());
        }
        g.uses.push(std::thread::current().id());
        Ok(BindingUse(self, InOperation::enter()))
    }

    /// Whether this thread is inside a use, whose end destroy or a close may be waiting for.
    pub(crate) fn in_use(&self) -> bool {
        self.lock().uses.contains(&std::thread::current().id())
    }

    pub(crate) fn lease_calls(&self) -> &Arc<ReleaseSet> {
        self.lease_calls.get_or_init(Arc::default)
    }

    /// Runs `body` on a thread of its own, which destroy waits for [ROUTE-LEASE R8]. Refused once destroy has ended
    /// the uses: what is left then, it does itself.
    pub(crate) fn start_helper(
        &self,
        name: &str,
        body: impl FnOnce() + Send + 'static,
    ) -> Result<(), Failure> {
        let ended = {
            let mut g = self.lock();
            if g.ended {
                return Err(ending());
            }
            let helper = threads::start(name.to_owned(), move || {
                panic::guard_thread();
                let _ = panic::catch(body);
            })?;
            let (ended, mut running): (Vec<_>, Vec<_>) =
                g.helpers.drain(..).partition(JoinHandle::is_finished);
            running.push(helper);
            g.helpers = running;
            ended
        };
        for h in ended {
            let _ = h.join();
        }
        Ok(())
    }

    /// Waits for the releases of remote bindings that run now, for at most `limit`.
    pub(crate) fn wait_for_releases(&self, limit: Duration) {
        let until = Instant::now() + limit;
        let remotes = self.lock().remotes.clone();
        remotes.iter().for_each(|r| r.wait_release(until));
    }

    /// Adds a new route set, for destroy to close.
    pub(crate) fn add_set(&self, set: Arc<SetCore>) {
        self.lock().sets.push(set);
    }

    /// Takes out a set whose close is all done.
    pub(crate) fn remove_set(&self, set: &SetCore) {
        let removed = {
            let mut g = self.lock();
            let i = g.sets.iter().position(|s| std::ptr::eq(&raw const **s, set));
            i.map(|i| g.sets.swap_remove(i))
        };
        drop(removed);
    }

    /// Registers an acquired remote Runtime Control binding for destroy to release
    /// [SPEC INTERFACE §5.2, IFC-0503/0504]. Returns `false` if destroy has already ended
    /// bindings.
    pub(crate) fn add_remote(&self, remote: Arc<RemoteBindingCore>) -> bool {
        let mut g = self.lock();
        if g.ended {
            return false;
        }
        g.remotes.push(remote);
        true
    }

    /// Removes a remote Runtime Control binding once its release has begun outside `end`.
    pub(crate) fn remove_remote(&self, remote: &RemoteBindingCore) {
        let removed = {
            let mut g = self.lock();
            let i = g.remotes.iter().position(|r| std::ptr::eq(&raw const **r, remote));
            i.map(|i| g.remotes.swap_remove(i))
        };
        drop(removed);
    }

    /// [ROUTE-LEASE R11, R12] Destroy's, right after the author's part, on a confined module's thread if there is one,
    /// where callbacks may be queued behind it. No callback of a lease begins any more, and a remote binding's release
    /// that is unfinished calls none, also one that a thread is at.
    pub(crate) fn after_destroy(&self) {
        // First: a release marks itself before it reads this, so one of the two sees the other.
        self.module_gone.store(true, Ordering::SeqCst);
        let remotes = self.lock().remotes.clone();
        remotes.iter().for_each(|remote| remote.be_silent_if_begun());
    }

    /// Whether the module's own destroy has run.
    pub(crate) fn module_gone(&self) -> bool {
        self.module_gone.load(Ordering::SeqCst)
    }

    /// Destroy's last step, after the author's `destroy`: runs what is left for the service thread, ends the leases,
    /// with their routes closed, and releases the remote Runtime Control bindings while the uses may still begin.
    /// Then it ends the uses, waits for the leases' threads, closes every route set, and releases the instance's own
    /// prepared calls. It waits for the uses on other threads, never for this thread's own.
    pub(crate) fn end(&self, service: &ServiceThread, releases: &ReleaseSet) {
        self.after_destroy();
        service.shutdown_and_join();
        let (sets, remotes) = {
            let g = self.lock();
            (g.sets.clone(), g.remotes.clone())
        };
        remotes.iter().for_each(|remote| remote.release_on_end());
        sets.iter().for_each(|set| set.end_leases());
        drop((sets, remotes));
        let me = std::thread::current().id();
        {
            let mut g = self.lock();
            g.ended = true;
            while g.uses.iter().any(|thread| *thread != me) {
                #[cfg(test)]
                {
                    g.waits = true;
                }
                g = self.over.wait(g).unwrap_or_else(|p| p.into_inner());
            }
        }
        if let Some(calls) = self.lease_calls.get() {
            calls.sweep();
        }
        let helpers = std::mem::take(&mut self.lock().helpers);
        for h in helpers {
            let _ = h.join();
        }
        // What came meanwhile.
        let (sets, remotes) = {
            let mut g = self.lock();
            (std::mem::take(&mut g.sets), std::mem::take(&mut g.remotes))
        };
        for set in sets {
            set.close();
            set.drop_leases();
        }
        for remote in remotes {
            remote.release_on_end();
        }
        releases.sweep();
    }

    /// Whether `end` had to wait for a use.
    #[cfg(test)]
    pub(crate) fn waits(&self) -> bool {
        self.lock().waits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::ErrorCode;
    use crate::tests::leak;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    /// A use stays on its thread. This does not compile when a use is `Send`: then both impls fit.
    #[test]
    fn a_use_is_not_send() {
        trait OneFits<T> {
            fn fits() {}
        }
        struct IfSend;
        impl<T: ?Sized> OneFits<()> for T {}
        impl<T: ?Sized + Send> OneFits<IfSend> for T {}
        <BindingUse<'static> as OneFits<_>>::fits();
    }

    /// [SPEC INTERFACE l.1956-1961] Destroy waits for the uses in progress, its own thread's excepted, and no
    /// other begins.
    #[test]
    fn the_end_waits_for_the_uses_on_other_threads() {
        const HUNG: Duration = Duration::from_secs(10);
        let bindings: &'static Bindings = leak(Bindings::default());
        let other = bindings.begin_use().unwrap();
        let (tx, ended) = mpsc::channel();
        std::thread::spawn(move || {
            let _own = bindings.begin_use().unwrap();
            assert!(bindings.in_use());
            bindings.end(&ServiceThread::new("probe"), &ReleaseSet::new());
            tx.send(()).unwrap();
        });
        let until = Instant::now() + HUNG;
        while !bindings.waits() {
            assert!(ended.try_recv().is_err() && Instant::now() < until, "it does not wait");
            std::thread::yield_now();
        }
        let refused = bindings.begin_use().map(drop).unwrap_err();
        assert_eq!(refused.code(), ErrorCode::NotReady);
        assert!(bindings.in_use() && ended.try_recv().is_err());
        drop(other);
        assert!(!bindings.in_use());
        assert_eq!(ended.recv_timeout(HUNG), Ok(()), "it waits for its own thread's");
    }
}
