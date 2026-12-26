//! [DECISIONS G1416] What a generated client asks for a route with is what logos-sdk-common has for its
//! contract: the schema root, the schema response and the declarations' roots.
//!
//! The flake names a directory with common's own (`nix/desc_tools.nim contract`), a file for each
//! description, in `LOGOS_SDK_CONTRACTS`.

use std::collections::BTreeSet;
use std::path::Path;

/// A client's stem, its contract's root and its schema response.
type Client = (&'static str, [u8; 32], &'static [u8]);

macro_rules! clients {
    ($($stem:literal $module:ident,)*) => {
        const CLIENTS: &[Client] =
            &[$(($stem, goldens::$module::CONTRACT_ROOT, goldens::$module::SCHEMA_RESPONSE),)*];

        /// Each client's request goes into a lease as it is, and is for its own contract.
        #[test]
        fn a_route_request_is_for_the_clients_contract() {
            $(
                let want = logos_sdk::lease::RouteRequest::new(
                    goldens::$module::CONTRACT_ROOT,
                    goldens::$module::SCHEMA_RESPONSE,
                );
                assert_eq!(format!("{:?}", goldens::$module::route_request()), format!("{want:?}"));
            )*
        }
    };
}

clients! {
    "beacon_module" beacon_module_client,
    "conform_probe" conform_probe_client,
    "coverage_module" coverage_module_client,
    "fetch_fake_module" fetch_fake_module_client,
    "gauge" gauge_client,
    "lcn_NS_storage_fetch" lcn_NS_storage_fetch_client,
    "ledger_module" ledger_module_client,
    "logos_runtime_control" logos_runtime_control_client,
    "meter_module" meter_module_client,
    "metrics_provider" metrics_provider_client,
    "quiet_module" quiet_module_client,
    "sensor_module" sensor_module_client,
    "shapes_module" shapes_module_client,
    "tally_module" tally_module_client,
    "tuner_module" tuner_module_client,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The lines `desc_tools contract` prints for the client's contract, from the client.
fn carried(client: &Client) -> BTreeSet<String> {
    let (stem, root, response) = client;
    let mut lines =
        BTreeSet::from([format!("root {}", hex(root)), format!("schema {}", hex(response))]);
    let file = format!("{}/rendered/{stem}/{stem}_client.rs", env!("CARGO_MANIFEST_DIR"));
    // The constants of the methods and the events, by the name in each one's comment.
    let mut named: Option<(&str, String)> = None;
    for line in std::fs::read_to_string(&file).unwrap().lines() {
        for kind in ["method", "event"] {
            let says = format!("/// [SPEC RUNTIME §9.3.12] The declaration root of {kind} `");
            if let Some(rest) = line.strip_prefix(&says) {
                named = Some((kind, rest.split('`').next().unwrap().to_owned()));
            }
        }
        let Some((name, bytes)) = line.split_once(": [u8; 32] = [") else { continue };
        let name = name.strip_prefix("pub const ").unwrap();
        if name == "CONTRACT_ROOT" {
            continue;
        }
        let (kind, bare) = named.take().unwrap_or_else(|| panic!("{file}: {name} has no comment"));
        assert_eq!(name, format!("{}_ROOT_{}", kind.to_uppercase(), bare.to_uppercase()), "{file}");
        let bytes = bytes.trim_end_matches("];").split(", ");
        let bytes: Vec<u8> =
            bytes.map(|b| u8::from_str_radix(b.strip_prefix("0x").unwrap(), 16).unwrap()).collect();
        assert!(lines.insert(format!("{kind} {bare} {}", hex(&bytes))), "{file}: {name} twice");
    }
    assert!(named.is_none(), "{file}: a comment without its constant");
    lines
}

#[test]
fn a_client_carries_what_common_has_for_its_contract() {
    let Some(dir) = std::env::var_os("LOGOS_SDK_CONTRACTS") else {
        // The flake sets both.
        let packaged = std::env::var_os("LOGOS_SDK_DESCRIPTIONS");
        assert!(packaged.is_none(), "LOGOS_SDK_DESCRIPTIONS is set, LOGOS_SDK_CONTRACTS not");
        return;
    };
    let mut contracts = BTreeSet::new();
    for e in std::fs::read_dir(Path::new(&dir)).unwrap() {
        let p = e.unwrap().path();
        let stem = p.file_stem().unwrap().to_str().unwrap().to_owned();
        let text = std::fs::read_to_string(&p).unwrap();
        let client = CLIENTS.iter().find(|(name, ..)| *name == stem);
        if text.trim() == "-" {
            assert!(client.is_none(), "{stem}: a client of no contract");
            continue;
        }
        let client = client.unwrap_or_else(|| panic!("{stem}: a contract without a client"));
        let want: BTreeSet<String> = text.lines().map(str::to_owned).collect();
        assert_eq!(carried(client), want, "{stem}");
        contracts.insert(stem);
    }
    assert_eq!(contracts.len(), CLIENTS.len(), "{contracts:?}");
}
