// sensor_module_types.rs: the Rust types, codec and schema of the sensor_module description,
// rendered by logos-sdk-gen from description format version 1. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

/// The pins the description was described under.
#[rustfmt::skip]
pub static CONTEXT: ::logos_sdk::schema::Context = ::logos_sdk::schema::Context { spec_revision: "513c8faaeac02b35eb091ba41b5ee12f9cb6262e", commitment_model: "logos.commitment-model.2026-10", hash_profile: "logos.hash-profile.2026-08.choice-index", hash_suite: "logos.hash-suite.blake3-256", common_root: [0x10, 0x58, 0xe9, 0xbc, 0x16, 0x4d, 0xcc, 0xb4, 0xad, 0xa7, 0x98, 0xbe, 0xd8, 0x93, 0xd9, 0xf7, 0xf0, 0xdb, 0x70, 0xed, 0x4c, 0x76, 0xfb, 0xa6, 0x09, 0xb9, 0x55, 0x89, 0xa7, 0x2f, 0x0d, 0x8f], c_mapping_revision: 7 };

/// The primary contract's schema root (COMMITMENT §9.1).
#[rustfmt::skip]
pub const PRIMARY_ROOT: [u8; 32] = [0x2c, 0x88, 0xf2, 0x67, 0x03, 0xe8, 0x04, 0xd9, 0xeb, 0x84, 0x51, 0xf7, 0xcf, 0xf7, 0xb7, 0x1a, 0x7e, 0xce, 0x8c, 0xd2, 0xbd, 0x51, 0x64, 0xc9, 0x65, 0x04, 0xde, 0xce, 0xfc, 0x9b, 0x4f, 0xc3];

/// The module sensor_module's exported symbols, by kind, in order (INTERFACE §2.4, §2.6).
#[rustfmt::skip]
pub const EXPORTS: &[(&str, &str)] = &[("name", "logos_sensor_module_MODULE_name"), ("init", "logos_sensor_module_MODULE_init"), ("destroy", "logos_sensor_module_MODULE_destroy"), ("call_surface", "logos_sensor_module_MODULE_call_surface"), ("free", "logos_sensor_module_MODULE_free"), ("dispatch", "logos_sensor_module_MODULE_dispatch"), ("call", "logos_sensor_module_CALL_sensor_NS_control_Configure"), ("call", "logos_sensor_module_CALL_metrics_provider_Snapshot")];

#[rustfmt::skip]
pub mod metrics_provider {
use ::logos_sdk as sdk__;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotRequest {
}
impl sdk__::typed::Encode for SnapshotRequest { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { sdk__::cbor::write_map_head(s__, 0usize);  } }
impl sdk__::typed::FromValid for SnapshotRequest { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self { }) } }
impl sdk__::wipe::Wipe for SnapshotRequest { fn wipe(&mut self) { } }
impl sdk__::typed::Typed for SnapshotRequest { fn schema() -> &'static sdk__::schema::Node { &S__SnapshotRequest } }
pub static S__SnapshotRequest: sdk__::schema::Node = sdk__::schema::Node::Map(&F__1);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotResponse {
    pub count: u64,
}
impl sdk__::typed::Encode for SnapshotResponse { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { sdk__::cbor::write_map_head(s__, 1usize); sdk__::cbor::write_text(s__, "count"); sdk__::cbor::write_uint(s__, *(&self.count));  } }
impl sdk__::typed::FromValid for SnapshotResponse { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self { count: (v__.get("count")?).as_u64()?, }) } }
impl sdk__::wipe::Wipe for SnapshotResponse { fn wipe(&mut self) { sdk__::wipe::Wipe::wipe(&mut self.count); } }
impl sdk__::typed::Typed for SnapshotResponse { fn schema() -> &'static sdk__::schema::Node { &S__SnapshotResponse } }
pub static S__SnapshotResponse: sdk__::schema::Node = sdk__::schema::Node::Map(&F__2);
static F__1: [sdk__::schema::Field; 0] = [];
static F__2: [sdk__::schema::Field; 1] = [sdk__::schema::Field { name: "count", optional: false, node: &sdk__::schema::UINT64 }];
}
#[rustfmt::skip]
pub mod metrics_types {
use ::logos_sdk as sdk__;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counter(pub u64);
impl sdk__::typed::Encode for Counter { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { sdk__::cbor::write_uint(s__, *(&self.0)); } }
impl sdk__::typed::FromValid for Counter { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self((v__).as_u64()?)) } }
impl sdk__::wipe::Wipe for Counter { fn wipe(&mut self) { sdk__::wipe::Wipe::wipe(&mut self.0);} }
impl sdk__::typed::Typed for Counter { fn schema() -> &'static sdk__::schema::Node { &S__Counter } }
pub static S__Counter: sdk__::schema::Node = sdk__::schema::Node::Uint(18446744073709551615);
}
#[rustfmt::skip]
pub mod sensor {
#[rustfmt::skip]
pub mod control {
use ::logos_sdk as sdk__;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigureRequest {
    pub settings: Settings,
}
impl sdk__::typed::Encode for ConfigureRequest { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { sdk__::cbor::write_map_head(s__, 1usize); sdk__::cbor::write_text(s__, "settings"); sdk__::typed::Encode::encode(&self.settings, s__);  } }
impl sdk__::typed::FromValid for ConfigureRequest { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self { settings: <Settings as sdk__::typed::FromValid>::from_valid(v__.get("settings")?)?, }) } }
impl sdk__::wipe::Wipe for ConfigureRequest { fn wipe(&mut self) { sdk__::wipe::Wipe::wipe(&mut self.settings); } }
impl sdk__::typed::Typed for ConfigureRequest { fn schema() -> &'static sdk__::schema::Node { &S__ConfigureRequest } }
pub static S__ConfigureRequest: sdk__::schema::Node = sdk__::schema::Node::Map(&F__1);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigureResponse {
}
impl sdk__::typed::Encode for ConfigureResponse { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { sdk__::cbor::write_map_head(s__, 0usize);  } }
impl sdk__::typed::FromValid for ConfigureResponse { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self { }) } }
impl sdk__::wipe::Wipe for ConfigureResponse { fn wipe(&mut self) { } }
impl sdk__::typed::Typed for ConfigureResponse { fn schema() -> &'static sdk__::schema::Node { &S__ConfigureResponse } }
pub static S__ConfigureResponse: sdk__::schema::Node = sdk__::schema::Node::Map(&F__2);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub limit: super::super::metrics_types::Counter,
}
impl sdk__::typed::Encode for Settings { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { sdk__::cbor::write_map_head(s__, 2usize); sdk__::cbor::write_text(s__, "kind"); sdk__::cbor::write_text(s__, "sensor"); sdk__::cbor::write_text(s__, "limit"); sdk__::typed::Encode::encode(&self.limit, s__);  } }
impl sdk__::typed::FromValid for Settings { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self { limit: <super::super::metrics_types::Counter as sdk__::typed::FromValid>::from_valid(v__.get("limit")?)?, }) } }
impl sdk__::wipe::Wipe for Settings { fn wipe(&mut self) { sdk__::wipe::Wipe::wipe(&mut self.limit); } }
impl sdk__::typed::Typed for Settings { fn schema() -> &'static sdk__::schema::Node { &S__Settings } }
pub static S__Settings: sdk__::schema::Node = sdk__::schema::Node::Map(&F__4);
static F__1: [sdk__::schema::Field; 1] = [sdk__::schema::Field { name: "settings", optional: false, node: &S__Settings }];
static F__2: [sdk__::schema::Field; 0] = [];
static N__3: sdk__::schema::Node = sdk__::schema::Node::Literal(sdk__::schema::Literal::Text("sensor"));
static F__4: [sdk__::schema::Field; 2] = [sdk__::schema::Field { name: "kind", optional: false, node: &N__3 }, sdk__::schema::Field { name: "limit", optional: false, node: &super::super::metrics_types::S__Counter }];
}
}
/// The C mirror of sensor_module_types.h: its declarations, laid out as the C compiler lays them out.
#[rustfmt::skip]
pub mod C {
use ::logos_sdk as sdk__;
pub type logos_metrics_types_Counter_t = u64;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct logos_sensor_NS_control_Settings_t {
    pub kind: *const ::std::ffi::c_char,
    pub limit: logos_metrics_types_Counter_t,
}
pub type logos_sensor_NS_control_Configure_FN_t = unsafe extern "C" fn(*mut sdk__::abi::c::logos_module_context_t, *mut sdk__::abi::c::logos_response_owner_t, *const logos_sensor_NS_control_Settings_t) -> sdk__::abi::c::logos_result_t;
pub type logos_metrics_provider_Snapshot_FN_t = unsafe extern "C" fn(*mut sdk__::abi::c::logos_module_context_t, *mut sdk__::abi::c::logos_response_owner_t, *mut u64) -> sdk__::abi::c::logos_result_t;
}
