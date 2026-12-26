// lcn_NS_storage_fetch_client.rs: typed consumer client for interface lcn.storage_fetch, rendered by logos-sdk-gen
// from description format version 1. A sibling of lcn_NS_storage_fetch_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::lcn_NS_storage_fetch_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x09, 0xf7, 0x84, 0xc9, 0x25, 0x59, 0xee, 0x90, 0xdc, 0xbf, 0x3a, 0x47, 0x24, 0x8f, 0xda, 0xaf, 0x64, 0xab, 0xbf, 0xc2, 0x9b, 0x76, 0x6d, 0xc5, 0x11, 0xed, 0xbd, 0x95, 0x87, 0xe7, 0x24, 0x29];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x05\xbc; -- metadata --\n\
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
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `fetch_readiness`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_FETCH_READINESS: [u8; 32] = [0x57, 0xc9, 0x9c, 0xda, 0xc7, 0x74, 0xcf, 0xd3, 0x0b, 0xdd, 0x6b, 0x4b, 0x66, 0x0a, 0xcc, 0xab, 0x99, 0x88, 0x0c, 0x88, 0xf9, 0x2c, 0xad, 0xbc, 0xbf, 0xea, 0xbd, 0x17, 0x6a, 0xe1, 0x17, 0xbc];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `read_object`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_READ_OBJECT: [u8; 32] = [0x41, 0x8d, 0x34, 0xe8, 0x32, 0xad, 0x67, 0xe1, 0xcd, 0x8d, 0x70, 0x05, 0x84, 0x9c, 0x23, 0xc7, 0xd9, 0x99, 0xbb, 0xe7, 0xfe, 0xd2, 0x3b, 0xcb, 0x21, 0x69, 0x9a, 0xf2, 0xf5, 0xee, 0xa3, 0x06];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `stat_object`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_STAT_OBJECT: [u8; 32] = [0xcc, 0x09, 0xbe, 0xfb, 0xc4, 0x12, 0x82, 0x9d, 0xec, 0x5e, 0xc0, 0x76, 0x57, 0xe7, 0x1a, 0x51, 0xde, 0x1c, 0xf8, 0x49, 0x7d, 0xaa, 0xfb, 0x99, 0xbe, 0xc7, 0x35, 0x68, 0x55, 0x0d, 0x95, 0xb6];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `fetch_readiness_changed_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_FETCH_READINESS_CHANGED_EVENT: [u8; 32] = [0x41, 0x07, 0x3c, 0xd8, 0xd0, 0x1b, 0x1d, 0xc9, 0xf3, 0xa6, 0xec, 0xa8, 0x73, 0xf2, 0xb9, 0xe4, 0x19, 0x69, 0x98, 0x4b, 0x89, 0x16, 0x3e, 0x2f, 0x57, 0x61, 0xd5, 0x38, 0x43, 0x5f, 0x33, 0x89];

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

    /// Blocking call to `fetch_readiness` (`lcn.storage_fetch.fetch_readiness`).
    pub fn fetch_readiness(&self, request: &t__::lcn::storage_fetch::FetchReadinessRequest) -> ::core::result::Result<t__::lcn::storage_fetch::FetchReadinessResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::lcn::storage_fetch::FetchReadinessRequest, t__::lcn::storage_fetch::FetchReadinessResponse>("fetch_readiness", request, false, false)
    }

    /// Asynchronous future call to `fetch_readiness` (`lcn.storage_fetch.fetch_readiness`).
    pub fn fetch_readiness_async(&self, request: &t__::lcn::storage_fetch::FetchReadinessRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::lcn::storage_fetch::FetchReadinessResponse> {
        self.on.call_async_typed::<t__::lcn::storage_fetch::FetchReadinessRequest, t__::lcn::storage_fetch::FetchReadinessResponse>("fetch_readiness", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `fetch_readiness` (`lcn.storage_fetch.fetch_readiness`).
    pub fn prepare_fetch_readiness(&self, request: &t__::lcn::storage_fetch::FetchReadinessRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::lcn::storage_fetch::FetchReadinessResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::lcn::storage_fetch::FetchReadinessRequest, t__::lcn::storage_fetch::FetchReadinessResponse>("fetch_readiness", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `read_object` (`lcn.storage_fetch.read_object`).
    pub fn read_object(&self, request: &t__::lcn::storage_fetch::ReadObjectRequest) -> ::core::result::Result<t__::lcn::storage_fetch::ReadObjectResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::lcn::storage_fetch::ReadObjectRequest, t__::lcn::storage_fetch::ReadObjectResponse>("read_object", request, false, false)
    }

    /// Asynchronous future call to `read_object` (`lcn.storage_fetch.read_object`).
    pub fn read_object_async(&self, request: &t__::lcn::storage_fetch::ReadObjectRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::lcn::storage_fetch::ReadObjectResponse> {
        self.on.call_async_typed::<t__::lcn::storage_fetch::ReadObjectRequest, t__::lcn::storage_fetch::ReadObjectResponse>("read_object", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `read_object` (`lcn.storage_fetch.read_object`).
    pub fn prepare_read_object(&self, request: &t__::lcn::storage_fetch::ReadObjectRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::lcn::storage_fetch::ReadObjectResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::lcn::storage_fetch::ReadObjectRequest, t__::lcn::storage_fetch::ReadObjectResponse>("read_object", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `stat_object` (`lcn.storage_fetch.stat_object`).
    pub fn stat_object(&self, request: &t__::lcn::storage_fetch::StatObjectRequest) -> ::core::result::Result<t__::lcn::storage_fetch::StatObjectResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::lcn::storage_fetch::StatObjectRequest, t__::lcn::storage_fetch::StatObjectResponse>("stat_object", request, false, false)
    }

    /// Asynchronous future call to `stat_object` (`lcn.storage_fetch.stat_object`).
    pub fn stat_object_async(&self, request: &t__::lcn::storage_fetch::StatObjectRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::lcn::storage_fetch::StatObjectResponse> {
        self.on.call_async_typed::<t__::lcn::storage_fetch::StatObjectRequest, t__::lcn::storage_fetch::StatObjectResponse>("stat_object", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `stat_object` (`lcn.storage_fetch.stat_object`).
    pub fn prepare_stat_object(&self, request: &t__::lcn::storage_fetch::StatObjectRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::lcn::storage_fetch::StatObjectResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::lcn::storage_fetch::StatObjectRequest, t__::lcn::storage_fetch::StatObjectResponse>("stat_object", request, timeout_ms, false, false, on_done)
    }

    /// Subscribes to event `lcn.storage_fetch.fetch_readiness_changed_event` (G339 1024 delivery bound).
    pub fn subscribe_fetch_readiness_changed_event(&self, on_event: impl ::core::ops::Fn(t__::lcn::storage_fetch::FetchReadinessChangedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::lcn::storage_fetch::FetchReadinessChangedEvent>(on_event, on_end)
    }

}
