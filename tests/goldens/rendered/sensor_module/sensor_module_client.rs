// sensor_module_client.rs: typed consumer client for module sensor_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of sensor_module_types. Do not edit.
// Not here: the interface `metrics_provider`. Its client is rendered from its own description.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::sensor_module_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x2c, 0x88, 0xf2, 0x67, 0x03, 0xe8, 0x04, 0xd9, 0xeb, 0x84, 0x51, 0xf7, 0xcf, 0xf7, 0xb7, 0x1a, 0x7e, 0xce, 0x8c, 0xd2, 0xbd, 0x51, 0x64, 0xc9, 0x65, 0x04, 0xde, 0xce, 0xfc, 0x9b, 0x4f, 0xc3];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x01J; -- metadata --\n\
    _module = \"sensor_module\"\n\
    _implements = [\n\
    \x20 h\'6abd62efd7835d78114f988733977d9d766c9cce56aef7e8b117c45b2955fc22\',\n\
    ]\n\
    \n\
    sensor.control.settings = {\n\
    \x20 kind: \"sensor\",\n\
    \x20 limit: metrics_types.counter,\n\
    }\n\
    \n\
    sensor.control.configure_request = {\n\
    \x20 settings: sensor.control.settings,\n\
    }\n\
    \n\
    sensor.control.configure_response = {}\n\
    qinterface_schemas\x81\xa3hdocumentx\x94; -- metadata --\n\
    _interface = \"metrics_provider\"\n\
    \n\
    metrics_provider.snapshot_request = {}\n\
    \n\
    metrics_provider.snapshot_response = {\n\
    \x20 count: uint64,\n\
    }\n\
    inamespacepmetrics_providerjcommitment\xa4jhash_suitex\x1blogos.hash-suite.blake3-256kschema_rootX j\xbdb\xef\xd7\x83]x\x11O\x98\x873\x97}\x9dvl\x9c\xceV\xae\xf7\xe8\xb1\x17\xc4[)U\xfc\"lhash_profilex\'logos.hash-profile.2026-08.choice-indexpcommitment_modelx\x1elogos.commitment-model.2026-10rsupporting_schemas\x81\xa3hdocumentx\x1fmetrics_types.counter = uint64\n\
    inamespacemmetrics_typesjcommitment\xa4jhash_suitex\x1blogos.hash-suite.blake3-256kschema_rootX \xacl6v8GII\x8d\xbe\rI>\x0b\xcd\xe9+!\xb2\x0fo.\xa2q\x90\xdd!\x17\x97\xb8j\x88lhash_profilex\'logos.hash-profile.2026-08.choice-indexpcommitment_modelx\x1elogos.commitment-model.2026-10";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `configure`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_CONFIGURE: [u8; 32] = [0xad, 0x01, 0xa7, 0xfb, 0x81, 0xfe, 0x9a, 0xb9, 0xfb, 0xf0, 0xd2, 0xf5, 0xe5, 0xc2, 0x71, 0xe6, 0x0b, 0x0b, 0xa2, 0x10, 0x94, 0xaf, 0xec, 0xa0, 0xc3, 0xcf, 0x80, 0x8a, 0xae, 0xb3, 0x6a, 0x4c];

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

    /// Blocking call to `configure` (`sensor.control.configure`).
    pub fn configure(&self, request: &t__::sensor::control::ConfigureRequest) -> ::core::result::Result<t__::sensor::control::ConfigureResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::sensor::control::ConfigureRequest, t__::sensor::control::ConfigureResponse>("configure", request, false, false)
    }

    /// Asynchronous future call to `configure` (`sensor.control.configure`).
    pub fn configure_async(&self, request: &t__::sensor::control::ConfigureRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::sensor::control::ConfigureResponse> {
        self.on.call_async_typed::<t__::sensor::control::ConfigureRequest, t__::sensor::control::ConfigureResponse>("configure", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `configure` (`sensor.control.configure`).
    pub fn prepare_configure(&self, request: &t__::sensor::control::ConfigureRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::sensor::control::ConfigureResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::sensor::control::ConfigureRequest, t__::sensor::control::ConfigureResponse>("configure", request, timeout_ms, false, false, on_done)
    }

}
