//! How long a route lease's handle still lives, when a renewal is due, and what an answer of the Runtime means
//! [IMPL] (`logos-sdk-common` docs/ROUTE-LEASE.md R2, R3, R11).
//!
//! Decisions only: no clock, no lock, and no Runtime Control call. [`lease`](crate::lease) gives it the times and
//! the answers, and carries out what it says.

use crate::failure::{ErrorCode, Failure, RefusedHere};
use crate::runtime_control::logos::runtime_control::{
    EstablishRouteResponse, RenewRouteResponse, RenewalSessionOutcome, RouteState,
};

/// [ROUTE-LEASE R2; G348] A renewal is due with less than `max(validity / 10, this)` left, in milliseconds.
const RENEW_FLOOR: i64 = 5_000;
/// [ROUTE-LEASE R2; G1402, IMPL] The shortest pause after a renewal that gained nothing, in milliseconds.
const PAUSE_FLOOR: i64 = 100;
/// What is left without a known end.
pub(crate) const NO_END: i64 = i64::MAX;

/// One reading of the wall clock, in Unix milliseconds, and of a monotonic one, in milliseconds since any fixed
/// moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Time {
    pub(crate) wall: u64,
    pub(crate) mono: u64,
}

/// One moment, on both clocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Limit {
    pub(crate) wall: u64,
    pub(crate) mono: u64,
}

impl Limit {
    /// The moment that the wall clock names, fixed on both clocks as they show `t` now.
    pub(crate) fn at_wall(wall: u64, t: Time) -> Self {
        let mono = match wall.checked_sub(t.wall) {
            Some(ahead) => t.mono.saturating_add(ahead),
            None => t.mono.saturating_sub(t.wall - wall),
        };
        Limit { wall, mono }
    }

    /// `ms` after `t`.
    fn after(t: Time, ms: u64) -> Self {
        Limit { wall: t.wall.saturating_add(ms), mono: t.mono.saturating_add(ms) }
    }

    fn earliest(self, other: Self) -> Self {
        Limit { wall: self.wall.min(other.wall), mono: self.mono.min(other.mono) }
    }

    /// [G1401] The smaller of what the two clocks say: a monotonic one may stand still while the machine sleeps,
    /// and a wall clock can be set back.
    pub(crate) fn left(self, t: Time) -> i64 {
        ms_between(t.wall, self.wall).min(ms_between(t.mono, self.mono))
    }
}

/// `b` minus `a`, at most what the type holds.
fn ms_between(a: u64, b: u64) -> i64 {
    let distance = |ms: u64| i64::try_from(ms).unwrap_or(NO_END);
    if b >= a { distance(b - a) } else { -distance(a - b) }
}

/// What a use of a live handle gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The handle: it has the deadline left.
    Handle,
    /// No renewal, and the handle has less than the deadline left.
    Short,
    /// A renewal first.
    Renew,
}

/// The pause after a renewal that gained nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pause {
    /// On the monotonic clock.
    until: u64,
    /// The renewal failed. Else it succeeded, and moved nothing.
    failed: bool,
}

/// The end that a lease counts to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Term {
    /// The handle's end. None when no end is known.
    limit: Option<Limit>,
    /// An admission's deadline, which no renewal passes [SPEC RUNTIME l.2994].
    cap: Option<Limit>,
    /// What was left when the end was learned.
    validity: i64,
    /// An end, or that there is none, was learned.
    known: bool,
    pause: Option<Pause>,
}

impl Term {
    /// Of a lease under an admission that ends at `cap`, if there is one.
    pub(crate) fn capped(cap: Option<Limit>) -> Self {
        Term { cap, ..Term::default() }
    }

    /// The end that it counts to.
    pub(crate) fn limit(&self) -> Option<Limit> {
        self.limit
    }

    pub(crate) fn has_cap(&self) -> bool {
        self.cap.is_some()
    }

    /// The milliseconds left, `NO_END` without a known end.
    pub(crate) fn left(&self, t: Time) -> i64 {
        self.limit.map_or(NO_END, |limit| limit.left(t))
    }

    /// [ROUTE-LEASE R11] The admission's deadline has passed on one of the clocks.
    pub(crate) fn is_over(&self, t: Time) -> bool {
        self.cap.is_some_and(|cap| cap.left(t) <= 0)
    }

    /// The end has reached that deadline: no renewal can gain anything.
    fn at_cap(&self) -> bool {
        matches!((self.limit, self.cap), (Some(limit), Some(cap)) if limit.wall >= cap.wall)
    }

    /// [ROUTE-LEASE R2; G348] Never without an end [SPEC RUNTIME l.3102] or at the cap; always with a validity of
    /// zero or less.
    fn is_due(&self, t: Time, needs: u64) -> bool {
        if self.limit.is_none() || self.at_cap() {
            return false;
        }
        let left = self.left(t);
        self.validity <= 0 || left < RENEW_FLOOR.max(self.validity / 10) || !covers(left, needs)
    }

    /// Whether the handle has `needs` milliseconds left, or any time at all for zero.
    pub(crate) fn fits(&self, t: Time, needs: u64) -> bool {
        // Without a known end it has any.
        self.limit.is_none_or(|limit| limit.left(t) > 0 && covers(limit.left(t), needs))
    }

    /// [ROUTE-LEASE R2; G1402] For a use whose handle lives and has not refused its call.
    pub(crate) fn next(&self, t: Time, needs: u64) -> Step {
        let enough = self.fits(t, needs);
        // One more renewal that moves nothing gives the same handle; one after a failure may give more.
        let paused = |p: Pause| t.mono < p.until && (enough || !p.failed);
        if self.is_due(t, needs) && !self.pause.is_some_and(paused) {
            Step::Renew
        } else if enough {
            Step::Handle
        } else {
            Step::Short
        }
    }

    /// Takes the end that an answer gave, not past the cap. `fresh`: of a new handle. True when it gained
    /// something: another end, with more left than before. The same end again moves nothing, so its validity
    /// stays what it was.
    pub(crate) fn take(&mut self, end: Option<Limit>, t: Time, fresh: bool) -> bool {
        let to = match (end, self.cap) {
            (Some(end), Some(cap)) => Some(end.earliest(cap)),
            (end, cap) => end.or(cap),
        };
        let first = !std::mem::replace(&mut self.known, true);
        let before = self.left(t);
        let same = to.map(|l| l.wall) == self.limit.map(|l| l.wall);
        if same && !fresh && !first {
            if let (Some(limit), Some(to)) = (&mut self.limit, to) {
                limit.mono = limit.mono.min(to.mono);
            }
            return false;
        }
        self.limit = to;
        self.validity = to.map_or(0, |to| to.left(t));
        first || (!same && self.left(t) > before)
    }

    /// [G1402] After a renewal that failed, or moved nothing: a quarter of what is left, on the monotonic clock.
    pub(crate) fn pause(&mut self, t: Time, failed: bool) {
        let left = self.left(t);
        self.pause = (left > 0 && left != NO_END).then(|| {
            let ms = u64::try_from((left / 4).max(PAUSE_FLOOR)).unwrap_or(0);
            Pause { until: t.mono.saturating_add(ms), failed }
        });
    }

    pub(crate) fn end_pause(&mut self) {
        self.pause = None;
    }
}

/// A deadline of zero is none.
fn covers(left: i64, needs: u64) -> bool {
    needs == 0 || u64::try_from(left).is_ok_and(|left| left >= needs)
}

/// What the lease does next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Do {
    /// The handle stays, or there is none to give.
    #[default]
    Keep,
    /// A new handle on the plan's route.
    Make,
    /// The route is over: a new one.
    Open,
}

/// What an answer asks of the lease.
#[derive(Debug, Default)]
pub(crate) struct Plan {
    pub(crate) what: Do,
    /// The Runtime said yes.
    pub(crate) renewed: bool,
    /// `route` is a new route.
    pub(crate) reopened: bool,
    /// The lease's end moves to `end`.
    pub(crate) moves: bool,
    pub(crate) end: Option<Limit>,
    /// The session's last `continued`.
    pub(crate) revision: Option<u64>,
    /// The handle, once made, comes from a `not-continued` with a descriptor.
    pub(crate) after_descriptor: bool,
    /// It counts as failed, with this.
    pub(crate) failure: Option<Failure>,
    pub(crate) route: String,
}

impl Plan {
    /// The replacement ends with `failure`, and changes nothing else.
    pub(crate) fn failed(failure: Failure) -> Self {
        Plan { failure: Some(failure), ..Plan::default() }
    }

    /// NOT_READY: the lease has no handle to give, and sent nothing, so the consumer may try again (R7).
    fn without_handle(mut self, why: &str) -> Self {
        self.failure = Some(Failure::of_lease(ErrorCode::NotReady, why));
        self
    }
}

/// What a renewal's answer is read against: the lease's handle when the answer came.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RenewalContext {
    /// Its end was reported, it refused the call, or there is none.
    pub(crate) gone: bool,
    /// It was made after a `not-continued` with a descriptor.
    pub(crate) after_descriptor: bool,
    pub(crate) revision: Option<u64>,
    /// When the renewal was asked for.
    pub(crate) start: Time,
    pub(crate) now: Time,
}

/// [ROUTE-LEASE R2; G1400] The meaning of a `renew_route` that succeeded.
pub(crate) fn read_renewal(resp: &RenewRouteResponse, at: &RenewalContext) -> Plan {
    let mut plan = Plan {
        route: resp.route.route.0.as_str().to_owned(),
        revision: at.revision,
        after_descriptor: at.after_descriptor,
        ..Plan::default()
    };
    if resp.route.state != RouteState::Ready {
        return plan.without_handle("renew_route answered a route that is not ready");
    }
    plan.renewed = true;
    plan.end = resp.route.expires_at.map(|end| Limit::at_wall(end, at.now));
    let keep_or_make = if at.gone { Do::Make } else { Do::Keep };
    match &resp.session {
        // [SPEC RUNTIME l.3588, l.3622] The same Runtime: applied to the live handles, "without replacing
        // either".
        None => Plan {
            what: keep_or_make,
            moves: true,
            revision: None,
            after_descriptor: false,
            ..plan
        },
        // [SPEC RUNTIME l.3614-3616, l.3640-3643]
        Some(RenewalSessionOutcome::LogosNsRuntimeControlRenewalSessionContinued(c)) => {
            if at.revision.is_some_and(|last| c.revision <= last) {
                return plan.without_handle("a renewed session's revision is not newer");
            }
            let session = Limit::at_wall(c.expires_at, at.now)
                .earliest(Limit::after(at.start, c.valid_for_ms));
            let limit = plan.end.map_or(session, |end| end.earliest(session));
            if limit.left(at.now) <= 0 {
                return plan.without_handle("a renewed session is over already");
            }
            Plan {
                what: keep_or_make,
                moves: true,
                end: Some(limit),
                revision: Some(c.revision),
                after_descriptor: false,
                ..plan
            }
        }
        Some(RenewalSessionOutcome::LogosNsRuntimeControlRenewalSessionNotContinued(_)) => {
            if resp.route.invocation.is_none() {
                return plan.without_handle("the remote session was not continued");
            }
            // [SPEC RUNTIME l.3602-3604] The Runtime answers this as long as an earlier exchange is pending: one
            // new handle after the first such answer, not one after each.
            if !at.gone && at.after_descriptor {
                return plan.without_handle("the remote session was not continued again");
            }
            Plan {
                what: Do::Make,
                // Beside a live handle the new one may be on the old session [SPEC RUNTIME l.743].
                moves: at.gone,
                revision: None,
                after_descriptor: true,
                ..plan
            }
        }
        Some(RenewalSessionOutcome::LogosNsRuntimeControlRenewalSessionUnconfirmed(_)) => {
            plan.without_handle("the remote session's continuation is unconfirmed")
        }
    }
}

/// The meaning of an `establish_route` that succeeded, for one route.
pub(crate) fn read_open(resp: &EstablishRouteResponse, now: Time) -> Plan {
    // [SPEC RUNTIME l.3236] Module-facing responses have none.
    if !resp.continuations.is_empty() {
        return Plan::failed(Failure::module("establish_route returned continuations"));
    }
    let [record] = resp.routes.as_slice() else {
        let n = resp.routes.len();
        return Plan::failed(Failure::module(format!(
            "establish_route answered {n} routes to a single one"
        )));
    };
    if record.state != RouteState::Ready {
        return Plan::failed(Failure::module("establish_route returned a route that is not ready"));
    }
    Plan {
        what: Do::Make,
        renewed: true,
        reopened: true,
        moves: true,
        end: record.expires_at.map(|end| Limit::at_wall(end, now)),
        route: record.route.0.as_str().to_owned(),
        ..Plan::default()
    }
}

/// [ROUTE-LEASE R7] Whether a call that failed with `failure` never reached the provider, so that it may be made once
/// more on another handle [SPEC RUNTIME l.1271-1272, l.1279; SPEC INTERFACE l.3331-3334].
///
/// Not after a refusal of this SDK's own that another handle would repeat: a blocking call on a confined module's
/// thread, and a lease that has no handle to give.
pub fn retry_is_safe(failure: &Failure) -> bool {
    let asks_again =
        !matches!(failure.why_refused_here(), Some(RefusedHere::MayNotBlock | RefusedHere::Lease));
    asks_again && matches!(failure.code(), ErrorCode::NotAuthorised | ErrorCode::NotReady)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::runtime_control::logos::runtime::{
        ConsumerReference, ModuleInstanceAddress, ModuleInstanceId, ModuleName,
        ModuleProviderAddress, ModuleProviderId, RouteId, RuntimeInstanceId,
    };
    use crate::runtime_control::logos::runtime_control::{
        InvocationDescriptor, InvocationDescriptor_Arm0, Path, RenewalSessionContinued,
        RenewalSessionNotContinued, RenewalSessionUnconfirmed, RouteAccess, RouteRecord,
    };
    use crate::typed::BoundedText;

    const WALL: u64 = 1_800_000_000_000;
    const MONO: u64 = 1_000;

    fn at(ms: u64) -> Time {
        Time { wall: WALL + ms, mono: MONO + ms }
    }

    /// The end that the wall clock names at `t`.
    fn end(ms: u64, t: Time) -> Option<Limit> {
        Some(Limit::at_wall(WALL + ms, t))
    }

    fn term_of(ms: u64) -> Term {
        let mut term = Term::default();
        assert!(term.take(end(ms, at(0)), at(0), true));
        term
    }

    /// A ready route, as a Runtime answers it.
    pub(crate) fn record(route: &str, expires_at: Option<u64>) -> RouteRecord {
        let text = |s: &str| BoundedText::new(s).unwrap();
        RouteRecord {
            access: RouteAccess { methods: None, publish_events: None, subscribe_events: None },
            consumer: ConsumerReference::LogosNsRuntimeModuleInstanceAddress(
                ModuleInstanceAddress {
                    module_instance_id: ModuleInstanceId(text("c1")),
                    runtime_instance_id: RuntimeInstanceId(text("r1")),
                },
            ),
            decision_id: None,
            expected_contract: None,
            expires_at,
            failure: None,
            instance: None,
            invocation: None,
            module: ModuleName(BoundedText::new("meter").unwrap()),
            route: RouteId(text(route)),
            state: RouteState::Ready,
            target_provider: ModuleProviderAddress {
                provider: ModuleProviderId(BoundedText::new("p1").unwrap()),
                runtime_instance_id: None,
            },
        }
    }

    /// A descriptor, for a `not-continued` that has one.
    pub(crate) fn descriptor() -> InvocationDescriptor {
        InvocationDescriptor::Arm0(InvocationDescriptor_Arm0 {
            path: Path(BoundedText::new("p").unwrap()),
            ticket: [0; 32],
        })
    }

    pub(crate) fn continued(revision: u64, expires_at: u64, valid: u64) -> RenewalSessionOutcome {
        RenewalSessionOutcome::LogosNsRuntimeControlRenewalSessionContinued(
            RenewalSessionContinued { expires_at, revision, valid_for_ms: valid },
        )
    }

    pub(crate) fn not_continued() -> RenewalSessionOutcome {
        RenewalSessionOutcome::LogosNsRuntimeControlRenewalSessionNotContinued(
            RenewalSessionNotContinued {},
        )
    }

    pub(crate) fn unconfirmed() -> RenewalSessionOutcome {
        RenewalSessionOutcome::LogosNsRuntimeControlRenewalSessionUnconfirmed(
            RenewalSessionUnconfirmed {},
        )
    }

    // What is left (R2, R3) ------------------------------------------------------------------------

    /// [G1401]
    #[test]
    fn what_is_left_is_the_smaller_of_two_clocks() {
        let l = Limit::at_wall(WALL + 60_000, at(0));
        assert_eq!(l.left(at(10_000)), 50_000);
        // The wall clock was set back an hour, or the monotonic one slept.
        assert_eq!(l.left(Time { wall: WALL - 3_600_000, mono: MONO + 10_000 }), 50_000);
        assert_eq!(l.left(Time { wall: WALL + 59_000, mono: MONO + 10_000 }), 1_000);
        assert_eq!(l.left(at(61_000)), -1_000);
        // An end in the past, and one before the monotonic clock's start.
        assert_eq!(Limit::at_wall(WALL - 500, at(0)).left(at(0)), -500);
        assert_eq!(Limit::at_wall(WALL - 5_000, at(0)).left(at(0)), -5_000);
        // Nothing wraps.
        assert_eq!(Limit::after(at(5), u64::MAX).wall, u64::MAX);
        assert_eq!(Limit::after(at(5), u64::MAX).left(at(5)), NO_END);
        assert_eq!(Limit::at_wall(u64::MAX, at(0)).left(at(0)), NO_END);
        let last = Time { wall: u64::MAX, mono: 0 };
        assert_eq!(Limit::at_wall(0, last).left(last), -NO_END);
    }

    #[test]
    fn a_renewal_is_due_at_a_tenth_of_the_validity_or_five_seconds() {
        let t = term_of(600_000);
        assert!(!t.is_due(at(540_000), 0) && t.is_due(at(540_001), 0));
        let s = term_of(20_000);
        assert!(!s.is_due(at(15_000), 0) && s.is_due(at(15_001), 0));
        // For a deadline longer than what is left.
        assert!(!s.is_due(at(0), 20_000) && s.is_due(at(0), 20_001) && s.is_due(at(0), u64::MAX));
        assert!(s.fits(at(0), 20_000) && !s.fits(at(0), 20_001) && !s.fits(at(0), u64::MAX));
        assert!(!s.fits(at(20_000), 0));
        // A validity of nothing at all is always due; no end never is.
        let mut z = Term::default();
        z.take(end(0, at(0)), at(0), true);
        assert!(z.is_due(at(0), 0));
        let mut none = Term::default();
        assert!(none.take(None, at(0), true));
        assert!(!none.is_due(at(1_000_000), u64::MAX) && none.fits(at(1_000_000), u64::MAX));
        assert_eq!(none.left(at(1_000_000)), NO_END);
    }

    /// [G1400]
    #[test]
    fn what_moves_the_end_and_what_that_gains() {
        let mut t = term_of(60_000);
        assert_eq!(t.validity, 60_000);
        // Later: a gain.
        assert!(t.take(end(110_000, at(50_000)), at(50_000), false));
        assert_eq!((t.validity, t.left(at(50_000))), (60_000, 60_000));
        // The same again gains nothing, and the validity stays that of when it was learned.
        assert!(!t.take(end(110_000, at(105_000)), at(105_000), false));
        assert_eq!(t.validity, 60_000);
        // Also with a wall clock set back meanwhile: the monotonic end does not move out with it.
        let back = Time { wall: WALL, mono: MONO + 105_000 };
        assert!(!t.take(end(110_000, back), back, false));
        assert_eq!(t.left(back), 5_000);
        // Sooner: taken over, and no gain.
        assert!(!t.take(end(108_000, at(105_000)), at(105_000), false));
        assert_eq!(t.left(at(105_000)), 3_000);
        // Away: a gain. And back.
        assert!(t.take(None, at(105_000), false));
        assert!(!t.take(None, at(105_000), false));
        assert!(!t.take(end(200_000, at(105_000)), at(105_000), false));
        assert_eq!(t.left(at(105_000)), 95_000);
        // A fresh handle's counts anew, the same moment or not.
        t.take(end(200_000, at(190_000)), at(190_000), true);
        assert_eq!(t.validity, 10_000);
    }

    /// (R11) [G1403]
    #[test]
    fn an_admission_caps_the_end() {
        let mut t = Term::capped(end(100_000, at(0)));
        assert!(t.take(end(60_000, at(0)), at(0), true));
        assert!(!t.at_cap() && t.is_due(at(56_000), 0));
        assert!(t.take(end(116_000, at(56_000)), at(56_000), false));
        assert_eq!(t.left(at(56_000)), 44_000);
        // At the cap nothing is due any more, whatever the deadline: no renewal can gain.
        assert!(t.at_cap() && !t.is_due(at(99_000), 0) && !t.is_due(at(99_000), 60_000));
        assert_eq!(t.next(at(99_000), 0), Step::Handle);
        assert_eq!(t.next(at(99_000), 60_000), Step::Short);
        assert!(!t.is_over(at(99_999)) && t.is_over(at(100_000)));
        // On either clock.
        assert!(t.is_over(Time { wall: WALL + 100_000, mono: MONO }));
        assert!(t.is_over(Time { wall: WALL, mono: MONO + 100_000 }));
        // A route without an end ends with the admission.
        let mut u = Term::capped(end(100_000, at(0)));
        assert!(u.take(None, at(0), true));
        assert!(u.left(at(0)) == 100_000 && u.at_cap());
    }

    /// [G1402]
    #[test]
    fn a_pause_after_a_renewal_without_a_gain() {
        let mut t = term_of(60_000);
        assert_eq!(t.next(at(56_000), 0), Step::Renew);
        t.pause(at(56_000), true); // 4 s left: a second
        assert_eq!(t.next(at(56_999), 0), Step::Handle);
        // It may help a use whose deadline does not fit.
        assert_eq!(t.next(at(56_999), 3_500), Step::Renew);
        assert_eq!(t.next(at(57_000), 0), Step::Renew);
        t.pause(at(57_000), false); // it moved nothing: another would neither
        assert_eq!(t.next(at(57_100), 3_500), Step::Short);
        assert_eq!(t.next(at(57_749), 0), Step::Handle);
        assert_eq!(t.next(at(57_750), 0), Step::Renew);
        // Never shorter than 100 ms.
        t.pause(at(59_900), true);
        assert_eq!(t.next(at(59_999), 0), Step::Handle);
        // On the monotonic clock: a wall clock set forward does not end it.
        let mut u = term_of(60_000);
        u.pause(at(56_000), true);
        assert_eq!(u.next(Time { wall: WALL + 59_500, mono: MONO + 56_500 }, 0), Step::Handle);
        // None without an end, or once it has passed.
        let mut none = Term::default();
        none.take(None, at(0), true);
        none.pause(at(0), true);
        assert_eq!(none.pause, None);
        t.pause(at(60_000), true);
        assert_eq!(t.pause, None);
    }

    // The answers (R2) [G1400] ---------------------------------------------------------------------

    fn answer(ends: Option<u64>, session: Option<RenewalSessionOutcome>) -> RenewRouteResponse {
        RenewRouteResponse { route: record("route-1", ends.map(|ms| WALL + ms)), session }
    }

    fn context(gone: bool, after_descriptor: bool, revision: Option<u64>) -> RenewalContext {
        RenewalContext { gone, after_descriptor, revision, start: at(0), now: at(100) }
    }

    fn is_failed(p: &Plan) -> bool {
        let code = p.failure.as_ref().map(Failure::code);
        p.what == Do::Keep && !p.moves && code == Some(ErrorCode::NotReady)
    }

    #[test]
    fn no_session_is_the_same_runtime_and_keeps_the_handle() {
        let mut a = answer(Some(60_000), None);
        let p = read_renewal(&a, &context(false, true, Some(7)));
        assert!(p.what == Do::Keep && p.renewed && p.moves && p.failure.is_none());
        assert_eq!(p.end, Some(Limit { wall: WALL + 60_000, mono: MONO + 60_000 }));
        assert!(p.revision.is_none() && !p.after_descriptor && p.route == "route-1");
        // Its handle gone, the same renewal makes one.
        assert_eq!(read_renewal(&a, &context(true, false, None)).what, Do::Make);
        assert_eq!(read_renewal(&answer(None, None), &context(false, false, None)).end, None);
        a.route.state = RouteState::Closed;
        let p = read_renewal(&a, &context(false, false, None));
        assert!(is_failed(&p) && !p.renewed);
    }

    #[test]
    fn continued_ends_at_the_earliest_bound() {
        let read = |ends, c, gone, revision| {
            read_renewal(&answer(ends, Some(c)), &context(gone, false, revision))
        };
        // The session's own end, the route's, and `valid_for_ms` from when the renewal was asked for.
        let p = read(Some(60_000), continued(1, WALL + 20_000, 50_000), false, None);
        assert!(p.what == Do::Keep && p.moves && p.revision == Some(1));
        assert_eq!(p.end.unwrap().wall, WALL + 20_000);
        let p = read(Some(10_000), continued(1, WALL + 20_000, 50_000), false, None);
        assert_eq!(p.end.unwrap().wall, WALL + 10_000);
        let p = read(Some(60_000), continued(1, WALL + 20_000, 5_000), false, None);
        assert_eq!(p.end, Some(Limit { wall: WALL + 5_000, mono: MONO + 5_000 }));
        let p = read(None, continued(1, WALL + 20_000, u64::MAX), false, None);
        assert_eq!(p.end.unwrap().wall, WALL + 20_000);
        // Gone: a new handle on the continued session.
        let p = read(Some(60_000), continued(3, WALL + 20_000, 50_000), true, Some(2));
        assert_eq!(p.what, Do::Make);
        // Refused: a revision that is not newer, no validity, a bound that has passed.
        for (c, last) in [
            (continued(2, WALL + 20_000, 5_000), Some(2)),
            (continued(1, WALL + 20_000, 0), None),
            (continued(1, WALL + 100, 5_000), None),
        ] {
            assert!(is_failed(&read(Some(60_000), c, false, last)));
        }
    }

    #[test]
    fn not_continued_with_a_descriptor_makes_one_new_handle() {
        let mut a = answer(Some(60_000), Some(not_continued()));
        // No descriptor: there is nothing to make a handle from.
        assert!(is_failed(&read_renewal(&a, &context(true, false, None))));
        a.route.invocation = Some(descriptor());
        let p = read_renewal(&a, &context(false, false, Some(4)));
        assert!(p.what == Do::Make && p.renewed && p.failure.is_none());
        assert!(!p.moves, "beside a live handle");
        assert!(p.after_descriptor && p.revision.is_none());
        let p = read_renewal(&a, &context(true, false, None));
        assert!(p.what == Do::Make && p.moves);
        // Again, with that handle alive: kept, and it counts as failed. With it gone: another one.
        let p = read_renewal(&a, &context(false, true, None));
        assert!(is_failed(&p) && p.renewed && p.after_descriptor);
        assert_eq!(read_renewal(&a, &context(true, true, None)).what, Do::Make);
    }

    #[test]
    fn unconfirmed_changes_nothing() {
        let mut a = answer(Some(60_000), Some(unconfirmed()));
        a.route.invocation = Some(descriptor());
        let p = read_renewal(&a, &context(false, true, Some(4)));
        assert!(is_failed(&p) && p.renewed && p.after_descriptor && p.revision == Some(4));
        assert!(is_failed(&read_renewal(&a, &context(true, false, None))));
    }

    #[test]
    fn an_open_gives_one_ready_route() {
        let open = |routes: Vec<RouteRecord>| {
            let r = EstablishRouteResponse { continuations: Vec::new(), partial: false, routes };
            read_open(&r, at(0))
        };
        let code = |p: Plan| p.failure.map(|f| f.code());
        let ready = record("route-1", Some(WALL + 60_000));
        let p = open(vec![ready.clone()]);
        assert!(p.what == Do::Make && p.renewed && p.reopened && p.moves);
        assert_eq!((p.end.unwrap().wall, p.route.as_str()), (WALL + 60_000, "route-1"));
        assert_eq!(code(open(Vec::new())), Some(ErrorCode::Module));
        assert_eq!(code(open(vec![ready.clone(), ready.clone()])), Some(ErrorCode::Module));
        let closed = RouteRecord { state: RouteState::Closed, ..ready };
        assert_eq!(code(open(vec![closed])), Some(ErrorCode::Module));
    }

    /// (R7) [G1413]
    #[test]
    fn a_retry_is_safe_for_a_refused_admission_only() {
        let safe = |c: &ErrorCode| retry_is_safe(&Failure::bare(*c));
        let safe: Vec<_> = ErrorCode::ALL.into_iter().filter(safe).collect();
        assert_eq!(safe.len(), 2);
        assert!(safe.contains(&ErrorCode::NotAuthorised) && safe.contains(&ErrorCode::NotReady));
        // By the cause, where this SDK refused it.
        let refused = |why| retry_is_safe(&Failure::refused_here(why, ""));
        assert!(refused(RefusedHere::Other));
        assert!(!refused(RefusedHere::MayNotBlock) && !refused(RefusedHere::Lease));
        assert!(!retry_is_safe(&Failure::of_lease(ErrorCode::NotAuthorised, "")));
    }
}
