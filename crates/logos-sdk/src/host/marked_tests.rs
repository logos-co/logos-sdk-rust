//! [SPEC INTERFACE §1.4.1] What is marked is erased however a call ends. The allocator of the library's tests looks for it
//! in every block that is freed.

use super::*;
use crate::lease::MARKED;
use crate::runtime_control::logos::runtime_control::RouteState;
use crate::typed::to_cbor;
use std::alloc::{GlobalAlloc, Layout, System};

const SECRET: &str = "\u{b6}the marked payload\u{b6}";

/// Whether freed blocks are looked at, and how many had [`SECRET`] in them.
static LOOKS: AtomicBool = AtomicBool::new(false);
static UNWIPED: AtomicUsize = AtomicUsize::new(0);

struct Reading;

// SAFETY: every block is the system allocator's, with its layout. `realloc` is the default one, which frees the old block
// through `dealloc`.
unsafe impl GlobalAlloc for Reading {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        let secret = SECRET.as_bytes();
        if LOOKS.load(SeqCst) {
            // The block's bytes, read as the raw memory they are.
            let held = (0..(layout.size() + 1).saturating_sub(secret.len())).any(|at| {
                // SAFETY: `at + i` is inside the block.
                (0..secret.len()).all(|i| unsafe { p.add(at + i).read_volatile() } == secret[i])
            });
            UNWIPED.fetch_add(usize::from(held), SeqCst);
        }
        // SAFETY: as the caller's.
        unsafe { System.dealloc(p, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Reading = Reading;

type Secret = Sensitive<CloseRouteResponse>;

fn secret() -> RouteId {
    RouteId(BoundedText::new(SECRET).unwrap())
}

/// A call whose request and response are marked. The app erases its own value.
fn marked(of: &Bound) -> Call<Secret> {
    let mut request = CloseRouteRequest { reason: None, route: secret() };
    let call = of.call_sensitive("meter.read", &request, true);
    request.wipe();
    call
}

fn answer(c: &MockCall) {
    c.finish_with(|| {
        let mut r = CloseRouteResponse { route: secret(), state: RouteState::Closed };
        let mut b = to_cbor(&r);
        // Of exactly its length: the stand-in hands this block to the SDK.
        let exact = b.clone();
        r.wipe();
        b.wipe();
        Ok(exact)
    });
}

/// Whether the answer has the secret. It goes here.
fn has(r: &Result<Secret, Failure>) -> bool {
    r.as_ref().is_ok_and(|r| r.expose().route.0.as_str() == SECRET)
}

/// How a call ends. In each one the request, the response or both are somewhere else at that moment.
const WAYS: &[&str] = &[
    // An answer that is taken.
    "started",
    "waited",
    "awaited",
    "tried again",
    // None.
    "never made",
    "never polled",
    "the module does not run",
    "the bridge is gone",
    "one too many",
    "refused by the runtime",
    "timed out",
    // Given up.
    "given up before it was sent",
    "given up before its route",
    "given up under way",
    "given up with its answer",
    "future dropped before it was sent",
    "future dropped under way",
    "future dropped with its answer",
    // An answer that is not one, and a callback that does not end.
    "another type",
    "a panic in the callback",
    // The stop.
    "stopped before it was sent",
    "stopped before its route",
    "stopped under way",
    "stopped with its answer",
    "future stopped with its answer",
];

#[test]
#[cfg_attr(miri, ignore = "it reads freed blocks as they are")]
fn what_is_marked_is_erased_on_every_way_out() {
    LOOKS.store(true, SeqCst);
    // It sees one that is not erased.
    drop(SECRET.to_owned());
    assert_eq!(UNWIPED.swap(0, SeqCst), 1);
    for way in WAYS {
        let mut app = app!(Calls).runs();
        end(way, &mut app);
        // Now, and not with the bridge.
        until(way, || MARKED.load(SeqCst) == 0);
        drop(app);
        assert_eq!(UNWIPED.swap(0, SeqCst), 0, "{way}: a copy was freed as it was");
    }
    LOOKS.store(false, SeqCst);
}

fn end<const LINE: usize>(way: &str, app: &mut App<Calls, LINE>) {
    let (m, on, heard) = (app.m, app.b().0.bound(0), Seen::new());
    let start = || {
        let to = heard.clone();
        marked(&on).start(move |r| to.push(has(&r)))
    };
    let refused = |code| {
        let call = marked(&on);
        let r = got(&on_a_thread(move || call.wait()));
        assert_eq!(r.unwrap_err().code(), code, "{way}");
    };
    let poll = |f: &mut CallFuture<Secret>| {
        let polled = Pin::new(f).poll(&mut Context::from_waker(Waker::noop()));
        assert!(polled.is_pending(), "{way}");
    };
    // The module's thread, or the one of the callbacks, stands still until the gate is opened.
    let module_stands = || {
        let gate = Gate::default();
        let held = gate.clone();
        app.shared().on_module(move || held.hold());
        gate.reached();
        gate
    };
    let callbacks_stand = || {
        let gate = Gate::default();
        let held = gate.clone();
        app.shared().tell(move || held.hold());
        gate.reached();
        gate
    };
    let released = |i: usize| until(way, || m.reads()[i].released.load(SeqCst));
    // So that a call which may take 10 s has to wait for a renewal.
    let before_its_route = || {
        m.advance(VALIDITY - 8_000);
        let to = heard.clone();
        let call = marked(&on).timeout(Duration::from_secs(10)).start(move |r| to.push(has(&r)));
        until("a renewal", || m.pending("renew_route").is_some());
        assert!(m.reads().is_empty());
        call
    };
    m.manual.store(true, SeqCst);
    match way {
        "started" => {
            let call = start();
            answer(m.the_read(0));
            heard.reaches(1);
            drop(call);
            assert_eq!(heard.all(), [true]);
        }
        "waited" | "awaited" => {
            let (call, waits) = (marked(&on), way == "waited");
            let got_it = on_a_thread(move || {
                has(&if waits { call.wait() } else { block_on(call.into_future()) })
            });
            answer(m.the_read(0));
            assert!(got(&got_it));
        }
        "tried again" => {
            let call = start();
            m.the_read(0).finish(Some(ErrorCode::NotReady));
            until("the lease takes another handle", || {
                m.pending("renew_route").into_iter().for_each(|c| c.finish(None));
                m.reads().len() == 2
            });
            answer(m.the_read(1));
            heard.reaches(1);
            drop(call);
            assert_eq!(heard.all(), [true]);
        }
        "never made" => drop(marked(&on)),
        "never polled" => drop(marked(&on).into_future()),
        "the module does not run" | "the bridge is gone" => {
            app.stop();
            if way == "the bridge is gone" {
                app.bridge = None;
            }
            refused(ErrorCode::NotReady);
            drop(start());
            drop(marked(&on).into_future());
        }
        "one too many" => {
            let others = Seen::new();
            let all: Vec<_> = (0..run::MOST_CALLS).map(|_| start_read(&on, &others)).collect();
            refused(ErrorCode::NotReady);
            drop(all);
        }
        "refused by the runtime" => {
            store(&m.route_prepare_code, Some(ErrorCode::InvalidParams));
            refused(ErrorCode::InvalidParams);
            store(&m.route_prepare_code, None);
        }
        "timed out" => {
            let call = start();
            m.the_read(0).finish(Some(ErrorCode::Timeout));
            heard.reaches(1);
            drop(call);
        }
        "given up before it was sent" | "future dropped before it was sent" => {
            let gate = module_stands();
            drop(start());
            let mut f = marked(&on).into_future();
            poll(&mut f);
            drop(f);
            gate.open();
        }
        "given up before its route" => {
            drop(before_its_route());
            // Before the renewal has an answer.
            until(way, || MARKED.load(SeqCst) == 0);
            m.pending("renew_route").unwrap().finish(None);
        }
        "given up under way" => {
            let call = start();
            let its = m.the_read(0);
            drop(call);
            // The Runtime may have its answer all the same.
            answer(its);
            released(0);
        }
        "given up with its answer" => {
            let gate = callbacks_stand();
            let call = start();
            answer(m.the_read(0));
            released(0);
            drop(call);
            gate.open();
        }
        "future dropped under way" | "future dropped with its answer" => {
            let mut f = marked(&on).into_future();
            poll(&mut f);
            let its = m.the_read(0);
            if way == "future dropped with its answer" {
                answer(its);
                released(0);
            }
            drop(f);
        }
        "another type" => {
            let call = start();
            m.the_read(0).finish_with(|| {
                let mut id = secret();
                let mut b = to_cbor(&id);
                let exact = b.clone();
                id.wipe();
                b.wipe();
                Ok(exact)
            });
            heard.reaches(1);
            drop(call);
            assert_eq!(heard.all(), [false]);
        }
        "a panic in the callback" => {
            let to = heard.clone();
            let call = marked(&on).start(move |r| {
                to.push(has(&r));
                let _held = r;
                panic!("the app's");
            });
            answer(m.the_read(0));
            heard.reaches(1);
            drop(call);
        }
        "stopped before it was sent" => {
            let gate = module_stands();
            let call = start();
            let stop = app.stops();
            some_looks();
            gate.open();
            got(&stop);
            drop(call);
        }
        "stopped before its route" => {
            let call = before_its_route();
            app.stop();
            drop(call);
        }
        "stopped under way" => {
            let call = start();
            m.the_read(0);
            app.stop();
            drop(call);
        }
        "stopped with its answer" => {
            let gate = callbacks_stand();
            let call = start();
            answer(m.the_read(0));
            let stop = app.stops();
            some_looks();
            gate.open();
            got(&stop);
            assert_eq!(heard.all(), [true]);
            drop(call);
        }
        "future stopped with its answer" => {
            let mut f = marked(&on).into_future();
            poll(&mut f);
            answer(m.the_read(0));
            app.stop();
            drop(f);
        }
        _ => unreachable!("{way}"),
    }
    m.manual.store(false, SeqCst);
}
