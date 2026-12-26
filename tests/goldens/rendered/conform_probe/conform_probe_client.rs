// conform_probe_client.rs: typed consumer client for interface conform_probe, rendered by logos-sdk-gen
// from description format version 1. A sibling of conform_probe_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::conform_probe_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x18, 0x2a, 0x9a, 0xbd, 0xc9, 0x30, 0xbf, 0x36, 0x7e, 0xb6, 0x18, 0x73, 0x97, 0x3a, 0x89, 0x8e, 0x82, 0xde, 0x13, 0x06, 0xd9, 0xd9, 0x77, 0xd2, 0x3e, 0xe0, 0x76, 0x29, 0x87, 0x12, 0x6e, 0x56];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x07\xc0; -- metadata --\n\
    _interface = \"conform_probe\"\n\
    \n\
    ; Fixture contract for `lcn-conform` (SDK-2b; stepSDK-plan \xc2\xa76.2):\n\
    ; conformance test modules implement this interface to expose test probes\n\
    ; across the C ABI (gates, burst publishing, blocking lanes, panics, and\n\
    ; internal counts). Real modules do not implement this interface.\n\
    \n\
    conform_probe.mode = \"shared\" / \"confined\"\n\
    \n\
    conform_probe.probe_kind =\n\
    \x20 \"gate\" / \"publish\" / \"lane\" / \"panic\" / \"counts\" / \"fatal\" / \"consumer\"\n\
    \n\
    conform_probe.lane_kind = \"wait\" / \"refuse\"\n\
    \n\
    conform_probe.panic_where = \"handler\" / \"async\" / \"lane\" / \"end_callback\"\n\
    \n\
    conform_probe.capabilities_request = {}\n\
    \n\
    conform_probe.capabilities_response = {\n\
    \x20 mode: conform_probe.mode,\n\
    \x20 probes: [* conform_probe.probe_kind],\n\
    \x20 async_api: bool,\n\
    }\n\
    \n\
    conform_probe.hold_gate_request = {\n\
    \x20 gate: uint32,\n\
    \x20 ? timeout_ms: uint32,\n\
    }\n\
    \n\
    conform_probe.hold_gate_response = {\n\
    \x20 released: bool,\n\
    \x20 cancelled: bool,\n\
    \x20 thread: uint64,\n\
    }\n\
    \n\
    conform_probe.release_gate_request = {\n\
    \x20 gate: uint32,\n\
    }\n\
    \n\
    conform_probe.release_gate_response = {\n\
    \x20 released_waiters: uint32,\n\
    }\n\
    \n\
    conform_probe.publish_burst_request = {\n\
    \x20 count: uint32,\n\
    \x20 payload_size: uint32,\n\
    \x20 scoped: bool,\n\
    }\n\
    \n\
    conform_probe.publish_burst_response = {\n\
    \x20 accepted: uint32,\n\
    \x20 refused: uint32,\n\
    \x20 results: [* uint32],\n\
    }\n\
    \n\
    conform_probe.lane_job_request = {\n\
    \x20 lane: conform_probe.lane_kind,\n\
    \x20 gate: uint32,\n\
    \x20 observe_cancel: bool,\n\
    \x20 hold_ms: uint32,\n\
    }\n\
    \n\
    conform_probe.lane_job_response = {\n\
    \x20 completed: bool,\n\
    \x20 cancelled: bool,\n\
    \x20 refused: bool,\n\
    \x20 thread: uint64,\n\
    }\n\
    \n\
    conform_probe.trigger_panic_request = {\n\
    \x20 where: conform_probe.panic_where,\n\
    }\n\
    \n\
    conform_probe.trigger_panic_response = {\n\
    \x20 survived: bool,\n\
    }\n\
    \n\
    conform_probe.counts_request = {}\n\
    \n\
    conform_probe.counts_response = {\n\
    \x20 live_tasks: uint64,\n\
    \x20 running_lane_jobs: uint64,\n\
    \x20 posts_refused: uint64,\n\
    \x20 invocations_outstanding: uint64,\n\
    \x20 publish_refusals: uint64,\n\
    \x20 last_publish_refusal_code: uint32,\n\
    }\n\
    \n\
    conform_probe.burst_event = {\n\
    \x20 seq: uint64,\n\
    \x20 data: bstr .size (0..262144),\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `capabilities`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_CAPABILITIES: [u8; 32] = [0xf4, 0xba, 0x1f, 0xa6, 0x8e, 0x1e, 0xf3, 0x94, 0x06, 0x04, 0x6a, 0x19, 0xd5, 0x67, 0xdf, 0x7a, 0x06, 0x04, 0xa3, 0xf4, 0x3d, 0x21, 0xd8, 0x18, 0xcf, 0x59, 0xb2, 0x6f, 0xdf, 0x1b, 0x14, 0xb9];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `counts`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_COUNTS: [u8; 32] = [0xf6, 0xea, 0x06, 0x46, 0x5e, 0xb4, 0x78, 0x43, 0x3d, 0x70, 0x19, 0xa8, 0xb4, 0x4a, 0xe7, 0x75, 0x00, 0x93, 0x71, 0xab, 0xfb, 0x14, 0x8f, 0xe5, 0xd6, 0x60, 0x09, 0x67, 0x71, 0x1d, 0xe9, 0xac];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `hold_gate`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_HOLD_GATE: [u8; 32] = [0x38, 0xe4, 0x27, 0xf7, 0xb4, 0x9c, 0xb8, 0x33, 0x18, 0x39, 0xa4, 0x0f, 0x0b, 0x22, 0x74, 0x34, 0x71, 0xba, 0x49, 0xd0, 0xa3, 0xc0, 0x8d, 0x41, 0x92, 0x46, 0x05, 0xec, 0xf2, 0xe2, 0x74, 0x82];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `lane_job`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_LANE_JOB: [u8; 32] = [0x68, 0x3a, 0x33, 0xaa, 0x4b, 0x2b, 0x02, 0xdb, 0x86, 0xa4, 0xee, 0x65, 0x51, 0x75, 0xcd, 0x94, 0xb8, 0x65, 0xf8, 0x3c, 0x60, 0xc2, 0x55, 0x52, 0xbd, 0x8b, 0x25, 0x35, 0x52, 0x37, 0xd0, 0xdd];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `publish_burst`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_PUBLISH_BURST: [u8; 32] = [0x01, 0xe0, 0xaf, 0x83, 0x42, 0xa0, 0x5b, 0x72, 0xfb, 0xba, 0xb2, 0xcb, 0xf0, 0x05, 0x25, 0x61, 0xae, 0x5b, 0x9b, 0x6f, 0x79, 0xd1, 0xbe, 0x39, 0x59, 0xf4, 0xaa, 0xf2, 0x46, 0x97, 0x43, 0xe5];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `release_gate`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_RELEASE_GATE: [u8; 32] = [0x26, 0x09, 0xcf, 0x32, 0x6c, 0x26, 0x48, 0x43, 0x4f, 0x7b, 0x38, 0x73, 0xe6, 0xe7, 0x21, 0xeb, 0x5a, 0x3f, 0x1a, 0xcf, 0xe7, 0x4f, 0x8a, 0x9c, 0xcf, 0x74, 0xa2, 0xa9, 0x50, 0xec, 0x69, 0xaf];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `trigger_panic`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_TRIGGER_PANIC: [u8; 32] = [0x9d, 0xde, 0xb1, 0x57, 0x24, 0x52, 0x20, 0xc2, 0x86, 0x27, 0xfe, 0x92, 0xbd, 0x39, 0x5e, 0xb2, 0x18, 0x6a, 0x89, 0x0e, 0x0e, 0x30, 0x67, 0x74, 0x63, 0x73, 0x27, 0x5c, 0xf1, 0xf5, 0x12, 0xba];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `burst_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_BURST_EVENT: [u8; 32] = [0x2f, 0x9a, 0x49, 0xd4, 0x96, 0xae, 0x17, 0xea, 0xf5, 0x2a, 0xea, 0xd9, 0x74, 0x0e, 0xf2, 0x63, 0x15, 0x86, 0xa9, 0x25, 0x8b, 0x2e, 0xe6, 0x01, 0x47, 0xba, 0x61, 0x30, 0x13, 0x65, 0x1c, 0x09];

/// A request for a route or a lease to the contract, with access to all of it.
pub fn route_request() -> sdk__::lease::RouteRequest {
    sdk__::lease::RouteRequest::new(CONTRACT_ROOT, SCHEMA_RESPONSE)
}

/// Typed consumer client over a materialized [`sdk__::consumer::Route`], or over a
/// [`sdk__::lease::RouteLease`], which keeps the route open and makes a refused call once more.
#[derive(Clone, Debug)]
pub struct Client<T = sdk__::consumer::Route> {
    on: T,
}

impl Client {
    /// Borrows the underlying route handle.
    pub fn route(&self) -> &sdk__::consumer::Route { &self.on }
}

impl Client<sdk__::lease::RouteLease> {
    /// Borrows the underlying lease.
    pub fn lease(&self) -> &sdk__::lease::RouteLease { &self.on }
}

#[rustfmt::skip]
impl<T: sdk__::consumer::Callee> Client<T> {
    /// Over a materialized route, or a lease.
    pub fn new(on: T) -> Self { Self { on } }

    /// Blocking call to `capabilities` (`conform_probe.capabilities`).
    pub fn capabilities(&self, request: &t__::conform_probe::CapabilitiesRequest) -> ::core::result::Result<t__::conform_probe::CapabilitiesResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::conform_probe::CapabilitiesRequest, t__::conform_probe::CapabilitiesResponse>("capabilities", request, false, false)
    }

    /// Asynchronous future call to `capabilities` (`conform_probe.capabilities`).
    pub fn capabilities_async(&self, request: &t__::conform_probe::CapabilitiesRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::conform_probe::CapabilitiesResponse> {
        self.on.call_async_typed::<t__::conform_probe::CapabilitiesRequest, t__::conform_probe::CapabilitiesResponse>("capabilities", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `capabilities` (`conform_probe.capabilities`).
    pub fn prepare_capabilities(&self, request: &t__::conform_probe::CapabilitiesRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::conform_probe::CapabilitiesResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::conform_probe::CapabilitiesRequest, t__::conform_probe::CapabilitiesResponse>("capabilities", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `counts` (`conform_probe.counts`).
    pub fn counts(&self, request: &t__::conform_probe::CountsRequest) -> ::core::result::Result<t__::conform_probe::CountsResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::conform_probe::CountsRequest, t__::conform_probe::CountsResponse>("counts", request, false, false)
    }

    /// Asynchronous future call to `counts` (`conform_probe.counts`).
    pub fn counts_async(&self, request: &t__::conform_probe::CountsRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::conform_probe::CountsResponse> {
        self.on.call_async_typed::<t__::conform_probe::CountsRequest, t__::conform_probe::CountsResponse>("counts", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `counts` (`conform_probe.counts`).
    pub fn prepare_counts(&self, request: &t__::conform_probe::CountsRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::conform_probe::CountsResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::conform_probe::CountsRequest, t__::conform_probe::CountsResponse>("counts", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `hold_gate` (`conform_probe.hold_gate`).
    pub fn hold_gate(&self, request: &t__::conform_probe::HoldGateRequest) -> ::core::result::Result<t__::conform_probe::HoldGateResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::conform_probe::HoldGateRequest, t__::conform_probe::HoldGateResponse>("hold_gate", request, false, false)
    }

    /// Asynchronous future call to `hold_gate` (`conform_probe.hold_gate`).
    pub fn hold_gate_async(&self, request: &t__::conform_probe::HoldGateRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::conform_probe::HoldGateResponse> {
        self.on.call_async_typed::<t__::conform_probe::HoldGateRequest, t__::conform_probe::HoldGateResponse>("hold_gate", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `hold_gate` (`conform_probe.hold_gate`).
    pub fn prepare_hold_gate(&self, request: &t__::conform_probe::HoldGateRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::conform_probe::HoldGateResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::conform_probe::HoldGateRequest, t__::conform_probe::HoldGateResponse>("hold_gate", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `lane_job` (`conform_probe.lane_job`).
    pub fn lane_job(&self, request: &t__::conform_probe::LaneJobRequest) -> ::core::result::Result<t__::conform_probe::LaneJobResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::conform_probe::LaneJobRequest, t__::conform_probe::LaneJobResponse>("lane_job", request, false, false)
    }

    /// Asynchronous future call to `lane_job` (`conform_probe.lane_job`).
    pub fn lane_job_async(&self, request: &t__::conform_probe::LaneJobRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::conform_probe::LaneJobResponse> {
        self.on.call_async_typed::<t__::conform_probe::LaneJobRequest, t__::conform_probe::LaneJobResponse>("lane_job", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `lane_job` (`conform_probe.lane_job`).
    pub fn prepare_lane_job(&self, request: &t__::conform_probe::LaneJobRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::conform_probe::LaneJobResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::conform_probe::LaneJobRequest, t__::conform_probe::LaneJobResponse>("lane_job", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `publish_burst` (`conform_probe.publish_burst`).
    pub fn publish_burst(&self, request: &t__::conform_probe::PublishBurstRequest) -> ::core::result::Result<t__::conform_probe::PublishBurstResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::conform_probe::PublishBurstRequest, t__::conform_probe::PublishBurstResponse>("publish_burst", request, false, false)
    }

    /// Asynchronous future call to `publish_burst` (`conform_probe.publish_burst`).
    pub fn publish_burst_async(&self, request: &t__::conform_probe::PublishBurstRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::conform_probe::PublishBurstResponse> {
        self.on.call_async_typed::<t__::conform_probe::PublishBurstRequest, t__::conform_probe::PublishBurstResponse>("publish_burst", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `publish_burst` (`conform_probe.publish_burst`).
    pub fn prepare_publish_burst(&self, request: &t__::conform_probe::PublishBurstRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::conform_probe::PublishBurstResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::conform_probe::PublishBurstRequest, t__::conform_probe::PublishBurstResponse>("publish_burst", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `release_gate` (`conform_probe.release_gate`).
    pub fn release_gate(&self, request: &t__::conform_probe::ReleaseGateRequest) -> ::core::result::Result<t__::conform_probe::ReleaseGateResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::conform_probe::ReleaseGateRequest, t__::conform_probe::ReleaseGateResponse>("release_gate", request, false, false)
    }

    /// Asynchronous future call to `release_gate` (`conform_probe.release_gate`).
    pub fn release_gate_async(&self, request: &t__::conform_probe::ReleaseGateRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::conform_probe::ReleaseGateResponse> {
        self.on.call_async_typed::<t__::conform_probe::ReleaseGateRequest, t__::conform_probe::ReleaseGateResponse>("release_gate", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `release_gate` (`conform_probe.release_gate`).
    pub fn prepare_release_gate(&self, request: &t__::conform_probe::ReleaseGateRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::conform_probe::ReleaseGateResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::conform_probe::ReleaseGateRequest, t__::conform_probe::ReleaseGateResponse>("release_gate", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `trigger_panic` (`conform_probe.trigger_panic`).
    pub fn trigger_panic(&self, request: &t__::conform_probe::TriggerPanicRequest) -> ::core::result::Result<t__::conform_probe::TriggerPanicResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::conform_probe::TriggerPanicRequest, t__::conform_probe::TriggerPanicResponse>("trigger_panic", request, false, false)
    }

    /// Asynchronous future call to `trigger_panic` (`conform_probe.trigger_panic`).
    pub fn trigger_panic_async(&self, request: &t__::conform_probe::TriggerPanicRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::conform_probe::TriggerPanicResponse> {
        self.on.call_async_typed::<t__::conform_probe::TriggerPanicRequest, t__::conform_probe::TriggerPanicResponse>("trigger_panic", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `trigger_panic` (`conform_probe.trigger_panic`).
    pub fn prepare_trigger_panic(&self, request: &t__::conform_probe::TriggerPanicRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::conform_probe::TriggerPanicResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::conform_probe::TriggerPanicRequest, t__::conform_probe::TriggerPanicResponse>("trigger_panic", request, timeout_ms, false, false, on_done)
    }

    /// Subscribes to event `conform_probe.burst_event` (G339 1024 delivery bound).
    pub fn subscribe_burst_event(&self, on_event: impl ::core::ops::Fn(t__::conform_probe::BurstEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::conform_probe::BurstEvent>(on_event, on_end)
    }

}
