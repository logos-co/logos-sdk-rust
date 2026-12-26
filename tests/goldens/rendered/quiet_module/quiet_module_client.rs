// quiet_module_client.rs: typed consumer client for module quiet_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of quiet_module_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::quiet_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0xbe, 0xb5, 0x78, 0xdb, 0x0d, 0x17, 0x38, 0xc5, 0xc7, 0x4f, 0xd4, 0x03, 0x72, 0xb2, 0xc5, 0xe0, 0x3c, 0x45, 0x7b, 0xb0, 0x98, 0x3a, 0x03, 0x4f, 0x10, 0x48, 0xe0, 0xdb, 0xbd, 0x22, 0x08, 0xdc];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x01\x05; -- metadata --\n\
    _module = \"quiet_module\"\n\
    \n\
    ; Input for tests/generated/quiet_module_*: a module that exposes no method,\n\
    ; configured with the SDK\'s logos_sdk/testing/fixtures/tuner_config.cddl at\n\
    ; startup only (CONFIG \xc2\xa76; DECISIONS I87).\n\
    \n\
    hush.level = uint32\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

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

}
