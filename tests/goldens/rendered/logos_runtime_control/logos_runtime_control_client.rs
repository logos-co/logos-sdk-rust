// logos_runtime_control_client.rs: typed consumer client for module logos_runtime_control, rendered by logos-sdk-gen
// from description format version 1. A sibling of logos_runtime_control_types. Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use super::logos_runtime_control_types as t__;
use ::logos_sdk as sdk__;

/// The contract's schema root: a route or a lease is asked for by it.
#[rustfmt::skip]
pub const CONTRACT_ROOT: [u8; 32] = [0x7c, 0xef, 0x50, 0x97, 0xfe, 0x2d, 0xf5, 0x34, 0x02, 0xf4, 0xcc, 0x77, 0xd0, 0x16, 0x40, 0x22, 0xa6, 0x24, 0x84, 0xb4, 0xed, 0xcf, 0x41, 0x0e, 0x25, 0xf6, 0x7e, 0x93, 0x6c, 0x4d, 0xf8, 0x30];

/// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.
#[rustfmt::skip]
pub const SCHEMA_RESPONSE: &[u8] = b"\xa3fschemayD\xb0; -- metadata --\n\
    _module = \"logos_runtime_control\"\n\
    \n\
    logos.runtime_control.cursor = tstr .size (1..512)\n\
    logos.runtime_control.inventory_collection =\n\
    \x20   \"modules\" / \"routes\" / \"remote-listeners\" / \"provider-exports\"\n\
    \n\
    logos.runtime_control.reason = tstr .size (0..512)\n\
    logos.runtime_control.decision_id = tstr .size (1..128)\n\
    logos.runtime_control.failure_code = tstr .size (1..64)\n\
    logos.runtime_control.path = tstr .size (1..4096)\n\
    \n\
    logos.runtime_control.state =\n\
    \x20   \"unloaded\" /\n\
    \x20   \"loaded\" /\n\
    \x20   \"ready\" /\n\
    \x20   \"stopping\" /\n\
    \x20   \"error\"\n\
    \n\
    logos.runtime_control.mode =\n\
    \x20   \"direct\" /\n\
    \x20   \"local-transport\" /\n\
    \x20   \"remote-transport\"\n\
    \n\
    logos.runtime_control.route_state =\n\
    \x20   \"establishing\" /\n\
    \x20   \"ready\" /\n\
    \x20   \"revoked\" /\n\
    \x20   \"failed\" /\n\
    \x20   \"closed\"\n\
    \n\
    logos.runtime_control.unix_stream_runtime_address = {\n\
    \x20   transport: \"unix-stream\",\n\
    \x20   path: logos.runtime_control.path,\n\
    \x20   ? profile: logos.runtime.address_profile,\n\
    }\n\
    \n\
    logos.runtime_control.runtime_address =\n\
    \x20   logos.runtime_control.unix_stream_runtime_address /\n\
    \x20   logos.runtime.tls_tcp_runtime_address /\n\
    \x20   logos.runtime.quic_runtime_address\n\
    \n\
    logos.runtime_control.runtime_endpoint = {\n\
    \x20   ? runtime_instance_id: logos.runtime.runtime_instance_id,\n\
    \x20   address: logos.runtime_control.runtime_address,\n\
    }\n\
    \n\
    logos.runtime_control.open_admission_result = {\n\
    \x20   admission: logos.runtime.admission_reference,\n\
    \x20   export: logos.runtime.export_reference,\n\
    \x20   valid_until: uint64,\n\
    \x20   share_control_connection: bool,\n\
    }\n\
    \n\
    logos.runtime_control.remote_listener_record = {\n\
    \x20   address: logos.runtime.remote_listener_address,\n\
    \x20   enabled: bool,\n\
    \x20   runtime_control_enabled: bool,\n\
    }\n\
    \n\
    logos.runtime_control.provider_export_record = {\n\
    \x20   listener: logos.runtime.remote_listener_address,\n\
    \x20   provider: logos.runtime.module_provider_address,\n\
    \x20   enabled: bool,\n\
    }\n\
    \n\
    logos.runtime_control.remote_provider_target = {\n\
    \x20   runtime: logos.runtime_control.runtime_endpoint,\n\
    \x20   ? provider: logos.runtime.module_provider_id,\n\
    \x20   ? module: logos.runtime.module_name,\n\
    }\n\
    \n\
    logos.runtime_control.execution_state = {\n\
    \x20   revision: uint64,\n\
    \x20   intent: \"uninitialized\" / \"requested\" / \"stopped\",\n\
    \x20   ? intent_revision: uint64,\n\
    }\n\
    \n\
    logos.runtime_control.module_record = {\n\
    \x20   ? failure: logos.runtime_control.failure_code,\n\
    \x20   module: logos.runtime.module_name,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    \x20   ? remote: logos.runtime_control.remote_provider_target,\n\
    \x20   ? instance: logos.runtime.module_instance_id,\n\
    \x20   ? state_assignment: logos.runtime.module_state_assignment_id,\n\
    \x20   ? execution: logos.runtime_control.execution_state,\n\
    \x20   state: logos.runtime_control.state,\n\
    \x20   mode: logos.runtime_control.mode,\n\
    \x20   ? primary_contract: logos.schema_commitment,\n\
    \x20   ? implements: [* logos.schema_commitment],\n\
    \x20   ? extends: [* logos.schema_commitment],\n\
    \x20   ? reason: logos.runtime_control.reason,\n\
    }\n\
    \n\
    logos.runtime_control.invocation_descriptor =\n\
    \x20   {\n\
    \x20       kind: \"local-transport\",\n\
    \x20       profile: \"logos.local.unix-stream\",\n\
    \x20       path: logos.runtime_control.path,\n\
    \x20       ticket: bstr .size 32,\n\
    \x20   } /\n\
    \x20   {\n\
    \x20       kind: \"remote-transport\",\n\
    \x20       runtime: logos.runtime.runtime_instance_id,\n\
    \x20       provider: logos.runtime.module_provider_id,\n\
    \x20       endpoint: logos.runtime.remote_listener_address,\n\
    \x20       ticket: bstr .size 32,\n\
    \x20   }\n\
    \n\
    logos.runtime_control.route_failure = {\n\
    \x20   code: logos.runtime_control.failure_code,\n\
    \x20   ? message: logos.runtime_control.reason,\n\
    }\n\
    \n\
    logos.runtime_control.error_code =\n\
    \x20   \"stale-revision\" /\n\
    \x20   \"configuration-rejected\" /\n\
    \x20   \"declaration-unavailable\"\n\
    \n\
    logos.runtime_control.error = {\n\
    \x20   code: logos.runtime_control.error_code,\n\
    \x20   ? current_revision: uint64,\n\
    }\n\
    \n\
    logos.runtime_control.route_access = {\n\
    \x20   ? methods: [* bstr .size 32],\n\
    \x20   ? publish_events: [* bstr .size 32],\n\
    \x20   ? subscribe_events: [* bstr .size 32],\n\
    }\n\
    \n\
    logos.runtime_control.provider_requirement_cardinality =\n\
    \x20   \"single\" /\n\
    \x20   \"all-runtime-visible\"\n\
    \n\
    logos.runtime_control.route_record = {\n\
    \x20   route: logos.runtime.route_id,\n\
    \x20   consumer: logos.runtime.consumer_reference,\n\
    \x20   target_provider: logos.runtime.module_provider_address,\n\
    \x20   module: logos.runtime.module_name,\n\
    \x20   ? instance: logos.runtime.module_instance_id,\n\
    \x20   ? expected_contract: logos.schema_commitment,\n\
    \x20   access: logos.runtime_control.route_access,\n\
    \x20   state: logos.runtime_control.route_state,\n\
    \x20   ? invocation: logos.runtime_control.invocation_descriptor,\n\
    \x20   ? decision_id: logos.runtime_control.decision_id,\n\
    \x20   ? expires_at: uint64,\n\
    \x20   ? failure: logos.runtime_control.route_failure,\n\
    }\n\
    \n\
    logos.runtime_control.establish_route_request = {\n\
    \x20   request_key: tstr .size (1..128),\n\
    \x20   contract: logos.schema_commitment,\n\
    \x20   cardinality: logos.runtime_control.provider_requirement_cardinality,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    \x20   access: logos.runtime_control.route_access,\n\
    }\n\
    \n\
    logos.runtime_control.route_continuation = {\n\
    \x20   provider: logos.runtime.module_provider_address,\n\
    \x20   target: logos.runtime_control.remote_provider_target,\n\
    }\n\
    \n\
    logos.runtime_control.establish_route_response = {\n\
    \x20   routes: [* logos.runtime_control.route_record],\n\
    \x20   continuations: [* logos.runtime_control.route_continuation],\n\
    \x20   partial: bool,\n\
    }\n\
    \n\
    logos.runtime_control.renew_route_request = {\n\
    \x20   request_key: tstr .size (1..128),\n\
    \x20   route: logos.runtime.route_id,\n\
    }\n\
    \n\
    logos.runtime_control.renew_route_response = {\n\
    \x20   route: logos.runtime_control.route_record,\n\
    \x20   ? session: logos.runtime_control.renewal_session_outcome,\n\
    }\n\
    \n\
    logos.runtime_control.renewal_session_outcome =\n\
    \x20     logos.runtime_control.renewal_session_continued\n\
    \x20   / logos.runtime_control.renewal_session_not_continued\n\
    \x20   / logos.runtime_control.renewal_session_unconfirmed\n\
    \n\
    logos.runtime_control.renewal_session_continued = {\n\
    \x20   outcome: \"continued\",\n\
    \x20   revision: uint64,\n\
    \x20   expires_at: uint64,\n\
    \x20   valid_for_ms: uint64,\n\
    }\n\
    \n\
    logos.runtime_control.renewal_session_not_continued = {\n\
    \x20   outcome: \"not-continued\",\n\
    }\n\
    \n\
    logos.runtime_control.renewal_session_unconfirmed = {\n\
    \x20   outcome: \"unconfirmed\",\n\
    }\n\
    \n\
    logos.runtime_control.describe_provider_request = {\n\
    \x20   provider: logos.runtime.module_provider_address,\n\
    }\n\
    \n\
    logos.runtime_control.describe_provider_response = {\n\
    \x20   provider: logos.runtime.module_provider_address,\n\
    \x20   surface: bstr .size (1..8388608),\n\
    }\n\
    \n\
    logos.runtime_control.get_self_request = {}\n\
    \n\
    logos.runtime_control.get_self_response = {\n\
    \x20   consumer: logos.runtime.module_instance_address,\n\
    }\n\
    \n\
    logos.runtime_control.list_modules_request = {\n\
    \x20   ? module: logos.runtime.module_name,\n\
    \x20   ? instance: logos.runtime.module_instance_id,\n\
    \x20   ? cursor: logos.runtime_control.cursor,\n\
    \x20   ? limit: uint16,\n\
    }\n\
    \n\
    logos.runtime_control.list_modules_response = {\n\
    \x20   modules: [* logos.runtime_control.module_record],\n\
    \x20   ? next_cursor: logos.runtime_control.cursor,\n\
    }\n\
    \n\
    logos.runtime_control.list_routes_request = {\n\
    \x20   ? module: logos.runtime.module_name,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    \x20   ? cursor: logos.runtime_control.cursor,\n\
    \x20   ? limit: uint16,\n\
    }\n\
    \n\
    logos.runtime_control.list_routes_response = {\n\
    \x20   routes: [* logos.runtime_control.route_record],\n\
    \x20   ? next_cursor: logos.runtime_control.cursor,\n\
    }\n\
    \n\
    logos.runtime_control.list_remote_listeners_request = {\n\
    \x20   ? cursor: logos.runtime_control.cursor,\n\
    \x20   ? limit: uint16,\n\
    }\n\
    \n\
    logos.runtime_control.list_remote_listeners_response = {\n\
    \x20   listeners: [* logos.runtime_control.remote_listener_record],\n\
    \x20   ? next_cursor: logos.runtime_control.cursor,\n\
    }\n\
    \n\
    logos.runtime_control.set_remote_listener_request = {\n\
    \x20   listener: logos.runtime_control.remote_listener_record,\n\
    }\n\
    \n\
    logos.runtime_control.set_remote_listener_response = {\n\
    \x20   listener: logos.runtime_control.remote_listener_record,\n\
    }\n\
    \n\
    logos.runtime_control.list_provider_exports_request = {\n\
    \x20   ? listener: logos.runtime.remote_listener_address,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    \x20   ? cursor: logos.runtime_control.cursor,\n\
    \x20   ? limit: uint16,\n\
    }\n\
    \n\
    logos.runtime_control.list_provider_exports_response = {\n\
    \x20   exports: [* logos.runtime_control.provider_export_record],\n\
    \x20   ? next_cursor: logos.runtime_control.cursor,\n\
    }\n\
    \n\
    logos.runtime_control.set_provider_export_request = {\n\
    \x20   export: logos.runtime_control.provider_export_record,\n\
    }\n\
    \n\
    logos.runtime_control.set_provider_export_response = {\n\
    \x20   export: logos.runtime_control.provider_export_record,\n\
    }\n\
    \n\
    logos.runtime_control.close_route_request = {\n\
    \x20   route: logos.runtime.route_id,\n\
    \x20   ? reason: logos.runtime_control.reason,\n\
    }\n\
    \n\
    logos.runtime_control.close_route_response = {\n\
    \x20   route: logos.runtime.route_id,\n\
    \x20   state: logos.runtime_control.route_state,\n\
    }\n\
    \n\
    logos.runtime_control.create_module_request = {\n\
    \x20   request_key: tstr .size (1..128),\n\
    \x20   module: logos.runtime.module_name,\n\
    }\n\
    \n\
    logos.runtime_control.create_module_response =\n\
    \x20   {\n\
    \x20       module: logos.runtime.module_name,\n\
    \x20       instance: logos.runtime.module_instance_id,\n\
    \x20   } /\n\
    \x20   { error: logos.runtime_control.error }\n\
    \n\
    logos.runtime_control.start_module_request = {\n\
    \x20   module: logos.runtime.module_name,\n\
    \x20   ? instance: logos.runtime.module_instance_id,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    \x20   ? expected_execution_revision: uint64,\n\
    \x20   ? request_key: tstr .size (1..128),\n\
    }\n\
    \n\
    logos.runtime_control.start_module_response =\n\
    \x20   {\n\
    \x20       module: logos.runtime.module_name,\n\
    \x20       ? instance: logos.runtime.module_instance_id,\n\
    \x20       ? provider: logos.runtime.module_provider_address,\n\
    \x20       state: logos.runtime_control.state,\n\
    \x20   } /\n\
    \x20   { error: logos.runtime_control.error }\n\
    \n\
    logos.runtime_control.stop_module_request = {\n\
    \x20   module: logos.runtime.module_name,\n\
    \x20   ? instance: logos.runtime.module_instance_id,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    \x20   ? expected_execution_revision: uint64,\n\
    }\n\
    \n\
    logos.runtime_control.stop_module_response =\n\
    \x20   {\n\
    \x20       module: logos.runtime.module_name,\n\
    \x20       ? instance: logos.runtime.module_instance_id,\n\
    \x20       ? provider: logos.runtime.module_provider_address,\n\
    \x20       state: logos.runtime_control.state,\n\
    \x20   } /\n\
    \x20   { error: logos.runtime_control.error }\n\
    \n\
    logos.runtime_control.recover_module_request = {\n\
    \x20   module: logos.runtime.module_name,\n\
    \x20   instance: logos.runtime.module_instance_id,\n\
    \x20   expected_execution_revision: uint64,\n\
    }\n\
    \n\
    logos.runtime_control.recover_module_response =\n\
    \x20   {\n\
    \x20       module: logos.runtime.module_name,\n\
    \x20       instance: logos.runtime.module_instance_id,\n\
    \x20       state: logos.runtime_control.state,\n\
    \x20   } /\n\
    \x20   { error: logos.runtime_control.error }\n\
    \n\
    logos.runtime_control.retire_module_request = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   expected_execution_revision: uint64,\n\
    }\n\
    \n\
    logos.runtime_control.retire_module_response =\n\
    \x20   {} /\n\
    \x20   { error: logos.runtime_control.error }\n\
    \n\
    logos.runtime_control.report_failure_request = {\n\
    \x20   ? reason: logos.runtime_control.reason,\n\
    }\n\
    \n\
    logos.runtime_control.report_failure_response = {}\n\
    \n\
    logos.runtime_control.shutdown_runtime_request = {}\n\
    \n\
    logos.runtime_control.shutdown_runtime_response = {}\n\
    \n\
    logos.runtime_control.execution_selection = {\n\
    \x20   ? signer: {\n\
    \x20       profile: \"logos.package-signing.cose-sign1-slh-dsa-sha2-192s\",\n\
    \x20       public_key: bstr .size 48,\n\
    \x20   },\n\
    \x20   ? package: {\n\
    \x20       package: tstr .size (1..128),\n\
    \x20       version: tstr .size (1..128),\n\
    \x20   },\n\
    \x20   implementation:\n\
    \x20       { strategy: \"direct_static\" } /\n\
    \x20       { strategy: \"direct_dynamic\" } /\n\
    \x20       {\n\
    \x20           strategy: \"hosted_dynamic\",\n\
    \x20           placement: \"process\" / \"sandbox\" / \"container\",\n\
    \x20           ? shared_host: true,\n\
    \x20       } /\n\
    \x20       { strategy: \"implementation-specific\" },\n\
    }\n\
    \n\
    logos.runtime_control.get_start_receipt_request = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   request_key: tstr .size (1..128),\n\
    }\n\
    \n\
    logos.runtime_control.get_start_receipt_response = {\n\
    \x20   ? intent_revision: uint64,\n\
    }\n\
    \n\
    logos.runtime_control.get_execution_summary_request = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    }\n\
    \n\
    logos.runtime_control.get_execution_summary_response = {\n\
    \x20   ? failure: logos.runtime_control.failure_code,\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   state: logos.runtime_control.state,\n\
    \x20   execution: logos.runtime_control.execution_state,\n\
    \x20   ? selection: logos.runtime_control.execution_selection,\n\
    \x20   realization: \"current\" / \"absent\" / \"unknown\",\n\
    }\n\
    \n\
    logos.runtime_control.get_readiness_request = {\n\
    \x20   module: logos.runtime.module_name,\n\
    \x20   ? instance: logos.runtime.module_instance_id,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    }\n\
    \n\
    logos.runtime_control.get_readiness_response = {\n\
    \x20   ? failure: logos.runtime_control.failure_code,\n\
    \x20   module: logos.runtime.module_name,\n\
    \x20   ? instance: logos.runtime.module_instance_id,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    \x20   ? execution: logos.runtime_control.execution_state,\n\
    \x20   state: logos.runtime_control.state,\n\
    \x20   ? reason: logos.runtime_control.reason,\n\
    }\n\
    \n\
    logos.runtime_control.permission_setting = {\n\
    \x20   permission: tstr .size (1..128),\n\
    \x20   constraints: bstr .size (1..1048576),\n\
    }\n\
    \n\
    logos.runtime_control.get_execution_permissions_request = {}\n\
    \n\
    logos.runtime_control.get_execution_permissions_response = {\n\
    \x20   status: \"available\",\n\
    \x20   permissions: [* logos.runtime_control.permission_setting],\n\
    } / {\n\
    \x20   status: \"unavailable\",\n\
    }\n\
    \n\
    logos.runtime_control.permission_settings_state = {\n\
    \x20   revision: uint64,\n\
    \x20   permissions: [* logos.runtime_control.permission_setting],\n\
    \x20   application: \"pending\" / \"applied\" / \"failed\",\n\
    \x20   ? failure: logos.runtime_control.failure_code,\n\
    }\n\
    \n\
    logos.runtime_control.get_permission_settings_request = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    }\n\
    \n\
    logos.runtime_control.get_permission_settings_response = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   state: logos.runtime_control.permission_settings_state,\n\
    }\n\
    \n\
    logos.runtime_control.update_permission_settings_request = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   expected_revision: uint64,\n\
    \x20   permissions: [* logos.runtime_control.permission_setting],\n\
    }\n\
    \n\
    logos.runtime_control.update_permission_settings_response =\n\
    \x20   {\n\
    \x20       target: logos.runtime.module_instance_address,\n\
    \x20       state: logos.runtime_control.permission_settings_state,\n\
    \x20   } /\n\
    \x20   { error: logos.runtime_control.error }\n\
    \n\
    logos.runtime_control.permission_settings_changed_event = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   state: logos.runtime_control.permission_settings_state,\n\
    }\n\
    \n\
    logos.runtime_control.get_configuration_schema_request = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    }\n\
    \n\
    logos.runtime_control.get_configuration_schema_response = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   state_revision: uint64,\n\
    \x20   schema: logos.module_configuration.schema_binding,\n\
    }\n\
    \n\
    logos.runtime_control.get_configuration_summary_request = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    }\n\
    \n\
    logos.runtime_control.get_configuration_summary_response = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   state: logos.module_configuration.configuration_state_summary,\n\
    }\n\
    \n\
    logos.runtime_control.get_configuration_request = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    }\n\
    \n\
    logos.runtime_control.get_configuration_response = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   state: logos.module_configuration.configuration_state,\n\
    }\n\
    \n\
    logos.runtime_control.update_configuration_request =\n\
    \x20   {\n\
    \x20       target: logos.runtime.module_instance_address,\n\
    \x20       expected_state_revision: uint64,\n\
    \x20       expected_schema_commitment: logos.module_configuration.schema_commitment,\n\
    \x20       action: \"stage\",\n\
    \x20       value: logos.module_configuration.configuration_value,\n\
    \x20   } /\n\
    \x20   {\n\
    \x20       target: logos.runtime.module_instance_address,\n\
    \x20       expected_state_revision: uint64,\n\
    \x20       expected_schema_commitment: logos.module_configuration.schema_commitment,\n\
    \x20       action: \"discard\",\n\
    \x20   }\n\
    \n\
    logos.runtime_control.update_configuration_response =\n\
    \x20   {\n\
    \x20       target: logos.runtime.module_instance_address,\n\
    \x20       state_revision: uint64,\n\
    \x20       ? staged: logos.module_configuration.value_record,\n\
    \x20   } /\n\
    \x20   { error: logos.runtime_control.error }\n\
    \n\
    logos.runtime_control.apply_configuration_request = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   expected_state_revision: uint64,\n\
    }\n\
    \n\
    logos.runtime_control.apply_configuration_response =\n\
    \x20   {\n\
    \x20       target: logos.runtime.module_instance_address,\n\
    \x20       state_revision: uint64,\n\
    \x20       applied_value_revision: uint64,\n\
    \x20   } /\n\
    \x20   { error: logos.runtime_control.error }\n\
    \n\
    logos.runtime_control.configuration_state_changed_event = {\n\
    \x20   target: logos.runtime.module_instance_address,\n\
    \x20   state: logos.module_configuration.configuration_state_summary,\n\
    }\n\
    \n\
    logos.runtime_control.execution_state_changed_event = {\n\
    \x20   module: logos.runtime.module_name,\n\
    \x20   instance: logos.runtime.module_instance_id,\n\
    \x20   execution: logos.runtime_control.execution_state,\n\
    }\n\
    \n\
    logos.runtime_control.inventory_changed_event = {\n\
    \x20   collection: logos.runtime_control.inventory_collection,\n\
    }\n\
    \n\
    logos.runtime_control.module_state_changed_event = {\n\
    \x20   ? failure: logos.runtime_control.failure_code,\n\
    \x20   module: logos.runtime.module_name,\n\
    \x20   ? instance: logos.runtime.module_instance_id,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    \x20   old_state: logos.runtime_control.state,\n\
    \x20   new_state: logos.runtime_control.state,\n\
    \x20   ? reason: logos.runtime_control.reason,\n\
    }\n\
    \n\
    logos.runtime_control.route_state_changed_event = {\n\
    \x20   route: logos.runtime.route_id,\n\
    \x20   old_state: logos.runtime_control.route_state,\n\
    \x20   new_state: logos.runtime_control.route_state,\n\
    \x20   ? module: logos.runtime.module_name,\n\
    \x20   ? provider: logos.runtime.module_provider_address,\n\
    \x20   ? reason: logos.runtime_control.reason,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x82\xa3hdocumenty\x08Dlogos.module_configuration.schema_commitment = {\n\
    \x20 commitment_model: \"logos.commitment-model.2026-10\",\n\
    \x20 schema_root: bstr .size 32,\n\
    \x20 schema_subtree_root: bstr .size 32,\n\
    \x20 hash_profile: \"logos.hash-profile.2026-08.choice-index\",\n\
    \x20 hash_suite: \"logos.hash-suite.blake3-256\",\n\
    }\n\
    \n\
    logos.module_configuration.configuration_value =\n\
    \x20 bstr .size (1..8388608)\n\
    \n\
    logos.module_configuration.schema_binding = {\n\
    \x20 document: tstr .size (1..1048576),\n\
    \x20 root: tstr .size (1..255),\n\
    \x20 schema_commitment: logos.module_configuration.schema_commitment,\n\
    \x20 ? live_reconfiguration: true,\n\
    }\n\
    \n\
    logos.module_configuration.configuration_declaration = {\n\
    \x20 schema: logos.module_configuration.schema_binding,\n\
    \x20 ? default_value: logos.module_configuration.configuration_value,\n\
    }\n\
    \n\
    logos.module_configuration.provenance =\n\
    \x20 \"package-default\" /\n\
    \x20 \"protected-provisioning\" /\n\
    \x20 \"runtime-control-update\"\n\
    \n\
    logos.module_configuration.value_record = {\n\
    \x20 value: logos.module_configuration.configuration_value,\n\
    \x20 schema_commitment: logos.module_configuration.schema_commitment,\n\
    \x20 value_root: bstr .size 32,\n\
    \x20 value_revision: uint64,\n\
    \x20 provenance: logos.module_configuration.provenance,\n\
    }\n\
    \n\
    logos.module_configuration.value_record_metadata = {\n\
    \x20 schema_commitment: logos.module_configuration.schema_commitment,\n\
    \x20 value_root: bstr .size 32,\n\
    \x20 value_revision: uint64,\n\
    \x20 provenance: logos.module_configuration.provenance,\n\
    }\n\
    \n\
    logos.module_configuration.configuration_state = {\n\
    \x20 state_revision: uint64,\n\
    \x20 schema_commitment: logos.module_configuration.schema_commitment,\n\
    \x20 ? current: logos.module_configuration.value_record,\n\
    \x20 ? staged: logos.module_configuration.value_record,\n\
    }\n\
    \n\
    logos.module_configuration.configuration_state_summary = {\n\
    \x20 state_revision: uint64,\n\
    \x20 ? schema_commitment: logos.module_configuration.schema_commitment,\n\
    \x20 ? current: logos.module_configuration.value_record_metadata,\n\
    \x20 ? staged: logos.module_configuration.value_record_metadata,\n\
    }\n\
    \n\
    logos.module_configuration.configuration_input = {\n\
    \x20 value: logos.module_configuration.configuration_value,\n\
    \x20 schema_commitment: logos.module_configuration.schema_commitment,\n\
    \x20 value_revision: uint64,\n\
    }\n\
    inamespacex\x1alogos.module_configurationjcommitment\xa4jhash_suitex\x1blogos.hash-suite.blake3-256kschema_rootX O\xfa<\x07O\xac\x91\xed\x0f\x14gt\xe7\xd7]\xd0\x1dQ\x7fH\xf9\x01hs\x8e\x18\xbd\xdd\xcc\x81B\x9clhash_profilex\'logos.hash-profile.2026-08.choice-indexpcommitment_modelx\x1elogos.commitment-model.2026-10\xa3hdocumenty\x06\xealogos.runtime.module_name = tstr .size (1..64)\n\
    logos.runtime.runtime_instance_id = tstr .size (1..128)\n\
    logos.runtime.module_instance_id = tstr .size (1..128)\n\
    logos.runtime.module_provider_id = tstr .size (1..128)\n\
    logos.runtime.route_id = tstr .size (1..128)\n\
    logos.runtime.module_state_assignment_id = tstr .size (1..128)\n\
    \n\
    logos.runtime.module_instance_address = {\n\
    \x20   runtime_instance_id: logos.runtime.runtime_instance_id,\n\
    \x20   module_instance_id: logos.runtime.module_instance_id,\n\
    }\n\
    \n\
    logos.runtime.admission_reference = {\n\
    \x20   target_runtime: logos.runtime.runtime_instance_id,\n\
    \x20   admission_id: bstr .size 32,\n\
    }\n\
    \n\
    logos.runtime.consumer_reference =\n\
    \x20   logos.runtime.module_instance_address /\n\
    \x20   logos.runtime.admission_reference\n\
    \n\
    logos.runtime.module_provider_address = {\n\
    \x20   ? runtime_instance_id: logos.runtime.runtime_instance_id,\n\
    \x20   provider: logos.runtime.module_provider_id,\n\
    }\n\
    \n\
    logos.runtime.address_profile = tstr .size (1..128)\n\
    logos.runtime.host_name = tstr .size (1..255)\n\
    logos.runtime.port = uint16\n\
    logos.runtime.server_name = tstr .size (1..255)\n\
    \n\
    logos.runtime.tls_tcp_runtime_address = {\n\
    \x20   transport: \"tls-tcp\",\n\
    \x20   host: logos.runtime.host_name,\n\
    \x20   port: logos.runtime.port,\n\
    \x20   ? server_name: logos.runtime.server_name,\n\
    \x20   profile: logos.runtime.address_profile,\n\
    }\n\
    \n\
    logos.runtime.quic_runtime_address = {\n\
    \x20   transport: \"quic\",\n\
    \x20   host: logos.runtime.host_name,\n\
    \x20   port: logos.runtime.port,\n\
    \x20   ? server_name: logos.runtime.server_name,\n\
    \x20   profile: logos.runtime.address_profile,\n\
    }\n\
    \n\
    logos.runtime.remote_listener_address =\n\
    \x20   logos.runtime.tls_tcp_runtime_address /\n\
    \x20   logos.runtime.quic_runtime_address\n\
    \n\
    logos.runtime.export_reference = {\n\
    \x20   listener: logos.runtime.remote_listener_address,\n\
    \x20   provider: logos.runtime.module_provider_id,\n\
    }\n\
    inamespacemlogos.runtimejcommitment\xa4jhash_suitex\x1blogos.hash-suite.blake3-256kschema_rootX iD\xf8\xe9\xbe\xd4U\x90X\xb5\x7f\x1d\x07\x1c\r x\x88\x13%|d\xc3`\xc4\x15 h\xb4\xcf\x9a\xe5lhash_profilex\'logos.hash-profile.2026-08.choice-indexpcommitment_modelx\x1elogos.commitment-model.2026-10";

/// [SPEC RUNTIME §9.3.12] The declaration root of method `apply_configuration`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_APPLY_CONFIGURATION: [u8; 32] = [0x85, 0x5a, 0x13, 0xcf, 0xba, 0x47, 0x1e, 0x3d, 0x25, 0x42, 0x20, 0x27, 0x18, 0x48, 0xef, 0x93, 0xf5, 0x73, 0x51, 0x75, 0x1d, 0x91, 0x6d, 0xff, 0xf2, 0x85, 0x42, 0x7c, 0x4b, 0xf7, 0xa8, 0xde];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `close_route`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_CLOSE_ROUTE: [u8; 32] = [0x98, 0x23, 0x2e, 0xe3, 0xee, 0xdb, 0x15, 0xfb, 0xbd, 0x8d, 0xda, 0x08, 0xbd, 0x86, 0xce, 0x6c, 0xea, 0xeb, 0x84, 0xa4, 0xc0, 0x43, 0x6a, 0xef, 0x86, 0xbe, 0x9a, 0xed, 0xcc, 0xbe, 0x9a, 0x89];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `create_module`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_CREATE_MODULE: [u8; 32] = [0xb4, 0xae, 0xda, 0xdb, 0x80, 0xd1, 0xbd, 0x96, 0x2c, 0x74, 0x0a, 0xab, 0x06, 0x00, 0x37, 0xaf, 0x2d, 0xaf, 0x31, 0xdb, 0xd2, 0x9f, 0x85, 0xd0, 0xc4, 0xd0, 0x77, 0x43, 0xea, 0x4d, 0x1a, 0xa2];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `describe_provider`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_DESCRIBE_PROVIDER: [u8; 32] = [0xab, 0x28, 0x13, 0x70, 0xcd, 0x5a, 0xaa, 0xf4, 0xf4, 0x55, 0x91, 0xd5, 0xd3, 0xeb, 0xd9, 0x44, 0xdd, 0x0b, 0x02, 0x5f, 0x54, 0xc7, 0x7d, 0x7d, 0xe3, 0x87, 0x0f, 0x69, 0x63, 0x05, 0xa3, 0xfe];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `establish_route`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_ESTABLISH_ROUTE: [u8; 32] = [0xd3, 0x3a, 0x1b, 0xc9, 0x86, 0x8c, 0x49, 0xa1, 0x0e, 0x69, 0xed, 0x5f, 0xf6, 0x71, 0xe5, 0x90, 0xf1, 0xdb, 0x9b, 0xd1, 0xf5, 0x39, 0xee, 0x05, 0xc3, 0xfd, 0x64, 0xec, 0x80, 0x39, 0x55, 0x8f];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `get_configuration`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_GET_CONFIGURATION: [u8; 32] = [0x62, 0xbe, 0xbc, 0x0f, 0x62, 0xdd, 0x60, 0x6e, 0x0c, 0x76, 0x29, 0x2d, 0xf3, 0x4e, 0xc9, 0x67, 0xe8, 0x7a, 0xfe, 0x44, 0xf2, 0x61, 0xa2, 0x92, 0x5b, 0x77, 0x27, 0xf0, 0x20, 0x0b, 0x4c, 0x5e];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `get_configuration_schema`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_GET_CONFIGURATION_SCHEMA: [u8; 32] = [0xda, 0x94, 0xe4, 0x64, 0xcf, 0x64, 0x67, 0x36, 0xda, 0x4e, 0xca, 0xcf, 0x9c, 0xfa, 0x74, 0xf5, 0x66, 0x21, 0x7a, 0x71, 0x78, 0x53, 0xc6, 0x43, 0x34, 0xc2, 0xb8, 0x14, 0x83, 0xdd, 0xbe, 0x55];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `get_configuration_summary`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_GET_CONFIGURATION_SUMMARY: [u8; 32] = [0xe0, 0x0b, 0x0f, 0x83, 0xef, 0xdf, 0xb9, 0xb9, 0x2b, 0x19, 0x8a, 0x9c, 0x4a, 0xc4, 0x4d, 0xe1, 0xa9, 0xdc, 0xf1, 0xae, 0x44, 0x80, 0x52, 0x33, 0x78, 0x61, 0x09, 0xbc, 0x32, 0xd6, 0x64, 0x7f];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `get_execution_permissions`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_GET_EXECUTION_PERMISSIONS: [u8; 32] = [0xdc, 0x9e, 0x5a, 0x4f, 0x05, 0x43, 0x37, 0x0e, 0x98, 0x04, 0x3d, 0x4f, 0x50, 0x25, 0x9f, 0x22, 0x61, 0x41, 0x6c, 0x52, 0x99, 0x60, 0x5f, 0x25, 0xb2, 0xc6, 0xed, 0x57, 0x10, 0x4c, 0xd5, 0x76];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `get_execution_summary`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_GET_EXECUTION_SUMMARY: [u8; 32] = [0x15, 0xe3, 0xcd, 0x9e, 0x6e, 0x28, 0x14, 0xad, 0x9c, 0xa4, 0xef, 0x20, 0x84, 0xa4, 0x44, 0x95, 0xfc, 0xf1, 0x8f, 0xb4, 0xfd, 0xa2, 0x3b, 0x64, 0xd6, 0x74, 0x57, 0x47, 0xbf, 0xc1, 0x9c, 0xd2];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `get_permission_settings`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_GET_PERMISSION_SETTINGS: [u8; 32] = [0xf6, 0x2c, 0xd3, 0x4c, 0x40, 0x2c, 0xd9, 0x44, 0xdd, 0xe7, 0xf6, 0xd1, 0x3e, 0x41, 0x2b, 0xa7, 0x61, 0x63, 0x12, 0x21, 0x67, 0x2a, 0x17, 0xc1, 0xbf, 0xcb, 0xd2, 0x57, 0x36, 0x08, 0x94, 0xd8];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `get_readiness`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_GET_READINESS: [u8; 32] = [0xfe, 0xfd, 0x5e, 0x9f, 0xb5, 0xab, 0x83, 0xcc, 0xcd, 0xbf, 0x70, 0xeb, 0xed, 0xe6, 0x94, 0x82, 0x72, 0x2e, 0x43, 0x88, 0x27, 0x21, 0x90, 0x9a, 0xd9, 0xf0, 0x33, 0x6a, 0xdf, 0x2e, 0x22, 0xdf];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `get_self`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_GET_SELF: [u8; 32] = [0xc4, 0x83, 0x8f, 0x85, 0x49, 0x87, 0x2b, 0xec, 0xeb, 0x33, 0xe9, 0x1d, 0x35, 0x30, 0x65, 0xa6, 0x83, 0x84, 0xdd, 0x4f, 0x8f, 0xfb, 0x27, 0x06, 0xd1, 0x60, 0x12, 0x59, 0x50, 0x15, 0x60, 0xbe];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `get_start_receipt`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_GET_START_RECEIPT: [u8; 32] = [0x58, 0x17, 0xea, 0x35, 0xdd, 0x42, 0xcd, 0x5f, 0x19, 0x87, 0x75, 0x38, 0xfd, 0x6e, 0x59, 0x94, 0xb2, 0x7a, 0xe8, 0x35, 0x63, 0x90, 0x82, 0xa1, 0xb9, 0x3c, 0xce, 0x58, 0x14, 0xfe, 0x21, 0xfb];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `list_modules`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_LIST_MODULES: [u8; 32] = [0x08, 0x6a, 0x55, 0xb4, 0xd5, 0xb4, 0x12, 0x11, 0x26, 0xec, 0x11, 0x74, 0x46, 0x5b, 0x8c, 0xe4, 0x5d, 0x32, 0x90, 0xbd, 0xb1, 0xf8, 0xad, 0x53, 0xca, 0xb7, 0x8c, 0x14, 0x3e, 0x17, 0x28, 0xf6];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `list_provider_exports`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_LIST_PROVIDER_EXPORTS: [u8; 32] = [0x04, 0x3f, 0xa9, 0xde, 0x90, 0x6e, 0x61, 0xfb, 0xa6, 0xb8, 0xdd, 0x93, 0x09, 0x9c, 0x31, 0x50, 0xa9, 0x5b, 0x32, 0xbd, 0x46, 0xf1, 0x47, 0xb6, 0xd8, 0xd0, 0x9d, 0xf0, 0xa2, 0xc6, 0x2e, 0x9f];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `list_remote_listeners`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_LIST_REMOTE_LISTENERS: [u8; 32] = [0x54, 0xe7, 0x72, 0xce, 0xa5, 0x0d, 0xdd, 0x67, 0xa4, 0xc9, 0x9a, 0x94, 0xb4, 0x21, 0xa0, 0xbb, 0x45, 0xf7, 0x7e, 0x15, 0xa3, 0x4f, 0x4d, 0x77, 0x71, 0x8a, 0x87, 0xf1, 0x0a, 0x94, 0x7c, 0xd0];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `list_routes`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_LIST_ROUTES: [u8; 32] = [0x80, 0xe6, 0xa7, 0x71, 0xf8, 0xae, 0xa6, 0x45, 0x04, 0xe4, 0x38, 0xb4, 0x83, 0xd6, 0x02, 0x68, 0xfb, 0xc5, 0x14, 0x22, 0xe8, 0xc6, 0xf2, 0x5b, 0xd3, 0x84, 0xce, 0x1c, 0x14, 0xa1, 0x49, 0xf1];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `recover_module`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_RECOVER_MODULE: [u8; 32] = [0xa9, 0x84, 0x96, 0x34, 0x11, 0xdd, 0x29, 0x08, 0x01, 0xc2, 0x75, 0xf7, 0xc0, 0x5c, 0x2e, 0x32, 0xbf, 0x8f, 0x38, 0xcf, 0xd5, 0xbd, 0x0f, 0xdd, 0x25, 0x69, 0xe3, 0x28, 0x05, 0xaa, 0xb6, 0x04];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `renew_route`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_RENEW_ROUTE: [u8; 32] = [0xd7, 0xed, 0x19, 0x43, 0x1f, 0x22, 0x17, 0x1e, 0x0b, 0x67, 0x7e, 0xd6, 0x3b, 0xb8, 0xb9, 0xa7, 0x08, 0x2a, 0x15, 0x52, 0xca, 0xb8, 0xa9, 0x49, 0x92, 0xf7, 0xe3, 0x59, 0xc1, 0xce, 0xbe, 0x17];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `report_failure`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_REPORT_FAILURE: [u8; 32] = [0x44, 0x1e, 0x08, 0x86, 0xbe, 0x1b, 0xb5, 0xe0, 0x0f, 0xd4, 0x73, 0x06, 0x13, 0x7c, 0xc7, 0x1e, 0x0d, 0x05, 0x2c, 0x78, 0x09, 0x84, 0xff, 0x71, 0xe5, 0x9d, 0x30, 0x12, 0xfb, 0xd7, 0xff, 0x95];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `retire_module`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_RETIRE_MODULE: [u8; 32] = [0x18, 0x8b, 0x31, 0x01, 0xb7, 0xe7, 0x22, 0x9b, 0x1f, 0x73, 0x98, 0x9e, 0x4e, 0x20, 0x8d, 0xe9, 0x4e, 0xeb, 0x3a, 0x90, 0x08, 0xc1, 0x0f, 0x29, 0x36, 0x01, 0x19, 0x33, 0xf0, 0xfc, 0x03, 0xa0];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `set_provider_export`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_SET_PROVIDER_EXPORT: [u8; 32] = [0xb1, 0x60, 0xa5, 0x04, 0xe3, 0xaf, 0x82, 0xda, 0x3d, 0xbf, 0xae, 0x43, 0x89, 0x3c, 0xc1, 0x2f, 0x15, 0x1c, 0xe3, 0x25, 0xa6, 0x3c, 0xb6, 0x8a, 0xbd, 0x99, 0x7f, 0xbc, 0x05, 0xbb, 0x78, 0x57];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `set_remote_listener`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_SET_REMOTE_LISTENER: [u8; 32] = [0x6d, 0x78, 0xa6, 0xf8, 0x82, 0x77, 0x09, 0x98, 0x22, 0xb6, 0x73, 0x44, 0x97, 0x7c, 0x60, 0x3f, 0x3a, 0xdd, 0x75, 0x49, 0xa5, 0xa2, 0x31, 0x31, 0xc8, 0x40, 0xb2, 0xde, 0x86, 0x0c, 0xbb, 0xfd];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `shutdown_runtime`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_SHUTDOWN_RUNTIME: [u8; 32] = [0x54, 0xc6, 0x5a, 0xbd, 0x26, 0xeb, 0xcb, 0xcc, 0xd0, 0x74, 0x6e, 0x5f, 0xec, 0x06, 0x31, 0x23, 0xf6, 0x5f, 0xfe, 0xc4, 0x76, 0x2e, 0xcb, 0xe7, 0x70, 0x77, 0x2f, 0x59, 0x2d, 0x96, 0xfa, 0xb4];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `start_module`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_START_MODULE: [u8; 32] = [0x86, 0x94, 0x44, 0x42, 0x21, 0xf1, 0xca, 0xd1, 0xb9, 0xdb, 0xfc, 0x24, 0x76, 0xc3, 0x79, 0x2d, 0xca, 0x96, 0x17, 0x86, 0xf5, 0x12, 0xdc, 0x6c, 0xef, 0x2e, 0xd9, 0xdc, 0xfc, 0xe6, 0xd0, 0x9f];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `stop_module`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_STOP_MODULE: [u8; 32] = [0x30, 0xff, 0xfb, 0x85, 0xcf, 0x9f, 0x9a, 0xf0, 0x88, 0xce, 0x26, 0x02, 0x65, 0xba, 0x1a, 0xd6, 0xc3, 0xce, 0x38, 0xa8, 0xa3, 0x3b, 0x80, 0x25, 0x62, 0xf1, 0x84, 0x2a, 0x29, 0xce, 0xfc, 0xd5];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `update_configuration`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_UPDATE_CONFIGURATION: [u8; 32] = [0xac, 0xd9, 0xa4, 0xe9, 0x09, 0x68, 0x05, 0x30, 0x84, 0x5b, 0xe5, 0xde, 0x7c, 0x3b, 0x32, 0x9d, 0x25, 0xdb, 0x24, 0xfd, 0x23, 0xc4, 0xd1, 0x69, 0x8b, 0x60, 0x38, 0x81, 0xaf, 0x99, 0x15, 0x1d];

/// [SPEC RUNTIME §9.3.12] The declaration root of method `update_permission_settings`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const METHOD_ROOT_UPDATE_PERMISSION_SETTINGS: [u8; 32] = [0x08, 0x7b, 0x5a, 0xa2, 0x26, 0x8c, 0x91, 0x0f, 0xf2, 0x1d, 0x9a, 0xc0, 0x14, 0x80, 0x7d, 0x7b, 0x6a, 0x12, 0xbc, 0xad, 0xa6, 0x96, 0xc9, 0xfd, 0xfc, 0x97, 0x81, 0xe2, 0x63, 0xc6, 0x52, 0x10];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `configuration_state_changed_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_CONFIGURATION_STATE_CHANGED_EVENT: [u8; 32] = [0xce, 0x82, 0xca, 0x47, 0x10, 0x7d, 0x0d, 0x3d, 0x2e, 0x78, 0x1f, 0xa8, 0xb9, 0x30, 0x90, 0x6a, 0x2d, 0x78, 0xe6, 0x8a, 0xf0, 0xc4, 0x67, 0x3e, 0x04, 0x3a, 0xfa, 0x80, 0xf0, 0xf7, 0x01, 0x2c];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `execution_state_changed_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_EXECUTION_STATE_CHANGED_EVENT: [u8; 32] = [0xf0, 0xe4, 0xa0, 0x4d, 0x31, 0x1d, 0x71, 0xa2, 0x3d, 0x99, 0xfd, 0xfc, 0xff, 0x91, 0x5c, 0x79, 0x7b, 0xf0, 0xef, 0x37, 0x6f, 0x58, 0xd0, 0x3b, 0x9d, 0x7b, 0xab, 0xc6, 0x8c, 0x0b, 0x83, 0x16];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `inventory_changed_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_INVENTORY_CHANGED_EVENT: [u8; 32] = [0xf8, 0xb5, 0xb6, 0xc3, 0x91, 0xf9, 0x4f, 0x72, 0x98, 0xcf, 0x76, 0x6f, 0xf0, 0x9f, 0x16, 0x60, 0x05, 0x38, 0x84, 0x94, 0xa9, 0x53, 0x90, 0x7c, 0x61, 0xe1, 0xb2, 0x08, 0x4e, 0xac, 0x5b, 0x0a];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `module_state_changed_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_MODULE_STATE_CHANGED_EVENT: [u8; 32] = [0x53, 0xb0, 0xc2, 0x3b, 0xd9, 0x8d, 0xd4, 0x74, 0x9e, 0x9f, 0x99, 0x09, 0x62, 0x76, 0x9f, 0xc5, 0x46, 0xde, 0xa1, 0x38, 0x43, 0x67, 0x37, 0xd0, 0x2a, 0x8a, 0xd8, 0xab, 0xb2, 0xb6, 0xb4, 0x13];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `permission_settings_changed_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_PERMISSION_SETTINGS_CHANGED_EVENT: [u8; 32] = [0xbe, 0x7f, 0x05, 0x86, 0x47, 0x19, 0xd6, 0x4f, 0xac, 0x24, 0x0f, 0x2f, 0x7d, 0x08, 0xe6, 0x19, 0x55, 0xa5, 0x4c, 0x36, 0x3d, 0xd4, 0x8c, 0x12, 0xf0, 0x03, 0x61, 0xe0, 0x84, 0x1e, 0x71, 0x24];

/// [SPEC RUNTIME §9.3.12] The declaration root of event `route_state_changed_event`, for a list of
/// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].
#[rustfmt::skip]
pub const EVENT_ROOT_ROUTE_STATE_CHANGED_EVENT: [u8; 32] = [0x00, 0x0a, 0xc4, 0x9f, 0xa2, 0x96, 0x08, 0xc0, 0xb2, 0x0a, 0xa0, 0xc5, 0x9f, 0x10, 0x17, 0xac, 0xe6, 0xfe, 0xdb, 0x9d, 0xc8, 0xdb, 0x85, 0x6b, 0x9d, 0x29, 0xcd, 0x14, 0xea, 0x68, 0xec, 0x15];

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

    /// Blocking call to `apply_configuration` (`logos.runtime_control.apply_configuration`).
    pub fn apply_configuration(&self, request: &t__::logos::runtime_control::ApplyConfigurationRequest) -> ::core::result::Result<t__::logos::runtime_control::ApplyConfigurationResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::ApplyConfigurationRequest, t__::logos::runtime_control::ApplyConfigurationResponse>("apply_configuration", request, false, false)
    }

    /// Asynchronous future call to `apply_configuration` (`logos.runtime_control.apply_configuration`).
    pub fn apply_configuration_async(&self, request: &t__::logos::runtime_control::ApplyConfigurationRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::ApplyConfigurationResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::ApplyConfigurationRequest, t__::logos::runtime_control::ApplyConfigurationResponse>("apply_configuration", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `apply_configuration` (`logos.runtime_control.apply_configuration`).
    pub fn prepare_apply_configuration(&self, request: &t__::logos::runtime_control::ApplyConfigurationRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::ApplyConfigurationResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::ApplyConfigurationRequest, t__::logos::runtime_control::ApplyConfigurationResponse>("apply_configuration", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `close_route` (`logos.runtime_control.close_route`).
    pub fn close_route(&self, request: &t__::logos::runtime_control::CloseRouteRequest) -> ::core::result::Result<t__::logos::runtime_control::CloseRouteResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::CloseRouteRequest, t__::logos::runtime_control::CloseRouteResponse>("close_route", request, false, false)
    }

    /// Asynchronous future call to `close_route` (`logos.runtime_control.close_route`).
    pub fn close_route_async(&self, request: &t__::logos::runtime_control::CloseRouteRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::CloseRouteResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::CloseRouteRequest, t__::logos::runtime_control::CloseRouteResponse>("close_route", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `close_route` (`logos.runtime_control.close_route`).
    pub fn prepare_close_route(&self, request: &t__::logos::runtime_control::CloseRouteRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::CloseRouteResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::CloseRouteRequest, t__::logos::runtime_control::CloseRouteResponse>("close_route", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `create_module` (`logos.runtime_control.create_module`).
    pub fn create_module(&self, request: &t__::logos::runtime_control::CreateModuleRequest) -> ::core::result::Result<t__::logos::runtime_control::CreateModuleResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::CreateModuleRequest, t__::logos::runtime_control::CreateModuleResponse>("create_module", request, false, false)
    }

    /// Asynchronous future call to `create_module` (`logos.runtime_control.create_module`).
    pub fn create_module_async(&self, request: &t__::logos::runtime_control::CreateModuleRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::CreateModuleResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::CreateModuleRequest, t__::logos::runtime_control::CreateModuleResponse>("create_module", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `create_module` (`logos.runtime_control.create_module`).
    pub fn prepare_create_module(&self, request: &t__::logos::runtime_control::CreateModuleRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::CreateModuleResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::CreateModuleRequest, t__::logos::runtime_control::CreateModuleResponse>("create_module", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `describe_provider` (`logos.runtime_control.describe_provider`).
    pub fn describe_provider(&self, request: &t__::logos::runtime_control::DescribeProviderRequest) -> ::core::result::Result<t__::logos::runtime_control::DescribeProviderResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::DescribeProviderRequest, t__::logos::runtime_control::DescribeProviderResponse>("describe_provider", request, false, false)
    }

    /// Asynchronous future call to `describe_provider` (`logos.runtime_control.describe_provider`).
    pub fn describe_provider_async(&self, request: &t__::logos::runtime_control::DescribeProviderRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::DescribeProviderResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::DescribeProviderRequest, t__::logos::runtime_control::DescribeProviderResponse>("describe_provider", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `describe_provider` (`logos.runtime_control.describe_provider`).
    pub fn prepare_describe_provider(&self, request: &t__::logos::runtime_control::DescribeProviderRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::DescribeProviderResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::DescribeProviderRequest, t__::logos::runtime_control::DescribeProviderResponse>("describe_provider", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `establish_route` (`logos.runtime_control.establish_route`).
    pub fn establish_route(&self, request: &t__::logos::runtime_control::EstablishRouteRequest) -> ::core::result::Result<t__::logos::runtime_control::EstablishRouteResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::EstablishRouteRequest, t__::logos::runtime_control::EstablishRouteResponse>("establish_route", request, false, false)
    }

    /// Asynchronous future call to `establish_route` (`logos.runtime_control.establish_route`).
    pub fn establish_route_async(&self, request: &t__::logos::runtime_control::EstablishRouteRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::EstablishRouteResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::EstablishRouteRequest, t__::logos::runtime_control::EstablishRouteResponse>("establish_route", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `establish_route` (`logos.runtime_control.establish_route`).
    pub fn prepare_establish_route(&self, request: &t__::logos::runtime_control::EstablishRouteRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::EstablishRouteResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::EstablishRouteRequest, t__::logos::runtime_control::EstablishRouteResponse>("establish_route", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `get_configuration` (`logos.runtime_control.get_configuration`).
    pub fn get_configuration(&self, request: &t__::logos::runtime_control::GetConfigurationRequest) -> ::core::result::Result<t__::logos::runtime_control::GetConfigurationResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::GetConfigurationRequest, t__::logos::runtime_control::GetConfigurationResponse>("get_configuration", request, false, false)
    }

    /// Asynchronous future call to `get_configuration` (`logos.runtime_control.get_configuration`).
    pub fn get_configuration_async(&self, request: &t__::logos::runtime_control::GetConfigurationRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::GetConfigurationResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::GetConfigurationRequest, t__::logos::runtime_control::GetConfigurationResponse>("get_configuration", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `get_configuration` (`logos.runtime_control.get_configuration`).
    pub fn prepare_get_configuration(&self, request: &t__::logos::runtime_control::GetConfigurationRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::GetConfigurationResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::GetConfigurationRequest, t__::logos::runtime_control::GetConfigurationResponse>("get_configuration", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `get_configuration_schema` (`logos.runtime_control.get_configuration_schema`).
    pub fn get_configuration_schema(&self, request: &t__::logos::runtime_control::GetConfigurationSchemaRequest) -> ::core::result::Result<t__::logos::runtime_control::GetConfigurationSchemaResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::GetConfigurationSchemaRequest, t__::logos::runtime_control::GetConfigurationSchemaResponse>("get_configuration_schema", request, false, false)
    }

    /// Asynchronous future call to `get_configuration_schema` (`logos.runtime_control.get_configuration_schema`).
    pub fn get_configuration_schema_async(&self, request: &t__::logos::runtime_control::GetConfigurationSchemaRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::GetConfigurationSchemaResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::GetConfigurationSchemaRequest, t__::logos::runtime_control::GetConfigurationSchemaResponse>("get_configuration_schema", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `get_configuration_schema` (`logos.runtime_control.get_configuration_schema`).
    pub fn prepare_get_configuration_schema(&self, request: &t__::logos::runtime_control::GetConfigurationSchemaRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::GetConfigurationSchemaResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::GetConfigurationSchemaRequest, t__::logos::runtime_control::GetConfigurationSchemaResponse>("get_configuration_schema", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `get_configuration_summary` (`logos.runtime_control.get_configuration_summary`).
    pub fn get_configuration_summary(&self, request: &t__::logos::runtime_control::GetConfigurationSummaryRequest) -> ::core::result::Result<t__::logos::runtime_control::GetConfigurationSummaryResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::GetConfigurationSummaryRequest, t__::logos::runtime_control::GetConfigurationSummaryResponse>("get_configuration_summary", request, false, false)
    }

    /// Asynchronous future call to `get_configuration_summary` (`logos.runtime_control.get_configuration_summary`).
    pub fn get_configuration_summary_async(&self, request: &t__::logos::runtime_control::GetConfigurationSummaryRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::GetConfigurationSummaryResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::GetConfigurationSummaryRequest, t__::logos::runtime_control::GetConfigurationSummaryResponse>("get_configuration_summary", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `get_configuration_summary` (`logos.runtime_control.get_configuration_summary`).
    pub fn prepare_get_configuration_summary(&self, request: &t__::logos::runtime_control::GetConfigurationSummaryRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::GetConfigurationSummaryResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::GetConfigurationSummaryRequest, t__::logos::runtime_control::GetConfigurationSummaryResponse>("get_configuration_summary", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `get_execution_permissions` (`logos.runtime_control.get_execution_permissions`).
    pub fn get_execution_permissions(&self, request: &t__::logos::runtime_control::GetExecutionPermissionsRequest) -> ::core::result::Result<t__::logos::runtime_control::GetExecutionPermissionsResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::GetExecutionPermissionsRequest, t__::logos::runtime_control::GetExecutionPermissionsResponse>("get_execution_permissions", request, false, false)
    }

    /// Asynchronous future call to `get_execution_permissions` (`logos.runtime_control.get_execution_permissions`).
    pub fn get_execution_permissions_async(&self, request: &t__::logos::runtime_control::GetExecutionPermissionsRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::GetExecutionPermissionsResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::GetExecutionPermissionsRequest, t__::logos::runtime_control::GetExecutionPermissionsResponse>("get_execution_permissions", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `get_execution_permissions` (`logos.runtime_control.get_execution_permissions`).
    pub fn prepare_get_execution_permissions(&self, request: &t__::logos::runtime_control::GetExecutionPermissionsRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::GetExecutionPermissionsResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::GetExecutionPermissionsRequest, t__::logos::runtime_control::GetExecutionPermissionsResponse>("get_execution_permissions", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `get_execution_summary` (`logos.runtime_control.get_execution_summary`).
    pub fn get_execution_summary(&self, request: &t__::logos::runtime_control::GetExecutionSummaryRequest) -> ::core::result::Result<t__::logos::runtime_control::GetExecutionSummaryResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::GetExecutionSummaryRequest, t__::logos::runtime_control::GetExecutionSummaryResponse>("get_execution_summary", request, false, false)
    }

    /// Asynchronous future call to `get_execution_summary` (`logos.runtime_control.get_execution_summary`).
    pub fn get_execution_summary_async(&self, request: &t__::logos::runtime_control::GetExecutionSummaryRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::GetExecutionSummaryResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::GetExecutionSummaryRequest, t__::logos::runtime_control::GetExecutionSummaryResponse>("get_execution_summary", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `get_execution_summary` (`logos.runtime_control.get_execution_summary`).
    pub fn prepare_get_execution_summary(&self, request: &t__::logos::runtime_control::GetExecutionSummaryRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::GetExecutionSummaryResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::GetExecutionSummaryRequest, t__::logos::runtime_control::GetExecutionSummaryResponse>("get_execution_summary", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `get_permission_settings` (`logos.runtime_control.get_permission_settings`).
    pub fn get_permission_settings(&self, request: &t__::logos::runtime_control::GetPermissionSettingsRequest) -> ::core::result::Result<t__::logos::runtime_control::GetPermissionSettingsResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::GetPermissionSettingsRequest, t__::logos::runtime_control::GetPermissionSettingsResponse>("get_permission_settings", request, false, false)
    }

    /// Asynchronous future call to `get_permission_settings` (`logos.runtime_control.get_permission_settings`).
    pub fn get_permission_settings_async(&self, request: &t__::logos::runtime_control::GetPermissionSettingsRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::GetPermissionSettingsResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::GetPermissionSettingsRequest, t__::logos::runtime_control::GetPermissionSettingsResponse>("get_permission_settings", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `get_permission_settings` (`logos.runtime_control.get_permission_settings`).
    pub fn prepare_get_permission_settings(&self, request: &t__::logos::runtime_control::GetPermissionSettingsRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::GetPermissionSettingsResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::GetPermissionSettingsRequest, t__::logos::runtime_control::GetPermissionSettingsResponse>("get_permission_settings", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `get_readiness` (`logos.runtime_control.get_readiness`).
    pub fn get_readiness(&self, request: &t__::logos::runtime_control::GetReadinessRequest) -> ::core::result::Result<t__::logos::runtime_control::GetReadinessResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::GetReadinessRequest, t__::logos::runtime_control::GetReadinessResponse>("get_readiness", request, false, false)
    }

    /// Asynchronous future call to `get_readiness` (`logos.runtime_control.get_readiness`).
    pub fn get_readiness_async(&self, request: &t__::logos::runtime_control::GetReadinessRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::GetReadinessResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::GetReadinessRequest, t__::logos::runtime_control::GetReadinessResponse>("get_readiness", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `get_readiness` (`logos.runtime_control.get_readiness`).
    pub fn prepare_get_readiness(&self, request: &t__::logos::runtime_control::GetReadinessRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::GetReadinessResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::GetReadinessRequest, t__::logos::runtime_control::GetReadinessResponse>("get_readiness", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `get_self` (`logos.runtime_control.get_self`).
    pub fn get_self(&self, request: &t__::logos::runtime_control::GetSelfRequest) -> ::core::result::Result<t__::logos::runtime_control::GetSelfResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::GetSelfRequest, t__::logos::runtime_control::GetSelfResponse>("get_self", request, false, false)
    }

    /// Asynchronous future call to `get_self` (`logos.runtime_control.get_self`).
    pub fn get_self_async(&self, request: &t__::logos::runtime_control::GetSelfRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::GetSelfResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::GetSelfRequest, t__::logos::runtime_control::GetSelfResponse>("get_self", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `get_self` (`logos.runtime_control.get_self`).
    pub fn prepare_get_self(&self, request: &t__::logos::runtime_control::GetSelfRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::GetSelfResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::GetSelfRequest, t__::logos::runtime_control::GetSelfResponse>("get_self", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `get_start_receipt` (`logos.runtime_control.get_start_receipt`).
    pub fn get_start_receipt(&self, request: &t__::logos::runtime_control::GetStartReceiptRequest) -> ::core::result::Result<t__::logos::runtime_control::GetStartReceiptResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::GetStartReceiptRequest, t__::logos::runtime_control::GetStartReceiptResponse>("get_start_receipt", request, false, false)
    }

    /// Asynchronous future call to `get_start_receipt` (`logos.runtime_control.get_start_receipt`).
    pub fn get_start_receipt_async(&self, request: &t__::logos::runtime_control::GetStartReceiptRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::GetStartReceiptResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::GetStartReceiptRequest, t__::logos::runtime_control::GetStartReceiptResponse>("get_start_receipt", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `get_start_receipt` (`logos.runtime_control.get_start_receipt`).
    pub fn prepare_get_start_receipt(&self, request: &t__::logos::runtime_control::GetStartReceiptRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::GetStartReceiptResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::GetStartReceiptRequest, t__::logos::runtime_control::GetStartReceiptResponse>("get_start_receipt", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `list_modules` (`logos.runtime_control.list_modules`).
    pub fn list_modules(&self, request: &t__::logos::runtime_control::ListModulesRequest) -> ::core::result::Result<t__::logos::runtime_control::ListModulesResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::ListModulesRequest, t__::logos::runtime_control::ListModulesResponse>("list_modules", request, false, false)
    }

    /// Asynchronous future call to `list_modules` (`logos.runtime_control.list_modules`).
    pub fn list_modules_async(&self, request: &t__::logos::runtime_control::ListModulesRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::ListModulesResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::ListModulesRequest, t__::logos::runtime_control::ListModulesResponse>("list_modules", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `list_modules` (`logos.runtime_control.list_modules`).
    pub fn prepare_list_modules(&self, request: &t__::logos::runtime_control::ListModulesRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::ListModulesResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::ListModulesRequest, t__::logos::runtime_control::ListModulesResponse>("list_modules", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `list_provider_exports` (`logos.runtime_control.list_provider_exports`).
    pub fn list_provider_exports(&self, request: &t__::logos::runtime_control::ListProviderExportsRequest) -> ::core::result::Result<t__::logos::runtime_control::ListProviderExportsResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::ListProviderExportsRequest, t__::logos::runtime_control::ListProviderExportsResponse>("list_provider_exports", request, false, false)
    }

    /// Asynchronous future call to `list_provider_exports` (`logos.runtime_control.list_provider_exports`).
    pub fn list_provider_exports_async(&self, request: &t__::logos::runtime_control::ListProviderExportsRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::ListProviderExportsResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::ListProviderExportsRequest, t__::logos::runtime_control::ListProviderExportsResponse>("list_provider_exports", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `list_provider_exports` (`logos.runtime_control.list_provider_exports`).
    pub fn prepare_list_provider_exports(&self, request: &t__::logos::runtime_control::ListProviderExportsRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::ListProviderExportsResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::ListProviderExportsRequest, t__::logos::runtime_control::ListProviderExportsResponse>("list_provider_exports", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `list_remote_listeners` (`logos.runtime_control.list_remote_listeners`).
    pub fn list_remote_listeners(&self, request: &t__::logos::runtime_control::ListRemoteListenersRequest) -> ::core::result::Result<t__::logos::runtime_control::ListRemoteListenersResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::ListRemoteListenersRequest, t__::logos::runtime_control::ListRemoteListenersResponse>("list_remote_listeners", request, false, false)
    }

    /// Asynchronous future call to `list_remote_listeners` (`logos.runtime_control.list_remote_listeners`).
    pub fn list_remote_listeners_async(&self, request: &t__::logos::runtime_control::ListRemoteListenersRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::ListRemoteListenersResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::ListRemoteListenersRequest, t__::logos::runtime_control::ListRemoteListenersResponse>("list_remote_listeners", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `list_remote_listeners` (`logos.runtime_control.list_remote_listeners`).
    pub fn prepare_list_remote_listeners(&self, request: &t__::logos::runtime_control::ListRemoteListenersRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::ListRemoteListenersResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::ListRemoteListenersRequest, t__::logos::runtime_control::ListRemoteListenersResponse>("list_remote_listeners", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `list_routes` (`logos.runtime_control.list_routes`).
    pub fn list_routes(&self, request: &t__::logos::runtime_control::ListRoutesRequest) -> ::core::result::Result<t__::logos::runtime_control::ListRoutesResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::ListRoutesRequest, t__::logos::runtime_control::ListRoutesResponse>("list_routes", request, false, false)
    }

    /// Asynchronous future call to `list_routes` (`logos.runtime_control.list_routes`).
    pub fn list_routes_async(&self, request: &t__::logos::runtime_control::ListRoutesRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::ListRoutesResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::ListRoutesRequest, t__::logos::runtime_control::ListRoutesResponse>("list_routes", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `list_routes` (`logos.runtime_control.list_routes`).
    pub fn prepare_list_routes(&self, request: &t__::logos::runtime_control::ListRoutesRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::ListRoutesResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::ListRoutesRequest, t__::logos::runtime_control::ListRoutesResponse>("list_routes", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `recover_module` (`logos.runtime_control.recover_module`).
    pub fn recover_module(&self, request: &t__::logos::runtime_control::RecoverModuleRequest) -> ::core::result::Result<t__::logos::runtime_control::RecoverModuleResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::RecoverModuleRequest, t__::logos::runtime_control::RecoverModuleResponse>("recover_module", request, false, false)
    }

    /// Asynchronous future call to `recover_module` (`logos.runtime_control.recover_module`).
    pub fn recover_module_async(&self, request: &t__::logos::runtime_control::RecoverModuleRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::RecoverModuleResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::RecoverModuleRequest, t__::logos::runtime_control::RecoverModuleResponse>("recover_module", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `recover_module` (`logos.runtime_control.recover_module`).
    pub fn prepare_recover_module(&self, request: &t__::logos::runtime_control::RecoverModuleRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::RecoverModuleResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::RecoverModuleRequest, t__::logos::runtime_control::RecoverModuleResponse>("recover_module", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `renew_route` (`logos.runtime_control.renew_route`).
    pub fn renew_route(&self, request: &t__::logos::runtime_control::RenewRouteRequest) -> ::core::result::Result<t__::logos::runtime_control::RenewRouteResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::RenewRouteRequest, t__::logos::runtime_control::RenewRouteResponse>("renew_route", request, false, false)
    }

    /// Asynchronous future call to `renew_route` (`logos.runtime_control.renew_route`).
    pub fn renew_route_async(&self, request: &t__::logos::runtime_control::RenewRouteRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::RenewRouteResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::RenewRouteRequest, t__::logos::runtime_control::RenewRouteResponse>("renew_route", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `renew_route` (`logos.runtime_control.renew_route`).
    pub fn prepare_renew_route(&self, request: &t__::logos::runtime_control::RenewRouteRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::RenewRouteResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::RenewRouteRequest, t__::logos::runtime_control::RenewRouteResponse>("renew_route", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `report_failure` (`logos.runtime_control.report_failure`).
    pub fn report_failure(&self, request: &t__::logos::runtime_control::ReportFailureRequest) -> ::core::result::Result<t__::logos::runtime_control::ReportFailureResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::ReportFailureRequest, t__::logos::runtime_control::ReportFailureResponse>("report_failure", request, false, false)
    }

    /// Asynchronous future call to `report_failure` (`logos.runtime_control.report_failure`).
    pub fn report_failure_async(&self, request: &t__::logos::runtime_control::ReportFailureRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::ReportFailureResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::ReportFailureRequest, t__::logos::runtime_control::ReportFailureResponse>("report_failure", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `report_failure` (`logos.runtime_control.report_failure`).
    pub fn prepare_report_failure(&self, request: &t__::logos::runtime_control::ReportFailureRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::ReportFailureResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::ReportFailureRequest, t__::logos::runtime_control::ReportFailureResponse>("report_failure", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `retire_module` (`logos.runtime_control.retire_module`).
    pub fn retire_module(&self, request: &t__::logos::runtime_control::RetireModuleRequest) -> ::core::result::Result<t__::logos::runtime_control::RetireModuleResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::RetireModuleRequest, t__::logos::runtime_control::RetireModuleResponse>("retire_module", request, false, false)
    }

    /// Asynchronous future call to `retire_module` (`logos.runtime_control.retire_module`).
    pub fn retire_module_async(&self, request: &t__::logos::runtime_control::RetireModuleRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::RetireModuleResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::RetireModuleRequest, t__::logos::runtime_control::RetireModuleResponse>("retire_module", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `retire_module` (`logos.runtime_control.retire_module`).
    pub fn prepare_retire_module(&self, request: &t__::logos::runtime_control::RetireModuleRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::RetireModuleResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::RetireModuleRequest, t__::logos::runtime_control::RetireModuleResponse>("retire_module", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `set_provider_export` (`logos.runtime_control.set_provider_export`).
    pub fn set_provider_export(&self, request: &t__::logos::runtime_control::SetProviderExportRequest) -> ::core::result::Result<t__::logos::runtime_control::SetProviderExportResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::SetProviderExportRequest, t__::logos::runtime_control::SetProviderExportResponse>("set_provider_export", request, false, false)
    }

    /// Asynchronous future call to `set_provider_export` (`logos.runtime_control.set_provider_export`).
    pub fn set_provider_export_async(&self, request: &t__::logos::runtime_control::SetProviderExportRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::SetProviderExportResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::SetProviderExportRequest, t__::logos::runtime_control::SetProviderExportResponse>("set_provider_export", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `set_provider_export` (`logos.runtime_control.set_provider_export`).
    pub fn prepare_set_provider_export(&self, request: &t__::logos::runtime_control::SetProviderExportRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::SetProviderExportResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::SetProviderExportRequest, t__::logos::runtime_control::SetProviderExportResponse>("set_provider_export", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `set_remote_listener` (`logos.runtime_control.set_remote_listener`).
    pub fn set_remote_listener(&self, request: &t__::logos::runtime_control::SetRemoteListenerRequest) -> ::core::result::Result<t__::logos::runtime_control::SetRemoteListenerResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::SetRemoteListenerRequest, t__::logos::runtime_control::SetRemoteListenerResponse>("set_remote_listener", request, false, false)
    }

    /// Asynchronous future call to `set_remote_listener` (`logos.runtime_control.set_remote_listener`).
    pub fn set_remote_listener_async(&self, request: &t__::logos::runtime_control::SetRemoteListenerRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::SetRemoteListenerResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::SetRemoteListenerRequest, t__::logos::runtime_control::SetRemoteListenerResponse>("set_remote_listener", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `set_remote_listener` (`logos.runtime_control.set_remote_listener`).
    pub fn prepare_set_remote_listener(&self, request: &t__::logos::runtime_control::SetRemoteListenerRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::SetRemoteListenerResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::SetRemoteListenerRequest, t__::logos::runtime_control::SetRemoteListenerResponse>("set_remote_listener", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `shutdown_runtime` (`logos.runtime_control.shutdown_runtime`).
    pub fn shutdown_runtime(&self, request: &t__::logos::runtime_control::ShutdownRuntimeRequest) -> ::core::result::Result<t__::logos::runtime_control::ShutdownRuntimeResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::ShutdownRuntimeRequest, t__::logos::runtime_control::ShutdownRuntimeResponse>("shutdown_runtime", request, false, false)
    }

    /// Asynchronous future call to `shutdown_runtime` (`logos.runtime_control.shutdown_runtime`).
    pub fn shutdown_runtime_async(&self, request: &t__::logos::runtime_control::ShutdownRuntimeRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::ShutdownRuntimeResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::ShutdownRuntimeRequest, t__::logos::runtime_control::ShutdownRuntimeResponse>("shutdown_runtime", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `shutdown_runtime` (`logos.runtime_control.shutdown_runtime`).
    pub fn prepare_shutdown_runtime(&self, request: &t__::logos::runtime_control::ShutdownRuntimeRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::ShutdownRuntimeResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::ShutdownRuntimeRequest, t__::logos::runtime_control::ShutdownRuntimeResponse>("shutdown_runtime", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `start_module` (`logos.runtime_control.start_module`).
    pub fn start_module(&self, request: &t__::logos::runtime_control::StartModuleRequest) -> ::core::result::Result<t__::logos::runtime_control::StartModuleResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::StartModuleRequest, t__::logos::runtime_control::StartModuleResponse>("start_module", request, false, false)
    }

    /// Asynchronous future call to `start_module` (`logos.runtime_control.start_module`).
    pub fn start_module_async(&self, request: &t__::logos::runtime_control::StartModuleRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::StartModuleResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::StartModuleRequest, t__::logos::runtime_control::StartModuleResponse>("start_module", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `start_module` (`logos.runtime_control.start_module`).
    pub fn prepare_start_module(&self, request: &t__::logos::runtime_control::StartModuleRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::StartModuleResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::StartModuleRequest, t__::logos::runtime_control::StartModuleResponse>("start_module", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `stop_module` (`logos.runtime_control.stop_module`).
    pub fn stop_module(&self, request: &t__::logos::runtime_control::StopModuleRequest) -> ::core::result::Result<t__::logos::runtime_control::StopModuleResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::StopModuleRequest, t__::logos::runtime_control::StopModuleResponse>("stop_module", request, false, false)
    }

    /// Asynchronous future call to `stop_module` (`logos.runtime_control.stop_module`).
    pub fn stop_module_async(&self, request: &t__::logos::runtime_control::StopModuleRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::StopModuleResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::StopModuleRequest, t__::logos::runtime_control::StopModuleResponse>("stop_module", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `stop_module` (`logos.runtime_control.stop_module`).
    pub fn prepare_stop_module(&self, request: &t__::logos::runtime_control::StopModuleRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::StopModuleResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::StopModuleRequest, t__::logos::runtime_control::StopModuleResponse>("stop_module", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `update_configuration` (`logos.runtime_control.update_configuration`).
    pub fn update_configuration(&self, request: &t__::logos::runtime_control::UpdateConfigurationRequest) -> ::core::result::Result<t__::logos::runtime_control::UpdateConfigurationResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::UpdateConfigurationRequest, t__::logos::runtime_control::UpdateConfigurationResponse>("update_configuration", request, false, false)
    }

    /// Asynchronous future call to `update_configuration` (`logos.runtime_control.update_configuration`).
    pub fn update_configuration_async(&self, request: &t__::logos::runtime_control::UpdateConfigurationRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::UpdateConfigurationResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::UpdateConfigurationRequest, t__::logos::runtime_control::UpdateConfigurationResponse>("update_configuration", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `update_configuration` (`logos.runtime_control.update_configuration`).
    pub fn prepare_update_configuration(&self, request: &t__::logos::runtime_control::UpdateConfigurationRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::UpdateConfigurationResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::UpdateConfigurationRequest, t__::logos::runtime_control::UpdateConfigurationResponse>("update_configuration", request, timeout_ms, false, false, on_done)
    }

    /// Blocking call to `update_permission_settings` (`logos.runtime_control.update_permission_settings`).
    pub fn update_permission_settings(&self, request: &t__::logos::runtime_control::UpdatePermissionSettingsRequest) -> ::core::result::Result<t__::logos::runtime_control::UpdatePermissionSettingsResponse, sdk__::failure::Failure> {
        self.on.call_typed::<t__::logos::runtime_control::UpdatePermissionSettingsRequest, t__::logos::runtime_control::UpdatePermissionSettingsResponse>("update_permission_settings", request, false, false)
    }

    /// Asynchronous future call to `update_permission_settings` (`logos.runtime_control.update_permission_settings`).
    pub fn update_permission_settings_async(&self, request: &t__::logos::runtime_control::UpdatePermissionSettingsRequest, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<t__::logos::runtime_control::UpdatePermissionSettingsResponse> {
        self.on.call_async_typed::<t__::logos::runtime_control::UpdatePermissionSettingsRequest, t__::logos::runtime_control::UpdatePermissionSettingsResponse>("update_permission_settings", request, timeout_ms, false, false)
    }

    /// Prepares an asynchronous callback call to `update_permission_settings` (`logos.runtime_control.update_permission_settings`).
    pub fn prepare_update_permission_settings(&self, request: &t__::logos::runtime_control::UpdatePermissionSettingsRequest, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<t__::logos::runtime_control::UpdatePermissionSettingsResponse, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {
        self.on.prepare_typed::<t__::logos::runtime_control::UpdatePermissionSettingsRequest, t__::logos::runtime_control::UpdatePermissionSettingsResponse>("update_permission_settings", request, timeout_ms, false, false, on_done)
    }

    /// Subscribes to event `logos.runtime_control.configuration_state_changed_event` (G339 1024 delivery bound).
    pub fn subscribe_configuration_state_changed_event(&self, on_event: impl ::core::ops::Fn(t__::logos::runtime_control::ConfigurationStateChangedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::logos::runtime_control::ConfigurationStateChangedEvent>(on_event, on_end)
    }

    /// Subscribes to event `logos.runtime_control.execution_state_changed_event` (G339 1024 delivery bound).
    pub fn subscribe_execution_state_changed_event(&self, on_event: impl ::core::ops::Fn(t__::logos::runtime_control::ExecutionStateChangedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::logos::runtime_control::ExecutionStateChangedEvent>(on_event, on_end)
    }

    /// Subscribes to event `logos.runtime_control.inventory_changed_event` (G339 1024 delivery bound).
    pub fn subscribe_inventory_changed_event(&self, on_event: impl ::core::ops::Fn(t__::logos::runtime_control::InventoryChangedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::logos::runtime_control::InventoryChangedEvent>(on_event, on_end)
    }

    /// Subscribes to event `logos.runtime_control.module_state_changed_event` (G339 1024 delivery bound).
    pub fn subscribe_module_state_changed_event(&self, on_event: impl ::core::ops::Fn(t__::logos::runtime_control::ModuleStateChangedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::logos::runtime_control::ModuleStateChangedEvent>(on_event, on_end)
    }

    /// Subscribes to event `logos.runtime_control.permission_settings_changed_event` (G339 1024 delivery bound).
    pub fn subscribe_permission_settings_changed_event(&self, on_event: impl ::core::ops::Fn(t__::logos::runtime_control::PermissionSettingsChangedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::logos::runtime_control::PermissionSettingsChangedEvent>(on_event, on_end)
    }

    /// Subscribes to event `logos.runtime_control.route_state_changed_event` (G339 1024 delivery bound).
    pub fn subscribe_route_state_changed_event(&self, on_event: impl ::core::ops::Fn(t__::logos::runtime_control::RouteStateChangedEvent) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {
        self.on.subscribe::<t__::logos::runtime_control::RouteStateChangedEvent>(on_event, on_end)
    }

}
