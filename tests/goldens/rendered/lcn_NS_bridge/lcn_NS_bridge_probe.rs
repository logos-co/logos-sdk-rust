// lcn_NS_bridge_probe.rs: the Rust side of the lcn_NS_bridge layout probe, and its declarations
// for the checks, rendered by logos-sdk-gen. A sibling of lcn_NS_bridge_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::lcn_NS_bridge_types as t__;
use ::logos_sdk as sdk__;

fn w__(o: &mut ::std::string::String, line: ::std::string::String) {
    o.push_str(&line);
    o.push('\n');
}

/// The figures the C probe prints, in its order.
#[rustfmt::skip]
pub fn layout() -> ::std::string::String {
    use ::core::mem::{align_of, offset_of, size_of};
    let mut o__ = ::std::string::String::new();
    w__(&mut o__, format!("typedef {} {} {}", "logos_tstr_size_1_128_t", size_of::<t__::C::logos_tstr_size_1_128_t>(), align_of::<t__::C::logos_tstr_size_1_128_t>()));
    w__(&mut o__, format!("typedef {} {} {}", "logos_tstr_size_1_64_t", size_of::<t__::C::logos_tstr_size_1_64_t>(), align_of::<t__::C::logos_tstr_size_1_64_t>()));
    w__(&mut o__, format!("struct {} {} {}", "logos_lcn_NS_bridge_Binding_Events_LI_t", size_of::<t__::C::logos_lcn_NS_bridge_Binding_Events_LI_t>(), align_of::<t__::C::logos_lcn_NS_bridge_Binding_Events_LI_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_Events_LI_t", "data", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_Events_LI_t, data), size_of::<[u8; 32]>()));
    w__(&mut o__, format!("struct {} {} {}", "logos_lcn_NS_bridge_Binding_Methods_LI_t", size_of::<t__::C::logos_lcn_NS_bridge_Binding_Methods_LI_t>(), align_of::<t__::C::logos_lcn_NS_bridge_Binding_Methods_LI_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_Methods_LI_t", "data", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_Methods_LI_t, data), size_of::<[u8; 32]>()));
    w__(&mut o__, format!("typedef {} {} {}", "logos_lcn_NS_bridge_Binding_Reach_KIND_t", size_of::<t__::C::logos_lcn_NS_bridge_Binding_Reach_KIND_t>(), align_of::<t__::C::logos_lcn_NS_bridge_Binding_Reach_KIND_t>()));
    w__(&mut o__, format!("case {} {}", "LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Facade", t__::C::LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Facade));
    w__(&mut o__, format!("case {} {}", "LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Local", t__::C::LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Local));
    w__(&mut o__, format!("case {} {}", "LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Open_admission", t__::C::LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Open_admission));
    w__(&mut o__, format!("struct {} {} {}", "logos_lcn_NS_bridge_Binding_Reach_t", size_of::<t__::C::logos_lcn_NS_bridge_Binding_Reach_t>(), align_of::<t__::C::logos_lcn_NS_bridge_Binding_Reach_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_Reach_t", "kind", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_Reach_t, kind), size_of::<t__::C::logos_lcn_NS_bridge_Binding_Reach_KIND_t>()));
    w__(&mut o__, format!("struct {} {} {}", "logos_lcn_NS_bridge_Binding_t", size_of::<t__::C::logos_lcn_NS_bridge_Binding_t>(), align_of::<t__::C::logos_lcn_NS_bridge_Binding_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_t", "alias", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_t, alias), size_of::<t__::C::logos_tstr_size_1_64_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_t", "contract", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_t, contract), size_of::<sdk__::abi::c::logos_schema_commitment_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_t", "events", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_t, events), size_of::<*const t__::C::logos_lcn_NS_bridge_Binding_Events_LI_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_t", "events_count", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_t, events_count), size_of::<usize>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_t", "methods", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_t, methods), size_of::<*const t__::C::logos_lcn_NS_bridge_Binding_Methods_LI_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_t", "methods_count", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_t, methods_count), size_of::<usize>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Binding_t", "reach", offset_of!(t__::C::logos_lcn_NS_bridge_Binding_t, reach), size_of::<t__::C::logos_lcn_NS_bridge_Binding_Reach_t>()));
    w__(&mut o__, format!("struct {} {} {}", "logos_lcn_NS_bridge_Bridge_t", size_of::<t__::C::logos_lcn_NS_bridge_Bridge_t>(), align_of::<t__::C::logos_lcn_NS_bridge_Bridge_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Bridge_t", "bindings", offset_of!(t__::C::logos_lcn_NS_bridge_Bridge_t, bindings), size_of::<*const t__::C::logos_lcn_NS_bridge_Binding_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Bridge_t", "bindings_count", offset_of!(t__::C::logos_lcn_NS_bridge_Bridge_t, bindings_count), size_of::<usize>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Bridge_t", "format", offset_of!(t__::C::logos_lcn_NS_bridge_Bridge_t, format), size_of::<*const ::std::ffi::c_char>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Bridge_t", "module", offset_of!(t__::C::logos_lcn_NS_bridge_Bridge_t, module), size_of::<t__::C::logos_tstr_size_1_64_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Bridge_t", "runtime_control", offset_of!(t__::C::logos_lcn_NS_bridge_Bridge_t, runtime_control), size_of::<*const t__::C::logos_tstr_size_1_128_t>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Bridge_t", "runtime_control_count", offset_of!(t__::C::logos_lcn_NS_bridge_Bridge_t, runtime_control_count), size_of::<usize>()));
    w__(&mut o__, format!("member {}.{} {} {}", "logos_lcn_NS_bridge_Bridge_t", "version", offset_of!(t__::C::logos_lcn_NS_bridge_Bridge_t, version), size_of::<u64>()));
    o__
}

/// Each declaration: its name, its schema node and its round trip.
#[rustfmt::skip]
pub static DECLARATIONS: &[(&str, &sdk__::schema::Node, fn(&sdk__::cbor::Value) -> ::core::option::Option<::std::vec::Vec<u8>>)] = &[
    ("lcn.bridge.binding", &t__::lcn::bridge::S__Binding, sdk__::typed::round_trip::<t__::lcn::bridge::Binding>),
    ("lcn.bridge.bridge", &t__::lcn::bridge::S__Bridge, sdk__::typed::round_trip::<t__::lcn::bridge::Bridge>),
];
