// tally_module_types.rs: the Rust types, codec and schema of the tally_module description,
// rendered by logos-sdk-gen from description format version 1. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

/// The pins the description was described under.
#[rustfmt::skip]
pub static CONTEXT: ::logos_sdk::schema::Context = ::logos_sdk::schema::Context { spec_revision: "513c8faaeac02b35eb091ba41b5ee12f9cb6262e", commitment_model: "logos.commitment-model.2026-10", hash_profile: "logos.hash-profile.2026-08.choice-index", hash_suite: "logos.hash-suite.blake3-256", common_root: [0x10, 0x58, 0xe9, 0xbc, 0x16, 0x4d, 0xcc, 0xb4, 0xad, 0xa7, 0x98, 0xbe, 0xd8, 0x93, 0xd9, 0xf7, 0xf0, 0xdb, 0x70, 0xed, 0x4c, 0x76, 0xfb, 0xa6, 0x09, 0xb9, 0x55, 0x89, 0xa7, 0x2f, 0x0d, 0x8f], c_mapping_revision: 7 };

/// The primary contract's schema root (COMMITMENT §9.1).
#[rustfmt::skip]
pub const PRIMARY_ROOT: [u8; 32] = [0x2b, 0xa3, 0x74, 0x43, 0x48, 0x95, 0xc7, 0x17, 0xd7, 0xe4, 0x57, 0xf2, 0x54, 0x6b, 0x32, 0xbf, 0x6b, 0xb3, 0xa2, 0xfc, 0x1f, 0x8f, 0x59, 0x1a, 0x26, 0x38, 0xa0, 0xba, 0x82, 0xe0, 0xfc, 0x7d];

/// The module tally_module's exported symbols, by kind, in order (INTERFACE §2.4, §2.6).
#[rustfmt::skip]
pub const EXPORTS: &[(&str, &str)] = &[("name", "logos_tally_module_MODULE_name"), ("init", "logos_tally_module_MODULE_init"), ("destroy", "logos_tally_module_MODULE_destroy"), ("call_surface", "logos_tally_module_MODULE_call_surface"), ("free", "logos_tally_module_MODULE_free"), ("dispatch", "logos_tally_module_MODULE_dispatch"), ("call", "logos_tally_module_CALL_metrics_provider_Snapshot")];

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
pub mod tally {
use ::logos_sdk as sdk__;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step(pub u64);
impl sdk__::typed::Encode for Step { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { sdk__::cbor::write_uint(s__, *(&self.0)); } }
impl sdk__::typed::FromValid for Step { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self((v__).as_u64()?)) } }
impl sdk__::wipe::Wipe for Step { fn wipe(&mut self) { sdk__::wipe::Wipe::wipe(&mut self.0);} }
impl sdk__::typed::Typed for Step { fn schema() -> &'static sdk__::schema::Node { &S__Step } }
pub static S__Step: sdk__::schema::Node = sdk__::schema::Node::Uint(18446744073709551615);
}
/// The C mirror of tally_module_types.h: its declarations, laid out as the C compiler lays them out.
#[rustfmt::skip]
pub mod C {
use ::logos_sdk as sdk__;
pub type logos_tally_Step_t = u64;
pub type logos_metrics_provider_Snapshot_FN_t = unsafe extern "C" fn(*mut sdk__::abi::c::logos_module_context_t, *mut sdk__::abi::c::logos_response_owner_t, *mut u64) -> sdk__::abi::c::logos_result_t;
}
