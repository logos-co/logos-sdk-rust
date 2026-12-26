// gauge_client.rs: typed consumer client for interface gauge, rendered by logos-sdk-gen
// from description format version 1. A sibling of gauge_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::gauge_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x4d, 0xee, 0x24, 0x36, 0x12, 0xb4, 0x93, 0xaa, 0xe1, 0x4c, 0x4e, 0x83, 0x30, 0x67, 0x82, 0xd5, 0x93, 0x5f, 0x3f, 0x75, 0x48, 0x14, 0x9b, 0xfe, 0x35, 0x07, 0xaf, 0x1d, 0xf3, 0x01, 0xa0, 0xac];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x01\x89; -- metadata --\n\
    _interface = \"gauge\"\n\
    \n\
    ; Input for tests/generated/gauge_module_*: an interface that declares only\n\
    ; events (INTERFACE l.2839), implemented by `gauge_module` with no primary\n\
    ; document (DECISIONS G339). It extends gauge_interface_v1.cddl beside it\n\
    ; with `gauge.alarm_event`.\n\
    \n\
    gauge.level_event = {\n\
    \x20 level: uint64,\n\
    }\n\
    \n\
    gauge.alarm_event = {\n\
    \x20 level: uint64,\n\
    \x20 bound: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of event `alarm_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_ALARM_EVENT: [u8; 32] = [0x13, 0x2f, 0x20, 0x3b, 0xda, 0x4f, 0xd2, 0x49, 0xfa, 0x26, 0x42, 0xe1, 0x7c, 0x5d, 0x94, 0xef, 0x78, 0xdd, 0x83, 0x57, 0xc2, 0x90, 0x54, 0x0c, 0x2e, 0x21, 0x8e, 0xc7, 0x2a, 0xac, 0x6c, 0x66];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `level_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_LEVEL_EVENT: [u8; 32] = [0x02, 0x68, 0x78, 0xe7, 0x91, 0xa8, 0x79, 0x48, 0x68, 0xe9, 0x2f, 0x89, 0xad, 0x5f, 0x2d, 0x3f, 0xc2, 0x3d, 0x50, 0x00, 0x73, 0x0c, 0x87, 0xea, 0x4c, 0xf8, 0x37, 0xbf, 0x26, 0x29, 0x22, 0xe1];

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

    /// Subscribes to event `gauge.alarm_event` (G339 1024 delivery bound).
    pub fn subscribe_alarm_event(&self, on_event: impl ::core::ops::Fn(t__::gauge::AlarmEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::gauge::AlarmEvent>(on_event, on_end)
    }

    /// Subscribes to event `gauge.level_event` (G339 1024 delivery bound).
    pub fn subscribe_level_event(&self, on_event: impl ::core::ops::Fn(t__::gauge::LevelEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::gauge::LevelEvent>(on_event, on_end)
    }

}
