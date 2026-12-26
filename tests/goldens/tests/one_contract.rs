//! [SPEC RUNTIME l.873-880] [DECISIONS G1416] A generated client is for one contract: a module's client
//! has the calls and the subscriptions of the module's own contract, and none of its interfaces'. An
//! interface's client, rendered from the interface's own description, has the interface's.
//!
//! `sensor_module` implements `metrics_provider`, whose method is `snapshot`; `fetch_fake_module`
//! implements `lcn.storage_fetch`, whose event is `fetch_readiness_changed_event`.

use goldens::{
    fetch_fake_module_client as fetch_fake, lcn_NS_storage_fetch_client as storage_fetch,
    metrics_provider_client as metrics, sensor_module_client as sensor,
};
use logos_sdk::consumer::{Subscription, SubscriptionEndCallback};
use logos_sdk::failure::Failure;

/// What a name gives that the client does not have itself.
struct Absent;

/// The interfaces' names. A client's own function goes before a trait's, so where the client has one of
/// these, the test does not compile.
trait InterfaceNames: Sized {
    fn snapshot(_: &Self) -> Absent {
        Absent
    }
    fn snapshot_async(_: &Self) -> Absent {
        Absent
    }
    fn prepare_snapshot(_: &Self) -> Absent {
        Absent
    }
    fn stat_object(_: &Self) -> Absent {
        Absent
    }
    fn subscribe_fetch_readiness_changed_event(_: &Self) -> Absent {
        Absent
    }
}

impl InterfaceNames for sensor::Client {}
impl InterfaceNames for fetch_fake::Client {}

#[test]
fn a_modules_client_has_nothing_of_its_interfaces() {
    let _: fn(&sensor::Client) -> Absent = <sensor::Client>::snapshot;
    let _: fn(&sensor::Client) -> Absent = <sensor::Client>::snapshot_async;
    let _: fn(&sensor::Client) -> Absent = <sensor::Client>::prepare_snapshot;
    let _: fn(&fetch_fake::Client) -> Absent = <fetch_fake::Client>::stat_object;
    let _: fn(&fetch_fake::Client) -> Absent =
        <fetch_fake::Client>::subscribe_fetch_readiness_changed_event;
}

#[test]
fn a_modules_client_has_its_own_contracts_calls() {
    use goldens::fetch_fake_module_types::fetch_fake as ff;
    use goldens::sensor_module_types::sensor::control as sc;

    let _: fn(&sensor::Client, &sc::ConfigureRequest) -> Result<sc::ConfigureResponse, Failure> =
        <sensor::Client>::configure;
    let _: fn(&fetch_fake::Client, &ff::SetFaultRequest) -> Result<ff::SetFaultResponse, Failure> =
        <fetch_fake::Client>::set_fault;
}

#[test]
fn an_interfaces_client_has_the_interfaces_calls() {
    use goldens::lcn_NS_storage_fetch_types::lcn::storage_fetch as sf;
    use goldens::metrics_provider_types::metrics_provider as mp;

    let _: fn(&metrics::Client, &mp::SnapshotRequest) -> Result<mp::SnapshotResponse, Failure> =
        <metrics::Client>::snapshot;
    let _: fn(&storage_fetch::Client, &sf::StatObjectRequest) -> Result<_, Failure> =
        <storage_fetch::Client>::stat_object;
    type Subscribe = fn(
        &storage_fetch::Client,
        fn(sf::FetchReadinessChangedEvent),
        Option<SubscriptionEndCallback>,
    ) -> Result<Subscription, Failure>;
    let _: Subscribe = <storage_fetch::Client>::subscribe_fetch_readiness_changed_event;
}
