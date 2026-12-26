//! [DECISIONS G1416] The client of an interface, used on a real Runtime (`tests/hosted/test_hosted.py`).
//!
//! `sensor_module` implements `metrics_provider`. The hosted check gives this module no root and no
//! schema of either: both come from the generated clients.
//!
//! Operation 60, which only this module has, calls `metrics_provider.snapshot` over a lease and closes
//! it; `value` is the snapshot's count. With `channel` 0 the lease is to the interface, as the
//! interface's client asks for it, with access to that one method. With 1 it is to the module's own
//! contract, and a route to that carries no method of an interface [SPEC RUNTIME l.878-880].

use crate::imp::{answer, code_of};
use crate::metrics_provider_client::{self as metrics, METHOD_ROOT_SNAPSHOT};
use crate::metrics_provider_types::metrics_provider::SnapshotRequest;
use crate::sensor_module_client as sensor;
use crate::watch_module_types::watch::{ProbeRequest, ProbeResponse};
use logos_sdk::consumer::RouteSet;
use logos_sdk::failure::Failure;
use logos_sdk::lease::{RouteLease, access_list};
use logos_sdk::runtime_control::logos::runtime_control::RouteAccess;

/// An interface's client over a lease.
type Metrics = metrics::Client<RouteLease>;

pub fn snapshot(set: &RouteSet, request: &ProbeRequest) -> ProbeResponse {
    let asked = if request.channel == 0 {
        metrics::route_request().access(RouteAccess {
            methods: Some(access_list([METHOD_ROOT_SNAPSHOT])),
            publish_events: Some(access_list([])),
            subscribe_events: Some(access_list([])),
        })
    } else {
        sensor::route_request()
    };
    let count = || -> Result<u64, Failure> {
        let client = Metrics::new(set.lease(asked).start()?);
        let answered = client.snapshot(&SnapshotRequest {});
        client.lease().close();
        Ok(answered?.count)
    };
    count().map_or_else(
        |f| answer(code_of(&f), 0, f.message().unwrap_or("")),
        |count| answer(0, count, ""),
    )
}
