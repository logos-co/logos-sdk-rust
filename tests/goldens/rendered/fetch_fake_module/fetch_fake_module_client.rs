// fetch_fake_module_client.rs: typed consumer client for module fetch_fake_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of fetch_fake_module_types. Do not edit.
// Not here: the interface `lcn.storage_fetch`. Its client is rendered from its own description.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::fetch_fake_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x4d, 0xd2, 0xfa, 0xdd, 0x62, 0x34, 0x5a, 0xc8, 0x90, 0x07, 0xb2, 0x52, 0x4a, 0x12, 0x2f, 0xca, 0x82, 0xa6, 0x3e, 0x13, 0x4e, 0x67, 0x0b, 0xe9, 0x2a, 0x30, 0x75, 0x26, 0xa8, 0x0d, 0x78, 0x45];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x04\x0e; -- metadata --\n\
    _module = \"fetch_fake_module\"\n\
    _implements = [\n\
    \x20 h\'09f784c92559ee90dcbf3a47248fdaaf64abbfc29b766dc511edbd9587e72429\',\n\
    ]\n\
    \n\
    ; The reference fake provider of `lcn.storage_fetch` (DECISIONS G395; the\n\
    ; SDK\'s docs/STORAGE-FETCH.md). `_implements` names the contract\'s root, and\n\
    ; acceptance fails when that root changes and this literal does not. Objects\n\
    ; derive from their locators; these methods set what the contract only\n\
    ; reports.\n\
    \n\
    ; Moves to `readiness`, publishing `fetch_readiness_changed_event` when it\n\
    ; changes; `held` are the locators served while not `ready`.\n\
    fetch_fake.set_readiness_request = {\n\
    \x20 readiness: \"starting\" / \"ready\" / \"offline\",\n\
    \x20 held: [* bstr .size (1..4096)],\n\
    }\n\
    \n\
    fetch_fake.set_readiness_response = {}\n\
    \n\
    ; For one locator: answer `unavailable` to its next `unavailable` reads and\n\
    ; stats, and hold each read `delay_ms` milliseconds before it answers.\n\
    fetch_fake.set_fault_request = {\n\
    \x20 object: bstr .size (1..4096),\n\
    \x20 unavailable: uint32,\n\
    \x20 delay_ms: uint32,\n\
    }\n\
    \n\
    fetch_fake.set_fault_response = {}\n\
    qinterface_schemas\x81\xa3hdocumenty\x05\xbc; -- metadata --\n\
    _interface = \"lcn.storage_fetch\"\n\
    \n\
    ; How a Logos Storage provider serves package objects to the Package Manager\n\
    ; (DECISIONS G91, G136, G395; PACKAGE MANAGER l.854-858, l.1453-1458).\n\
    ; The SDK\'s docs/STORAGE-FETCH.md documents it.\n\
    \n\
    ; An LGX source\'s `object` or `provenance_object`, as the catalog gives it.\n\
    ; Opaque to the Package Manager; each provider documents its encoding.\n\
    lcn.storage_fetch.locator = bstr .size (1..4096)\n\
    \n\
    lcn.storage_fetch.readiness = \"starting\" / \"ready\" / \"offline\"\n\
    \n\
    lcn.storage_fetch.failure = {\n\
    \x20 code: \"invalid-length\" / \"invalid-locator\" / \"not-ready\" / \"unavailable\" / \"out-of-range\",\n\
    \x20 ? detail: tstr .size (1..256),\n\
    }\n\
    \n\
    lcn.storage_fetch.stat_object_request = {\n\
    \x20 object: lcn.storage_fetch.locator,\n\
    }\n\
    \n\
    lcn.storage_fetch.stat_object_response =\n\
    \x20 { size: uint64 } /\n\
    \x20 { failure: lcn.storage_fetch.failure }\n\
    \n\
    ; `length` is 1..1048576 by rule (STORAGE-FETCH.md); a schema cannot bound\n\
    ; an integer outside the prelude aliases (INTERFACE l.446-458).\n\
    lcn.storage_fetch.read_object_request = {\n\
    \x20 object: lcn.storage_fetch.locator,\n\
    \x20 offset: uint64,\n\
    \x20 length: uint32,\n\
    }\n\
    \n\
    lcn.storage_fetch.read_object_response =\n\
    \x20 { data: bstr .size (0..1048576) } /\n\
    \x20 { failure: lcn.storage_fetch.failure }\n\
    \n\
    lcn.storage_fetch.fetch_readiness_request = {}\n\
    \n\
    lcn.storage_fetch.fetch_readiness_response = {\n\
    \x20 readiness: lcn.storage_fetch.readiness,\n\
    }\n\
    \n\
    lcn.storage_fetch.fetch_readiness_changed_event = {\n\
    \x20 readiness: lcn.storage_fetch.readiness,\n\
    }\n\
    inamespaceqlcn.storage_fetchjcommitment\xa4jhash_suitex\x1blogos.hash-suite.blake3-256kschema_rootX \t\xf7\x84\xc9%Y\xee\x90\xdc\xbf:G$\x8f\xda\xafd\xab\xbf\xc2\x9bvm\xc5\x11\xed\xbd\x95\x87\xe7$)lhash_profilex\'logos.hash-profile.2026-08.choice-indexpcommitment_modelx\x1elogos.commitment-model.2026-10rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `set_fault`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_SET_FAULT: [u8; 32] = [0x50, 0x4a, 0xa9, 0xb6, 0x7e, 0x02, 0x5a, 0x2e, 0x9c, 0xa3, 0xef, 0x82, 0x4b, 0xeb, 0x88, 0x7d, 0xa0, 0xee, 0x8c, 0xe2, 0x49, 0x53, 0xce, 0x36, 0x09, 0x94, 0x29, 0x73, 0xa9, 0x51, 0x83, 0x5b];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `set_readiness`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_SET_READINESS: [u8; 32] = [0xba, 0x42, 0x87, 0x86, 0x13, 0x7d, 0xf7, 0xf1, 0x1b, 0x7b, 0xce, 0x9a, 0xa0, 0x0d, 0x2c, 0x58, 0x5b, 0x23, 0x39, 0xa6, 0xb2, 0x22, 0x97, 0x99, 0x02, 0xed, 0xd1, 0xf6, 0x49, 0xa2, 0x2a, 0x0a];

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

    /// Blocking call to `set_fault` (`fetch_fake.set_fault`).
    pub fn set_fault(&self, request: &t__::fetch_fake::SetFaultRequest) -> ::core::result::Result<t__::fetch_fake::SetFaultResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::fetch_fake::SetFaultRequest, t__::fetch_fake::SetFaultResponse>("set_fault", request, false, false)
    }

    /// Asynchronous future call to `set_fault` (`fetch_fake.set_fault`).
    pub fn set_fault_async(&self, request: &t__::fetch_fake::SetFaultRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::fetch_fake::SetFaultResponse> {
        self.on.call_async_typed::<t__::fetch_fake::SetFaultRequest, t__::fetch_fake::SetFaultResponse>("set_fault", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `set_fault` (`fetch_fake.set_fault`).
    pub fn prepare_set_fault(&self, request: &t__::fetch_fake::SetFaultRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::fetch_fake::SetFaultResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::fetch_fake::SetFaultRequest, t__::fetch_fake::SetFaultResponse>("set_fault", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `set_readiness` (`fetch_fake.set_readiness`).
    pub fn set_readiness(&self, request: &t__::fetch_fake::SetReadinessRequest) -> ::core::result::Result<t__::fetch_fake::SetReadinessResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::fetch_fake::SetReadinessRequest, t__::fetch_fake::SetReadinessResponse>("set_readiness", request, false, false)
    }

    /// Asynchronous future call to `set_readiness` (`fetch_fake.set_readiness`).
    pub fn set_readiness_async(&self, request: &t__::fetch_fake::SetReadinessRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::fetch_fake::SetReadinessResponse> {
        self.on.call_async_typed::<t__::fetch_fake::SetReadinessRequest, t__::fetch_fake::SetReadinessResponse>("set_readiness", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `set_readiness` (`fetch_fake.set_readiness`).
    pub fn prepare_set_readiness(&self, request: &t__::fetch_fake::SetReadinessRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::fetch_fake::SetReadinessResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::fetch_fake::SetReadinessRequest, t__::fetch_fake::SetReadinessResponse>("set_readiness", request, timeout_ms, false, false, on_done)
    }

}
