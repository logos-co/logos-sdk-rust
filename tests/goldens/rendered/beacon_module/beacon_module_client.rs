// beacon_module_client.rs: typed consumer client for module beacon_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of beacon_module_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::beacon_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x86, 0xc7, 0xad, 0x33, 0x6f, 0xb2, 0x74, 0x91, 0xc3, 0x2f, 0xca, 0x36, 0x7b, 0xe3, 0x69, 0xf0, 0xc6, 0xff, 0x42, 0xbe, 0x83, 0xe3, 0x53, 0x10, 0x12, 0x29, 0xa0, 0x5e, 0x86, 0x9f, 0x68, 0x36];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemax\xe6; -- metadata --\n\
    _module = \"beacon_module\"\n\
    \n\
    ; Input for logos_sdk/testing/generated/beacon_module_*: a provider whose\n\
    ; contract set declares one event and no method (INTERFACE \xc2\xa72.6).\n\
    \n\
    beacon.flashed_event = {\n\
    \x20 count: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of event `flashed_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_FLASHED_EVENT: [u8; 32] = [0xba, 0x1a, 0xb0, 0xd6, 0x29, 0x64, 0x9c, 0x02, 0x31, 0x25, 0xe0, 0x6a, 0x10, 0xc8, 0xe9, 0x57, 0x27, 0x02, 0x03, 0x44, 0x82, 0x31, 0xb7, 0x98, 0x04, 0x4e, 0xde, 0x3b, 0x76, 0xba, 0x8b, 0xe2];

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

    /// Subscribes to event `beacon.flashed_event` (G339 1024 delivery bound).
    pub fn subscribe_flashed_event(&self, on_event: impl ::core::ops::Fn(t__::beacon::FlashedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::beacon::FlashedEvent>(on_event, on_end)
    }

}
