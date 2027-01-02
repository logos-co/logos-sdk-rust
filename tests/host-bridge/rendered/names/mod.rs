// The host app's bridge `names`, rendered by logos-sdk-gen from names.bridge (bridge format version 1).
// Do not edit.
#![allow(dead_code, missing_docs, missing_debug_implementations, missing_copy_implementations, non_camel_case_types, non_snake_case, non_upper_case_globals, unreachable_pub, unused_braces, unused_imports, unused_mut, unused_parens, unused_unsafe, unused_qualifications, unused_results, unused_variables, trivial_casts, trivial_numeric_casts, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

#[rustfmt::skip]
pub mod beacon_module_types;
#[rustfmt::skip]
pub mod conform_probe_types;
#[rustfmt::skip]
pub mod coverage_module_types;
#[rustfmt::skip]
pub mod fetch_fake_module_types;
#[rustfmt::skip]
pub mod gauge_types;
#[rustfmt::skip]
pub mod lcn_NS_storage_fetch_types;
#[rustfmt::skip]
pub mod ledger_module_types;
#[rustfmt::skip]
pub mod meter_module_types;
#[rustfmt::skip]
pub mod metrics_provider_types;
#[rustfmt::skip]
pub mod sensor_module_types;
#[rustfmt::skip]
pub mod shapes_module_types;
#[rustfmt::skip]
pub mod tuner_module_types;

use ::logos_sdk as sdk__;

/// The app's bridge `names`: the small module through which the app calls other modules. Make one before the
/// Runtime starts, and give it to the Runtime, which keeps it until its shutdown is over. A clone is the same
/// bridge, and any thread may use it ([`logos_sdk::host`](sdk__::host)).
#[derive(Clone, Debug)]
pub struct Names(sdk__::host::Bridge);

#[rustfmt::skip]
impl Names {
    /// What the bridge is made with. `NOT_READY` from its `build` while the process has this bridge already.
    pub fn builder() -> sdk__::host::Builder<Self> { sdk__::host::Builder::new() }

    /// Waits until the module runs and every binding can be used ([`Bridge::wait_ready`](sdk__::host::Bridge::wait_ready)).
    pub fn wait_ready(&self, timeout: ::core::time::Duration) -> ::core::result::Result<(), sdk__::failure::Failure> { self.0.wait_ready(timeout) }

    /// Looks at every binding now: the app came to the front, or the network changed. It waits for nothing.
    pub fn wake(&self) { self.0.wake(); }

    /// `call`. Methods: `set_fault`, `set_readiness`. Events: none.
    pub fn call(&self) -> Call { Call(self.0.bound(0)) }

    /// `self`. Methods: `configure`. Events: none.
    pub fn self_(&self) -> Self_ { Self_(self.0.bound(1)) }

    /// `send`. Methods: none. Events: `gauge.alarm_event`, `gauge.level_event`.
    pub fn send(&self) -> Send { Send(self.0.bound(2)) }

    /// `type`. Methods: none. Events: `meter.changed_event`.
    pub fn r#type(&self) -> Type { Type(self.0.bound(3)) }

    /// `wake`. Methods: none. Events: `beacon.flashed_event`.
    pub fn wake_(&self) -> Wake { Wake(self.0.bound(4)) }

    /// `async`. Methods: `pick`, `ping`, `reflect`. Events: none.
    pub fn r#async(&self) -> Async { Async(self.0.bound(5)) }

    /// `clone`. Methods: `now`. Events: none.
    pub fn clone_(&self) -> Clone { Clone(self.0.bound(6)) }

    /// `hooks`. Methods: `fetch_readiness`, `read_object`, `stat_object`. Events:
    /// `lcn.storage_fetch.fetch_readiness_changed_event`.
    pub fn hooks(&self) -> Hooks { Hooks(self.0.bound(7)) }

    /// `bridge`. Methods: `snapshot`. Events: none.
    pub fn bridge(&self) -> Bridge { Bridge(self.0.bound(8)) }

    /// `builder`. Methods: `post`, `probe`, `seal`, `wait`. Events: `ledger.posted_event`.
    pub fn builder_(&self) -> Builder { Builder(self.0.bound(9)) }

    /// `wait_ready`. Methods: `capabilities`, `counts`, `hold_gate`, `lane_job`, `publish_burst`, `release_gate`,
    /// `trigger_panic`. Events: `conform_probe.burst_event`.
    pub fn wait_ready_(&self) -> WaitReady { WaitReady(self.0.bound(10)) }

    /// `runtime_control`. Methods: `mark`. Events: none.
    pub fn runtime_control_(&self) -> RuntimeControl { RuntimeControl(self.0.bound(11)) }
}

/// The binding `call`: the contract of `fetch_fake_module`, in this Runtime. It stays usable: each use finds
/// the present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Call(sdk__::host::Bound);

#[rustfmt::skip]
impl Call {
    /// `fetch_fake.set_fault`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn set_fault(&self, request: &self::fetch_fake_module_types::fetch_fake::SetFaultRequest) -> sdk__::host::Call<self::fetch_fake_module_types::fetch_fake::SetFaultResponse> {
        self.0.call::<self::fetch_fake_module_types::fetch_fake::SetFaultRequest, self::fetch_fake_module_types::fetch_fake::SetFaultResponse>("set_fault", request, false)
    }

    /// `fetch_fake.set_readiness`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn set_readiness(&self, request: &self::fetch_fake_module_types::fetch_fake::SetReadinessRequest) -> sdk__::host::Call<self::fetch_fake_module_types::fetch_fake::SetReadinessResponse> {
        self.0.call::<self::fetch_fake_module_types::fetch_fake::SetReadinessRequest, self::fetch_fake_module_types::fetch_fake::SetReadinessResponse>("set_readiness", request, false)
    }
}

/// The binding `self`: the contract of `sensor_module`, in this Runtime. It stays usable: each use finds the
/// present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Self_(sdk__::host::Bound);

#[rustfmt::skip]
impl Self_ {
    /// `sensor.control.configure`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn configure(&self, request: &self::sensor_module_types::sensor::control::ConfigureRequest) -> sdk__::host::Call<self::sensor_module_types::sensor::control::ConfigureResponse> {
        self.0.call::<self::sensor_module_types::sensor::control::ConfigureRequest, self::sensor_module_types::sensor::control::ConfigureResponse>("configure", request, false)
    }
}

/// The binding `send`: the contract of `gauge`, in this Runtime. It stays usable: each use finds the present
/// run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Send(sdk__::host::Bound);

#[rustfmt::skip]
impl Send {
    /// The event `gauge.alarm_event`. It returns at once: `on_end` tells a refusal as well as a later end.
    pub fn subscribe_alarm_event(&self, on_event: impl ::core::ops::FnMut(self::gauge_types::gauge::AlarmEvent) + ::core::marker::Send + 'static, on_end: impl ::core::ops::FnOnce(sdk__::failure::ErrorCode) + ::core::marker::Send + 'static) -> sdk__::host::Subscription {
        self.0.subscribe(on_event, on_end)
    }

    /// The event `gauge.level_event`. It returns at once: `on_end` tells a refusal as well as a later end.
    pub fn subscribe_level_event(&self, on_event: impl ::core::ops::FnMut(self::gauge_types::gauge::LevelEvent) + ::core::marker::Send + 'static, on_end: impl ::core::ops::FnOnce(sdk__::failure::ErrorCode) + ::core::marker::Send + 'static) -> sdk__::host::Subscription {
        self.0.subscribe(on_event, on_end)
    }
}

/// The binding `type`: the contract of `meter_module`, in this Runtime. It stays usable: each use finds the
/// present run of the bridge's module.
/// 
/// Not here, since names.bridge leaves them out: `read`.
#[derive(Clone, Debug)]
pub struct Type(sdk__::host::Bound);

#[rustfmt::skip]
impl Type {
    /// The event `meter.changed_event`. It returns at once: `on_end` tells a refusal as well as a later end.
    pub fn subscribe_changed_event(&self, on_event: impl ::core::ops::FnMut(self::meter_module_types::meter::ChangedEvent) + ::core::marker::Send + 'static, on_end: impl ::core::ops::FnOnce(sdk__::failure::ErrorCode) + ::core::marker::Send + 'static) -> sdk__::host::Subscription {
        self.0.subscribe(on_event, on_end)
    }
}

/// The binding `wake`: the contract of `beacon_module`, in this Runtime. It stays usable: each use finds the
/// present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Wake(sdk__::host::Bound);

#[rustfmt::skip]
impl Wake {
    /// The event `beacon.flashed_event`. It returns at once: `on_end` tells a refusal as well as a later end.
    pub fn subscribe_flashed_event(&self, on_event: impl ::core::ops::FnMut(self::beacon_module_types::beacon::FlashedEvent) + ::core::marker::Send + 'static, on_end: impl ::core::ops::FnOnce(sdk__::failure::ErrorCode) + ::core::marker::Send + 'static) -> sdk__::host::Subscription {
        self.0.subscribe(on_event, on_end)
    }
}

/// The binding `async`: the contract of `shapes_module`, in this Runtime. It stays usable: each use finds the
/// present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Async(sdk__::host::Bound);

#[rustfmt::skip]
impl Async {
    /// `shapes.pick`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn pick(&self, request: &self::shapes_module_types::shapes::PickRequest) -> sdk__::host::Call<self::shapes_module_types::shapes::PickResponse> {
        self.0.call::<self::shapes_module_types::shapes::PickRequest, self::shapes_module_types::shapes::PickResponse>("pick", request, false)
    }

    /// `shapes.ping`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn ping(&self, request: &self::shapes_module_types::shapes::PingRequest) -> sdk__::host::Call<self::shapes_module_types::shapes::PingResponse> {
        self.0.call::<self::shapes_module_types::shapes::PingRequest, self::shapes_module_types::shapes::PingResponse>("ping", request, false)
    }

    /// `shapes.reflect`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn reflect(&self, request: &self::shapes_module_types::shapes::ReflectRequest) -> sdk__::host::Call<self::shapes_module_types::shapes::ReflectResponse> {
        self.0.call::<self::shapes_module_types::shapes::ReflectRequest, self::shapes_module_types::shapes::ReflectResponse>("reflect", request, false)
    }
}

/// The binding `clone`: the contract of `tuner_module`, in this Runtime. It stays usable: each use finds the
/// present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Clone(sdk__::host::Bound);

#[rustfmt::skip]
impl Clone {
    /// `radio.now`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn now(&self, request: &self::tuner_module_types::radio::NowRequest) -> sdk__::host::Call<self::tuner_module_types::radio::NowResponse> {
        self.0.call::<self::tuner_module_types::radio::NowRequest, self::tuner_module_types::radio::NowResponse>("now", request, false)
    }
}

/// The binding `hooks`: the contract of `lcn_NS_storage_fetch`, in this Runtime. It stays usable: each use
/// finds the present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Hooks(sdk__::host::Bound);

#[rustfmt::skip]
impl Hooks {
    /// `lcn.storage_fetch.fetch_readiness`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn fetch_readiness(&self, request: &self::lcn_NS_storage_fetch_types::lcn::storage_fetch::FetchReadinessRequest) -> sdk__::host::Call<self::lcn_NS_storage_fetch_types::lcn::storage_fetch::FetchReadinessResponse> {
        self.0.call::<self::lcn_NS_storage_fetch_types::lcn::storage_fetch::FetchReadinessRequest, self::lcn_NS_storage_fetch_types::lcn::storage_fetch::FetchReadinessResponse>("fetch_readiness", request, false)
    }

    /// `lcn.storage_fetch.read_object`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn read_object(&self, request: &self::lcn_NS_storage_fetch_types::lcn::storage_fetch::ReadObjectRequest) -> sdk__::host::Call<self::lcn_NS_storage_fetch_types::lcn::storage_fetch::ReadObjectResponse> {
        self.0.call::<self::lcn_NS_storage_fetch_types::lcn::storage_fetch::ReadObjectRequest, self::lcn_NS_storage_fetch_types::lcn::storage_fetch::ReadObjectResponse>("read_object", request, false)
    }

    /// `lcn.storage_fetch.stat_object`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn stat_object(&self, request: &self::lcn_NS_storage_fetch_types::lcn::storage_fetch::StatObjectRequest) -> sdk__::host::Call<self::lcn_NS_storage_fetch_types::lcn::storage_fetch::StatObjectResponse> {
        self.0.call::<self::lcn_NS_storage_fetch_types::lcn::storage_fetch::StatObjectRequest, self::lcn_NS_storage_fetch_types::lcn::storage_fetch::StatObjectResponse>("stat_object", request, false)
    }

    /// The event `lcn.storage_fetch.fetch_readiness_changed_event`. It returns at once: `on_end` tells a refusal as well as a later end.
    pub fn subscribe_fetch_readiness_changed_event(&self, on_event: impl ::core::ops::FnMut(self::lcn_NS_storage_fetch_types::lcn::storage_fetch::FetchReadinessChangedEvent) + ::core::marker::Send + 'static, on_end: impl ::core::ops::FnOnce(sdk__::failure::ErrorCode) + ::core::marker::Send + 'static) -> sdk__::host::Subscription {
        self.0.subscribe(on_event, on_end)
    }
}

/// The binding `bridge`: the contract of `metrics_provider`, in this Runtime. It stays usable: each use finds
/// the present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Bridge(sdk__::host::Bound);

#[rustfmt::skip]
impl Bridge {
    /// `metrics_provider.snapshot`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn snapshot(&self, request: &self::metrics_provider_types::metrics_provider::SnapshotRequest) -> sdk__::host::Call<self::metrics_provider_types::metrics_provider::SnapshotResponse> {
        self.0.call::<self::metrics_provider_types::metrics_provider::SnapshotRequest, self::metrics_provider_types::metrics_provider::SnapshotResponse>("snapshot", request, false)
    }
}

/// The binding `builder`: the contract of `ledger_module`, in this Runtime. It stays usable: each use finds
/// the present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct Builder(sdk__::host::Bound);

#[rustfmt::skip]
impl Builder {
    /// `ledger.post`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn post(&self, request: &self::ledger_module_types::ledger::PostRequest) -> sdk__::host::Call<self::ledger_module_types::ledger::PostResponse> {
        self.0.call::<self::ledger_module_types::ledger::PostRequest, self::ledger_module_types::ledger::PostResponse>("post", request, false)
    }

    /// `ledger.probe`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn probe(&self, request: &self::ledger_module_types::ledger::ProbeRequest) -> sdk__::host::Call<self::ledger_module_types::ledger::ProbeResponse> {
        self.0.call::<self::ledger_module_types::ledger::ProbeRequest, self::ledger_module_types::ledger::ProbeResponse>("probe", request, false)
    }

    /// `ledger.seal`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn seal(&self, request: &sdk__::wipe::Sensitive<self::ledger_module_types::ledger::SealRequest>) -> sdk__::host::Call<sdk__::wipe::Sensitive<self::ledger_module_types::ledger::SealResponse>> {
        self.0.call_sensitive::<self::ledger_module_types::ledger::SealRequest, self::ledger_module_types::ledger::SealResponse>("seal", request.expose(), true)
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

/// The binding `wait_ready`: the contract of `conform_probe`, in this Runtime. It stays usable: each use
/// finds the present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct WaitReady(sdk__::host::Bound);

#[rustfmt::skip]
impl WaitReady {
    /// `conform_probe.capabilities`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn capabilities(&self, request: &self::conform_probe_types::conform_probe::CapabilitiesRequest) -> sdk__::host::Call<self::conform_probe_types::conform_probe::CapabilitiesResponse> {
        self.0.call::<self::conform_probe_types::conform_probe::CapabilitiesRequest, self::conform_probe_types::conform_probe::CapabilitiesResponse>("capabilities", request, false)
    }

    /// `conform_probe.counts`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn counts(&self, request: &self::conform_probe_types::conform_probe::CountsRequest) -> sdk__::host::Call<self::conform_probe_types::conform_probe::CountsResponse> {
        self.0.call::<self::conform_probe_types::conform_probe::CountsRequest, self::conform_probe_types::conform_probe::CountsResponse>("counts", request, false)
    }

    /// `conform_probe.hold_gate`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn hold_gate(&self, request: &self::conform_probe_types::conform_probe::HoldGateRequest) -> sdk__::host::Call<self::conform_probe_types::conform_probe::HoldGateResponse> {
        self.0.call::<self::conform_probe_types::conform_probe::HoldGateRequest, self::conform_probe_types::conform_probe::HoldGateResponse>("hold_gate", request, false)
    }

    /// `conform_probe.lane_job`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn lane_job(&self, request: &self::conform_probe_types::conform_probe::LaneJobRequest) -> sdk__::host::Call<self::conform_probe_types::conform_probe::LaneJobResponse> {
        self.0.call::<self::conform_probe_types::conform_probe::LaneJobRequest, self::conform_probe_types::conform_probe::LaneJobResponse>("lane_job", request, false)
    }

    /// `conform_probe.publish_burst`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn publish_burst(&self, request: &self::conform_probe_types::conform_probe::PublishBurstRequest) -> sdk__::host::Call<self::conform_probe_types::conform_probe::PublishBurstResponse> {
        self.0.call::<self::conform_probe_types::conform_probe::PublishBurstRequest, self::conform_probe_types::conform_probe::PublishBurstResponse>("publish_burst", request, false)
    }

    /// `conform_probe.release_gate`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn release_gate(&self, request: &self::conform_probe_types::conform_probe::ReleaseGateRequest) -> sdk__::host::Call<self::conform_probe_types::conform_probe::ReleaseGateResponse> {
        self.0.call::<self::conform_probe_types::conform_probe::ReleaseGateRequest, self::conform_probe_types::conform_probe::ReleaseGateResponse>("release_gate", request, false)
    }

    /// `conform_probe.trigger_panic`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn trigger_panic(&self, request: &self::conform_probe_types::conform_probe::TriggerPanicRequest) -> sdk__::host::Call<self::conform_probe_types::conform_probe::TriggerPanicResponse> {
        self.0.call::<self::conform_probe_types::conform_probe::TriggerPanicRequest, self::conform_probe_types::conform_probe::TriggerPanicResponse>("trigger_panic", request, false)
    }

    /// The event `conform_probe.burst_event`. It returns at once: `on_end` tells a refusal as well as a later end.
    pub fn subscribe_burst_event(&self, on_event: impl ::core::ops::FnMut(self::conform_probe_types::conform_probe::BurstEvent) + ::core::marker::Send + 'static, on_end: impl ::core::ops::FnOnce(sdk__::failure::ErrorCode) + ::core::marker::Send + 'static) -> sdk__::host::Subscription {
        self.0.subscribe(on_event, on_end)
    }
}

/// The binding `runtime_control`: the contract of `coverage_module`, in this Runtime. It stays usable: each
/// use finds the present run of the bridge's module.
#[derive(Clone, Debug)]
pub struct RuntimeControl(sdk__::host::Bound);

#[rustfmt::skip]
impl RuntimeControl {
    /// `coverage.mark`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.
    pub fn mark(&self, request: &sdk__::wipe::Sensitive<self::coverage_module_types::coverage::MarkRequest>) -> sdk__::host::Call<self::coverage_module_types::coverage::MarkResponse> {
        self.0.call::<self::coverage_module_types::coverage::MarkRequest, self::coverage_module_types::coverage::MarkResponse>("mark", request.expose(), true)
    }
}

#[rustfmt::skip]
static BINDINGS: &[sdk__::host::BindingSpec] = &[
    sdk__::host::BindingSpec {
        alias: "call",
        contract: [0x4d, 0xd2, 0xfa, 0xdd, 0x62, 0x34, 0x5a, 0xc8, 0x90, 0x07, 0xb2, 0x52, 0x4a, 0x12, 0x2f, 0xca, 0x82, 0xa6, 0x3e, 0x13, 0x4e, 0x67, 0x0b, 0xe9, 0x2a, 0x30, 0x75, 0x26, 0xa8, 0x0d, 0x78, 0x45],
        schema: b"\xa3fschemay\x04\x0e; -- metadata --\n\
    _module = \"fetch_fake_module\"\n\
    _implements = [\n\
    \x20 h\'09f784c92559ee90dcbf3a47248fdaaf64abbfc29b766dc511edbd9587e72429\',\n\
    ]\n\
    \n\
    ; The reference fake provider of `lcn.storage_fetch` (DECISIONS G395; the\n\
    ; SDK\'s docs/STORAGE-FETCH.md). `_implements` names the contract\'s root, and\n\
    ; acceptance fails when that root changes and this literal does not. Objects\n\
    ; derive from their locators; these methods set what the contract only\n\
    ; reports.\n\
    \n\
    ; Moves to `readiness`, publishing `fetch_readiness_changed_event` when it\n\
    ; changes; `held` are the locators served while not `ready`.\n\
    fetch_fake.set_readiness_request = {\n\
    \x20 readiness: \"starting\" / \"ready\" / \"offline\",\n\
    \x20 held: [* bstr .size (1..4096)],\n\
    }\n\
    \n\
    fetch_fake.set_readiness_response = {}\n\
    \n\
    ; For one locator: answer `unavailable` to its next `unavailable` reads and\n\
    ; stats, and hold each read `delay_ms` milliseconds before it answers.\n\
    fetch_fake.set_fault_request = {\n\
    \x20 object: bstr .size (1..4096),\n\
    \x20 unavailable: uint32,\n\
    \x20 delay_ms: uint32,\n\
    }\n\
    \n\
    fetch_fake.set_fault_response = {}\n\
    qinterface_schemas\x81\xa3hdocumenty\x05\xbc; -- metadata --\n\
    _interface = \"lcn.storage_fetch\"\n\
    \n\
    ; How a Logos Storage provider serves package objects to the Package Manager\n\
    ; (DECISIONS G91, G136, G395; PACKAGE MANAGER l.854-858, l.1453-1458).\n\
    ; The SDK\'s docs/STORAGE-FETCH.md documents it.\n\
    \n\
    ; An LGX source\'s `object` or `provenance_object`, as the catalog gives it.\n\
    ; Opaque to the Package Manager; each provider documents its encoding.\n\
    lcn.storage_fetch.locator = bstr .size (1..4096)\n\
    \n\
    lcn.storage_fetch.readiness = \"starting\" / \"ready\" / \"offline\"\n\
    \n\
    lcn.storage_fetch.failure = {\n\
    \x20 code: \"invalid-length\" / \"invalid-locator\" / \"not-ready\" / \"unavailable\" / \"out-of-range\",\n\
    \x20 ? detail: tstr .size (1..256),\n\
    }\n\
    \n\
    lcn.storage_fetch.stat_object_request = {\n\
    \x20 object: lcn.storage_fetch.locator,\n\
    }\n\
    \n\
    lcn.storage_fetch.stat_object_response =\n\
    \x20 { size: uint64 } /\n\
    \x20 { failure: lcn.storage_fetch.failure }\n\
    \n\
    ; `length` is 1..1048576 by rule (STORAGE-FETCH.md); a schema cannot bound\n\
    ; an integer outside the prelude aliases (INTERFACE l.446-458).\n\
    lcn.storage_fetch.read_object_request = {\n\
    \x20 object: lcn.storage_fetch.locator,\n\
    \x20 offset: uint64,\n\
    \x20 length: uint32,\n\
    }\n\
    \n\
    lcn.storage_fetch.read_object_response =\n\
    \x20 { data: bstr .size (0..1048576) } /\n\
    \x20 { failure: lcn.storage_fetch.failure }\n\
    \n\
    lcn.storage_fetch.fetch_readiness_request = {}\n\
    \n\
    lcn.storage_fetch.fetch_readiness_response = {\n\
    \x20 readiness: lcn.storage_fetch.readiness,\n\
    }\n\
    \n\
    lcn.storage_fetch.fetch_readiness_changed_event = {\n\
    \x20 readiness: lcn.storage_fetch.readiness,\n\
    }\n\
    inamespaceqlcn.storage_fetchjcommitment\xa4jhash_suitex\x1blogos.hash-suite.blake3-256kschema_rootX \t\xf7\x84\xc9%Y\xee\x90\xdc\xbf:G$\x8f\xda\xafd\xab\xbf\xc2\x9bvm\xc5\x11\xed\xbd\x95\x87\xe7$)lhash_profilex\'logos.hash-profile.2026-08.choice-indexpcommitment_modelx\x1elogos.commitment-model.2026-10rsupporting_schemas\x80",
        methods: &[[0x50, 0x4a, 0xa9, 0xb6, 0x7e, 0x02, 0x5a, 0x2e, 0x9c, 0xa3, 0xef, 0x82, 0x4b, 0xeb, 0x88, 0x7d, 0xa0, 0xee, 0x8c, 0xe2, 0x49, 0x53, 0xce, 0x36, 0x09, 0x94, 0x29, 0x73, 0xa9, 0x51, 0x83, 0x5b], [0xba, 0x42, 0x87, 0x86, 0x13, 0x7d, 0xf7, 0xf1, 0x1b, 0x7b, 0xce, 0x9a, 0xa0, 0x0d, 0x2c, 0x58, 0x5b, 0x23, 0x39, 0xa6, 0xb2, 0x22, 0x97, 0x99, 0x02, 0xed, 0xd1, 0xf6, 0x49, 0xa2, 0x2a, 0x0a]],
        events: &[],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "self",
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
    sdk__::host::BindingSpec {
        alias: "send",
        contract: [0x4d, 0xee, 0x24, 0x36, 0x12, 0xb4, 0x93, 0xaa, 0xe1, 0x4c, 0x4e, 0x83, 0x30, 0x67, 0x82, 0xd5, 0x93, 0x5f, 0x3f, 0x75, 0x48, 0x14, 0x9b, 0xfe, 0x35, 0x07, 0xaf, 0x1d, 0xf3, 0x01, 0xa0, 0xac],
        schema: b"\xa3fschemay\x01\x89; -- metadata --\n\
    _interface = \"gauge\"\n\
    \n\
    ; Input for tests/generated/gauge_module_*: an interface that declares only\n\
    ; events (INTERFACE l.2839), implemented by `gauge_module` with no primary\n\
    ; document (DECISIONS G339). It extends gauge_interface_v1.cddl beside it\n\
    ; with `gauge.alarm_event`.\n\
    \n\
    gauge.level_event = {\n\
    \x20 level: uint64,\n\
    }\n\
    \n\
    gauge.alarm_event = {\n\
    \x20 level: uint64,\n\
    \x20 bound: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[],
        events: &[[0x02, 0x68, 0x78, 0xe7, 0x91, 0xa8, 0x79, 0x48, 0x68, 0xe9, 0x2f, 0x89, 0xad, 0x5f, 0x2d, 0x3f, 0xc2, 0x3d, 0x50, 0x00, 0x73, 0x0c, 0x87, 0xea, 0x4c, 0xf8, 0x37, 0xbf, 0x26, 0x29, 0x22, 0xe1], [0x13, 0x2f, 0x20, 0x3b, 0xda, 0x4f, 0xd2, 0x49, 0xfa, 0x26, 0x42, 0xe1, 0x7c, 0x5d, 0x94, 0xef, 0x78, 0xdd, 0x83, 0x57, 0xc2, 0x90, 0x54, 0x0c, 0x2e, 0x21, 0x8e, 0xc7, 0x2a, 0xac, 0x6c, 0x66]],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "type",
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
        methods: &[],
        events: &[[0x31, 0x26, 0x59, 0x28, 0x3e, 0x91, 0x35, 0x18, 0xab, 0x8c, 0x7b, 0x77, 0x9a, 0xda, 0x48, 0x7d, 0xdd, 0x2c, 0x69, 0x18, 0x06, 0x30, 0xf3, 0x71, 0xa6, 0x4c, 0x5a, 0x46, 0x7e, 0xf1, 0xa1, 0x02]],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "wake",
        contract: [0x86, 0xc7, 0xad, 0x33, 0x6f, 0xb2, 0x74, 0x91, 0xc3, 0x2f, 0xca, 0x36, 0x7b, 0xe3, 0x69, 0xf0, 0xc6, 0xff, 0x42, 0xbe, 0x83, 0xe3, 0x53, 0x10, 0x12, 0x29, 0xa0, 0x5e, 0x86, 0x9f, 0x68, 0x36],
        schema: b"\xa3fschemax\xe6; -- metadata --\n\
    _module = \"beacon_module\"\n\
    \n\
    ; Input for logos_sdk/testing/generated/beacon_module_*: a provider whose\n\
    ; contract set declares one event and no method (INTERFACE \xc2\xa72.6).\n\
    \n\
    beacon.flashed_event = {\n\
    \x20 count: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[],
        events: &[[0xba, 0x1a, 0xb0, 0xd6, 0x29, 0x64, 0x9c, 0x02, 0x31, 0x25, 0xe0, 0x6a, 0x10, 0xc8, 0xe9, 0x57, 0x27, 0x02, 0x03, 0x44, 0x82, 0x31, 0xb7, 0x98, 0x04, 0x4e, 0xde, 0x3b, 0x76, 0xba, 0x8b, 0xe2]],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "async",
        contract: [0x32, 0xd7, 0x61, 0xb1, 0x02, 0x50, 0x76, 0xd1, 0x53, 0xc2, 0x29, 0xea, 0xa0, 0x4e, 0x3b, 0x83, 0x49, 0xbb, 0xb5, 0x4e, 0x79, 0x54, 0x94, 0xd3, 0x07, 0x83, 0x0c, 0x68, 0xd8, 0x5c, 0x13, 0xa0],
        schema: b"\xa3fschemay\x07K; -- metadata --\n\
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
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[[0x44, 0x74, 0x53, 0xd1, 0xf7, 0xb3, 0xa7, 0x54, 0x4f, 0x54, 0x9b, 0x5d, 0xf7, 0x0a, 0x26, 0x52, 0x1b, 0xbc, 0x6a, 0xdf, 0xb5, 0xf0, 0x2a, 0x98, 0xc5, 0x02, 0x1a, 0x28, 0x2c, 0x20, 0x74, 0x13], [0xa3, 0x17, 0xda, 0xdb, 0xd2, 0x2c, 0x98, 0xb1, 0x7f, 0xd0, 0xc5, 0x57, 0x0d, 0x8b, 0x6c, 0xa3, 0xd5, 0x1c, 0xfe, 0x75, 0xa0, 0x88, 0x1c, 0x20, 0xb4, 0xe4, 0x79, 0x7e, 0xd0, 0x3c, 0x37, 0x5c], [0xc4, 0xf0, 0xae, 0x34, 0x24, 0xe0, 0xcc, 0xb5, 0xd7, 0x73, 0x8a, 0x3d, 0xf2, 0xd6, 0x11, 0x02, 0x66, 0x83, 0xd9, 0x63, 0xcb, 0x1c, 0xaa, 0x8b, 0x66, 0xf6, 0x9a, 0xda, 0xb8, 0xed, 0xa7, 0x50]],
        events: &[],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "clone",
        contract: [0x4b, 0xad, 0x93, 0x57, 0x6e, 0x14, 0x38, 0xd3, 0x96, 0x37, 0x15, 0x3a, 0x74, 0xf5, 0xfd, 0xdc, 0x58, 0x6c, 0x41, 0x6c, 0x44, 0x5f, 0x2d, 0xb4, 0x57, 0xf0, 0x24, 0x26, 0x86, 0xb3, 0x7f, 0x39],
        schema: b"\xa3fschemay\x01\xe4; -- metadata --\n\
    _module = \"tuner_module\"\n\
    \n\
    ; Input for logos_sdk/testing/generated/tuner_module_*: a provider module\n\
    ; with a configuration (tuner_config.cddl beside it), live-reconfigurable\n\
    ; (CONFIG \xc2\xa72, \xc2\xa76, \xc2\xa78; DECISIONS I87). `now` reports the configuration in\n\
    ; force and how it came.\n\
    \n\
    radio.now_request = {\n\
    \x20 ? verbose: bool,\n\
    }\n\
    \n\
    radio.band = \"am\" / \"fm\"\n\
    \n\
    radio.now_response = {\n\
    \x20 ? band: radio.band,\n\
    \x20 station: tstr,\n\
    \x20 volume: uint32,\n\
    \x20 revision: uint64,\n\
    \x20 applied: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[[0x1d, 0xa0, 0xa8, 0xa7, 0xdf, 0xac, 0x35, 0xfe, 0xd4, 0x70, 0xb0, 0x7d, 0xe3, 0xa4, 0xc7, 0xc3, 0xec, 0xd3, 0x33, 0x77, 0x11, 0xcb, 0xa8, 0xb6, 0x24, 0xaa, 0xa5, 0x31, 0x5e, 0xc7, 0xf1, 0xa1]],
        events: &[],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "hooks",
        contract: [0x09, 0xf7, 0x84, 0xc9, 0x25, 0x59, 0xee, 0x90, 0xdc, 0xbf, 0x3a, 0x47, 0x24, 0x8f, 0xda, 0xaf, 0x64, 0xab, 0xbf, 0xc2, 0x9b, 0x76, 0x6d, 0xc5, 0x11, 0xed, 0xbd, 0x95, 0x87, 0xe7, 0x24, 0x29],
        schema: b"\xa3fschemay\x05\xbc; -- metadata --\n\
    _interface = \"lcn.storage_fetch\"\n\
    \n\
    ; How a Logos Storage provider serves package objects to the Package Manager\n\
    ; (DECISIONS G91, G136, G395; PACKAGE MANAGER l.854-858, l.1453-1458).\n\
    ; The SDK\'s docs/STORAGE-FETCH.md documents it.\n\
    \n\
    ; An LGX source\'s `object` or `provenance_object`, as the catalog gives it.\n\
    ; Opaque to the Package Manager; each provider documents its encoding.\n\
    lcn.storage_fetch.locator = bstr .size (1..4096)\n\
    \n\
    lcn.storage_fetch.readiness = \"starting\" / \"ready\" / \"offline\"\n\
    \n\
    lcn.storage_fetch.failure = {\n\
    \x20 code: \"invalid-length\" / \"invalid-locator\" / \"not-ready\" / \"unavailable\" / \"out-of-range\",\n\
    \x20 ? detail: tstr .size (1..256),\n\
    }\n\
    \n\
    lcn.storage_fetch.stat_object_request = {\n\
    \x20 object: lcn.storage_fetch.locator,\n\
    }\n\
    \n\
    lcn.storage_fetch.stat_object_response =\n\
    \x20 { size: uint64 } /\n\
    \x20 { failure: lcn.storage_fetch.failure }\n\
    \n\
    ; `length` is 1..1048576 by rule (STORAGE-FETCH.md); a schema cannot bound\n\
    ; an integer outside the prelude aliases (INTERFACE l.446-458).\n\
    lcn.storage_fetch.read_object_request = {\n\
    \x20 object: lcn.storage_fetch.locator,\n\
    \x20 offset: uint64,\n\
    \x20 length: uint32,\n\
    }\n\
    \n\
    lcn.storage_fetch.read_object_response =\n\
    \x20 { data: bstr .size (0..1048576) } /\n\
    \x20 { failure: lcn.storage_fetch.failure }\n\
    \n\
    lcn.storage_fetch.fetch_readiness_request = {}\n\
    \n\
    lcn.storage_fetch.fetch_readiness_response = {\n\
    \x20 readiness: lcn.storage_fetch.readiness,\n\
    }\n\
    \n\
    lcn.storage_fetch.fetch_readiness_changed_event = {\n\
    \x20 readiness: lcn.storage_fetch.readiness,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[[0x41, 0x8d, 0x34, 0xe8, 0x32, 0xad, 0x67, 0xe1, 0xcd, 0x8d, 0x70, 0x05, 0x84, 0x9c, 0x23, 0xc7, 0xd9, 0x99, 0xbb, 0xe7, 0xfe, 0xd2, 0x3b, 0xcb, 0x21, 0x69, 0x9a, 0xf2, 0xf5, 0xee, 0xa3, 0x06], [0x57, 0xc9, 0x9c, 0xda, 0xc7, 0x74, 0xcf, 0xd3, 0x0b, 0xdd, 0x6b, 0x4b, 0x66, 0x0a, 0xcc, 0xab, 0x99, 0x88, 0x0c, 0x88, 0xf9, 0x2c, 0xad, 0xbc, 0xbf, 0xea, 0xbd, 0x17, 0x6a, 0xe1, 0x17, 0xbc], [0xcc, 0x09, 0xbe, 0xfb, 0xc4, 0x12, 0x82, 0x9d, 0xec, 0x5e, 0xc0, 0x76, 0x57, 0xe7, 0x1a, 0x51, 0xde, 0x1c, 0xf8, 0x49, 0x7d, 0xaa, 0xfb, 0x99, 0xbe, 0xc7, 0x35, 0x68, 0x55, 0x0d, 0x95, 0xb6]],
        events: &[[0x41, 0x07, 0x3c, 0xd8, 0xd0, 0x1b, 0x1d, 0xc9, 0xf3, 0xa6, 0xec, 0xa8, 0x73, 0xf2, 0xb9, 0xe4, 0x19, 0x69, 0x98, 0x4b, 0x89, 0x16, 0x3e, 0x2f, 0x57, 0x61, 0xd5, 0x38, 0x43, 0x5f, 0x33, 0x89]],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "bridge",
        contract: [0x6a, 0xbd, 0x62, 0xef, 0xd7, 0x83, 0x5d, 0x78, 0x11, 0x4f, 0x98, 0x87, 0x33, 0x97, 0x7d, 0x9d, 0x76, 0x6c, 0x9c, 0xce, 0x56, 0xae, 0xf7, 0xe8, 0xb1, 0x17, 0xc4, 0x5b, 0x29, 0x55, 0xfc, 0x22],
        schema: b"\xa3fschemax\x94; -- metadata --\n\
    _interface = \"metrics_provider\"\n\
    \n\
    metrics_provider.snapshot_request = {}\n\
    \n\
    metrics_provider.snapshot_response = {\n\
    \x20 count: uint64,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[[0x43, 0xe3, 0x04, 0x9f, 0x78, 0xdb, 0x6e, 0xd9, 0x10, 0x42, 0xcf, 0x4c, 0x82, 0x59, 0x11, 0x4e, 0xcc, 0xc6, 0xed, 0x11, 0xf2, 0x4a, 0x7e, 0xbc, 0xb4, 0x62, 0xe2, 0xf6, 0xc1, 0x07, 0x6d, 0x25]],
        events: &[],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "builder",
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
        methods: &[[0x48, 0x1c, 0x2b, 0x0b, 0x9e, 0x95, 0x8a, 0x41, 0xdd, 0x33, 0xd6, 0x61, 0x0b, 0xbe, 0x1e, 0x1b, 0xa8, 0x12, 0x1a, 0xb1, 0x4b, 0x79, 0xea, 0xfd, 0xfa, 0x19, 0xd4, 0xc5, 0x4c, 0xf5, 0xa2, 0xd2], [0x97, 0x60, 0xba, 0x24, 0xe1, 0xe0, 0x49, 0x84, 0xaf, 0x7c, 0xec, 0x84, 0x90, 0xe8, 0xa0, 0x82, 0x9d, 0x03, 0x15, 0xf3, 0x65, 0x6d, 0x98, 0xff, 0x2c, 0x16, 0x60, 0x24, 0xd8, 0x82, 0x15, 0xf6], [0xcb, 0x24, 0xa0, 0xa8, 0x9b, 0x11, 0x9f, 0x20, 0x06, 0x5a, 0xa8, 0xc6, 0x58, 0x31, 0x79, 0x1e, 0x81, 0xc7, 0xd8, 0x4a, 0xd3, 0x97, 0xbc, 0xfa, 0x39, 0x84, 0xa8, 0x74, 0xf6, 0x73, 0x9b, 0xf1], [0xe0, 0x1a, 0x53, 0x3c, 0x5a, 0x40, 0xb2, 0x85, 0xab, 0xba, 0x43, 0x41, 0x42, 0x39, 0xb7, 0x36, 0xb9, 0x93, 0xad, 0x4a, 0x2b, 0xac, 0x5f, 0x68, 0xc5, 0x19, 0xfd, 0x81, 0x02, 0xb1, 0xf0, 0x70]],
        events: &[[0x04, 0x41, 0xe4, 0x03, 0xdf, 0xcc, 0xbe, 0xc3, 0x9f, 0x11, 0x85, 0x28, 0xf7, 0x9b, 0xb0, 0x31, 0x6d, 0xa7, 0x6b, 0xcc, 0x68, 0x40, 0x6b, 0x7f, 0xbe, 0x47, 0xdf, 0x12, 0xa3, 0xeb, 0xd2, 0x0c]],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "wait_ready",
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
        methods: &[[0x01, 0xe0, 0xaf, 0x83, 0x42, 0xa0, 0x5b, 0x72, 0xfb, 0xba, 0xb2, 0xcb, 0xf0, 0x05, 0x25, 0x61, 0xae, 0x5b, 0x9b, 0x6f, 0x79, 0xd1, 0xbe, 0x39, 0x59, 0xf4, 0xaa, 0xf2, 0x46, 0x97, 0x43, 0xe5], [0x26, 0x09, 0xcf, 0x32, 0x6c, 0x26, 0x48, 0x43, 0x4f, 0x7b, 0x38, 0x73, 0xe6, 0xe7, 0x21, 0xeb, 0x5a, 0x3f, 0x1a, 0xcf, 0xe7, 0x4f, 0x8a, 0x9c, 0xcf, 0x74, 0xa2, 0xa9, 0x50, 0xec, 0x69, 0xaf], [0x38, 0xe4, 0x27, 0xf7, 0xb4, 0x9c, 0xb8, 0x33, 0x18, 0x39, 0xa4, 0x0f, 0x0b, 0x22, 0x74, 0x34, 0x71, 0xba, 0x49, 0xd0, 0xa3, 0xc0, 0x8d, 0x41, 0x92, 0x46, 0x05, 0xec, 0xf2, 0xe2, 0x74, 0x82], [0x68, 0x3a, 0x33, 0xaa, 0x4b, 0x2b, 0x02, 0xdb, 0x86, 0xa4, 0xee, 0x65, 0x51, 0x75, 0xcd, 0x94, 0xb8, 0x65, 0xf8, 0x3c, 0x60, 0xc2, 0x55, 0x52, 0xbd, 0x8b, 0x25, 0x35, 0x52, 0x37, 0xd0, 0xdd], [0x9d, 0xde, 0xb1, 0x57, 0x24, 0x52, 0x20, 0xc2, 0x86, 0x27, 0xfe, 0x92, 0xbd, 0x39, 0x5e, 0xb2, 0x18, 0x6a, 0x89, 0x0e, 0x0e, 0x30, 0x67, 0x74, 0x63, 0x73, 0x27, 0x5c, 0xf1, 0xf5, 0x12, 0xba], [0xf4, 0xba, 0x1f, 0xa6, 0x8e, 0x1e, 0xf3, 0x94, 0x06, 0x04, 0x6a, 0x19, 0xd5, 0x67, 0xdf, 0x7a, 0x06, 0x04, 0xa3, 0xf4, 0x3d, 0x21, 0xd8, 0x18, 0xcf, 0x59, 0xb2, 0x6f, 0xdf, 0x1b, 0x14, 0xb9], [0xf6, 0xea, 0x06, 0x46, 0x5e, 0xb4, 0x78, 0x43, 0x3d, 0x70, 0x19, 0xa8, 0xb4, 0x4a, 0xe7, 0x75, 0x00, 0x93, 0x71, 0xab, 0xfb, 0x14, 0x8f, 0xe5, 0xd6, 0x60, 0x09, 0x67, 0x71, 0x1d, 0xe9, 0xac]],
        events: &[[0x2f, 0x9a, 0x49, 0xd4, 0x96, 0xae, 0x17, 0xea, 0xf5, 0x2a, 0xea, 0xd9, 0x74, 0x0e, 0xf2, 0x63, 0x15, 0x86, 0xa9, 0x25, 0x8b, 0x2e, 0xe6, 0x01, 0x47, 0xba, 0x61, 0x30, 0x13, 0x65, 0x1c, 0x09]],
        facade: false,
    },
    sdk__::host::BindingSpec {
        alias: "runtime_control",
        contract: [0x1c, 0x70, 0xf3, 0xef, 0x30, 0xee, 0x2b, 0xc5, 0x19, 0x55, 0xf1, 0x0b, 0x75, 0x8e, 0xdc, 0x5f, 0x9b, 0x83, 0x42, 0x8f, 0xb9, 0x2b, 0x8f, 0xf4, 0x0a, 0xfb, 0x3c, 0x62, 0xae, 0x26, 0x7e, 0xa0],
        schema: b"\xa3fschemay\x03\xf1; -- metadata --\n\
    _module = \"coverage_module\"\n\
    _sensitive = [\"coverage.mark_request\"]\n\
    \n\
    ; Input for testing/generated/coverage_module.lcnbd (DECISIONS G601; I180):\n\
    ; the parts of the binding description format the other descriptions leave\n\
    ; unused, in a contract of its own so that no other fixture\'s root changes,\n\
    ; and packaged with them so that every renderer renders it. Scalars of width\n\
    ; 8, 16 and 32; a text string of exact size; selection plans that compare with\n\
    ; a bool and with a negative integer, as a map field\'s literal and as the\n\
    ; value\'s own; and a sensitive request.\n\
    \n\
    coverage.widths = {\n\
    \x20 small: uint8,\n\
    \x20 short: int16,\n\
    \x20 word: int32,\n\
    \x20 code: tstr .size 8,\n\
    }\n\
    \n\
    coverage.flag = { on: true, n: uint8 } / { on: false, n: uint8 }\n\
    \n\
    coverage.sign = { sign: -1, v: int16 } / { sign: 1, v: int16 }\n\
    \n\
    coverage.level = -2 / -1 / 0\n\
    \n\
    coverage.mark_request = {\n\
    \x20 widths: coverage.widths,\n\
    \x20 flag: coverage.flag,\n\
    \x20 sign: coverage.sign,\n\
    \x20 level: coverage.level,\n\
    }\n\
    \n\
    coverage.mark_response = {\n\
    \x20 accepted: bool,\n\
    }\n\
    qinterface_schemas\x80rsupporting_schemas\x80",
        methods: &[[0x92, 0x6f, 0xb5, 0xcd, 0x44, 0xca, 0x8d, 0x21, 0xeb, 0xf4, 0xb7, 0x9a, 0xb4, 0x9b, 0x3b, 0x62, 0xf0, 0xdc, 0x4c, 0x2c, 0x03, 0xff, 0x13, 0x36, 0xe2, 0x9e, 0x2b, 0xea, 0xde, 0x46, 0x4d, 0x23]],
        events: &[],
        facade: false,
    },
];

#[rustfmt::skip]
static MODULE: sdk__::module::Binding = sdk__::module::Binding { module: c"names", exports: &[("name", "logos_names_MODULE_name"), ("init", "logos_names_MODULE_init"), ("destroy", "logos_names_MODULE_destroy")], call_surface: ::core::option::Option::None, accepts_admission_reference: false, methods: &[] };

static SLOT: sdk__::host::Slot = sdk__::host::Slot::new();

// [SPEC INTERFACE §2.6] The symbols of the bridge's module, which the Runtime gets by their addresses: no library
// exports them, and two bridges in one app do not meet.
type Hooks__ = sdk__::host::Hooks<Names>;

#[rustfmt::skip]
extern "C" fn logos_names_MODULE_name() -> *const ::core::ffi::c_char { MODULE.module.as_ptr() }

#[rustfmt::skip]
unsafe extern "C" fn logos_names_MODULE_init(input: *const sdk__::abi::c::logos_module_init_input_t, out_context: *mut *mut sdk__::abi::c::logos_module_context_t) -> sdk__::abi::c::logos_result_t {
    // SAFETY: the Runtime's arguments, passed on unchanged.
    unsafe { <Hooks__ as sdk__::module::Hooks>::init(&MODULE, input, out_context) }
}

#[rustfmt::skip]
unsafe extern "C" fn logos_names_MODULE_destroy(module: *mut sdk__::abi::c::logos_module_context_t) {
    // SAFETY: the Runtime's argument, passed on unchanged.
    unsafe { <Hooks__ as sdk__::module::Hooks>::destroy(&MODULE, module) }
}

// SAFETY: the three functions above, which have their symbols' signatures.
static SYMBOLS: [sdk__::host::NativeSymbol; 3] = [
    unsafe { sdk__::host::NativeSymbol::new(c"logos_names_MODULE_name", logos_names_MODULE_name as *const ()) },
    unsafe { sdk__::host::NativeSymbol::new(c"logos_names_MODULE_init", logos_names_MODULE_init as *const ()) },
    unsafe { sdk__::host::NativeSymbol::new(c"logos_names_MODULE_destroy", logos_names_MODULE_destroy as *const ()) },
];

static TABLE: sdk__::host::NativeBinding = sdk__::host::NativeBinding::new(c"names", &SYMBOLS);

#[rustfmt::skip]
impl sdk__::host::HostBridge for Names {
    fn bindings() -> &'static [sdk__::host::BindingSpec] { BINDINGS }
    fn slot() -> &'static sdk__::host::Slot { &SLOT }
    fn native() -> &'static sdk__::host::NativeBinding { &TABLE }
    fn of(bridge: sdk__::host::Bridge) -> Self { Names(bridge) }
    fn bridge(&self) -> &sdk__::host::Bridge { &self.0 }
}
