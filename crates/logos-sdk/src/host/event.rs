//! A subscription of the app's, and the thread of a binding that subscribes and unsubscribes, which may wait.

use super::run::{LONGEST_WAIT, Shared};
use super::{may_wait, not_ready};
use crate::failure::{ErrorCode, Failure};
use crate::lease::{LeaseSubscription, RouteLease};
use crate::panic;
use crate::provider::Event;
use crate::threads;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

type OnEnd = Box<dyn FnOnce(ErrorCode) + Send>;

/// A subscription, from a method of a binding's type. Dropping it ends it and waits for nothing: then no handler and no
/// `on_end` begins any more, but for one that runs, or is about to run, at that moment on its own thread. So a handler
/// uses nothing that the app frees together with this value: it holds what it uses, or holds it weakly.
///
/// - It is there before the Runtime was asked. `on_end` gets the code of a refused subscribe, as it does when the
///   subscription ends later by itself: once at most. Do not subscribe again in it at once: a refusal may last, and
///   would come back as fast as it is asked for.
/// - The handlers run one at a time on a thread of the subscription's own, and may use the bridge. Nothing may wait in
///   them. A panic in one fails the bridge's module, as one in any module's handler does.
/// - It stays across the renewals of its route. [`BindingState::Ready`](super::BindingState::Ready) tells when events may
///   have been lost.
/// - When the bridge's module stops it ends without `on_end`: the next run has a new count.
#[must_use = "dropping it ends the subscription; `detach` lets it go on"]
pub struct Subscription(Option<Arc<Part>>);

impl std::fmt::Debug for Subscription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let stage = self.0.as_ref().map(|p| *p.lock());
        f.debug_struct("Subscription").field("stage", &stage).finish()
    }
}

impl Subscription {
    /// Waits until the Runtime has taken the subscription: what is published after that comes. The failure is the one
    /// that `on_end` gets too. `NOT_READY` at once where nothing may wait ([`may_wait`](super::may_wait)).
    pub fn wait_made(&self, timeout: Duration) -> Result<(), Failure> {
        may_wait("wait_made")?;
        let Some(part) = &self.0 else { return Ok(()) };
        let asked = |stage: &mut Stage| *stage == Stage::Asked;
        let limit = timeout.min(LONGEST_WAIT);
        let g = part.changed.wait_timeout_while(part.lock(), limit, asked);
        match *g.unwrap_or_else(|p| p.into_inner()).0 {
            Stage::Made => Ok(()),
            Stage::Asked => Err(not_ready("the Runtime has not taken the subscription yet")),
            Stage::Over(None) => Err(not_ready("the bridge's module has stopped")),
            Stage::Over(Some(code)) => Err(Failure::new(code, "the subscription has ended")),
        }
    }

    /// Whether it has ended by itself, or with the bridge's module.
    pub fn is_over(&self) -> bool {
        self.0.as_ref().is_some_and(|p| p.is_over())
    }

    /// Lets it go on until it ends by itself or the bridge's module stops.
    pub fn detach(mut self) {
        self.0 = None;
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let Some(part) = self.0.take() else { return };
        part.left.store(true, Ordering::SeqCst);
        part.end(None);
        part.queue.upgrade().into_iter().for_each(|q| q.sweep());
    }
}

/// Where a subscription is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Asked,
    Made,
    /// By itself, with what `on_end` hears. Without a code: by the app, or with the module.
    Over(Option<ErrorCode>),
}

/// What the app's object, the handlers and the binding's thread share.
struct Part {
    stage: Mutex<Stage>,
    changed: Condvar,
    /// The app's object is gone.
    left: AtomicBool,
    queue: Weak<Queue>,
}

impl Part {
    fn lock(&self) -> MutexGuard<'_, Stage> {
        self.stage.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn is_over(&self) -> bool {
        matches!(*self.lock(), Stage::Over(_))
    }

    /// Whether this ended it.
    fn end(&self, code: Option<ErrorCode>) -> bool {
        let mut g = self.lock();
        let ends = !matches!(*g, Stage::Over(_));
        if ends {
            *g = Stage::Over(code);
        }
        drop(g);
        self.changed.notify_all();
        ends
    }

    fn made(&self) {
        let mut g = self.lock();
        if *g == Stage::Asked {
            *g = Stage::Made;
        }
        drop(g);
        self.changed.notify_all();
    }
}

/// The app's `on_end`, which runs once at most and never after the app's own end.
struct Ending {
    part: Arc<Part>,
    on_end: Mutex<Option<OnEnd>>,
}

impl Ending {
    /// Ends the subscription, and gives what is to run then, if anything is.
    fn end(&self, code: ErrorCode) -> Option<impl FnOnce() + Send + use<>> {
        if !self.part.end(Some(code)) {
            return None;
        }
        // The Runtime has nothing of it any more, and the binding's thread can let go of it.
        self.part.queue.upgrade().into_iter().for_each(|q| q.sweep());
        let on_end = self.on_end.lock().unwrap_or_else(|p| p.into_inner()).take()?;
        let part = Arc::clone(&self.part);
        Some(move || {
            if !part.left.load(Ordering::SeqCst) {
                on_end(code);
            }
        })
    }
}

/// It waits for nothing. A refusal comes to `on_end`.
pub(super) fn subscribe<E: Event + 'static>(
    shared: &Arc<Shared>,
    binding: usize,
    on_event: impl FnMut(E) + Send + 'static,
    on_end: OnEnd,
) -> Subscription {
    let run = shared.run();
    let subscriber = run.as_ref().map(|run| run.subscriber(binding));
    let queue = match &subscriber {
        Ok(Some((s, _))) => Arc::downgrade(&s.queue),
        _ => Weak::new(),
    };
    let part = Arc::new(Part {
        stage: Mutex::new(Stage::Asked),
        changed: Condvar::new(),
        left: AtomicBool::new(false),
        queue,
    });
    let ending = Arc::new(Ending { part: Arc::clone(&part), on_end: Mutex::new(Some(on_end)) });
    let fail = run.as_ref().ok().map(|run| Arc::clone(&run.fail));
    let refused: Refused = {
        let (shared, ending) = (Arc::downgrade(shared), Arc::clone(&ending));
        Box::new(move |code| {
            let (Some(shared), Some(tell)) = (shared.upgrade(), ending.end(code)) else { return };
            shared.tell(move || match fail {
                Some(fail) => fail.guard_callback("a subscription's end", tell),
                None => tell(),
            });
        })
    };
    let (subscriber, lease) = match subscriber {
        Ok(Some(found)) => found,
        Ok(None) => {
            refused(ErrorCode::Module);
            return Subscription(Some(part));
        }
        Err(f) => {
            refused(f.code());
            return Subscription(Some(part));
        }
    };
    let over = Arc::clone(&part);
    let on_event = Mutex::new(on_event);
    let handler = move |event: E| {
        if !over.is_over() {
            (on_event.lock().unwrap_or_else(|p| p.into_inner()))(event);
        }
    };
    let ended: crate::consumer::SubscriptionEndCallback = Box::new(move |code| {
        ending.end(code).into_iter().for_each(|tell| tell());
    });
    let make = move |lease: &RouteLease| lease.subscribe::<E>(handler, Some(ended));
    subscriber.ask(lease, Make { part: Arc::clone(&part), make: Box::new(make), refused });
    Subscription(Some(part))
}

// A binding's thread -------------------------------------------------------------------------------

type Refused = Box<dyn FnOnce(ErrorCode) + Send>;
type Subscribe = Box<dyn FnOnce(&RouteLease) -> Result<LeaseSubscription, Failure> + Send>;

struct Make {
    part: Arc<Part>,
    make: Subscribe,
    refused: Refused,
}

/// The thread that subscribes and unsubscribes for one binding in one run of the module, from its first subscription on.
/// The Runtime's `subscribe` can wait for a provider on another Runtime until that one is given up: here it holds up the
/// binding's other subscriptions, and nothing else.
#[derive(Default)]
pub(super) struct Subscriber {
    queue: Arc<Queue>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

/// The pauses between the tries to end what the Runtime has not ended yet: each is twice the one before, up to the last.
const FIRST_PAUSE: Duration = Duration::from_millis(50);
const LAST_PAUSE: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Queue {
    asked: Mutex<Asked>,
    changed: Condvar,
}

#[derive(Default)]
struct Asked {
    makes: VecDeque<Make>,
    /// A subscription has ended.
    sweep: bool,
    begun: bool,
    closed: bool,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn sweep(&self) {
        self.lock().sweep = true;
        self.changed.notify_all();
    }

    fn work(&self, lease: &RouteLease) {
        panic::guard_thread();
        let mut live: Vec<(Arc<Part>, LeaseSubscription)> = Vec::new();
        // The pause that runs, and its end, while `live` has one that is over and was refused its end.
        let mut again: Option<(Duration, Instant)> = None;
        let mut g = self.lock();
        while !g.closed {
            let due = again.is_some_and(|(_, at)| Instant::now() >= at);
            if std::mem::take(&mut g.sweep) || due {
                drop(g);
                // It waits for a handler that runs, and the app is not held up by that. What is refused goes on at the
                // Runtime, and nobody else asks again. The lease does so when its route gets a new handle at that moment.
                let mut refused = false;
                live.retain(|(part, sub)| {
                    if !part.is_over() {
                        return true;
                    }
                    let stays = sub.unsubscribe().is_err();
                    refused |= stays;
                    stays
                });
                again = refused.then(|| {
                    let pause = again.map_or(FIRST_PAUSE, |(pause, _)| LAST_PAUSE.min(2 * pause));
                    (pause, Instant::now() + pause)
                });
                g = self.lock();
            } else if let Some(Make { part, make, refused }) = g.makes.pop_front() {
                drop(g);
                if !part.is_over() {
                    match panic::catch(|| make(lease)) {
                        Ok(Ok(sub)) => {
                            part.made();
                            live.push((part, sub));
                        }
                        // The stop's refusal is no news of the subscription.
                        _ if self.lock().closed => {
                            part.end(None);
                        }
                        Ok(Err(f)) => refused(f.code()),
                        Err(panic::Panicked) => refused(ErrorCode::Module),
                    }
                }
                g = self.lock();
            } else if let Some((_, at)) = again {
                let left = at.saturating_duration_since(Instant::now());
                g = self.changed.wait_timeout(g, left).unwrap_or_else(|p| p.into_inner()).0;
            } else {
                g = self.changed.wait(g).unwrap_or_else(|p| p.into_inner());
            }
        }
        let asked = std::mem::take(&mut g.makes);
        drop(g);
        // The close of the run's routes ends those that were made.
        let parts = live.iter().map(|(p, _)| p).chain(asked.iter().map(|m| &m.part));
        for part in parts {
            part.end(None);
        }
    }
}

impl Subscriber {
    fn ask(&self, lease: &RouteLease, make: Make) {
        let mut g = self.queue.lock();
        let refused = if g.closed {
            Some(ErrorCode::NotReady)
        } else if g.begun {
            None
        } else {
            let (queue, lease) = (Arc::clone(&self.queue), lease.clone());
            match threads::start("lcn-subscribe".into(), move || queue.work(&lease)) {
                Ok(t) => {
                    *self.thread.lock().unwrap_or_else(|p| p.into_inner()) = Some(t);
                    g.begun = true;
                    None
                }
                Err(f) => Some(f.code()),
            }
        };
        if let Some(code) = refused {
            drop(g);
            return (make.refused)(code);
        }
        g.makes.push_back(make);
        drop(g);
        self.queue.changed.notify_all();
    }

    /// Begins nothing any more.
    pub(super) fn close(&self) {
        self.queue.lock().closed = true;
        self.queue.changed.notify_all();
    }

    /// Waits for the thread, after [`close`](Self::close).
    pub(super) fn join(&self) {
        let thread = self.thread.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(t) = thread {
            let _ = t.join();
        }
    }
}
