//! The app's configuration, `logos-core-nim.app-config.v1` (HOST-CONFIG.md of logos-core-nim): what its Runtime runs, and
//! what each module may do there (AUTHORITY-POLICY.md). The bridge's part of both is not here. `lcn-app-config bridge`
//! wrote it from the same file as the bridge's code.

use crate::generated::lcn_orchestrator_types::{CONTEXT, configuration};
use logos_sdk::cbor::{self, Value};
use std::io;
use std::path::{Path, PathBuf};

const AUTHORITY: &str = "logos_capability_authority";

/// A module that the app brings along, as a library.
#[derive(Debug)]
pub struct Module<'a> {
    /// The app's name for this one instance.
    pub instance: &'a str,
    /// The module's own name.
    pub name: &'a str,
    pub library: PathBuf,
    /// The library's BLAKE3-256. The Runtime loads no other bytes.
    pub digest: Vec<u8>,
    /// The schema root of its contract.
    pub contract: [u8; 32],
    /// It gets a process of its own, or else it runs in the app's.
    pub hosted: bool,
}

/// What the configuration is made of.
#[derive(Debug)]
pub struct App<'a> {
    /// The app's own directory. Two Runtimes never use the same one.
    pub state: &'a Path,
    /// `logos-module-host`, the program of a hosted module's process.
    pub module_host: &'a Path,
    /// What `lcn-app-config bridge` wrote.
    pub bridge: &'a Value,
    pub modules: &'a [Module<'a>],
}

pub fn configuration(app: &App<'_>) -> io::Result<Value> {
    let of_bridge = |key| field(app.bridge, key);

    // The orchestrator starts the authority, then these in this order.
    let mut starts: Vec<Value> = Vec::new();
    for m in app.modules {
        starts.push(map([("module", text(m.name)), ("instance", text(m.instance))]));
    }
    starts.push(of_bridge("orchestrator_default")?);
    let orchestrator = map([
        ("instance", text("orch")),
        ("module", text("lcn_orchestrator")),
        ("implementation", built_in("lcn_orchestrator")),
        ("state_assignment", text("orch")),
        ("configuration", Value::Bytes(encode(&orchestrator_schema())?)),
        (
            "provisioned_configuration",
            Value::Bytes(encode(&map([
                ("authority", map([("module", text(AUTHORITY)), ("instance", text("ca"))])),
                ("defaults", Value::Array(starts)),
            ]))?),
        ),
    ]);
    let authority = map([
        ("instance", text("ca")),
        ("module", text(AUTHORITY)),
        ("implementation", built_in(AUTHORITY)),
        ("state_assignment", text("ca")),
    ]);
    let mut modules = vec![orchestrator, authority, of_bridge("module")?];
    for m in app.modules {
        modules.push(library(m)?);
    }

    let mut rules = vec![authority_rule(), orchestrator_rule(app)?];
    rules.extend(list(of_bridge("rules")?));

    let under = |name| path(&app.state.join(name));
    Ok(map([
        // The rules were made for this version, and may mean something else in another one.
        ("core_version", of_bridge("core_version")?),
        (
            "runtime",
            map([
                ("work_dir", under("work")?),
                ("state_root", under("state")?),
                ("store_dir", under("store")?),
                // The Runtime takes no symbolic link here.
                ("module_host", path(&app.module_host.canonicalize()?)?),
            ]),
        ),
        (
            "policy",
            map([
                ("kind", text("capability-authority")),
                ("authority", text("ca")),
                (
                    "policy",
                    map([
                        ("format", text("logos-core-nim.authority-policy.v1")),
                        ("source", text("host-app")),
                        // How long a permission is good for before the Runtime asks again. The bridge renews its routes.
                        ("decision_validity_ms", Value::Uint(600_000)),
                        ("rules", set(rules)),
                    ]),
                ),
            ]),
        ),
        ("orchestration", text("orch")),
        ("builtin_orchestrator", Value::Bool(true)),
        ("modules", Value::Array(modules)),
    ]))
}

// Who may do what ---------------------------------------------------------------------------------

/// The authority tells the Runtime when a permission has changed.
fn authority_rule() -> Value {
    let publish = map([
        ("kind", text("provider-access")),
        ("contract", text("capability-authority")),
        ("actions", texts(["publish-event"])),
        ("access", map([("publish_events", texts(["observed_change"]))])),
    ]);
    allow(map([("modules", texts([AUTHORITY]))]), vec![publish])
}

/// The orchestrator starts every module that is there from the beginning. It has this one rule: a start and the
/// permissions that it needs must be in the same one.
fn orchestrator_rule(app: &App<'_>) -> io::Result<Value> {
    let instances = app.modules.iter().map(|m| m.instance).chain(["ca"]);
    let control = ["get_readiness", "get_self", "list_modules", "recover_module", "start_module"];
    Ok(allow(
        map([("instances", texts(["orch"]))]),
        vec![
            map([("kind", text("runtime-control")), ("methods", texts(control))]),
            map([
                ("kind", text("module-execution")),
                ("targets", map([("instances", texts(instances))])),
                ("actions", texts(["start"])),
            ]),
            field(app.bridge, "orchestrator_scope")?,
        ],
    ))
}

fn allow(subject: Value, scopes: Vec<Value>) -> Value {
    map([("kind", text("allow")), ("subject", subject), ("scopes", set(scopes))])
}

// The modules -------------------------------------------------------------------------------------

/// Code that is in the app's own process already, by the name that it is registered under.
fn built_in(binding: &str) -> Value {
    map([("strategy", text("direct_static")), ("binding", text(binding))])
}

pub fn library(m: &Module<'_>) -> io::Result<Value> {
    let artifact = map([
        ("id", text(m.instance)),
        ("local_path", path(&m.library.canonicalize()?)?),
        ("hash", Value::Bytes(m.digest.clone())),
        ("hash_suite", text(CONTEXT.hash_suite)),
    ]);
    let implementation = if m.hosted {
        map([
            ("strategy", text("hosted_dynamic")),
            ("placement", text("process")),
            ("artifact", artifact),
        ])
    } else {
        map([("strategy", text("direct_dynamic")), ("artifact", artifact)])
    };
    Ok(map([
        ("instance", text(m.instance)),
        ("module", text(m.name)),
        ("implementation", implementation),
        ("primary_contract", map(commitment(m.contract))),
        ("state_assignment", text(m.instance)),
    ]))
}

/// The schema of the orchestrator's own configuration, which the Runtime checks the value against.
fn orchestrator_schema() -> Value {
    let roots = &configuration::ROOTS;
    let mut of_root = commitment(roots.schema_root).to_vec();
    of_root.push(("schema_subtree_root", Value::Bytes(roots.subtree_root.to_vec())));
    map([(
        "schema",
        map([
            ("root", text("lcn_orchestrator.config")),
            ("document", text(include_str!("generated/lcn_orchestrator.cddl"))),
            ("schema_commitment", map(of_root)),
        ]),
    )])
}

pub fn commitment(root: [u8; 32]) -> [(&'static str, Value); 4] {
    [
        ("commitment_model", text(CONTEXT.commitment_model)),
        ("hash_profile", text(CONTEXT.hash_profile)),
        ("hash_suite", text(CONTEXT.hash_suite)),
        ("schema_root", Value::Bytes(root.to_vec())),
    ]
}

// Values ------------------------------------------------------------------------------------------

pub fn text(s: &str) -> Value {
    Value::text(s)
}

pub fn map(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Map(entries.into_iter().map(|(key, v)| (text(key), v)).collect())
}

/// An array in the order of its encoding, with each item once: what the policy asks of its lists.
pub fn set(mut items: Vec<Value>) -> Value {
    items.sort_by_cached_key(|v| encode(v).expect("a value of this file has each key once"));
    items.dedup();
    Value::Array(items)
}

pub fn texts<'a>(items: impl IntoIterator<Item = &'a str>) -> Value {
    set(items.into_iter().map(text).collect())
}

fn path(p: &Path) -> io::Result<Value> {
    p.to_str().map(text).ok_or_else(|| io::Error::other(format!("not UTF-8: {}", p.display())))
}

pub fn field(v: &Value, key: &str) -> io::Result<Value> {
    v.get(key).cloned().ok_or_else(|| io::Error::other(format!("the bridge's file has no {key}")))
}

pub fn list(v: Value) -> Vec<Value> {
    match v {
        Value::Array(items) => items,
        other => vec![other],
    }
}

pub fn encode(v: &Value) -> io::Result<Vec<u8>> {
    cbor::encode(v).map_err(io::Error::other)
}
