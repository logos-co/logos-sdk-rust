// metrics_provider_types.rs: the Rust types, codec and schema of the metrics_provider description,
// rendered by logos-sdk-gen from description format version 1. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

/// The pins the description was described under.
#[rustfmt::skip]
pub static CONTEXT: ::logos_sdk::schema::Context = ::logos_sdk::schema::Context { spec_revision: "513c8faaeac02b35eb091ba41b5ee12f9cb6262e", commitment_model: "logos.commitment-model.2026-10", hash_profile: "logos.hash-profile.2026-08.choice-index", hash_suite: "logos.hash-suite.blake3-256", common_root: [0x10, 0x58, 0xe9, 0xbc, 0x16, 0x4d, 0xcc, 0xb4, 0xad, 0xa7, 0x98, 0xbe, 0xd8, 0x93, 0xd9, 0xf7, 0xf0, 0xdb, 0x70, 0xed, 0x4c, 0x76, 0xfb, 0xa6, 0x09, 0xb9, 0x55, 0x89, 0xa7, 0x2f, 0x0d, 0x8f], c_mapping_revision: 7 };

/// The primary contract's schema root (COMMITMENT §9.1).
#[rustfmt::skip]
pub const PRIMARY_ROOT: [u8; 32] = [0x6a, 0xbd, 0x62, 0xef, 0xd7, 0x83, 0x5d, 0x78, 0x11, 0x4f, 0x98, 0x87, 0x33, 0x97, 0x7d, 0x9d, 0x76, 0x6c, 0x9c, 0xce, 0x56, 0xae, 0xf7, 0xe8, 0xb1, 0x17, 0xc4, 0x5b, 0x29, 0x55, 0xfc, 0x22];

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
/// The C mirror of metrics_provider_types.h: its declarations, laid out as the C compiler lays them out.
#[rustfmt::skip]
pub mod C {
use ::logos_sdk as sdk__;
pub type logos_metrics_provider_Snapshot_FN_t = unsafe extern "C" fn(*mut sdk__::abi::c::logos_module_context_t, *mut sdk__::abi::c::logos_response_owner_t, *mut u64) -> sdk__::abi::c::logos_result_t;
}
