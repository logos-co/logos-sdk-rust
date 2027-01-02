// The host app's bridge `app_bridge`, rendered by logos-sdk-gen from app_bridge.bridge (bridge format version 1).
// Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

#[rustfmt::skip]
pub mod conform_probe_types;
#[rustfmt::skip]
pub mod ledger_module_types;
#[rustfmt::skip]
pub mod meter_module_types;
#[rustfmt::skip]
pub mod sensor_module_types;

use ::logos_sdk as sdk__;

/// The app's bridge `app_bridge`: the small module through which the app calls other modules. Make one before
/// the Runtime starts, and give it to the Runtime, which keeps it until its shutdown is over. A clone is the
/// same bridge, and any thread may use it ([`logos_sdk::host`](sdk__::host)).
#[derive(Clone, Debug)]
pub struct AppBridge(sdk__::host::Bridge);

#[rustfmt::skip]
impl AppBridge {
    /// What the bridge is made with. `NOT_READY` from its `build` while the process has this bridge already.
    pub fn builder() -> sdk__::host::Builder<Self> { sdk__::host::Builder::new() }

    /// Waits until the module runs and every binding can be used ([`Bridge::wait_ready`](sdk__::host::Bridge::wait_ready)).
    pub fn wait_ready(&self, timeout: ::core::time::Duration) -> ::core::result::Result<(), sdk__::failure::Failure> { self.0.wait_ready(timeout) }

    /// Looks at every binding now: the app came to the front, or the network changed. It waits for nothing.
    pub fn wake(&self) { self.0.wake(); }

    /// `meter`. Methods: `read`. Events: `meter.changed_event`.
    pub fn meter(&self) -> Meter { Meter(self.0.bound(0)) }

    /// `probe`. Methods: `counts`. Events: none.
    pub fn probe(&self) -> Probe { Probe(self.0.bound(1)) }

    /// `ledger`. Methods: `post`, `probe`, `wait`. Events: `ledger.posted_event`.
    pub fn ledger(&self) -> Ledger { Ledger(self.0.bound(2)) }

    /// `sensor`. Methods: `configure`. Events: none.
    pub fn sensor(&self) -> Sensor { Sensor(self.0.bound(3)) }

    /// The Runtime's own methods that the app calls: `list_modules`, `set_provider_export`.
    pub fn runtime_control(&self) -> RuntimeControl { RuntimeControl(self.0.runtime_control()) }
}

/// The binding `meter`: the contract of `meter_module`, in this Runtime. It stays usable: each use finds the
/// present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Meter(sdk__::host::Bound);

#[rustfmt::skip]
impl Meter {
    /// `meter.read`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn read(&self, request: &self::meter_module_types::meter::ReadRequest) -> sdk__::host::Call<self::meter_module_types::meter::ReadResponse> {
        self.0.call::<self::meter_module_types::meter::ReadRequest, self::meter_module_types::meter::ReadResponse>("read", request, false)
    }

    /// The event `meter.changed_event`. It returns at once: `on_end` tells a refusal as well as a later end.
    pub fn subscribe_changed_event(&self, on_event: impl ::core::ops::FnMut(self::meter_module_types::meter::ChangedEvent) + ::core::marker::Send + 'static, on_end: impl ::core::ops::FnOnce(sdk__::failure::ErrorCode) + ::core::marker::Send + 'static) -> sdk__::host::Subscription {
        self.0.subscribe(on_event, on_end)
    }
}

/// The binding `probe`: the contract of `conform_probe`, in this Runtime. It stays usable: each use finds the
/// present run of the bridge's module.
/// 
/// Not here, since app_bridge.bridge leaves them out: `capabilities`, `hold_gate`, `lane_job`,
/// `publish_burst`, `release_gate`, `trigger_panic`, `conform_probe.burst_event`.
#[derive(Clone, Debug)]
pub struct Probe(sdk__::host::Bound);

#[rustfmt::skip]
impl Probe {
    /// `conform_probe.counts`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn counts(&self, request: &self::conform_probe_types::conform_probe::CountsRequest) -> sdk__::host::Call<self::conform_probe_types::conform_probe::CountsResponse> {
        self.0.call::<self::conform_probe_types::conform_probe::CountsRequest, self::conform_probe_types::conform_probe::CountsResponse>("counts", request, false)
    }
}

/// The binding `ledger`: the contract of `ledger_module`, on another Runtime behind the facade. It stays
/// usable: each use finds the present run of the bridge's module.
/// 
/// Not here, since their marked payloads may not leave this Runtime: `seal`.
#[derive(Clone, Debug)]
pub struct Ledger(sdk__::host::Bound);

#[rustfmt::skip]
impl Ledger {
    /// `ledger.post`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn post(&self, request: &self::ledger_module_types::ledger::PostRequest) -> sdk__::host::Call<self::ledger_module_types::ledger::PostResponse> {
        self.0.call::<self::ledger_module_types::ledger::PostRequest, self::ledger_module_types::ledger::PostResponse>("post", request, false)
    }

    /// `ledger.probe`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn probe(&self, request: &self::ledger_module_types::ledger::ProbeRequest) -> sdk__::host::Call<self::ledger_module_types::ledger::ProbeResponse> {
        self.0.call::<self::ledger_module_types::ledger::ProbeRequest, self::ledger_module_types::ledger::ProbeResponse>("probe", request, false)
    }

    /// `ledger.wait`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn wait(&self, request: &self::ledger_module_types::ledger::WaitRequest) -> sdk__::host::Call<self::ledger_module_types::ledger::WaitResponse> {
        self.0.call::<self::ledger_module_types::ledger::WaitRequest, self::ledger_module_types::ledger::WaitResponse>("wait", request, false)
    }

    /// The event `ledger.posted_event`. It returns at once: `on_end` tells a refusal as well as a later end.
    pub fn subscribe_posted_event(&self, on_event: impl ::core::ops::FnMut(self::ledger_module_types::ledger::PostedEvent) + ::core::marker::Send + 'static, on_end: impl ::core::ops::FnOnce(sdk__::failure::ErrorCode) + ::core::marker::Send + 'static) -> sdk__::host::Subscription {
        self.0.subscribe(on_event, on_end)
    }
}

/// The binding `sensor`: the contract of `sensor_module`, in this Runtime. It stays usable: each use finds
/// the present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Sensor(sdk__::host::Bound);

#[rustfmt::skip]
impl Sensor {
    /// `sensor.control.configure`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn configure(&self, request: &self::sensor_module_types::sensor::control::ConfigureRequest) -> sdk__::host::Call<self::sensor_module_types::sensor::control::ConfigureResponse> {
        self.0.call::<self::sensor_module_types::sensor::control::ConfigureRequest, self::sensor_module_types::sensor::control::ConfigureResponse>("configure", request, false)
    }
}

/// The Runtime Control methods that app_bridge.bridge names.
#[derive(Clone, Debug)]
pub struct RuntimeControl(sdk__::host::BoundControl);

#[rustfmt::skip]
impl RuntimeControl {
    /// `logos.runtime_control.list_modules`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn list_modules(&self, request: &sdk__::runtime_control::logos::runtime_control::ListModulesRequest) -> sdk__::host::Call<sdk__::runtime_control::logos::runtime_control::ListModulesResponse> {
        self.0.call::<sdk__::runtime_control::logos::runtime_control::ListModulesRequest, sdk__::runtime_control::logos::runtime_control::ListModulesResponse>("list_modules", request, false)
    }

    /// `logos.runtime_control.set_provider_export`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn set_provider_export(&self, request: &sdk__::runtime_control::logos::runtime_control::SetProviderExportRequest) -> sdk__::host::Call<sdk__::runtime_control::logos::runtime_control::SetProviderExportResponse> {
        self.0.call::<sdk__::runtime_control::logos::runtime_control::SetProviderExportRequest, sdk__::runtime_control::logos::runtime_control::SetProviderExportResponse>("set_provider_export", request, false)
    }
}

#[rustfmt::skip]
static BINDINGS: &[sdk__::host::BindingSpec] = &[
    sdk__::host::BindingSpec {
        alias: "meter",
        contract: [0xbb, 0x2f, 0x31, 0xc6, 0x56, 0x81, 0x99, 0xdd, 0x41, 0x34, 0x54, 0xe5, 0x4f, 0x6b, 0x27, 0xee, 0x0a, 0xd2, 0xbb, 0x63, 0xe0, 0xf8, 0x1a, 0x2a, 0x0e, 0x3a, 0x84, 0x0b, 0x20, 0x3e, 0x81, 0x5d],
        schema: b"\xa3fschemay\x01\x0c; -- metadata --\n\
    _module = \"meter_module\"\n\
    \n\
    meter.changed_event = {\n\
    \x20 value: uint64,\n\
    }\n\
    \n\
    meter.reading = {\n\
    \x20 ? label: tstr,\n\
    \x20 value: uint64,\n\
    }\n\
    \n\
    meter.read_request = {\n\
    \x20 channel: uint32,\n\
    }\n\
    \n\
    meter.read_response = {\n\
    \x20 label: tstr .size (1..64),\n\
    \x20 reading: meter.reading,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[[0xab, 0x66, 0x25, 0x0a, 0x0f, 0xd1, 0x45, 0x46, 0x39, 0x82, 0x39, 0x1f, 0xd5, 0xad, 0x50, 0x28, 0xa1, 0x7c, 0x50, 0x0a, 0xe0, 0x5d, 0xcf, 0xa9, 0x42, 0xd5, 0x91, 0xf5, 0x0c, 0x92, 0x56, 0xc7]],
        events: &[[0x31, 0x26, 0x59, 0x28, 0x3e, 0x91, 0x35, 0x18, 0xab, 0x8c, 0x7b, 0x77, 0x9a, 0xda, 0x48, 0x7d, 0xdd, 0x2c, 0x69, 0x18, 0x06, 0x30, 0xf3, 0x71, 0xa6, 0x4c, 0x5a, 0x46, 0x7e, 0xf1, 0xa1, 0x02]],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "probe",
        contract: [0x18, 0x2a, 0x9a, 0xbd, 0xc9, 0x30, 0xbf, 0x36, 0x7e, 0xb6, 0x18, 0x73, 0x97, 0x3a, 0x89, 0x8e, 0x82, 0xde, 0x13, 0x06, 0xd9, 0xd9, 0x77, 0xd2, 0x3e, 0xe0, 0x76, 0x29, 0x87, 0x12, 0x6e, 0x56],
        schema: b"\xa3fschemay\x07\xc0; -- metadata --\n\
    _interface = \"conform_probe\"\n\
    \n\
    ; Fixture contract for `lcn-conform` (SDK-2b; stepSDK-plan \xc2\xa76.2):\n\
    ; conformance test modules implement this interface to expose test probes\n\
    ; across the C ABI (gates, burst publishing, blocking lanes, panics, and\n\
    ; internal counts). Real modules do not implement this interface.\n\
    \n\
    conform_probe.mode = \"shared\" / \"confined\"\n\
    \n\
    conform_probe.probe_kind =\n\
    \x20 \"gate\" / \"publish\" / \"lane\" / \"panic\" / \"counts\" / \"fatal\" / \"consumer\"\n\
    \n\
    conform_probe.lane_kind = \"wait\" / \"refuse\"\n\
    \n\
    conform_probe.panic_where = \"handler\" / \"async\" / \"lane\" / \"end_callback\"\n\
    \n\
    conform_probe.capabilities_request = {}\n\
    \n\
    conform_probe.capabilities_response = {\n\
    \x20 mode: conform_probe.mode,\n\
    \x20 probes: [* conform_probe.probe_kind],\n\
    \x20 async_api: bool,\n\
    }\n\
    \n\
    conform_probe.hold_gate_request = {\n\
    \x20 gate: uint32,\n\
    \x20 ? timeout_ms: uint32,\n\
    }\n\
    \n\
    conform_probe.hold_gate_response = {\n\
    \x20 released: bool,\n\
    \x20 cancelled: bool,\n\
    \x20 thread: uint64,\n\
    }\n\
    \n\
    conform_probe.release_gate_request = {\n\
    \x20 gate: uint32,\n\
    }\n\
    \n\
    conform_probe.release_gate_response = {\n\
    \x20 released_waiters: uint32,\n\
    }\n\
    \n\
    conform_probe.publish_burst_request = {\n\
    \x20 count: uint32,\n\
    \x20 payload_size: uint32,\n\
    \x20 scoped: bool,\n\
    }\n\
    \n\
    conform_probe.publish_burst_response = {\n\
    \x20 accepted: uint32,\n\
    \x20 refused: uint32,\n\
    \x20 results: [* uint32],\n\
    }\n\
    \n\
    conform_probe.lane_job_request = {\n\
    \x20 lane: conform_probe.lane_kind,\n\
    \x20 gate: uint32,\n\
    \x20 observe_cancel: bool,\n\
    \x20 hold_ms: uint32,\n\
    }\n\
    \n\
    conform_probe.lane_job_response = {\n\
    \x20 completed: bool,\n\
    \x20 cancelled: bool,\n\
    \x20 refused: bool,\n\
    \x20 thread: uint64,\n\
    }\n\
    \n\
    conform_probe.trigger_panic_request = {\n\
    \x20 where: conform_probe.panic_where,\n\
    }\n\
    \n\
    conform_probe.trigger_panic_response = {\n\
    \x20 survived: bool,\n\
    }\n\
    \n\
    conform_probe.counts_request = {}\n\
    \n\
    conform_probe.counts_response = {\n\
    \x20 live_tasks: uint64,\n\
    \x20 running_lane_jobs: uint64,\n\
    \x20 posts_refused: uint64,\n\
    \x20 invocations_outstanding: uint64,\n\
    \x20 publish_refusals: uint64,\n\
    \x20 last_publish_refusal_code: uint32,\n\
    }\n\
    \n\
    conform_probe.burst_event = {\n\
    \x20 seq: uint64,\n\
    \x20 data: bstr .size (0..262144),\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[[0xf6, 0xea, 0x06, 0x46, 0x5e, 0xb4, 0x78, 0x43, 0x3d, 0x70, 0x19, 0xa8, 0xb4, 0x4a, 0xe7, 0x75, 0x00, 0x93, 0x71, 0xab, 0xfb, 0x14, 0x8f, 0xe5, 0xd6, 0x60, 0x09, 0x67, 0x71, 0x1d, 0xe9, 0xac]],
        events: &[],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "ledger",
        contract: [0xb9, 0xda, 0x5e, 0x4e, 0xc1, 0x8b, 0x6e, 0x50, 0x69, 0x1c, 0x9e, 0x14, 0xb9, 0x21, 0x6f, 0xff, 0xc5, 0x40, 0x5b, 0x72, 0x82, 0x34, 0x1f, 0x94, 0x33, 0x79, 0x4e, 0xa5, 0x5c, 0xa7, 0x11, 0x12],
        schema: b"\xa3fschemay\x04\x1b; -- metadata --\n\
    _module = \"ledger_module\"\n\
    _sensitive = [\"ledger.seal_request\", \"ledger.seal_response\"]\n\
    \n\
    ; Input for logos_sdk/testing/generated/ledger_module_*: a thread-confined\n\
    ; module (DECISIONS G335-G337; ledger_impl.nim). `post` and `probe` have plain\n\
    ; handlers, `wait` an async one, `seal` marks both its payloads (INTERFACE\n\
    ; \xc2\xa71.2.1). Every response names the thread its handler ran on.\n\
    \n\
    ledger.post_request = {\n\
    \x20 key: tstr .size (1..64),\n\
    \x20 amount: uint64,\n\
    }\n\
    \n\
    ledger.post_response = {\n\
    \x20 total: uint64,\n\
    \x20 thread: uint64,\n\
    }\n\
    \n\
    ledger.probe_request = {\n\
    \x20 channel: uint32,\n\
    \x20 value: uint64,\n\
    }\n\
    \n\
    ledger.probe_response = {\n\
    \x20 value: uint64,\n\
    \x20 thread: uint64,\n\
    \x20 note: tstr .size (0..256),\n\
    }\n\
    \n\
    ledger.wait_request = {\n\
    \x20 channel: uint32,\n\
    \x20 millis: uint32,\n\
    \x20 value: uint64,\n\
    }\n\
    \n\
    ledger.wait_response = {\n\
    \x20 value: uint64,\n\
    \x20 thread: uint64,\n\
    \x20 note: tstr .size (0..256),\n\
    }\n\
    \n\
    ledger.seal_request = {\n\
    \x20 secret: bstr .size (1..256),\n\
    }\n\
    \n\
    ledger.seal_response = {\n\
    \x20 sealed: bstr .size (1..256),\n\
    }\n\
    \n\
    ledger.posted_event = {\n\
    \x20 key: tstr .size (1..64),\n\
    \x20 total: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[[0x48, 0x1c, 0x2b, 0x0b, 0x9e, 0x95, 0x8a, 0x41, 0xdd, 0x33, 0xd6, 0x61, 0x0b, 0xbe, 0x1e, 0x1b, 0xa8, 0x12, 0x1a, 0xb1, 0x4b, 0x79, 0xea, 0xfd, 0xfa, 0x19, 0xd4, 0xc5, 0x4c, 0xf5, 0xa2, 0xd2], [0x97, 0x60, 0xba, 0x24, 0xe1, 0xe0, 0x49, 0x84, 0xaf, 0x7c, 0xec, 0x84, 0x90, 0xe8, 0xa0, 0x82, 0x9d, 0x03, 0x15, 0xf3, 0x65, 0x6d, 0x98, 0xff, 0x2c, 0x16, 0x60, 0x24, 0xd8, 0x82, 0x15, 0xf6], [0xe0, 0x1a, 0x53, 0x3c, 0x5a, 0x40, 0xb2, 0x85, 0xab, 0xba, 0x43, 0x41, 0x42, 0x39, 0xb7, 0x36, 0xb9, 0x93, 0xad, 0x4a, 0x2b, 0xac, 0x5f, 0x68, 0xc5, 0x19, 0xfd, 0x81, 0x02, 0xb1, 0xf0, 0x70]],
        events: &[[0x04, 0x41, 0xe4, 0x03, 0xdf, 0xcc, 0xbe, 0xc3, 0x9f, 0x11, 0x85, 0x28, 0xf7, 0x9b, 0xb0, 0x31, 0x6d, 0xa7, 0x6b, 0xcc, 0x68, 0x40, 0x6b, 0x7f, 0xbe, 0x47, 0xdf, 0x12, 0xa3, 0xeb, 0xd2, 0x0c]],
        facade: true,
    },
    sdk__::host::BindingSpec {
        alias: "sensor",
        contract: [0x2c, 0x88, 0xf2, 0x67, 0x03, 0xe8, 0x04, 0xd9, 0xeb, 0x84, 0x51, 0xf7, 0xcf, 0xf7, 0xb7, 0x1a, 0x7e, 0xce, 0x8c, 0xd2, 0xbd, 0x51, 0x64, 0xc9, 0x65, 0x04, 0xde, 0xce, 0xfc, 0x9b, 0x4f, 0xc3],
        schema: b"\xa3fschemay\x01J; -- metadata --\n\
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
    inamespacemmetrics_typesjcommitment\xa4jhash_suitex\x1blogos.hash-suite.blake3-256kschema_rootX \xacl6v8GII\x8d\xbe\rI>\x0b\xcd\xe9+!\xb2\x0fo.\xa2q\x90\xdd!\x17\x97\xb8j\x88lhash_profilex\'logos.hash-profile.2026-08.choice-indexpcommitment_modelx\x1elogos.commitment-model.2026-10",
        methods: &[[0xad, 0x01, 0xa7, 0xfb, 0x81, 0xfe, 0x9a, 0xb9, 0xfb, 0xf0, 0xd2, 0xf5, 0xe5, 0xc2, 0x71, 0xe6, 0x0b, 0x0b, 0xa2, 0x10, 0x94, 0xaf, 0xec, 0xa0, 0xc3, 0xcf, 0x80, 0x8a, 0xae, 0xb3, 0x6a, 0x4c]],
        events: &[],
        facade: false,
    },
];

#[rustfmt::skip]
static MODULE: sdk__::module::Binding = sdk__::module::Binding { module: c"app_bridge", exports: &[("name", "logos_app_bridge_MODULE_name"), ("init", "logos_app_bridge_MODULE_init"), ("destroy", "logos_app_bridge_MODULE_destroy")], call_surface: ::core::option::Option::None, accepts_admission_reference: false, methods: &[] };

static SLOT: sdk__::host::Slot = sdk__::host::Slot::new();

// [SPEC INTERFACE §2.6] The symbols of the bridge's module, which the Runtime gets by their addresses: no library
// exports them, and two bridges in one app do not meet.
type Hooks__ = sdk__::host::Hooks<AppBridge>;

#[rustfmt::skip]
extern "C" fn logos_app_bridge_MODULE_name() -> *const ::core::ffi::c_char { MODULE.module.as_ptr() }

#[rustfmt::skip]
unsafe extern "C" fn logos_app_bridge_MODULE_init(input: *const sdk__::abi::c::logos_module_init_input_t, out_context: *mut *mut sdk__::abi::c::logos_module_context_t) -> sdk__::abi::c::logos_result_t {
    // SAFETY: the Runtime's arguments, passed on unchanged.
    unsafe { <Hooks__ as sdk__::module::Hooks>::init(&MODULE, input, out_context) }
}

#[rustfmt::skip]
unsafe extern "C" fn logos_app_bridge_MODULE_destroy(module: *mut sdk__::abi::c::logos_module_context_t) {
    // SAFETY: the Runtime's argument, passed on unchanged.
    unsafe { <Hooks__ as sdk__::module::Hooks>::destroy(&MODULE, module) }
}

// SAFETY: the three functions above, which have their symbols' signatures.
static SYMBOLS: [sdk__::host::NativeSymbol; 3] = [
    unsafe { sdk__::host::NativeSymbol::new(c"logos_app_bridge_MODULE_name", logos_app_bridge_MODULE_name as *const ()) },
    unsafe { sdk__::host::NativeSymbol::new(c"logos_app_bridge_MODULE_init", logos_app_bridge_MODULE_init as *const ()) },
    unsafe { sdk__::host::NativeSymbol::new(c"logos_app_bridge_MODULE_destroy", logos_app_bridge_MODULE_destroy as *const ()) },
];

static TABLE: sdk__::host::NativeBinding = sdk__::host::NativeBinding::new(c"app_bridge", &SYMBOLS);

#[rustfmt::skip]
impl sdk__::host::HostBridge for AppBridge {
    fn bindings() -> &'static [sdk__::host::BindingSpec] { BINDINGS }
    fn slot() -> &'static sdk__::host::Slot { &SLOT }
    fn native() -> &'static sdk__::host::NativeBinding { &TABLE }
    fn of(bridge: sdk__::host::Bridge) -> Self { AppBridge(bridge) }
    fn bridge(&self) -> &sdk__::host::Bridge { &self.0 }
}
