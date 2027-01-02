//! A call of the app's: one object, and the author chooses how to take its answer.

use super::run::{Ask, Shared, Target, Teller, UnderWay};
use super::{may_wait, not_ready};
use crate::consumer::{AsyncCall, decode_as, decode_sensitive};
use crate::failure::{ErrorCode, Failure};
use crate::lease::Payload;
use crate::panic::{self, FAILED_MESSAGE, FailState};
use crate::typed::Typed;
use crate::wipe::{Sensitive, Wipe};
use std::future::{Future, IntoFuture};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

/// The SDK's call, whose answer stays encoded for whoever takes it.
pub(super) type Submitted = AsyncCall<Payload>;
type Answer = Result<Payload, Failure>;

/// What gives a [`Submitted`] its answer's bytes.
pub(super) fn copy_of(marked: bool) -> fn(&[u8]) -> Answer {
    if marked {
        |b| Ok(Payload::new(b.to_vec(), true))
    } else {
        |b| Ok(Payload::new(b.to_vec(), false))
    }
}

/// A call that is ready to be made, from a method of a binding's type. Take its answer in one of three ways:
///
/// - [`wait`](Call::wait) blocks this thread.
/// - `.await` works on any executor, which is told of the answer on the thread of the bridge's callbacks. Dropping the
///   future gives the call up.
/// - [`start`](Call::start) returns at once, and a callback gets the answer.
///
/// None of them holds up another call, a subscription or a renewal. While the binding's route is renewed or opened the
/// call waits for that in the background. At most 1,024 calls may be under way in one bridge: the next one answers
/// `NOT_READY`, as every call does while the bridge's module does not run.
///
/// The bridge erases its copies of a marked request or response, however the call ends. The request's value is the app's.
///
/// A call that was given up may have reached the provider all the same. One that is under way when the module stops has
/// its answer before the stop is over: `CANCELLED`, for the bridge gives it up, or `TRANSPORT_ERROR`, if the Runtime has
/// ended its route first.
#[must_use = "a call is made once it is awaited, waited for or started"]
pub struct Call<R> {
    shared: Arc<Shared>,
    target: Target,
    ask: Result<Ask, Failure>,
    decode: fn(&[u8]) -> Result<R, Failure>,
}

impl<R> std::fmt::Debug for Call<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let method = self.ask.as_ref().map(|a| a.method);
        f.debug_struct("Call").field("method", &method).finish_non_exhaustive()
    }
}

impl<R: Typed + 'static> Call<R> {
    pub(super) fn new<Req: Typed>(
        shared: &Arc<Shared>,
        target: Target,
        method: &'static str,
        request: &Req,
        marked: bool,
    ) -> Self {
        let ask = Payload::of(request, marked);
        let ask = ask.map(|params| Ask { method, params, timeout_ms: None, marked: false });
        Call { shared: Arc::clone(shared), target, ask, decode: decode_as::<R>(false) }
    }
}

impl<R: Typed + Wipe + 'static> Call<Sensitive<R>> {
    pub(super) fn new_sensitive<Req: Typed>(
        shared: &Arc<Shared>,
        target: Target,
        method: &'static str,
        request: &Req,
        marked: bool,
    ) -> Self {
        let ask = Payload::of(request, marked);
        let ask = ask.map(|params| Ask { method, params, timeout_ms: None, marked: true });
        Call { shared: Arc::clone(shared), target, ask, decode: decode_sensitive::<R> }
    }
}

impl<R: 'static> Call<R> {
    /// The call's deadline at the Runtime, from when it is sent: `TIMEOUT` after it. The route that it is sent on lives
    /// at least that long, or is renewed first. So one that is longer than a route's validity can never be met, and the
    /// call is not sent: `NOT_READY`. Without one the Runtime decides.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        if let Ok(ask) = &mut self.ask {
            // Not less than was asked for.
            let ms = timeout.as_nanos().div_ceil(1_000_000);
            ask.timeout_ms = Some(u64::try_from(ms).unwrap_or(u64::MAX));
        }
        self
    }

    /// Makes the call and waits for its answer. `NOT_READY` at once where nothing may wait
    /// ([`may_wait`](super::may_wait)).
    pub fn wait(self) -> Result<R, Failure> {
        may_wait("a call's wait")?;
        let Call { shared, target, ask, decode } = self;
        let (to, answer) = sync_channel(1);
        let reply = Reply::new(&shared, To::Waiter(to));
        make(&shared, target, ask, reply, &Arc::default());
        let none = |_| Err(Failure::module("a call without an answer"));
        answer.recv().unwrap_or_else(none).and_then(|a| decode(&a.bytes))
    }

    /// Makes the call and returns at once. `on_answer` gets the answer, or why there is none, on the thread of the
    /// bridge's callbacks: once, unless the [`Pending`] is dropped first. So keep that.
    ///
    /// The callback may use the bridge, but nothing may wait in it: hand the answer on to where it is used. A panic in it
    /// fails the bridge's module, as one in any module's handler does.
    pub fn start(self, on_answer: impl FnOnce(Result<R, Failure>) + Send + 'static) -> Pending {
        let Call { shared, target, ask, decode } = self;
        let ticket = Arc::new(Ticket::default());
        let to = Arc::clone(&ticket);
        let run = move |answer: Answer, fail: Option<Arc<FailState>>| {
            if to.over.swap(true, Ordering::SeqCst) {
                return panic::drop_quietly((on_answer, answer));
            }
            let run = || on_answer(answer.and_then(|a| decode(&a.bytes)));
            match fail {
                // A failed instance answers what it owes as well.
                Some(fail) => {
                    if panic::catch(run).is_err() {
                        let _ = fail.fail(panic::panic_message("an answer's callback"));
                    }
                }
                None => drop(panic::catch(run)),
            }
        };
        let reply = Reply::new(&shared, To::Callback(Box::new(run)));
        make(&shared, target, ask, reply, &ticket);
        Pending(Some(ticket))
    }
}

fn make(
    shared: &Shared,
    target: Target,
    ask: Result<Ask, Failure>,
    mut reply: Reply,
    ticket: &Arc<Ticket>,
) {
    match ask {
        Ok(ask) => shared.call(target, ask, reply, Arc::clone(ticket)),
        Err(f) => reply.give(Err(f)),
    }
}

impl<R: 'static> IntoFuture for Call<R> {
    type Output = Result<R, Failure>;
    type IntoFuture = CallFuture<R>;

    fn into_future(self) -> CallFuture<R> {
        CallFuture(Stage::New(self))
    }
}

/// The future of a [`Call`]. The call is made when it is first polled, and given up when it is dropped.
#[must_use = "a future does nothing until it is polled"]
#[derive(Debug)]
pub struct CallFuture<R>(Stage<R>);

enum Stage<R> {
    New(Call<R>),
    UnderWay { answer: Arc<Mutex<Awaited>>, ticket: Arc<Ticket>, decode: Decode<R> },
    Over,
}

type Decode<R> = fn(&[u8]) -> Result<R, Failure>;

impl<R> std::fmt::Debug for Stage<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Stage::New(_) => "New",
            Stage::UnderWay { .. } => "UnderWay",
            Stage::Over => "Over",
        })
    }
}

impl<R> Unpin for CallFuture<R> {}

impl<R: 'static> Future for CallFuture<R> {
    type Output = Result<R, Failure>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if matches!(self.0, Stage::New(_)) {
            let Stage::New(call) = std::mem::replace(&mut self.0, Stage::Over) else {
                unreachable!("it was matched")
            };
            let Call { shared, target, ask, decode } = call;
            let (answer, ticket) = (Arc::default(), Arc::default());
            let reply = Reply::new(&shared, To::Future(Arc::clone(&answer)));
            make(&shared, target, ask, reply, &ticket);
            self.0 = Stage::UnderWay { answer, ticket, decode };
        }
        let Stage::UnderWay { answer, decode, .. } = &self.0 else {
            return Poll::Ready(Err(Failure::module("a call was polled after its answer")));
        };
        // The executor's code: cloned and dropped outside the lock.
        let waker = cx.waker().clone();
        let (given, old) = {
            let mut g = lock(answer);
            match g.answer.take() {
                Some(given) => (Some(given), None),
                None => (None, g.waker.replace(waker)),
            }
        };
        drop(old);
        let Some(given) = given else { return Poll::Pending };
        let decoded = given.and_then(|a| decode(&a.bytes));
        self.0 = Stage::Over;
        Poll::Ready(decoded)
    }
}

impl<R> Drop for CallFuture<R> {
    fn drop(&mut self) {
        if let Stage::UnderWay { answer, ticket, .. } = &self.0 {
            // The executor's waker ends here too, and not on the module's thread. It is out before that thread hears of this,
            // or it would be woken for a future that is gone.
            let left = std::mem::take(&mut *lock(answer));
            ticket.give_up();
            drop(left);
        }
    }
}

/// A call that was [started](Call::start). Dropping it gives the call up and waits for nothing: then the callback does not
/// begin any more, but for one that runs, or is about to run, at that moment on its own thread.
///
/// So a callback uses nothing that the app frees together with this value: it holds what it uses, or holds it weakly.
#[must_use = "dropping it gives the call up; `detach` lets it go on"]
#[derive(Debug)]
pub struct Pending(Option<Arc<Ticket>>);

impl Pending {
    /// Lets the call go on to its answer.
    pub fn detach(mut self) {
        self.0 = None;
    }

    /// Whether the callback has still to run.
    pub fn is_pending(&self) -> bool {
        self.0.as_ref().is_some_and(|t| !t.is_over())
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.0.take().into_iter().for_each(|t| t.give_up());
    }
}

// On the module's thread ---------------------------------------------------------------------------

/// What the app's end of a call and the module's thread share.
#[derive(Debug, Default)]
pub(super) struct Ticket {
    /// Its callback has begun, or the app gave it up.
    over: AtomicBool,
    /// The module's task.
    waker: Mutex<Option<Waker>>,
}

impl Ticket {
    pub(super) fn is_over(&self) -> bool {
        self.over.load(Ordering::SeqCst)
    }

    fn give_up(&self) {
        self.over.store(true, Ordering::SeqCst);
        // The task of the module's executor: this queues it.
        let waker = lock(&self.waker).take();
        waker.into_iter().for_each(Waker::wake);
        #[cfg(test)]
        std::thread::sleep(SLOWLY.get());
    }
}

#[cfg(test)]
thread_local! {
    /// How long this thread stands still once it has given a call up: long enough for the module's thread to come to it.
    pub(super) static SLOWLY: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
}

#[derive(Default)]
struct Awaited {
    answer: Option<Answer>,
    waker: Option<Waker>,
}

enum To {
    /// A thread of the app's that waits. It needs nobody else's thread for that.
    Waiter(SyncSender<Answer>),
    Future(Arc<Mutex<Awaited>>),
    Callback(Box<dyn FnOnce(Answer, Option<Arc<FailState>>) + Send>),
}

/// Where a call's answer goes, once. One that is dropped without an answer was under way when the module stopped.
///
/// The app's callback and its executor's waker are the app's code. They run on the thread of the callbacks, and end there
/// too, whether they ran or not: never on the module's thread, and never under a lock.
pub(super) struct Reply {
    teller: Teller,
    fail: Option<Arc<FailState>>,
    to: Option<To>,
}

impl Reply {
    fn new(shared: &Shared, to: To) -> Self {
        Reply { teller: shared.teller(), fail: None, to: Some(to) }
    }

    /// It is a call of this instance's.
    pub(super) fn of(&mut self, fail: &Arc<FailState>) {
        self.fail = Some(Arc::clone(fail));
    }

    pub(super) fn give(&mut self, answer: Answer) {
        let fail = self.fail.take();
        match self.to.take() {
            None => {}
            // It has room for one, and there is one.
            Some(To::Waiter(to)) => drop(to.try_send(answer)),
            Some(To::Callback(run)) => self.teller.push(Box::new(move || run(answer, fail))),
            Some(To::Future(to)) => {
                let waker = {
                    let mut g = lock(&to);
                    g.answer = Some(answer);
                    g.waker.take()
                };
                let Some(waker) = waker else { return };
                self.teller.push(Box::new(move || match fail {
                    Some(fail) => fail.wake(waker),
                    None => waker.wake(),
                }));
            }
        }
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        if self.to.is_some() {
            let failed = self.fail.as_ref().is_some_and(|f| f.is_failed());
            self.give(Err(if failed {
                Failure::module(FAILED_MESSAGE)
            } else {
                Failure::new(ErrorCode::Cancelled, "the bridge's module has stopped")
            }));
        }
    }
}

/// The module's task of one call. Its parts end in this order: the Runtime is asked for nothing more, the app has its
/// answer, and the next call may come.
struct Running {
    call: Option<Submitted>,
    ticket: Arc<Ticket>,
    reply: Reply,
    _one: UnderWay,
}

pub(super) fn running(
    call: Submitted,
    ticket: Arc<Ticket>,
    reply: Reply,
    one: UnderWay,
) -> impl Future<Output = ()> {
    Running { call: Some(call), ticket, reply, _one: one }
}

/// What the app keeps of the call keeps nothing of the module.
impl Drop for Running {
    fn drop(&mut self) {
        let waker = lock(&self.ticket.waker).take();
        drop(waker);
    }
}

impl Future for Running {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let old = lock(&self.ticket.waker).replace(cx.waker().clone());
        drop(old);
        let answer = if self.ticket.is_over() {
            Err(not_ready("the call was given up"))
        } else {
            let Some(call) = &mut self.call else { return Poll::Ready(()) };
            std::task::ready!(Pin::new(call).poll(cx))
        };
        // Given up, this cancels it. It waits for nothing on this thread.
        self.call = None;
        self.reply.give(answer);
        Poll::Ready(())
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
