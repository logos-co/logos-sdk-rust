// watch_module_client.rs: typed consumer client for module watch_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of watch_module_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::watch_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x95, 0x1d, 0x28, 0x30, 0x7a, 0x56, 0x6c, 0x63, 0x6b, 0xdb, 0xec, 0x56, 0xa4, 0x85, 0x29, 0x6c, 0x02, 0xc6, 0xd4, 0x78, 0xea, 0x8b, 0x7c, 0x76, 0xc1, 0x23, 0xdd, 0xcb, 0x36, 0x63, 0x12, 0xac];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x02W; -- metadata --\n\
    _module = \"watch_module\"\n\
    \n\
    ; Input for sdk/src/logos_sdk/testing/generated/watch_module_*: a plain-kit\n\
    ; consumer of `meter_module` (spec/mirrors/IFC/3.9.1.module.cddl), proven\n\
    ; against the consumer stand-in (logos_sdk/testing/standin; SDK-2a, I181). `probe` drives\n\
    ; the kit by `op` (watch_impl.nim lists them); `code` is the kit\'s outcome,\n\
    ; `value` and `note` what the op reads.\n\
    \n\
    watch.probe_request = {\n\
    \x20 op: uint32,\n\
    \x20 route: uint32,\n\
    \x20 slot: uint32,\n\
    \x20 channel: uint32,\n\
    \x20 value: uint64,\n\
    }\n\
    \n\
    watch.probe_response = {\n\
    \x20 code: uint32,\n\
    \x20 value: uint64,\n\
    \x20 note: tstr .size (0..512),\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `probe`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_PROBE: [u8; 32] = [0xa7, 0x0e, 0x92, 0xb5, 0xc9, 0x2c, 0x29, 0x4c, 0x1f, 0x35, 0x78, 0xc4, 0x76, 0x64, 0x4a, 0x7a, 0x00, 0xae, 0x4d, 0x83, 0xf3, 0xf7, 0xd6, 0x19, 0x66, 0x07, 0x82, 0x08, 0x0e, 0xbc, 0x67, 0x3b];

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

    /// Blocking call to `probe` (`watch.probe`).
    pub fn probe(&self, request: &t__::watch::ProbeRequest) -> ::core::result::Result<t__::watch::ProbeResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::watch::ProbeRequest, t__::watch::ProbeResponse>("probe", request, false, false)
    }

    /// Asynchronous future call to `probe` (`watch.probe`).
    pub fn probe_async(&self, request: &t__::watch::ProbeRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::watch::ProbeResponse> {
        self.on.call_async_typed::<t__::watch::ProbeRequest, t__::watch::ProbeResponse>("probe", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `probe` (`watch.probe`).
    pub fn prepare_probe(&self, request: &t__::watch::ProbeRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::watch::ProbeResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::watch::ProbeRequest, t__::watch::ProbeResponse>("probe", request, timeout_ms, false, false, on_done)
    }

}
