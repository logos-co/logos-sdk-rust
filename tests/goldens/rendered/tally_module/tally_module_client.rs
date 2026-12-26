// tally_module_client.rs: typed consumer client for module tally_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of tally_module_types. Do not edit.
// Not here: the interface `metrics_provider`. Its client is rendered from its own description.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::tally_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x2b, 0xa3, 0x74, 0x43, 0x48, 0x95, 0xc7, 0x17, 0xd7, 0xe4, 0x57, 0xf2, 0x54, 0x6b, 0x32, 0xbf, 0x6b, 0xb3, 0xa2, 0xfc, 0x1f, 0x8f, 0x59, 0x1a, 0x26, 0x38, 0xa0, 0xba, 0x82, 0xe0, 0xfc, 0x7d];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x02%; -- metadata --\n\
    _module = \"tally_module\"\n\
    _implements = [\n\
    \x20 h\'6abd62efd7835d78114f988733977d9d766c9cce56aef7e8b117c45b2955fc22\',\n\
    ]\n\
    \n\
    ; Input for tests/generated/tally_module_*: a types-only primary document with\n\
    ; an implemented callable interface (INTERFACE l.2839; DECISIONS G339), the\n\
    ; \xc2\xa73.9.2 `metrics_provider` (spec/mirrors/IFC/3.9.2.interface.cddl).\n\
    ; `_implements` is the \xc2\xa73.9.2 module\'s literal (spec/mirrors/IFC/3.9.2.module.cddl),\n\
    ; and acceptance fails when that interface\'s root changes and this literal does not.\n\
    \n\
    tally.step = uint64\n\
    qinterface_schemas\x81\xa3hdocumentx\x94; -- metadata --\n\
    _interface = \"metrics_provider\"\n\
    \n\
    metrics_provider.snapshot_request = {}\n\
    \n\
    metrics_provider.snapshot_response = {\n\
    \x20 count: uint64,\n\
    }\n\
    inamespacepmetrics_providerjcommitment\xa4jhash_suitex\x1blogos.hash-suite.blake3-256kschema_rootX j\xbdb\xef\xd7\x83]x\x11O\x98\x873\x97}\x9dvl\x9c\xceV\xae\xf7\xe8\xb1\x17\xc4[)U\xfc\"lhash_profilex\'logos.hash-profile.2026-08.choice-indexpcommitment_modelx\x1elogos.commitment-model.2026-10rsupporting_schemas\x80";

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
