//! The route lease of `lcn-conform consumer --lease` and `--lease-remote` (logos-sdk-common's
//! `docs/ROUTE-LEASE.md`), each operation at the time `value`: Unix ms, the stage's clock, and 0
//! keeps the last.
//!
//! - 40 opens it (`value` its `expires_at`, `note` its route). With a line `remote:HEX` in
//!   `watch.cmd` it is over that endpoint's binding (`connect_remote`).
//! - 41 reads `channel` with `RouteLease::call`, for a call of `slot` ms; 46 through the generated
//!   client made from the lease.
//! - 42 is `renew_if_due`; 51 `renew_now`; 52 `left`; 45 renews its route directly.
//! - 43 subscribes to `meter.changed_event`: through that client when `route` is 1, or on the
//!   handle, which the replacement callback moves when it is 2.
//! - 44 answers `replaced=N reopens=N attempts=N`, `value` its `expires_at`.
//! - 48 sets its monotonic clock (0: it follows the wall clock).
//! - 49 closes it (`route` 0), or its set (1), or releases the remote binding (3).
//! - 50 answers its own end: `code` 255 until then, `value` how often it was told, and `note`
//!   `subends=N`, the subscription ends heard before the first.
//! - 54 with `slot` 1 has 43's next handler read `channel` through the client, in its blocking
//!   form; with `slot` 0 it answers that read.

use crate::imp::{Counters, MeterClient, PENDING, answer, code_of};
use crate::meter_module_types::meter::{ChangedEvent, ReadRequest};
use crate::watch_module_types::watch::{ProbeRequest, ProbeResponse};
use logos_sdk::consumer::{RemoteBinding, Route, RouteSet, Subscription};
use logos_sdk::failure::{ErrorCode, Failure};
use logos_sdk::lease::{LeaseClock, LeaseSubscription, Replacement, RouteLease, RouteRequest};
use logos_sdk::runtime_control::PRIMARY_ROOT as RUNTIME_CONTROL_ROOT;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn no_lease() -> Failure {
    Failure::new(ErrorCode::InvalidParams, "no lease")
}

/// The stage's clocks.
#[derive(Debug, Default)]
struct Clock {
    wall: AtomicU64,
    /// 0: follows `wall`.
    monotonic: AtomicU64,
}

impl LeaseClock for Clock {
    fn wall_ms(&self) -> u64 {
        self.wall.load(Ordering::SeqCst)
    }

    fn monotonic(&self) -> Duration {
        match self.monotonic.load(Ordering::SeqCst) {
            0 => Duration::from_millis(self.wall_ms()),
            ms => Duration::from_millis(ms),
        }
    }
}

/// 43's subscription.
#[derive(Debug, Default)]
enum Listening {
    #[default]
    No,
    /// The lease carries it.
    Carried(LeaseSubscription),
    /// On a handle; `moves` when the replacement callback moves it.
    OnHandle { sub: Subscription, moves: bool },
}

impl Listening {
    fn end(self) {
        // An error says that it has ended.
        let _ = match self {
            Listening::No => Ok(()),
            Listening::Carried(sub) => sub.unsubscribe(),
            Listening::OnHandle { sub, .. } => sub.unsubscribe(),
        };
    }
}

#[derive(Debug)]
struct State {
    counters: Arc<Counters>,
    clock: Arc<Clock>,
    lease: Mutex<Option<RouteLease>>,
    listening: Mutex<Listening>,
    replaced: AtomicUsize,
    reopens: AtomicUsize,
    attempts: AtomicUsize,
    end_code: AtomicU32,
    end_runs: AtomicU64,
    sub_ends_at_end: AtomicUsize,
    /// What the next handler reads.
    to_read: Mutex<Option<u32>>,
    read_code: AtomicU32,
    read_value: AtomicU64,
}

impl State {
    fn on_replaced(self: &Arc<Self>, r: &Replacement) {
        self.replaced.fetch_add(1, Ordering::SeqCst);
        if r.reopened {
            self.reopens.fetch_add(1, Ordering::SeqCst);
        }
        if !matches!(*lock(&self.listening), Listening::OnHandle { moves: true, .. }) {
            return;
        }
        // [ROUTE-LEASE R6] Subscribe on the new handle, then end the old subscription.
        if let Ok(sub) = self.listen_on(&r.new) {
            let sub = Listening::OnHandle { sub, moves: true };
            let old = std::mem::replace(&mut *lock(&self.listening), sub);
            old.end();
        }
    }

    fn on_end(&self, code: ErrorCode) {
        if self.end_runs.fetch_add(1, Ordering::SeqCst) == 0 {
            let heard = self.counters.sub_ends.iter().map(|n| n.load(Ordering::SeqCst)).sum();
            self.sub_ends_at_end.store(heard, Ordering::SeqCst);
            self.end_code.store(code.raw().0 as u32, Ordering::SeqCst);
        }
    }

    fn on_heard(&self, ev: &ChangedEvent) {
        self.counters.heard.fetch_add(1, Ordering::SeqCst);
        self.counters.last.store(ev.value, Ordering::SeqCst);
        let Some(channel) = lock(&self.to_read).take() else { return };
        let Some(lease) = lock(&self.lease).clone() else { return };
        let code = match MeterClient::new(lease).read(&ReadRequest { channel }) {
            Ok(resp) => {
                self.read_value.store(resp.reading.value, Ordering::SeqCst);
                0
            }
            Err(f) => code_of(&f),
        };
        self.read_code.store(code, Ordering::SeqCst);
    }

    fn listen_on(self: &Arc<Self>, route: &Route) -> Result<Subscription, Failure> {
        let (heard, ended) = (Arc::clone(self), Arc::clone(self));
        MeterClient::new(route.clone()).subscribe_changed_event(
            move |ev: ChangedEvent| heard.on_heard(&ev),
            Some(Box::new(move |code: ErrorCode| {
                Counters::bump(&ended.counters.sub_ends, code.raw().0 as u32);
            })),
        )
    }

    fn listen_through(self: &Arc<Self>, lease: &RouteLease) -> Result<LeaseSubscription, Failure> {
        let (heard, ended) = (Arc::clone(self), Arc::clone(self));
        MeterClient::new(lease.clone()).subscribe_changed_event(
            move |ev: ChangedEvent| heard.on_heard(&ev),
            Some(Box::new(move |code: ErrorCode| {
                Counters::bump(&ended.counters.sub_ends, code.raw().0 as u32);
            })),
        )
    }
}

#[derive(Debug)]
struct Remote {
    /// Until 49 releases it.
    binding: Option<RemoteBinding>,
    set: RouteSet,
}

/// Operations 40 to 54.
#[derive(Debug)]
pub struct Leased {
    state: Arc<State>,
    /// `watch.cmd`'s `remote:` line.
    endpoint: Vec<u8>,
    remote: Mutex<Option<Remote>>,
}

impl Leased {
    pub fn new(counters: Arc<Counters>, endpoint: Vec<u8>) -> Self {
        Leased {
            state: Arc::new(State {
                counters,
                clock: Arc::default(),
                lease: Mutex::default(),
                listening: Mutex::default(),
                replaced: AtomicUsize::new(0),
                reopens: AtomicUsize::new(0),
                attempts: AtomicUsize::new(0),
                end_code: AtomicU32::new(PENDING),
                end_runs: AtomicU64::new(0),
                sub_ends_at_end: AtomicUsize::new(0),
                to_read: Mutex::default(),
                read_code: AtomicU32::new(PENDING),
                read_value: AtomicU64::new(0),
            }),
            endpoint,
            remote: Mutex::default(),
        }
    }

    /// Before the module's own set closes.
    pub fn end(&self) {
        let listening = std::mem::take(&mut *lock(&self.state.listening));
        listening.end();
        let lease = lock(&self.state.lease).take();
        drop(lease);
        if let Some(remote) = lock(&self.remote).take() {
            if let Some(binding) = remote.binding {
                binding.release();
            }
            remote.set.close();
        }
    }

    /// Runs `f` on the set that the lease is made from.
    fn with_set<T>(&self, own: &RouteSet, f: impl FnOnce(&RouteSet) -> T) -> T {
        match &*lock(&self.remote) {
            Some(remote) => f(&remote.set),
            None => f(own),
        }
    }

    fn open(&self, own: &RouteSet, root: [u8; 32], schema: &[u8]) -> Result<RouteLease, Failure> {
        if !self.endpoint.is_empty() {
            let binding = own.connect_remote(&self.endpoint, RUNTIME_CONTROL_ROOT)?;
            let set = RouteSet::over(&binding)?;
            *lock(&self.remote) = Some(Remote { binding: Some(binding), set });
        }
        let (replaced, ended) = (Arc::clone(&self.state), Arc::clone(&self.state));
        let lease = self.with_set(own, |set| {
            set.lease(RouteRequest::new(root, schema))
                .on_replaced(move |r| replaced.on_replaced(r))
                .on_end(move |code| ended.on_end(code))
                .clock(Arc::clone(&self.state.clock))
                .start()
        })?;
        lease.route_for(Duration::ZERO)?;
        *lock(&self.state.lease) = Some(lease.clone());
        Ok(lease)
    }

    /// Operation 43. A second one ends the first.
    fn listen(&self, lease: &RouteLease, how: u32) -> Result<(), Failure> {
        let new = if how == 1 {
            Listening::Carried(self.state.listen_through(lease)?)
        } else {
            let sub = self.state.listen_on(&lease.route_for(Duration::ZERO)?)?;
            Listening::OnHandle { sub, moves: how == 2 }
        };
        let old = std::mem::replace(&mut *lock(&self.state.listening), new);
        old.end();
        Ok(())
    }

    pub fn probe(
        &self,
        own: &RouteSet,
        root: [u8; 32],
        schema: &[u8],
        request: &ProbeRequest,
    ) -> Result<ProbeResponse, Failure> {
        let s = &self.state;
        match request.op {
            44 | 45 => {}
            48 => {
                s.clock.monotonic.store(request.value, Ordering::SeqCst);
                return Ok(answer(0, 0, ""));
            }
            _ if request.value > 0 => s.clock.wall.store(request.value, Ordering::SeqCst),
            _ => {}
        }
        if request.op == 40 {
            return Ok(match self.open(own, root, schema) {
                Ok(l) => answer(0, l.expires_at().unwrap_or(0), l.route_id().unwrap_or_default()),
                Err(f) => answer(code_of(&f), 0, f.message().unwrap_or("")),
            });
        }
        let lease = lock(&s.lease).clone().ok_or_else(no_lease)?;
        let route = || lease.route_id().unwrap_or_default();
        let read = ReadRequest { channel: request.channel };
        // An outcome, with the end that the lease counts to and its route.
        let renewed = |r: Result<(), Failure>| {
            let code = r.map_or_else(|f| code_of(&f), |()| 0);
            answer(code, lease.expires_at().unwrap_or(0), route())
        };
        Ok(match request.op {
            41 => {
                s.attempts.store(0, Ordering::SeqCst);
                let r = lease.call(Duration::from_millis(request.slot.into()), |on| {
                    s.attempts.fetch_add(1, Ordering::SeqCst);
                    MeterClient::new(on.clone()).read(&read)
                });
                r.map_or_else(
                    |f| answer(code_of(&f), 0, route()),
                    |resp| answer(0, resp.reading.value, route()),
                )
            }
            42 => renewed(lease.renew_if_due()),
            43 => match self.listen(&lease, request.route) {
                Ok(()) => answer(0, 0, ""),
                Err(f) => answer(code_of(&f), 0, ""),
            },
            44 => {
                let note = format!(
                    "replaced={} reopens={} attempts={}",
                    s.replaced.load(Ordering::SeqCst),
                    s.reopens.load(Ordering::SeqCst),
                    s.attempts.load(Ordering::SeqCst),
                );
                answer(0, lease.expires_at().unwrap_or(0), note)
            }
            45 => match self.with_set(own, |set| set.renew_route(&route())) {
                Ok(rec) => answer(0, rec.expires_at.unwrap_or(0), rec.route.0.as_str()),
                Err(f) => answer(code_of(&f), 0, ""),
            },
            46 => MeterClient::new(lease.clone()).read(&read).map_or_else(
                |f| answer(code_of(&f), 0, route()),
                |resp| answer(0, resp.reading.value, route()),
            ),
            49 => {
                match request.route {
                    0 => lease.close(),
                    1 => self.with_set(own, RouteSet::close),
                    3 => {
                        let binding = lock(&self.remote).as_mut().and_then(|r| r.binding.take());
                        binding.ok_or_else(no_lease)?.release();
                    }
                    _ => {}
                }
                answer(0, 0, "")
            }
            50 => answer(
                s.end_code.load(Ordering::SeqCst),
                s.end_runs.load(Ordering::SeqCst),
                format!("subends={}", s.sub_ends_at_end.load(Ordering::SeqCst)),
            ),
            51 => renewed(lease.renew_now()),
            52 => match lease.left() {
                Some(left) => answer(0, u64::try_from(left.as_millis()).unwrap_or(u64::MAX), ""),
                None => answer(ErrorCode::NotReady.raw().0 as u32, 0, ""),
            },
            54 if request.slot == 0 => {
                answer(s.read_code.load(Ordering::SeqCst), s.read_value.load(Ordering::SeqCst), "")
            }
            54 => {
                s.read_code.store(PENDING, Ordering::SeqCst);
                *lock(&s.to_read) = Some(request.channel);
                answer(0, 0, "")
            }
            other => {
                let why = format!("no op {other}");
                return Err(Failure::new(ErrorCode::InvalidParams, why));
            }
        })
    }
}
