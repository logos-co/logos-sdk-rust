//! `watch_module` as a confined module with `_MODULE_async_api`, for `lcn-conform consumer
//! --lease-confined`: a route lease on a module's thread (logos-sdk-common's
//! `docs/ROUTE-LEASE.md`, R8; G1404).
//!
//! `probe` runs on that thread, where nothing may block, so the lease renews and opens there through
//! prepared calls. By `op`, each at the time `value` (Unix ms, the stage's clock; 0 keeps the last):
//!
//! - 40 opens the lease (`value` its `expires_at`, `note` its route).
//! - 41 reads `channel` through the generated client made from the lease, in its asynchronous form with
//!   a deadline of `slot` ms (0: none); 53 in its blocking form, which that thread refuses (R7).
//! - 43 subscribes to `meter.changed_event` through that client; 13 answers what it heard (`value` the
//!   last, `note` `heard N | subends CODE:N`).
//! - 44 answers `replaced=N reopens=N attempts=N`, `value` its `expires_at`.
//! - 47 asks once for a handle with `slot` ms left.
//! - 49 closes the lease (`route` 0) or its set (1). With 2 it closes nothing, and neither does the
//!   module's destroy: it leaves a clone of the lease behind, and what is left is the SDK's.
//! - 51 is `renew_now_async`; 52 `left`.

#[rustfmt::skip]
#[path = "../../watch-module/src/generated/watch_module_types.rs"]
pub mod watch_module_types;
#[rustfmt::skip]
#[path = "../../watch-module/src/generated/watch_module_provider.rs"]
pub mod watch_module_provider;
#[rustfmt::skip]
#[path = "generated/watch_module_module.rs"]
pub mod watch_module_module;

#[rustfmt::skip]
#[path = "../../../goldens/rendered/meter_module/meter_module_types.rs"]
pub mod meter_module_types;
#[rustfmt::skip]
#[path = "../../../goldens/rendered/meter_module/meter_module_client.rs"]
pub mod meter_module_client;

/// Bridges exported C symbols (including `_MODULE_async_api`) to the confined Rust runtime.
pub type Hooks =
    logos_sdk::async_provider::ConfinedHooks<watch_module_provider::ConfinedRuntime<imp::Watch>>;

#[forbid(unsafe_code)]
mod imp {
    use super::meter_module_client::Client as MeterClient;
    use super::meter_module_types::meter::{ChangedEvent, ReadRequest};
    use super::watch_module_provider::ConfinedProvider;
    use super::watch_module_types::watch::{ProbeRequest, ProbeResponse};
    use logos_sdk::async_provider::{ConfinedModuleInit, Invocation};
    use logos_sdk::consumer::RouteSet;
    use logos_sdk::failure::{ErrorCode, Failure};
    use logos_sdk::lease::{LeaseClock, LeaseSubscription, RouteLease, RouteRequest};
    use logos_sdk::typed::BoundedText;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::fmt::Write as _;
    use std::future::Future;
    use std::path::Path;
    use std::pin::Pin;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    /// What the lease's callbacks and handlers, which run on other threads too, share with the module.
    #[derive(Debug, Default)]
    struct Shared {
        wall: AtomicU64,
        replaced: AtomicUsize,
        reopens: AtomicUsize,
        heard: AtomicUsize,
        last: AtomicU64,
        sub_ends: Mutex<BTreeMap<u32, usize>>,
    }

    impl LeaseClock for Shared {
        fn wall_ms(&self) -> u64 {
            self.wall.load(Ordering::SeqCst)
        }
    }

    #[derive(Debug)]
    pub struct Watch {
        set: RouteSet,
        request: RouteRequest,
        shared: Arc<Shared>,
        lease: RefCell<Option<RouteLease>>,
        sub: RefCell<Option<LeaseSubscription>>,
        attempts: Cell<usize>,
    }

    fn bad(message: impl Into<String>) -> Failure {
        Failure::new(ErrorCode::InvalidParams, message)
    }

    fn unhex(s: &str) -> Option<Vec<u8>> {
        let digits = s.trim().as_bytes();
        if digits.len() % 2 != 0 {
            return None;
        }
        let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
        digits.chunks(2).map(byte).collect()
    }

    fn answer(code: u32, value: u64, note: impl Into<String>) -> ProbeResponse {
        let note = BoundedText::new(note).unwrap_or_else(|_| BoundedText::new("").expect("empty"));
        ProbeResponse { code, note, value }
    }

    fn code_of(f: &Failure) -> u32 {
        f.code().raw().0 as u32
    }

    impl Watch {
        fn open(&self) -> Result<RouteLease, Failure> {
            let shared = Arc::clone(&self.shared);
            let lease = self
                .set
                .lease(self.request.clone())
                .on_replaced(move |r| {
                    shared.replaced.fetch_add(1, Ordering::SeqCst);
                    if r.reopened {
                        shared.reopens.fetch_add(1, Ordering::SeqCst);
                    }
                })
                .clock(Arc::clone(&self.shared))
                .start()?;
            *self.lease.borrow_mut() = Some(lease.clone());
            Ok(lease)
        }

        fn listen(&self, lease: &RouteLease) -> Result<(), Failure> {
            let (heard, ended) = (Arc::clone(&self.shared), Arc::clone(&self.shared));
            let sub = MeterClient::new(lease.clone()).subscribe_changed_event(
                move |ev: ChangedEvent| {
                    heard.heard.fetch_add(1, Ordering::SeqCst);
                    heard.last.store(ev.value, Ordering::SeqCst);
                },
                Some(Box::new(move |code: ErrorCode| {
                    let mut ends = ended.sub_ends.lock().unwrap_or_else(PoisonError::into_inner);
                    *ends.entry(code.raw().0 as u32).or_default() += 1;
                })),
            )?;
            *self.sub.borrow_mut() = Some(sub);
            Ok(())
        }

        fn heard(&self) -> ProbeResponse {
            let mut note = format!("heard {} | subends", self.shared.heard.load(Ordering::SeqCst));
            let ends = self.shared.sub_ends.lock().unwrap_or_else(PoisonError::into_inner);
            for (code, n) in ends.iter() {
                let _ = write!(note, " {code}:{n}");
            }
            answer(0, self.shared.last.load(Ordering::SeqCst), note)
        }

        async fn run(self: Rc<Self>, request: ProbeRequest) -> Result<ProbeResponse, Failure> {
            if request.value > 0 && request.op != 44 {
                self.shared.wall.store(request.value, Ordering::SeqCst);
            }
            // An outcome, with the end that the lease counts to and its route.
            let of = |l: &RouteLease, r: Result<(), Failure>| {
                let code = r.map_or_else(|f| code_of(&f), |()| 0);
                answer(code, l.expires_at().unwrap_or(0), l.route_id().unwrap_or_default())
            };
            if request.op == 40 {
                return Ok(match self.open() {
                    Ok(l) => {
                        let first = l.renew_if_due_async().await;
                        of(&l, first)
                    }
                    Err(f) => answer(code_of(&f), 0, f.message().unwrap_or("")),
                });
            }
            if request.op == 13 {
                return Ok(self.heard());
            }
            let lease = self.lease.borrow().clone().ok_or_else(|| bad("no lease"))?;
            let read = ReadRequest { channel: request.channel };
            Ok(match request.op {
                41 | 53 => {
                    self.attempts.set(1);
                    let client = MeterClient::new(lease.clone());
                    let r = if request.op == 53 {
                        client.read(&read)
                    } else {
                        let deadline = (request.slot > 0).then_some(request.slot.into());
                        client.read_async(&read, deadline).await
                    };
                    let route = lease.route_id().unwrap_or_default();
                    match r {
                        Ok(resp) => answer(0, resp.reading.value, route),
                        Err(f) => answer(code_of(&f), 0, route),
                    }
                }
                43 => answer(self.listen(&lease).map_or_else(|f| code_of(&f), |()| 0), 0, ""),
                44 => {
                    let note = format!(
                        "replaced={} reopens={} attempts={}",
                        self.shared.replaced.load(Ordering::SeqCst),
                        self.shared.reopens.load(Ordering::SeqCst),
                        self.attempts.get(),
                    );
                    answer(0, lease.expires_at().unwrap_or(0), note)
                }
                47 => {
                    let handle = lease.route_for(Duration::from_millis(request.slot.into()));
                    of(&lease, handle.map(drop))
                }
                49 => {
                    match request.route {
                        0 => lease.close(),
                        1 => self.set.close(),
                        _ => std::mem::forget(lease),
                    }
                    answer(0, 0, "")
                }
                51 => {
                    let renewed = lease.renew_now_async().await;
                    of(&lease, renewed)
                }
                52 => match lease.left() {
                    Some(left) => {
                        answer(0, u64::try_from(left.as_millis()).unwrap_or(u64::MAX), "")
                    }
                    None => answer(ErrorCode::NotReady.raw().0 as u32, 0, ""),
                },
                other => return Err(bad(format!("no op {other}"))),
            })
        }
    }

    impl ConfinedProvider for Watch {
        fn init(init: ConfinedModuleInit) -> Result<Self, Failure> {
            let dir = init.state_dir.ok_or_else(|| bad("no state directory"))?;
            let cmd = std::fs::read_to_string(Path::new(&dir).join("watch.cmd"))
                .map_err(|e| bad(format!("watch.cmd: {e}")))?;
            let mut words = cmd.lines().map(unhex);
            let mut next = || words.next().flatten().unwrap_or_default();
            let root = <[u8; 32]>::try_from(next())
                .map_err(|_| bad("watch.cmd: a 32-byte root and a schema"))?;
            Ok(Watch {
                set: RouteSet::new_confined(&init.services)?,
                request: RouteRequest::new(root, next()),
                shared: Arc::default(),
                lease: RefCell::default(),
                sub: RefCell::default(),
                attempts: Cell::new(0),
            })
        }

        fn probe(
            self: Rc<Self>,
            _inv: Invocation,
            request: ProbeRequest,
        ) -> Pin<Box<dyn Future<Output = Result<ProbeResponse, Failure>> + 'static>> {
            Box::pin(self.run(request))
        }
    }
}
