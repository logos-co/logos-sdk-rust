// ledger_module_client.rs: typed consumer client for module ledger_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of ledger_module_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::ledger_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0xb9, 0xda, 0x5e, 0x4e, 0xc1, 0x8b, 0x6e, 0x50, 0x69, 0x1c, 0x9e, 0x14, 0xb9, 0x21, 0x6f, 0xff, 0xc5, 0x40, 0x5b, 0x72, 0x82, 0x34, 0x1f, 0x94, 0x33, 0x79, 0x4e, 0xa5, 0x5c, 0xa7, 0x11, 0x12];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x04\x1b; -- metadata --\n\
    _module = \"ledger_module\"\n\
    _sensitive = [\"ledger.seal_request\", \"ledger.seal_response\"]\n\
    \n\
    ; Input for logos_sdk/testing/generated/ledger_module_*: a thread-confined\n\
    ; module (DECISIONS G335-G337; ledger_impl.nim). `post` and `probe` have plain\n\
    ; handlers, `wait` an async one, `seal` marks both its payloads (INTERFACE\n\
    ; \xc2\xa71.2.1). Every response names the thread its handler ran on.\n\
    \n\
    ledger.post_request = {\n\
    \x20 key: tstr .size (1..64),\n\
    \x20 amount: uint64,\n\
    }\n\
    \n\
    ledger.post_response = {\n\
    \x20 total: uint64,\n\
    \x20 thread: uint64,\n\
    }\n\
    \n\
    ledger.probe_request = {\n\
    \x20 channel: uint32,\n\
    \x20 value: uint64,\n\
    }\n\
    \n\
    ledger.probe_response = {\n\
    \x20 value: uint64,\n\
    \x20 thread: uint64,\n\
    \x20 note: tstr .size (0..256),\n\
    }\n\
    \n\
    ledger.wait_request = {\n\
    \x20 channel: uint32,\n\
    \x20 millis: uint32,\n\
    \x20 value: uint64,\n\
    }\n\
    \n\
    ledger.wait_response = {\n\
    \x20 value: uint64,\n\
    \x20 thread: uint64,\n\
    \x20 note: tstr .size (0..256),\n\
    }\n\
    \n\
    ledger.seal_request = {\n\
    \x20 secret: bstr .size (1..256),\n\
    }\n\
    \n\
    ledger.seal_response = {\n\
    \x20 sealed: bstr .size (1..256),\n\
    }\n\
    \n\
    ledger.posted_event = {\n\
    \x20 key: tstr .size (1..64),\n\
    \x20 total: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `post`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_POST: [u8; 32] = [0xe0, 0x1a, 0x53, 0x3c, 0x5a, 0x40, 0xb2, 0x85, 0xab, 0xba, 0x43, 0x41, 0x42, 0x39, 0xb7, 0x36, 0xb9, 0x93, 0xad, 0x4a, 0x2b, 0xac, 0x5f, 0x68, 0xc5, 0x19, 0xfd, 0x81, 0x02, 0xb1, 0xf0, 0x70];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `probe`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_PROBE: [u8; 32] = [0x48, 0x1c, 0x2b, 0x0b, 0x9e, 0x95, 0x8a, 0x41, 0xdd, 0x33, 0xd6, 0x61, 0x0b, 0xbe, 0x1e, 0x1b, 0xa8, 0x12, 0x1a, 0xb1, 0x4b, 0x79, 0xea, 0xfd, 0xfa, 0x19, 0xd4, 0xc5, 0x4c, 0xf5, 0xa2, 0xd2];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `seal`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_SEAL: [u8; 32] = [0xcb, 0x24, 0xa0, 0xa8, 0x9b, 0x11, 0x9f, 0x20, 0x06, 0x5a, 0xa8, 0xc6, 0x58, 0x31, 0x79, 0x1e, 0x81, 0xc7, 0xd8, 0x4a, 0xd3, 0x97, 0xbc, 0xfa, 0x39, 0x84, 0xa8, 0x74, 0xf6, 0x73, 0x9b, 0xf1];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `wait`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_WAIT: [u8; 32] = [0x97, 0x60, 0xba, 0x24, 0xe1, 0xe0, 0x49, 0x84, 0xaf, 0x7c, 0xec, 0x84, 0x90, 0xe8, 0xa0, 0x82, 0x9d, 0x03, 0x15, 0xf3, 0x65, 0x6d, 0x98, 0xff, 0x2c, 0x16, 0x60, 0x24, 0xd8, 0x82, 0x15, 0xf6];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `posted_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_POSTED_EVENT: [u8; 32] = [0x04, 0x41, 0xe4, 0x03, 0xdf, 0xcc, 0xbe, 0xc3, 0x9f, 0x11, 0x85, 0x28, 0xf7, 0x9b, 0xb0, 0x31, 0x6d, 0xa7, 0x6b, 0xcc, 0x68, 0x40, 0x6b, 0x7f, 0xbe, 0x47, 0xdf, 0x12, 0xa3, 0xeb, 0xd2, 0x0c];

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

    /// Blocking call to `post` (`ledger.post`).
    pub fn post(&self, request: &t__::ledger::PostRequest) -> ::core::result::Result<t__::ledger::PostResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::ledger::PostRequest, t__::ledger::PostResponse>("post", request, false, false)
    }

    /// Asynchronous future call to `post` (`ledger.post`).
    pub fn post_async(&self, request: &t__::ledger::PostRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::ledger::PostResponse> {
        self.on.call_async_typed::<t__::ledger::PostRequest, t__::ledger::PostResponse>("post", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `post` (`ledger.post`).
    pub fn prepare_post(&self, request: &t__::ledger::PostRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::ledger::PostResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::ledger::PostRequest, t__::ledger::PostResponse>("post", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `probe` (`ledger.probe`).
    pub fn probe(&self, request: &t__::ledger::ProbeRequest) -> ::core::result::Result<t__::ledger::ProbeResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::ledger::ProbeRequest, t__::ledger::ProbeResponse>("probe", request, false, false)
    }

    /// Asynchronous future call to `probe` (`ledger.probe`).
    pub fn probe_async(&self, request: &t__::ledger::ProbeRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::ledger::ProbeResponse> {
        self.on.call_async_typed::<t__::ledger::ProbeRequest, t__::ledger::ProbeResponse>("probe", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `probe` (`ledger.probe`).
    pub fn prepare_probe(&self, request: &t__::ledger::ProbeRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::ledger::ProbeResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::ledger::ProbeRequest, t__::ledger::ProbeResponse>("probe", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `seal` (`ledger.seal`).
    pub fn seal(&self, request: &sdk__::wipe::Sensitive<t__::ledger::SealRequest>) -> ::core::result::Result<sdk__::wipe::Sensitive<t__::ledger::SealResponse>, sdk__::failure::Failure> {
        self.on.call_typed::<t__::ledger::SealRequest, t__::ledger::SealResponse>("seal", request.expose(), true, true).map(sdk__::wipe::Sensitive::new)
    }

    /// Asynchronous future call to `seal` (`ledger.seal`).
    pub fn seal_async(&self, request: &sdk__::wipe::Sensitive<t__::ledger::SealRequest>, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<sdk__::wipe::Sensitive<t__::ledger::SealResponse>> {
        self.on.call_async_sensitive::<t__::ledger::SealRequest, t__::ledger::SealResponse>("seal", request.expose(), timeout_ms, true)
    }

    /// Prepares an asynchronous callback call to `seal` (`ledger.seal`).
    pub fn prepare_seal(&self, request: &sdk__::wipe::Sensitive<t__::ledger::SealRequest>, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<sdk__::wipe::Sensitive<t__::ledger::SealResponse>, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::ledger::SealRequest, t__::ledger::SealResponse>("seal", request.expose(), timeout_ms, true, true, move |r__| on_done(r__.map(sdk__::wipe::Sensitive::new)))
    }

    /// Blocking call to `wait` (`ledger.wait`).
    pub fn wait(&self, request: &t__::ledger::WaitRequest) -> ::core::result::Result<t__::ledger::WaitResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::ledger::WaitRequest, t__::ledger::WaitResponse>("wait", request, false, false)
    }

    /// Asynchronous future call to `wait` (`ledger.wait`).
    pub fn wait_async(&self, request: &t__::ledger::WaitRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::ledger::WaitResponse> {
        self.on.call_async_typed::<t__::ledger::WaitRequest, t__::ledger::WaitResponse>("wait", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `wait` (`ledger.wait`).
    pub fn prepare_wait(&self, request: &t__::ledger::WaitRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::ledger::WaitResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::ledger::WaitRequest, t__::ledger::WaitResponse>("wait", request, timeout_ms, false, false, on_done)
    }

    /// Subscribes to event `ledger.posted_event` (G339 1024 delivery bound).
    pub fn subscribe_posted_event(&self, on_event: impl ::core::ops::Fn(t__::ledger::PostedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::ledger::PostedEvent>(on_event, on_end)
    }

}
