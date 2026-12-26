// tuner_module_client.rs: typed consumer client for module tuner_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of tuner_module_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::tuner_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x4b, 0xad, 0x93, 0x57, 0x6e, 0x14, 0x38, 0xd3, 0x96, 0x37, 0x15, 0x3a, 0x74, 0xf5, 0xfd, 0xdc, 0x58, 0x6c, 0x41, 0x6c, 0x44, 0x5f, 0x2d, 0xb4, 0x57, 0xf0, 0x24, 0x26, 0x86, 0xb3, 0x7f, 0x39];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x01\xe4; -- metadata --\n\
    _module = \"tuner_module\"\n\
    \n\
    ; Input for logos_sdk/testing/generated/tuner_module_*: a provider module\n\
    ; with a configuration (tuner_config.cddl beside it), live-reconfigurable\n\
    ; (CONFIG \xc2\xa72, \xc2\xa76, \xc2\xa78; DECISIONS I87). `now` reports the configuration in\n\
    ; force and how it came.\n\
    \n\
    radio.now_request = {\n\
    \x20 ? verbose: bool,\n\
    }\n\
    \n\
    radio.band = \"am\" / \"fm\"\n\
    \n\
    radio.now_response = {\n\
    \x20 ? band: radio.band,\n\
    \x20 station: tstr,\n\
    \x20 volume: uint32,\n\
    \x20 revision: uint64,\n\
    \x20 applied: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `now`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_NOW: [u8; 32] = [0x1d, 0xa0, 0xa8, 0xa7, 0xdf, 0xac, 0x35, 0xfe, 0xd4, 0x70, 0xb0, 0x7d, 0xe3, 0xa4, 0xc7, 0xc3, 0xec, 0xd3, 0x33, 0x77, 0x11, 0xcb, 0xa8, 0xb6, 0x24, 0xaa, 0xa5, 0x31, 0x5e, 0xc7, 0xf1, 0xa1];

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

    /// Blocking call to `now` (`radio.now`).
    pub fn now(&self, request: &t__::radio::NowRequest) -> ::core::result::Result<t__::radio::NowResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::radio::NowRequest, t__::radio::NowResponse>("now", request, false, false)
    }

    /// Asynchronous future call to `now` (`radio.now`).
    pub fn now_async(&self, request: &t__::radio::NowRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::radio::NowResponse> {
        self.on.call_async_typed::<t__::radio::NowRequest, t__::radio::NowResponse>("now", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `now` (`radio.now`).
    pub fn prepare_now(&self, request: &t__::radio::NowRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::radio::NowResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::radio::NowRequest, t__::radio::NowResponse>("now", request, timeout_ms, false, false, on_done)
    }

}
