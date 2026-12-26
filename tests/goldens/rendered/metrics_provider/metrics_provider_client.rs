// metrics_provider_client.rs: typed consumer client for interface metrics_provider, rendered by logos-sdk-gen
// from description format version 1. A sibling of metrics_provider_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::metrics_provider_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x6a, 0xbd, 0x62, 0xef, 0xd7, 0x83, 0x5d, 0x78, 0x11, 0x4f, 0x98, 0x87, 0x33, 0x97, 0x7d, 0x9d, 0x76, 0x6c, 0x9c, 0xce, 0x56, 0xae, 0xf7, 0xe8, 0xb1, 0x17, 0xc4, 0x5b, 0x29, 0x55, 0xfc, 0x22];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemax\x94; -- metadata --\n\
    _interface = \"metrics_provider\"\n\
    \n\
    metrics_provider.snapshot_request = {}\n\
    \n\
    metrics_provider.snapshot_response = {\n\
    \x20 count: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `snapshot`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_SNAPSHOT: [u8; 32] = [0x43, 0xe3, 0x04, 0x9f, 0x78, 0xdb, 0x6e, 0xd9, 0x10, 0x42, 0xcf, 0x4c, 0x82, 0x59, 0x11, 0x4e, 0xcc, 0xc6, 0xed, 0x11, 0xf2, 0x4a, 0x7e, 0xbc, 0xb4, 0x62, 0xe2, 0xf6, 0xc1, 0x07, 0x6d, 0x25];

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

    /// Blocking call to `snapshot` (`metrics_provider.snapshot`).
    pub fn snapshot(&self, request: &t__::metrics_provider::SnapshotRequest) -> ::core::result::Result<t__::metrics_provider::SnapshotResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::metrics_provider::SnapshotRequest, t__::metrics_provider::SnapshotResponse>("snapshot", request, false, false)
    }

    /// Asynchronous future call to `snapshot` (`metrics_provider.snapshot`).
    pub fn snapshot_async(&self, request: &t__::metrics_provider::SnapshotRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::metrics_provider::SnapshotResponse> {
        self.on.call_async_typed::<t__::metrics_provider::SnapshotRequest, t__::metrics_provider::SnapshotResponse>("snapshot", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `snapshot` (`metrics_provider.snapshot`).
    pub fn prepare_snapshot(&self, request: &t__::metrics_provider::SnapshotRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::metrics_provider::SnapshotResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::metrics_provider::SnapshotRequest, t__::metrics_provider::SnapshotResponse>("snapshot", request, timeout_ms, false, false, on_done)
    }

}
