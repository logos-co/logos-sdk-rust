// fetch_fake_module_client.rs: typed consumer client for module fetch_fake_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of fetch_fake_module_types. Do not edit.
// Not here: the interface `lcn.storage_fetch`. Its client is rendered from its own description.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::fetch_fake_module_types as t__;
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
