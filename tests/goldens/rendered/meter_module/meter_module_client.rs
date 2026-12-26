// meter_module_client.rs: typed consumer client for module meter_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of meter_module_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::meter_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0xbb, 0x2f, 0x31, 0xc6, 0x56, 0x81, 0x99, 0xdd, 0x41, 0x34, 0x54, 0xe5, 0x4f, 0x6b, 0x27, 0xee, 0x0a, 0xd2, 0xbb, 0x63, 0xe0, 0xf8, 0x1a, 0x2a, 0x0e, 0x3a, 0x84, 0x0b, 0x20, 0x3e, 0x81, 0x5d];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x01\x0c; -- metadata --\n\
    _module = \"meter_module\"\n\
    \n\
    meter.changed_event = {\n\
    \x20 value: uint64,\n\
    }\n\
    \n\
    meter.reading = {\n\
    \x20 ? label: tstr,\n\
    \x20 value: uint64,\n\
    }\n\
    \n\
    meter.read_request = {\n\
    \x20 channel: uint32,\n\
    }\n\
    \n\
    meter.read_response = {\n\
    \x20 label: tstr .size (1..64),\n\
    \x20 reading: meter.reading,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `read`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_READ: [u8; 32] = [0xab, 0x66, 0x25, 0x0a, 0x0f, 0xd1, 0x45, 0x46, 0x39, 0x82, 0x39, 0x1f, 0xd5, 0xad, 0x50, 0x28, 0xa1, 0x7c, 0x50, 0x0a, 0xe0, 0x5d, 0xcf, 0xa9, 0x42, 0xd5, 0x91, 0xf5, 0x0c, 0x92, 0x56, 0xc7];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `changed_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_CHANGED_EVENT: [u8; 32] = [0x31, 0x26, 0x59, 0x28, 0x3e, 0x91, 0x35, 0x18, 0xab, 0x8c, 0x7b, 0x77, 0x9a, 0xda, 0x48, 0x7d, 0xdd, 0x2c, 0x69, 0x18, 0x06, 0x30, 0xf3, 0x71, 0xa6, 0x4c, 0x5a, 0x46, 0x7e, 0xf1, 0xa1, 0x02];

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

    /// Blocking call to `read` (`meter.read`).
    pub fn read(&self, request: &t__::meter::ReadRequest) -> ::core::result::Result<t__::meter::ReadResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::meter::ReadRequest, t__::meter::ReadResponse>("read", request, false, false)
    }

    /// Asynchronous future call to `read` (`meter.read`).
    pub fn read_async(&self, request: &t__::meter::ReadRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::meter::ReadResponse> {
        self.on.call_async_typed::<t__::meter::ReadRequest, t__::meter::ReadResponse>("read", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `read` (`meter.read`).
    pub fn prepare_read(&self, request: &t__::meter::ReadRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::meter::ReadResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::meter::ReadRequest, t__::meter::ReadResponse>("read", request, timeout_ms, false, false, on_done)
    }

    /// Subscribes to event `meter.changed_event` (G339 1024 delivery bound).
    pub fn subscribe_changed_event(&self, on_event: impl ::core::ops::Fn(t__::meter::ChangedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::meter::ChangedEvent>(on_event, on_end)
    }

}
