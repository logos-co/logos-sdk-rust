// lcn_NS_bridge_types.rs: the Rust types, codec and schema of the lcn_NS_bridge description,
// rendered by logos-sdk-gen from description format version 1. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

/// The pins the description was described under.
#[rustfmt::skip]
pub static CONTEXT: ::logos_sdk::schema::Context = ::logos_sdk::schema::Context { spec_revision: "91b1e4cda0e6050e0a07e646ce2b123385c7827d", commitment_model: "logos.commitment-model.2026-10", hash_profile: "logos.hash-profile.2026-08.choice-index", hash_suite: "logos.hash-suite.blake3-256", common_root: [0x10, 0x58, 0xe9, 0xbc, 0x16, 0x4d, 0xcc, 0xb4, 0xad, 0xa7, 0x98, 0xbe, 0xd8, 0x93, 0xd9, 0xf7, 0xf0, 0xdb, 0x70, 0xed, 0x4c, 0x76, 0xfb, 0xa6, 0x09, 0xb9, 0x55, 0x89, 0xa7, 0x2f, 0x0d, 0x8f], c_mapping_revision: 8 };

/// The primary contract's schema root (COMMITMENT §9.1).
#[rustfmt::skip]
pub const PRIMARY_ROOT: [u8; 32] = [0x93, 0xc3, 0xcd, 0x2b, 0xeb, 0x5e, 0x80, 0xf1, 0x1a, 0x4d, 0x3f, 0x96, 0x20, 0xcf, 0x82, 0x6d, 0x1d, 0xbf, 0x78, 0xf7, 0x58, 0xf3, 0x98, 0x4b, 0x3a, 0x28, 0x6d, 0x68, 0xdc, 0x3e, 0xfc, 0x6a];

#[rustfmt::skip]
pub mod lcn {
#[rustfmt::skip]
pub mod bridge {
use ::logos_sdk as sdk__;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub alias: sdk__::typed::BoundedText<1, 64>,
    pub contract: sdk__::common::logos::SchemaCommitment,
    pub events: ::std::vec::Vec<[u8; 32]>,
    pub methods: ::std::vec::Vec<[u8; 32]>,
    pub reach: Binding_Reach,
}
impl sdk__::typed::Encode for Binding { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { sdk__::cbor::write_map_head(s__, 5usize); sdk__::cbor::write_text(s__, "alias"); sdk__::cbor::write_text(s__, (&self.alias).as_str()); sdk__::cbor::write_text(s__, "reach"); sdk__::typed::Encode::encode(&self.reach, s__); sdk__::cbor::write_text(s__, "events"); { let l1__ = &self.events; sdk__::cbor::write_array_head(s__, l1__.len()); for x1__ in l1__.iter() { sdk__::cbor::write_bytes(s__, x1__); } } sdk__::cbor::write_text(s__, "methods"); { let l1__ = &self.methods; sdk__::cbor::write_array_head(s__, l1__.len()); for x1__ in l1__.iter() { sdk__::cbor::write_bytes(s__, x1__); } } sdk__::cbor::write_text(s__, "contract"); sdk__::typed::Encode::encode(&self.contract, s__);  } }
impl sdk__::typed::FromValid for Binding { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self { alias: <sdk__::typed::BoundedText<1, 64>>::new((v__.get("alias")?).as_str()?).ok()?, contract: <sdk__::common::logos::SchemaCommitment as sdk__::typed::FromValid>::from_valid(v__.get("contract")?)?, events: { let xs1__ = (v__.get("events")?).as_array()?; let mut o1__: ::std::vec::Vec<[u8; 32]> = ::std::vec::Vec::with_capacity(xs1__.len()); for x1__ in xs1__ { o1__.push(<[u8; 32]>::try_from((x1__).as_bytes()?).ok()?); } o1__ }, methods: { let xs1__ = (v__.get("methods")?).as_array()?; let mut o1__: ::std::vec::Vec<[u8; 32]> = ::std::vec::Vec::with_capacity(xs1__.len()); for x1__ in xs1__ { o1__.push(<[u8; 32]>::try_from((x1__).as_bytes()?).ok()?); } o1__ }, reach: <Binding_Reach as sdk__::typed::FromValid>::from_valid(v__.get("reach")?)?, }) } }
impl sdk__::wipe::Wipe for Binding { fn wipe(&mut self) { sdk__::wipe::Wipe::wipe(&mut self.alias); sdk__::wipe::Wipe::wipe(&mut self.contract); { let l1__ = &mut self.events; for x1__ in l1__.iter_mut() { sdk__::wipe::Wipe::wipe(x1__); } sdk__::typed::wipe_storage(l1__); } { let l1__ = &mut self.methods; for x1__ in l1__.iter_mut() { sdk__::wipe::Wipe::wipe(x1__); } sdk__::typed::wipe_storage(l1__); } sdk__::wipe::Wipe::wipe(&mut self.reach); } }
impl sdk__::typed::Typed for Binding { fn schema() -> &'static sdk__::schema::Node { &S__Binding } }
pub static S__Binding: sdk__::schema::Node = sdk__::schema::Node::Map(&F__6);
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Binding_Reach {
    Local,
    Facade,
    OpenAdmission,
}
impl sdk__::typed::Encode for Binding_Reach { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { match self { Self::Local => { sdk__::cbor::write_text(s__, "local"); } Self::Facade => { sdk__::cbor::write_text(s__, "facade"); } Self::OpenAdmission => { sdk__::cbor::write_text(s__, "open-admission"); } } } }
impl sdk__::typed::FromValid for Binding_Reach { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { match sdk__::schema::select_arm(&S__Binding_Reach, v__)? { 0 => ::core::option::Option::Some(Self::Local), 1 => ::core::option::Option::Some(Self::Facade), 2 => ::core::option::Option::Some(Self::OpenAdmission), _ => ::core::option::Option::None } } }
impl sdk__::wipe::Wipe for Binding_Reach { fn wipe(&mut self) { match self { Self::Local => {} Self::Facade => {} Self::OpenAdmission => {} }} }
impl sdk__::typed::Typed for Binding_Reach { fn schema() -> &'static sdk__::schema::Node { &S__Binding_Reach } }
static S__Binding_Reach: sdk__::schema::Node = sdk__::schema::Node::Choice(&I__10, &P__15);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bridge {
    pub bindings: ::std::vec::Vec<Binding>,
    pub module: sdk__::typed::BoundedText<1, 64>,
    pub runtime_control: ::std::vec::Vec<sdk__::typed::BoundedText<1, 128>>,
}
impl sdk__::typed::Encode for Bridge { fn encode(&self, s__: &mut dyn sdk__::cbor::Sink) { sdk__::cbor::write_map_head(s__, 5usize); sdk__::cbor::write_text(s__, "format"); sdk__::cbor::write_text(s__, "logos-host-bridge"); sdk__::cbor::write_text(s__, "module"); sdk__::cbor::write_text(s__, (&self.module).as_str()); sdk__::cbor::write_text(s__, "version"); sdk__::cbor::write_uint(s__, 1); sdk__::cbor::write_text(s__, "bindings"); { let l1__ = &self.bindings; sdk__::cbor::write_array_head(s__, l1__.len()); for x1__ in l1__.iter() { sdk__::typed::Encode::encode(x1__, s__); } } sdk__::cbor::write_text(s__, "runtime_control"); { let l1__ = &self.runtime_control; sdk__::cbor::write_array_head(s__, l1__.len()); for x1__ in l1__.iter() { sdk__::cbor::write_text(s__, (x1__).as_str()); } }  } }
impl sdk__::typed::FromValid for Bridge { fn from_valid(v__: &sdk__::cbor::Value) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self { bindings: { let xs1__ = (v__.get("bindings")?).as_array()?; let mut o1__: ::std::vec::Vec<Binding> = ::std::vec::Vec::with_capacity(xs1__.len()); for x1__ in xs1__ { o1__.push(<Binding as sdk__::typed::FromValid>::from_valid(x1__)?); } o1__ }, module: <sdk__::typed::BoundedText<1, 64>>::new((v__.get("module")?).as_str()?).ok()?, runtime_control: { let xs1__ = (v__.get("runtime_control")?).as_array()?; let mut o1__: ::std::vec::Vec<sdk__::typed::BoundedText<1, 128>> = ::std::vec::Vec::with_capacity(xs1__.len()); for x1__ in xs1__ { o1__.push(<sdk__::typed::BoundedText<1, 128>>::new((x1__).as_str()?).ok()?); } o1__ }, }) } }
impl sdk__::wipe::Wipe for Bridge { fn wipe(&mut self) { { let l1__ = &mut self.bindings; for x1__ in l1__.iter_mut() { sdk__::wipe::Wipe::wipe(x1__); } sdk__::typed::wipe_storage(l1__); } sdk__::wipe::Wipe::wipe(&mut self.module); { let l1__ = &mut self.runtime_control; for x1__ in l1__.iter_mut() { sdk__::wipe::Wipe::wipe(x1__); } sdk__::typed::wipe_storage(l1__); } } }
impl sdk__::typed::Typed for Bridge { fn schema() -> &'static sdk__::schema::Node { &S__Bridge } }
pub static S__Bridge: sdk__::schema::Node = sdk__::schema::Node::Map(&F__22);
static N__1: sdk__::schema::Node = sdk__::schema::Node::Text(sdk__::schema::Size { min: 1, max: 64 });
static N__2: sdk__::schema::Node = sdk__::schema::Node::Bytes(sdk__::schema::Size { min: 32, max: 32 });
static N__3: sdk__::schema::Node = sdk__::schema::Node::List(&N__2);
static N__4: sdk__::schema::Node = sdk__::schema::Node::Bytes(sdk__::schema::Size { min: 32, max: 32 });
static N__5: sdk__::schema::Node = sdk__::schema::Node::List(&N__4);
static F__6: [sdk__::schema::Field; 5] = [sdk__::schema::Field { name: "alias", optional: false, node: &N__1 }, sdk__::schema::Field { name: "contract", optional: false, node: &sdk__::common::logos::S__SchemaCommitment }, sdk__::schema::Field { name: "events", optional: false, node: &N__3 }, sdk__::schema::Field { name: "methods", optional: false, node: &N__5 }, sdk__::schema::Field { name: "reach", optional: false, node: &S__Binding_Reach }];
static N__7: sdk__::schema::Node = sdk__::schema::Node::Literal(sdk__::schema::Literal::Text("local"));
static N__8: sdk__::schema::Node = sdk__::schema::Node::Literal(sdk__::schema::Literal::Text("facade"));
static N__9: sdk__::schema::Node = sdk__::schema::Node::Literal(sdk__::schema::Literal::Text("open-admission"));
static I__10: [&sdk__::schema::Node; 3] = [&N__7, &N__8, &N__9];
static P__11: sdk__::schema::Plan = sdk__::schema::Plan::Leaf(0);
static P__12: sdk__::schema::Plan = sdk__::schema::Plan::Leaf(1);
static P__13: sdk__::schema::Plan = sdk__::schema::Plan::Leaf(2);
static B__14: [sdk__::schema::Branch; 5] = [sdk__::schema::Branch { outcome: sdk__::schema::Outcome::Literal(sdk__::schema::Literal::Text("local")), next: ::core::option::Option::Some(&P__11) }, sdk__::schema::Branch { outcome: sdk__::schema::Outcome::Literal(sdk__::schema::Literal::Text("facade")), next: ::core::option::Option::Some(&P__12) }, sdk__::schema::Branch { outcome: sdk__::schema::Outcome::Literal(sdk__::schema::Literal::Text("open-admission")), next: ::core::option::Option::Some(&P__13) }, sdk__::schema::Branch { outcome: sdk__::schema::Outcome::Other, next: ::core::option::Option::None }, sdk__::schema::Branch { outcome: sdk__::schema::Outcome::NotApplicable, next: ::core::option::Option::None }];
static P__15: sdk__::schema::Plan = sdk__::schema::Plan::Test(sdk__::schema::Test::ScalarLiteral, "", &B__14);
static N__16: sdk__::schema::Node = sdk__::schema::Node::List(&S__Binding);
static N__17: sdk__::schema::Node = sdk__::schema::Node::Literal(sdk__::schema::Literal::Text("logos-host-bridge"));
static N__18: sdk__::schema::Node = sdk__::schema::Node::Text(sdk__::schema::Size { min: 1, max: 64 });
static N__19: sdk__::schema::Node = sdk__::schema::Node::Text(sdk__::schema::Size { min: 1, max: 128 });
static N__20: sdk__::schema::Node = sdk__::schema::Node::List(&N__19);
static N__21: sdk__::schema::Node = sdk__::schema::Node::Literal(sdk__::schema::Literal::Uint(1));
static F__22: [sdk__::schema::Field; 5] = [sdk__::schema::Field { name: "bindings", optional: false, node: &N__16 }, sdk__::schema::Field { name: "format", optional: false, node: &N__17 }, sdk__::schema::Field { name: "module", optional: false, node: &N__18 }, sdk__::schema::Field { name: "runtime_control", optional: false, node: &N__20 }, sdk__::schema::Field { name: "version", optional: false, node: &N__21 }];
}
}
/// The C mirror of lcn_NS_bridge_types.h: its declarations, laid out as the C compiler lays them out.
#[rustfmt::skip]
pub mod C {
use ::logos_sdk as sdk__;
pub type logos_tstr_size_1_128_t = *const ::std::ffi::c_char;
pub type logos_tstr_size_1_64_t = *const ::std::ffi::c_char;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct logos_lcn_NS_bridge_Binding_Events_LI_t {
    pub data: [u8; 32],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct logos_lcn_NS_bridge_Binding_Methods_LI_t {
    pub data: [u8; 32],
}
pub type logos_lcn_NS_bridge_Binding_Reach_KIND_t = u32;
pub const LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Facade: logos_lcn_NS_bridge_Binding_Reach_KIND_t = 0;
pub const LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Local: logos_lcn_NS_bridge_Binding_Reach_KIND_t = 1;
pub const LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Open_admission: logos_lcn_NS_bridge_Binding_Reach_KIND_t = 2;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct logos_lcn_NS_bridge_Binding_Reach_t {
    pub kind: logos_lcn_NS_bridge_Binding_Reach_KIND_t,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct logos_lcn_NS_bridge_Binding_t {
    pub alias: logos_tstr_size_1_64_t,
    pub contract: sdk__::abi::c::logos_schema_commitment_t,
    pub events: *const logos_lcn_NS_bridge_Binding_Events_LI_t,
    pub events_count: usize,
    pub methods: *const logos_lcn_NS_bridge_Binding_Methods_LI_t,
    pub methods_count: usize,
    pub reach: logos_lcn_NS_bridge_Binding_Reach_t,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct logos_lcn_NS_bridge_Bridge_t {
    pub bindings: *const logos_lcn_NS_bridge_Binding_t,
    pub bindings_count: usize,
    pub format: *const ::std::ffi::c_char,
    pub module: logos_tstr_size_1_64_t,
    pub runtime_control: *const logos_tstr_size_1_128_t,
    pub runtime_control_count: usize,
    pub version: u64,
}
}
