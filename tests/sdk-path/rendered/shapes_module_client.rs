// shapes_module_client.rs: typed consumer client for module shapes_module, rendered by logos-sdk-gen
// from description format version 1. A sibling of shapes_module_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::shapes_module_types as t__;
use ::sdk_reexport::sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x32, 0xd7, 0x61, 0xb1, 0x02, 0x50, 0x76, 0xd1, 0x53, 0xc2, 0x29, 0xea, 0xa0, 0x4e, 0x3b, 0x83, 0x49, 0xbb, 0xb5, 0x4e, 0x79, 0x54, 0x94, 0xd3, 0x07, 0x83, 0x0c, 0x68, 0xd8, 0x5c, 0x13, 0xa0];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemay\x07K; -- metadata --\n\
    _module = \"shapes_module\"\n\
    \n\
    ; Input for logos_sdk/testing/generated/shapes_module_*: a module whose typed\n\
    ; provider functions (INTERFACE \xc2\xa72.4) carry every C shape lcn-gen\'s kit\n\
    ; converts.\n\
    \n\
    shapes.blob = bstr .size (1..16)\n\
    \n\
    shapes.counter = uint32\n\
    \n\
    shapes.digest = bstr .size 4\n\
    \n\
    shapes.entry =\n\
    \x20 { kind: \"file\", path: tstr } /\n\
    \x20 { kind: \"dir\", path: tstr, entries: [* tstr] }\n\
    \n\
    shapes.leaf = \"leaf\"\n\
    \n\
    shapes.names = [* tstr .size (1..8)]\n\
    \n\
    shapes.pair = [shapes.tree, uint64]\n\
    \n\
    shapes.tree = {\n\
    \x20 ? left: shapes.tree,\n\
    \x20 kids: [* shapes.tree],\n\
    \x20 tag: shapes.leaf,\n\
    \x20 ? twin: shapes.pair,\n\
    }\n\
    \n\
    shapes.value = uint64 / tstr / bool\n\
    \n\
    shapes.reflect_request = {\n\
    \x20 a: 7,\n\
    \x20 b: int64,\n\
    \x20 c: tstr,\n\
    \x20 d: bstr .size 32,\n\
    \x20 e: [* bstr .size 4],\n\
    \x20 f: [* [uint64, tstr]],\n\
    \x20 g: shapes.value / [uint64] / [uint64, uint64],\n\
    \x20 ? h: [uint64, bstr],\n\
    \x20 i: logos.schema_commitment,\n\
    \x20 j: [],\n\
    \x20 l: bstr .size 0,\n\
    \x20 m: int8,\n\
    \x20 n: uint16,\n\
    \x20 o: shapes.counter,\n\
    \x20 p: logos.error_code,\n\
    \x20 ? q: logos.error_detail,\n\
    \x20 r: shapes.names,\n\
    \x20 s: bstr,\n\
    \x20 t: [* shapes.entry],\n\
    \x20 u: shapes.tree,\n\
    \x20 v: { w: bool, ? x: tstr .size (1..8) },\n\
    \x20 y: shapes.blob,\n\
    \x20 z: shapes.digest,\n\
    }\n\
    \n\
    shapes.reflect_response = {\n\
    \x20 a: 7,\n\
    \x20 b: int64,\n\
    \x20 c: tstr,\n\
    \x20 d: bstr .size 32,\n\
    \x20 e: [* bstr .size 4],\n\
    \x20 f: [* [uint64, tstr]],\n\
    \x20 g: shapes.value / [uint64] / [uint64, uint64],\n\
    \x20 ? h: [uint64, bstr],\n\
    \x20 i: logos.schema_commitment,\n\
    \x20 j: [],\n\
    \x20 l: bstr .size 0,\n\
    \x20 m: int8,\n\
    \x20 n: uint16,\n\
    \x20 o: shapes.counter,\n\
    \x20 p: logos.error_code,\n\
    \x20 ? q: logos.error_detail,\n\
    \x20 r: shapes.names,\n\
    \x20 s: bstr,\n\
    \x20 t: [* shapes.entry],\n\
    \x20 u: shapes.tree,\n\
    \x20 v: { w: bool, ? x: tstr .size (1..8) },\n\
    \x20 y: shapes.blob,\n\
    \x20 z: shapes.digest,\n\
    }\n\
    \n\
    shapes.pick_request =\n\
    \x20 { by: \"id\", id: uint64 } /\n\
    \x20 { by: \"name\", name: tstr }\n\
    \n\
    shapes.pick_response =\n\
    \x20 { found: true, entry: shapes.entry } /\n\
    \x20 { found: false }\n\
    \n\
    shapes.ping_request = {}\n\
    \n\
    shapes.ping_response = {}\n\
    qinterface_schemas\x80rsupporting_schemas\x80";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `pick`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_PICK: [u8; 32] = [0x44, 0x74, 0x53, 0xd1, 0xf7, 0xb3, 0xa7, 0x54, 0x4f, 0x54, 0x9b, 0x5d, 0xf7, 0x0a, 0x26, 0x52, 0x1b, 0xbc, 0x6a, 0xdf, 0xb5, 0xf0, 0x2a, 0x98, 0xc5, 0x02, 0x1a, 0x28, 0x2c, 0x20, 0x74, 0x13];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `ping`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_PING: [u8; 32] = [0xa3, 0x17, 0xda, 0xdb, 0xd2, 0x2c, 0x98, 0xb1, 0x7f, 0xd0, 0xc5, 0x57, 0x0d, 0x8b, 0x6c, 0xa3, 0xd5, 0x1c, 0xfe, 0x75, 0xa0, 0x88, 0x1c, 0x20, 0xb4, 0xe4, 0x79, 0x7e, 0xd0, 0x3c, 0x37, 0x5c];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `reflect`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_REFLECT: [u8; 32] = [0xc4, 0xf0, 0xae, 0x34, 0x24, 0xe0, 0xcc, 0xb5, 0xd7, 0x73, 0x8a, 0x3d, 0xf2, 0xd6, 0x11, 0x02, 0x66, 0x83, 0xd9, 0x63, 0xcb, 0x1c, 0xaa, 0x8b, 0x66, 0xf6, 0x9a, 0xda, 0xb8, 0xed, 0xa7, 0x50];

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

    /// Blocking call to `pick` (`shapes.pick`).
    pub fn pick(&self, request: &t__::shapes::PickRequest) -> ::core::result::Result<t__::shapes::PickResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::shapes::PickRequest, t__::shapes::PickResponse>("pick", request, false, false)
    }

    /// Asynchronous future call to `pick` (`shapes.pick`).
    pub fn pick_async(&self, request: &t__::shapes::PickRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::shapes::PickResponse> {
        self.on.call_async_typed::<t__::shapes::PickRequest, t__::shapes::PickResponse>("pick", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `pick` (`shapes.pick`).
    pub fn prepare_pick(&self, request: &t__::shapes::PickRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::shapes::PickResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::shapes::PickRequest, t__::shapes::PickResponse>("pick", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `ping` (`shapes.ping`).
    pub fn ping(&self, request: &t__::shapes::PingRequest) -> ::core::result::Result<t__::shapes::PingResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::shapes::PingRequest, t__::shapes::PingResponse>("ping", request, false, false)
    }

    /// Asynchronous future call to `ping` (`shapes.ping`).
    pub fn ping_async(&self, request: &t__::shapes::PingRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::shapes::PingResponse> {
        self.on.call_async_typed::<t__::shapes::PingRequest, t__::shapes::PingResponse>("ping", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `ping` (`shapes.ping`).
    pub fn prepare_ping(&self, request: &t__::shapes::PingRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::shapes::PingResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::shapes::PingRequest, t__::shapes::PingResponse>("ping", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `reflect` (`shapes.reflect`).
    pub fn reflect(&self, request: &t__::shapes::ReflectRequest) -> ::core::result::Result<t__::shapes::ReflectResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::shapes::ReflectRequest, t__::shapes::ReflectResponse>("reflect", request, false, false)
    }

    /// Asynchronous future call to `reflect` (`shapes.reflect`).
    pub fn reflect_async(&self, request: &t__::shapes::ReflectRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::shapes::ReflectResponse> {
        self.on.call_async_typed::<t__::shapes::ReflectRequest, t__::shapes::ReflectResponse>("reflect", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `reflect` (`shapes.reflect`).
    pub fn prepare_reflect(&self, request: &t__::shapes::ReflectRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::shapes::ReflectResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::shapes::ReflectRequest, t__::shapes::ReflectResponse>("reflect", request, timeout_ms, false, false, on_done)
    }

}
