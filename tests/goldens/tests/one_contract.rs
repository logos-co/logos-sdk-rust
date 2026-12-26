//! [SPEC RUNTIME l.873-880] [DECISIONS G1416] A generated client is for one contract: a module's client
//! has the calls and the subscriptions of the module's own contract, and none of its interfaces'. An
//! interface's client, rendered from the interface's own description, has the interface's.
//!
//! `sensor_module` implements `metrics_provider`, whose method is `snapshot`; `fetch_fake_module`
//! implements `lcn.storage_fetch`, whose event is `fetch_readiness_changed_event`.

use goldens::{
    fetch_fake_module_client as fetch_fake, gauge_client as gauge,
    lcn_NS_storage_fetch_client as storage_fetch, metrics_provider_client as metrics,
    sensor_module_client as sensor,
};
use logos_sdk::consumer::{RouteSet, Subscription, SubscriptionEndCallback};
use logos_sdk::failure::Failure;
use logos_sdk::lease::{RouteLease, RouteRequest, access_list};
use logos_sdk::runtime_control::logos::runtime_control::RouteAccess;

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

/// [SPEC INTERFACE l.2854] An interface may have events only: `gauge_module` implements this one.
#[test]
fn an_interface_with_events_only_has_a_client() {
    use goldens::gauge_types::gauge as g;

    type Subscribe<E> =
        fn(&gauge::Client, fn(E), Option<SubscriptionEndCallback>) -> Result<Subscription, Failure>;
    let _: Subscribe<g::LevelEvent> = <gauge::Client>::subscribe_level_event;
    let _: Subscribe<g::AlarmEvent> = <gauge::Client>::subscribe_alarm_event;
    assert_ne!(gauge::EVENT_ROOT_LEVEL_EVENT, gauge::EVENT_ROOT_ALARM_EVENT);
}

/// A name for the client over a lease, as an application writes it.
type Leased = metrics::Client<RouteLease>;

/// The names stand in the client's module, so they are the same beside a client over a route and beside
/// one over a lease, and need no type annotation.
#[test]
fn a_request_is_written_the_same_for_a_route_and_for_a_lease() {
    fn request() -> RouteRequest {
        metrics::route_request().access(RouteAccess {
            methods: Some(access_list([metrics::METHOD_ROOT_SNAPSHOT])),
            publish_events: None,
            subscribe_events: Some(access_list([])),
        })
    }
    fn lease(routes: &RouteSet) -> Result<Leased, Failure> {
        Ok(Leased::new(routes.lease(request()).start()?))
    }
    fn route(routes: &RouteSet) -> Result<Vec<metrics::Client>, Failure> {
        let opened = routes.open(&request(), None)?;
        opened.routes.into_iter().map(|r| r.handle.map(metrics::Client::new)).collect()
    }
    let _: fn(&RouteSet) -> Result<Leased, Failure> = lease;
    let _: fn(&RouteSet) -> Result<Vec<metrics::Client>, Failure> = route;
    assert_ne!(metrics::CONTRACT_ROOT, sensor::CONTRACT_ROOT);
    assert_ne!(metrics::SCHEMA_RESPONSE, sensor::SCHEMA_RESPONSE);
}

/// [SPEC RUNTIME l.3142-3143] The Runtime refuses a list out of order or with a duplicate.
#[test]
fn an_access_list_is_in_order_and_without_duplicates() {
    let (a, b) = (storage_fetch::METHOD_ROOT_STAT_OBJECT, storage_fetch::METHOD_ROOT_READ_OBJECT);
    let list = access_list([a, b, a]);
    assert_eq!(list, access_list([b, a]));
    assert_eq!(list.len(), 2);
    assert!(list.is_sorted());
}
