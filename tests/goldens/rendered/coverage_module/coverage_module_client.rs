// coverage_module_client.rs: typed consumer client for module coverage_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of coverage_module_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::coverage_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x1c, 0x70, 0xf3, 0xef, 0x30, 0xee, 0x2b, 0xc5, 0x19, 0x55, 0xf1, 0x0b, 0x75, 0x8e, 0xdc, 0x5f, 0x9b, 0x83, 0x42, 0x8f, 0xb9, 0x2b, 0x8f, 0xf4, 0x0a, 0xfb, 0x3c, 0x62, 0xae, 0x26, 0x7e, 0xa0];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x03\xf1; -- metadata --\n\
    _module = \"coverage_module\"\n\
    _sensitive = [\"coverage.mark_request\"]\n\
    \n\
    ; Input for testing/generated/coverage_module.lcnbd (DECISIONS G601; I180):\n\
    ; the parts of the binding description format the other descriptions leave\n\
    ; unused, in a contract of its own so that no other fixture\'s root changes,\n\
    ; and packaged with them so that every renderer renders it. Scalars of width\n\
    ; 8, 16 and 32; a text string of exact size; selection plans that compare with\n\
    ; a bool and with a negative integer, as a map field\'s literal and as the\n\
    ; value\'s own; and a sensitive request.\n\
    \n\
    coverage.widths = {\n\
    \x20 small: uint8,\n\
    \x20 short: int16,\n\
    \x20 word: int32,\n\
    \x20 code: tstr .size 8,\n\
    }\n\
    \n\
    coverage.flag = { on: true, n: uint8 } / { on: false, n: uint8 }\n\
    \n\
    coverage.sign = { sign: -1, v: int16 } / { sign: 1, v: int16 }\n\
    \n\
    coverage.level = -2 / -1 / 0\n\
    \n\
    coverage.mark_request = {\n\
    \x20 widths: coverage.widths,\n\
    \x20 flag: coverage.flag,\n\
    \x20 sign: coverage.sign,\n\
    \x20 level: coverage.level,\n\
    }\n\
    \n\
    coverage.mark_response = {\n\
    \x20 accepted: bool,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `mark`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_MARK: [u8; 32] = [0x92, 0x6f, 0xb5, 0xcd, 0x44, 0xca, 0x8d, 0x21, 0xeb, 0xf4, 0xb7, 0x9a, 0xb4, 0x9b, 0x3b, 0x62, 0xf0, 0xdc, 0x4c, 0x2c, 0x03, 0xff, 0x13, 0x36, 0xe2, 0x9e, 0x2b, 0xea, 0xde, 0x46, 0x4d, 0x23];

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

    /// Blocking call to `mark` (`coverage.mark`).
    pub fn mark(&self, request: &sdk__::wipe::Sensitive<t__::coverage::MarkRequest>) -> ::core::result::Result<t__::coverage::MarkResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::coverage::MarkRequest, t__::coverage::MarkResponse>("mark", request.expose(), true, false)
    }

    /// Asynchronous future call to `mark` (`coverage.mark`).
    pub fn mark_async(&self, request: &sdk__::wipe::Sensitive<t__::coverage::MarkRequest>, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::coverage::MarkResponse> {
        self.on.call_async_typed::<t__::coverage::MarkRequest, t__::coverage::MarkResponse>("mark", request.expose(), timeout_ms, true, false)
    }

    /// Prepares an asynchronous callback call to `mark` (`coverage.mark`).
    pub fn prepare_mark(&self, request: &sdk__::wipe::Sensitive<t__::coverage::MarkRequest>, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::coverage::MarkResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::coverage::MarkRequest, t__::coverage::MarkResponse>("mark", request.expose(), timeout_ms, true, false, on_done)
    }

}
