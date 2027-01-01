//! Reading a `.bridge` file: what a host app's bridge needs, as `lcn-common bridge` writes it (logos-sdk-common's
//! `codegen/bridge.cddl`, format version 1; DECISIONS G1420). Core makes the app's permission rules from the same file.
//!
//! The format and its version come first, by name, then its schema, rendered from the format's own description, then the
//! rules that the schema cannot express. A file that reads is one that `lcn-common bridge` could have written.

use crate::bridge_types::lcn::bridge as f;
use crate::rules;
use logos_sdk::cbor::{self, DecodeOptions, Value};
use logos_sdk::typed::{self, DecodeFailure};
use std::collections::HashMap;
use std::fmt::Write as _;

pub use f::{Binding, Binding_Reach as Reach, Bridge};

/// The format this renderer reads.
pub const FORMAT: &str = "logos-host-bridge";
/// The one version of it that this renderer accepts.
pub const VERSION: u64 = 1;

/// [IMPL] (DECISIONS G1420) The Runtime Control methods that every bridge calls for its routes.
pub const ROUTE_METHODS: [&str; 3] = ["establish_route", "renew_route", "close_route"];

/// The file, or why it is refused.
pub fn read(bytes: &[u8]) -> Result<Bridge, String> {
    let v = cbor::decode(bytes, &DecodeOptions::STRICT)
        .map_err(|e| format!("not a bridge file: not Logos deterministic CBOR: {e}"))?;
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(format!("not a bridge file: its format is not {FORMAT:?}"));
    }
    match v.get("version").and_then(Value::as_u64) {
        Some(VERSION) => {}
        Some(n) => {
            return Err(format!(
                "bridge format version {n}: this renderer reads version {VERSION} only"
            ));
        }
        None => return Err("the bridge file has no format version".into()),
    }
    let bridge = typed::from_value::<Bridge>(&v, false).map_err(|e| {
        let at = match e {
            DecodeFailure::Mismatch(path) => path_text(&path),
            DecodeFailure::Malformed(_) => String::new(),
        };
        format!("bridge{at} is not as the bridge format's schema has it")
    })?;
    check(&bridge)?;
    Ok(bridge)
}

/// `.bindings[0].alias`.
fn path_text(path: &[Value]) -> String {
    let mut out = String::new();
    for x in path {
        let _ = match (x.as_str(), x.as_u64()) {
            (Some(key), _) => write!(out, ".{key}"),
            (_, Some(i)) => write!(out, "[{i}]"),
            _ => write!(out, ".?"),
        };
    }
    out
}

/// Whether `a` comes before `b` by their deterministic-CBOR bytes: a shorter text comes first.
fn before(a: &str, b: &str) -> bool {
    (a.len(), a) < (b.len(), b)
}

fn ascending(roots: &[[u8; 32]]) -> bool {
    roots.windows(2).all(|w| w[0] < w[1])
}

/// [IMPL] (DECISIONS G1420) The rules that `bridge.cddl` cannot express, as common's `checkBridge` has them.
fn check(b: &Bridge) -> Result<(), String> {
    let module = b.module.as_str();
    if !rules::module_name(module) || module.starts_with("logos_") {
        return Err(format!("the module name {} is not one", rules::shown(module)));
    }
    if b.bindings.is_empty() {
        return Err("the bridge has no binding".into());
    }
    let mut words: HashMap<String, &str> = HashMap::new();
    let mut contracts: HashMap<[u8; 32], &str> = HashMap::new();
    for (i, x) in b.bindings.iter().enumerate() {
        let alias = x.alias.as_str();
        if !rules::segment(alias) {
            return Err(format!(
                "the alias {} is not lowercase words joined by single underscores",
                rules::shown(alias)
            ));
        }
        if i > 0 && !before(b.bindings[i - 1].alias.as_str(), alias) {
            return Err("the bindings are not in the order of their aliases, each once".into());
        }
        if let Some(other) = words.insert(alias.replace('_', ""), alias) {
            return Err(format!("the aliases {other} and {alias} differ only in underscores"));
        }
        if let Some(other) = contracts.insert(x.contract.schema_root, alias) {
            return Err(format!("the bindings {other} and {alias} name one contract"));
        }
        if x.methods.is_empty() && x.events.is_empty() {
            return Err(format!("the binding {alias} has no method and no event"));
        }
        if !ascending(&x.methods) || !ascending(&x.events) {
            return Err(format!("a list of the binding {alias} is not strictly ascending"));
        }
    }
    for (i, m) in b.runtime_control.iter().enumerate() {
        let m = m.as_str();
        if ROUTE_METHODS.contains(&m) {
            return Err(format!(
                "the bridge itself calls {m} for its routes, so the app does not name it"
            ));
        }
        if !rules::segment(m) {
            return Err(format!("{} is not the bare name of a method", rules::shown(m)));
        }
        if i > 0 && !before(b.runtime_control[i - 1].as_str(), m) {
            return Err("the Runtime Control methods are not in order, each once".into());
        }
    }
    Ok(())
}

/// [DECISIONS G1420] The refusals of a file. Each case changes one thing in logos-sdk-common's own example and names the
/// words of the refusal, so that a rule which is gone shows as a file that reads.
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use logos_sdk::typed::{BoundedText, to_cbor};

    /// Common's example `app_bridge.bridge`, which the flake names in `LOGOS_SDK_BRIDGE`: `meter`, `probe`, `sensor`,
    /// `ledger` behind the facade and `far_beacon` by Open Admission.
    pub(crate) fn example() -> Option<Vec<u8>> {
        let Some(path) = std::env::var_os("LOGOS_SDK_BRIDGE") else {
            // The flake sets both: a run that reads the packaged descriptions reads this too.
            let packaged = std::env::var_os("LOGOS_SDK_DESCRIPTIONS");
            assert!(packaged.is_none(), "LOGOS_SDK_DESCRIPTIONS is set, LOGOS_SDK_BRIDGE not");
            return None;
        };
        Some(std::fs::read(path).unwrap())
    }

    fn text<const A: u64, const B: u64>(s: &str) -> BoundedText<A, B> {
        BoundedText::new(s).unwrap()
    }

    pub(crate) fn at<'a>(b: &'a mut Bridge, alias: &str) -> &'a mut Binding {
        b.bindings.iter_mut().find(|x| x.alias.as_str() == alias).unwrap()
    }

    #[track_caller]
    fn refused(what: &str, words: &str, bytes: &[u8]) {
        match read(bytes) {
            Ok(_) => panic!("{what}: not refused"),
            Err(e) => assert!(e.contains(words), "{what}: {e}\n    not with: {words}"),
        }
    }

    #[test]
    fn a_bridge_file_reads() {
        let Some(bytes) = example() else { return };
        let b = read(&bytes).unwrap();
        let aliases: Vec<&str> = b.bindings.iter().map(|x| x.alias.as_str()).collect();
        assert_eq!(b.module.as_str(), "app_bridge");
        assert_eq!(aliases, ["meter", "probe", "ledger", "sensor", "far_beacon"]);
        assert_eq!(b.bindings[2].reach, Reach::Facade);
        assert_eq!(b.bindings[4].reach, Reach::OpenAdmission);
        assert!(b.runtime_control.len() > 1, "the order of one method says nothing");
        assert_eq!(to_cbor(&b), bytes, "the whole file is read");
    }

    /// The file's own form: the format and the version by name, then the schema, with the place.
    #[test]
    fn what_is_no_bridge_file_is_refused() {
        let Some(bytes) = example() else { return };
        let v = cbor::decode(&bytes, &DecodeOptions::STRICT).unwrap();
        // One of the map's values replaced, or its key taken out.
        let with = |key: &str, value: Option<Value>| {
            let Value::Map(mut entries) = v.clone() else { panic!("no map") };
            let i = entries.iter().position(|(k, _)| k.as_str() == Some(key)).unwrap();
            match value {
                Some(x) => entries[i].1 = x,
                None => drop(entries.remove(i)),
            }
            cbor::encode(&Value::Map(entries)).unwrap()
        };
        refused("no file", "not a bridge file", &[]);
        refused("no CBOR map", "not a bridge file", &[0x01]);
        refused("a description", "not a bridge file", logos_sdk::COMMON_DESCRIPTION);
        refused("a file with a byte more", "not a bridge file", &[&bytes[..], &[0]].concat());
        for n in [0, 2, 1 << 32] {
            let words = format!("format version {n}: this renderer reads version 1 only");
            refused("another version", &words, &with("version", Some(Value::Uint(n))));
        }
        refused("no version", "no format version", &with("version", None));
        let schema = |place: &str| format!("bridge{place} is not as the bridge format's schema");
        refused("no module", &schema(""), &with("module", None));
        let one = Some(Value::Uint(1));
        refused("bindings that are none", &schema(".bindings"), &with("bindings", one));
        for n in [0, 65] {
            let name = Some(Value::text(&"a".repeat(n)));
            refused("a module name's length", &schema(".module"), &with("module", name));
        }
        let Some(Value::Array(mut bindings)) = v.get("bindings").cloned() else {
            panic!("no list")
        };
        if let Value::Map(entries) = &mut bindings[0] {
            let alias = entries.iter_mut().find(|(k, _)| k.as_str() == Some("alias")).unwrap();
            alias.1 = Value::text("");
        }
        let bindings = with("bindings", Some(Value::Array(bindings)));
        refused("an empty alias", &schema(".bindings[0].alias"), &bindings);
    }

    /// The rules that the schema cannot express.
    #[test]
    fn a_file_that_breaks_a_rule_is_refused() {
        let Some(bytes) = example() else { return };
        let whole = read(&bytes).unwrap();
        let rule = |what: &str, words: &str, change: &dyn Fn(&mut Bridge)| {
            let mut b = whole.clone();
            change(&mut b);
            refused(what, words, &to_cbor(&b));
        };
        for name in ["App", "logos_bridge", "a_call_b", "a_publish_b", "a-b"] {
            rule(name, "the module name", &|b| b.module = text(name));
        }
        rule("no binding", "has no binding", &|b| b.bindings.clear());
        for alias in ["Meter", "m eter", "meter_", "me__ter", "1meter"] {
            rule(alias, "is not lowercase words joined by single underscores", &|b| {
                b.bindings.truncate(1);
                b.bindings[0].alias = text(alias);
            });
        }
        let order = "not in the order of their aliases";
        rule("another order", order, &|b| b.bindings.swap(0, 1));
        rule("one alias twice", order, &|b| b.bindings[1].alias = b.bindings[0].alias.clone());
        rule("aliases that differ in underscores", "differ only in underscores", &|b| {
            b.bindings.truncate(2);
            b.bindings[0].alias = text("ab_c");
            b.bindings[1].alias = text("a_b_c");
        });
        rule("one contract twice", "name one contract", &|b| {
            b.bindings[1].contract = b.bindings[0].contract.clone();
        });
        rule("a binding with nothing", "has no method and no event", &|b| {
            b.bindings[0].methods.clear();
            b.bindings[0].events.clear();
        });
        let list = "is not strictly ascending";
        rule("a list in another order", list, &|b| at(b, "ledger").methods.reverse());
        rule("a method twice", list, &|b| {
            let m = at(b, "meter").methods[0];
            at(b, "meter").methods.push(m);
        });
        rule("an event twice", list, &|b| {
            let e = at(b, "meter").events[0];
            at(b, "meter").events.push(e);
        });
        for own in ROUTE_METHODS {
            rule(own, "the bridge itself calls", &|b| b.runtime_control = vec![text(own)]);
        }
        rule("a full Runtime Control name", "is not the bare name of a method", &|b| {
            b.runtime_control = vec![text("logos.runtime_control.list_modules")];
        });
        let order = "the Runtime Control methods are not in order";
        rule("Runtime Control methods in another order", order, &|b| b.runtime_control.reverse());
        rule("a Runtime Control method twice", order, &|b| {
            b.runtime_control = vec![text("list_modules"), text("list_modules")];
        });
    }
}
