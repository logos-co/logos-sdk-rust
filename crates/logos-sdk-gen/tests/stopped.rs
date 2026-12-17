//! The renderer as a command (A428-SR-13): a description that stops it is refused in one line,
//! nothing is written, and Rust's own report comes first only when `RUST_BACKTRACE` asks for it.

use logos_sdk::cbor::{self, DecodeOptions, Value};
use std::path::Path;
use std::process::Command;

fn field_mut<'a>(v: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    match v {
        Value::Map(entries) => {
            entries.iter_mut().find(|(k, _)| k.as_str() == Some(key)).map(|(_, x)| x)
        }
        _ => None,
    }
}

/// A packaged provider description whose typed calls have request members, with those members'
/// parameters taken away: the reader passes it, and the renderer stops at the lookup.
fn stopping_description(dir: &Path) -> Option<Vec<u8>> {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_none_or(|x| x != "lcnbd") {
            continue;
        }
        let mut v = cbor::decode(&std::fs::read(&p).unwrap(), &DecodeOptions::STRICT).unwrap();
        let provider = v.get("binding").and_then(|b| b.get("provider")).and_then(Value::as_bool);
        if provider != Some(true) {
            continue;
        }
        let mut removed = false;
        if let Some(Value::Array(methods)) =
            field_mut(&mut v, "c").and_then(|c| field_mut(c, "methods"))
        {
            for m in methods {
                if let Some(Value::Array(params)) = field_mut(m, "params") {
                    let n = params.len();
                    params.retain(|x| {
                        x.get("role").and_then(Value::as_str) != Some("request-member")
                    });
                    removed |= params.len() != n;
                }
            }
        }
        if removed {
            return Some(cbor::encode(&v).unwrap());
        }
    }
    None
}

/// Whether `render` succeeded, and what it wrote to stderr.
fn render(file: &Path, out: &Path, backtrace: Option<&str>) -> (bool, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_logos-sdk-gen"));
    c.arg("render").arg("--out").arg(out).arg(file);
    match backtrace {
        Some(v) => c.env("RUST_BACKTRACE", v),
        None => c.env_remove("RUST_BACKTRACE"),
    };
    let o = c.output().unwrap();
    (o.status.success(), String::from_utf8(o.stderr).unwrap())
}

/// Read from the packaged descriptions in `LOGOS_SDK_DESCRIPTIONS` (the flake sets it).
#[test]
fn a_stopped_renderer_refuses_in_one_line() {
    let Some(dir) = std::env::var_os("LOGOS_SDK_DESCRIPTIONS") else {
        return;
    };
    let bytes = stopping_description(Path::new(&dir))
        .unwrap_or_else(|| panic!("no provider description with request members in {dir:?}"));
    let tmp = std::env::temp_dir().join(format!("logos-sdk-gen-stopped-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let file = tmp.join("stopping.lcnbd");
    std::fs::write(&file, bytes).unwrap();
    let out = tmp.join("out");
    let refusal = format!("logos-sdk-gen: {}: the renderer stopped (", file.display());
    let cause = "): the description's numbers do not agree, or the renderer has a fault";
    for backtrace in [None, Some("0"), Some("1")] {
        let (ok, err) = render(&file, &out, backtrace);
        assert!(!ok, "{err}");
        let (report, line) = err.trim_end().rsplit_once('\n').unwrap_or(("", err.trim_end()));
        assert!(line.starts_with(&refusal) && line.ends_with(cause), "{err}");
        assert!(line.contains(" at "), "the place: {err}");
        if backtrace == Some("1") {
            assert!(report.contains("panicked at"), "Rust's report: {err}");
        } else {
            assert!(report.is_empty(), "one line: {err}");
        }
        assert!(!out.exists(), "nothing is written");
    }
    std::fs::remove_dir_all(&tmp).unwrap();
}
