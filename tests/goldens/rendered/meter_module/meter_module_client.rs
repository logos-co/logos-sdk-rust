// meter_module_client.rs: typed consumer client for module meter_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of meter_module_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::meter_module_types as t__;
use ::logos_sdk as sdk__;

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
