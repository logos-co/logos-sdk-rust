//! `logos-sdk-gen`: the Rust SDK's renderer (stepSDK-plan §3.1, §3.2; G601–G603).
//!
//! It reads a binding description that `lcn-gen describe` wrote (format version 1) and writes,
//! for the description's header stem `<stem>`:
//! - `<stem>_types.rs`: the types, their codec and their schema statics, and the C mirror;
//! - `<stem>_probe.rs` and `<stem>_probe.c`: the two sides of the layout probe;
//! - for a module binding, `<stem>_module.rs`, its exported symbols, and `<stem>.exports` and
//!   `<stem>.map`, the export lists.
//!
//! ```text
//! logos-sdk-gen render [--out DIR] [--sdk-path PATH] [--check] FILE.lcnbd
//! ```
//!
//! `--sdk-path` is the path the output names the SDK by (default `::logos_sdk`), for a crate
//! that reaches it through a re-export. `--check` writes nothing: it renders and compares with
//! the files in DIR, and fails naming each one that differs.

#[rustfmt::skip]
#[path = "generated/lcn_NS_description_types.rs"]
mod format_types;
mod client_gen;
mod model;
mod names;
mod provider_gen;
mod read;
mod reader;
mod rules;
mod rust;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;

const USAGE: &str =
    "usage: logos-sdk-gen render [--out DIR] [--sdk-path PATH] [--async-api] [--check] FILE.lcnbd";

/// The export lists of a binding: the kit's two formats (G341), symbols in the description's
/// order.
fn export_lists(stem: &str, b: &model::Binding, async_api: bool) -> (String, String) {
    let mut exports = format!("# {stem}.exports: rendered by logos-sdk-gen. Do not edit.\n");
    let mut map =
        format!("/* {stem}.map: rendered by logos-sdk-gen. Do not edit. */\n{{\n  global:\n");
    for s in &b.exports {
        exports.push_str(&format!("_{}\n", s.name));
        map.push_str(&format!("    {};\n", s.name));
    }
    if async_api {
        if let Some(sym) = &b.async_api {
            exports.push_str(&format!("_{sym}\n"));
            map.push_str(&format!("    {sym};\n"));
        }
    }
    map.push_str("  local: *;\n};\n");
    (exports, map)
}

/// Every file a description renders to, by name.
fn files(
    d: &model::Description,
    settings: &rust::Settings,
) -> Result<Vec<(String, String)>, String> {
    let stem = &d.c.stem;
    let r = rust::render(d, settings)?;
    let mut out = vec![
        (format!("{stem}_types.rs"), r.types),
        (format!("{stem}_probe.rs"), r.probe_rs),
        (format!("{stem}_probe.c"), r.probe_c),
    ];
    if let Some(module) = r.module {
        out.push((format!("{stem}_module.rs"), module));
    }
    if let Some(provider) = r.provider {
        out.push((format!("{stem}_provider.rs"), provider));
    }
    if let Some(client) = r.client {
        out.push((format!("{stem}_client.rs"), client));
    }
    if let Some(b) = &d.binding {
        let (exports, map) = export_lists(stem, b, settings.async_api);
        out.push((format!("{stem}.exports"), exports));
        out.push((format!("{stem}.map"), map));
    }
    Ok(out)
}

fn run(args: &[String]) -> Result<(), String> {
    let mut it = args.iter();
    if it.next().map(String::as_str) != Some("render") {
        return Err(USAGE.into());
    }
    let mut out = PathBuf::from(".");
    let mut settings = rust::Settings::default();
    let mut check = false;
    let mut input = None;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = PathBuf::from(it.next().ok_or(USAGE)?),
            "--sdk-path" => settings.sdk_path = it.next().ok_or(USAGE)?.clone(),
            "--async-api" => settings.async_api = true,
            "--check" => check = true,
            _ if a.starts_with("--") || input.is_some() => return Err(USAGE.into()),
            _ => input = Some(PathBuf::from(a)),
        }
    }
    let input = input.ok_or(USAGE)?;
    let bytes = std::fs::read(&input).map_err(|e| format!("{}: {e}", input.display()))?;
    let d = read::read(&bytes).map_err(|e| format!("{}: {e}", input.display()))?;
    let rendered =
        refuse_panics(|| files(&d, &settings)).map_err(|e| format!("{}: {e}", input.display()))?;
    if check {
        let stale: Vec<String> = rendered
            .iter()
            .filter(|(name, text)| {
                std::fs::read(out.join(name)).ok().as_deref() != Some(text.as_bytes())
            })
            .map(|(name, _)| name.clone())
            .collect();
        if !stale.is_empty() {
            return Err(format!("not current in {}: {}", out.display(), stale.join(", ")));
        }
        return Ok(());
    }
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (name, text) in rendered {
        write(&out.join(name), &text)?;
    }
    Ok(())
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Where the renderer stopped, as the panic hook saw it.
static STOPPED: Mutex<Option<String>> = Mutex::new(None);

fn payload_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_default()
}

/// [IMPL] A428-SR-13: the renderer's tables refer to one another by the description's numbers (a
/// request member's parameter, a node's document, a definition). The reader checks the text
/// (G1072) and the format's schema, not that these agree. A description whose numbers do not
/// agree stops the renderer at one of its lookups; `f` stopping that way is a refusal, not a
/// crash. Nothing is written, for the files are written only once all are rendered. A fault of
/// the renderer's own stops it the same way, so the refusal names both causes.
fn refuse_panics<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| {
        let at = STOPPED.lock().unwrap_or_else(|e| e.into_inner()).take();
        let what = at.unwrap_or_else(|| payload_text(&*p));
        Err(format!(
            "the renderer stopped ({what}): the description's numbers do not agree, or the \
             renderer has a fault"
        ))
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Rust's own report, its backtrace included, when RUST_BACKTRACE asks for one.
    let report = std::env::var_os("RUST_BACKTRACE").is_some_and(|v| v != "0");
    let rust_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if report {
            rust_hook(info);
        }
        let at = info.location().map(|l| format!(" at {}:{}", l.file(), l.line()));
        let what = format!("{}{}", payload_text(info.payload()), at.unwrap_or_default());
        *STOPPED.lock().unwrap_or_else(|e| e.into_inner()) = Some(what);
    }));
    match refuse_panics(|| run(&args)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("logos-sdk-gen: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A428-SR-13: a lookup that misses is a refusal; an answer passes through.
    #[test]
    fn a_stopped_renderer_refuses() {
        let tables: Vec<u32> = vec![1, 2];
        let missing = std::hint::black_box(7);
        let e = refuse_panics(|| Ok(tables[missing])).unwrap_err();
        assert!(e.starts_with("the renderer stopped (index out of bounds"), "{e}");
        assert_eq!(refuse_panics(|| Ok(tables[1])), Ok(2));
        assert_eq!(refuse_panics::<()>(|| Err("refused".into())), Err("refused".into()));
    }

    /// A428-SR-13, the scan's case: a typed call's request member has no parameter. Each packaged
    /// description with request members is refused with them taken away, and renders with them.
    #[test]
    fn a_request_member_without_a_parameter_is_refused() {
        let Some(dir) = std::env::var_os("LOGOS_SDK_DESCRIPTIONS") else {
            return;
        };
        let mut cases = 0;
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_none_or(|x| x != "lcnbd") {
                continue;
            }
            let d = read::read_unpinned(&std::fs::read(&p).unwrap()).unwrap();
            let settings = rust::Settings::default();
            let members = |m: &model::CMethod| m.params.iter().any(|x| x.role == "request-member");
            if d.binding.as_ref().is_none_or(|b| !b.provider) || !d.c.methods.iter().any(members) {
                continue;
            }
            assert!(refuse_panics(|| files(&d, &settings)).is_ok(), "{}", p.display());
            let mut bad = d.clone();
            for m in &mut bad.c.methods {
                m.params.retain(|x| x.role != "request-member");
            }
            let e = refuse_panics(|| files(&bad, &settings)).unwrap_err();
            assert!(e.starts_with("the renderer stopped"), "{e}");
            cases += 1;
        }
        assert!(cases > 0, "no description with request members in {dir:?}");
    }
}
