//! `logos-sdk-gen`: the Rust SDK's renderer (stepSDK-plan §3.1, §3.2; G601–G603).
//!
//! It reads a binding description that `lcn-gen describe` wrote (format version 1) and writes,
//! for the description's header stem `<stem>`:
//! - `<stem>_types.rs`: the types, their codec and their schema statics, and the C mirror;
//! - `<stem>_probe.rs` and `<stem>_probe.c`: the two sides of the layout probe;
//! - for a module binding, `<stem>_module.rs`, its exported symbols, and `<stem>.exports` and
//!   `<stem>.map`, the export lists;
//! - for a module's or an interface's contract, `<stem>_client.rs`, its typed client. An interface has a
//!   client from its own description, never from a module's (DECISIONS G1416): where the description has
//!   no contract, the renderer says so and names the interfaces to describe.
//!
//! ```text
//! logos-sdk-gen render [--out DIR] [--sdk-path PATH] [--check] FILE.lcnbd
//! logos-sdk-gen bridge [--out DIR] [--sdk-path PATH] [--check] --bind:ALIAS=FILE.lcnbd... FILE.bridge
//! ```
//!
//! `bridge` writes a host app's bridge from its `.bridge` file (DECISIONS G1420) and the descriptions of its contracts
//! into DIR, a module directory: `mod.rs` and a `<stem>_types.rs` for each contract (`bridge_gen.rs`).
//!
//! `--sdk-path` is the path the output names the SDK by (default `::logos_sdk`), for a crate
//! that reaches it through a re-export. `--check` writes nothing: it renders and compares with
//! the files in DIR, and fails naming each one that differs, and a client that is no longer written.

#[rustfmt::skip]
#[path = "generated/lcn_NS_description_types.rs"]
mod format_types;
#[rustfmt::skip]
#[path = "generated/lcn_NS_bridge_types.rs"]
mod bridge_types;
mod bridge_gen;
mod bridge_read;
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

const USAGE: &str = "\
usage: logos-sdk-gen render [--out DIR] [--sdk-path PATH] [--async-api] [--check] FILE.lcnbd
       logos-sdk-gen bridge [--out DIR] [--sdk-path PATH] [--check] --bind:ALIAS=FILE.lcnbd... FILE.bridge";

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

/// The client that an earlier renderer wrote into `out`, when this one writes none: a file that is out
/// of date, and that the renderer leaves where it is.
fn old_client(out: &Path, d: &model::Description) -> Option<String> {
    let name = format!("{}_client.rs", d.c.stem);
    (client_gen::contract(d).is_none() && out.join(&name).exists()).then_some(name)
}

/// What to say of a client that is not written.
fn client_notes(out: &Path, d: &model::Description) -> Vec<String> {
    let mut notes: Vec<String> =
        client_gen::no_client(d).map(|why| format!("no client: {why}")).into_iter().collect();
    if let Some(name) = old_client(out, d) {
        let at = out.join(name);
        notes.push(format!("{} is out of date: nothing writes it any more", at.display()));
    }
    notes
}

fn run(args: &[String]) -> Result<(), String> {
    match args.split_first() {
        Some((first, rest)) if first == "render" => run_render(rest),
        Some((first, rest)) if first == "bridge" => run_bridge(rest),
        _ => Err(USAGE.into()),
    }
}

/// The names of the `rendered` files that are not in `out` byte for byte.
fn stale(out: &Path, rendered: &[(String, String)]) -> Vec<String> {
    let differs = |name: &str, text: &str| {
        std::fs::read(out.join(name)).ok().as_deref() != Some(text.as_bytes())
    };
    rendered.iter().filter(|(name, text)| differs(name, text)).map(|(n, _)| n.clone()).collect()
}

fn run_bridge(args: &[String]) -> Result<(), String> {
    let mut it = args.iter();
    let mut out = PathBuf::from(".");
    let mut settings = rust::Settings::default();
    let mut check = false;
    let mut input = None;
    let mut binds: Vec<(&str, &Path)> = Vec::new();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = PathBuf::from(it.next().ok_or(USAGE)?),
            "--sdk-path" => settings.sdk_path = it.next().ok_or(USAGE)?.clone(),
            "--check" => check = true,
            _ => match a.strip_prefix("--bind:").map(|b| b.split_once('=')) {
                Some(Some((alias, file))) => binds.push((alias, Path::new(file))),
                Some(None) => return Err(USAGE.into()),
                None if a.starts_with("--") || input.is_some() => return Err(USAGE.into()),
                None => input = Some(Path::new(a)),
            },
        }
    }
    let input = input.ok_or(USAGE)?;
    let at = |path: &Path, e: String| format!("{}: {e}", path.display());
    let bytes = |path: &Path| std::fs::read(path).map_err(|e| at(path, e.to_string()));
    let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let bridge = bridge_read::read(&bytes(input)?).map_err(|e| at(input, e))?;
    let given = binds
        .into_iter()
        .map(|(alias, path)| {
            let description = read::read(&bytes(path)?).map_err(|e| at(path, e))?;
            Ok(bridge_gen::Given { alias: alias.into(), file: name(path), description })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let rendered = refuse_panics(|| bridge_gen::render(&bridge, &name(input), &given, &settings))
        .map_err(|e| at(input, e))?;
    if check {
        let stale = stale(&out, &rendered);
        if !stale.is_empty() {
            return Err(format!("not current in {}: {}", out.display(), stale.join(", ")));
        }
        return Ok(());
    }
    std::fs::create_dir_all(&out).map_err(|e| at(&out, e.to_string()))?;
    rendered.iter().try_for_each(|(name, text)| write(&out.join(name), text))
}

fn run_render(args: &[String]) -> Result<(), String> {
    let mut it = args.iter();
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
        let mut stale = stale(&out, &rendered);
        stale.extend(old_client(&out, &d).map(|name| format!("{name} (no longer written)")));
        if !stale.is_empty() {
            return Err(format!("not current in {}: {}", out.display(), stale.join(", ")));
        }
        return Ok(());
    }
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (name, text) in rendered {
        write(&out.join(name), &text)?;
    }
    for note in client_notes(&out, &d) {
        eprintln!("logos-sdk-gen: {}: {note}", input.display());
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

    /// The packaged descriptions, by their file's stem; none outside the flake's checks.
    fn packaged() -> Vec<(String, model::Description)> {
        let Some(dir) = std::env::var_os("LOGOS_SDK_DESCRIPTIONS") else {
            return Vec::new();
        };
        let files = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path());
        files
            .filter(|p| p.extension().is_some_and(|x| x == "lcnbd"))
            .map(|p| {
                let name = p.file_stem().unwrap().to_str().unwrap().to_owned();
                (name, read::read_unpinned(&std::fs::read(&p).unwrap()).unwrap())
            })
            .collect()
    }

    fn client_of(d: &model::Description) -> Option<String> {
        let written = files(d, &rust::Settings::default()).unwrap();
        written.into_iter().find(|(name, _)| name.ends_with("_client.rs")).map(|(_, text)| text)
    }

    /// [SPEC RUNTIME l.873-880] [DECISIONS G1416] A client is for the primary contract of its
    /// description, a module's or an interface's. Of a module's declarations it has that contract's own
    /// and none of its interfaces', which it names. What has no contract has no client: a module with
    /// interfaces only, a supporting schema, the common schema.
    #[test]
    fn a_client_is_for_the_descriptions_own_contract() {
        let all = packaged();
        let (mut own, mut others) = (0, 0);
        let (mut modules, mut interfaces, mut none) = (0, 0, 0);
        for (file, d) in &all {
            let primary = d.documents.iter().position(|x| x.place == model::Place::Primary);
            let role = primary.map(|p| d.documents[p].role.as_str());
            let Some(text) = client_of(d) else {
                assert!(!matches!(role, Some("module" | "interface")), "{file}: no client");
                assert!(client_gen::no_client(d).is_some(), "{file}: no reason");
                none += 1;
                continue;
            };
            match role {
                Some("module") => modules += 1,
                Some("interface") => interfaces += 1,
                _ => panic!("{file}: a client of no contract"),
            }
            assert_eq!(client_gen::no_client(d), None, "{file}");
            let methods =
                d.surface.methods.iter().map(|m| (m.doc, format!("call to `{}`", m.bare)));
            let events = d.surface.events.iter().map(|x| (x.doc, format!("to event `{}`", x.id)));
            for (doc, says) in methods.chain(events) {
                let its = doc as usize == primary.unwrap();
                assert_eq!(text.contains(&says), its, "{file}: {says}");
                *(if its { &mut own } else { &mut others }) += 1;
            }
            for x in &d.documents {
                let line = format!("\n// Not here: the interface `{}`. ", x.namespace);
                assert_eq!(
                    text.contains(&line),
                    x.place == model::Place::Interface,
                    "{file}: {line}"
                );
            }
        }
        let counts = [own, others, modules, interfaces, none];
        assert!(all.is_empty() || counts.iter().all(|n| *n > 0), "{counts:?}");
    }

    /// The edges: a contract that declares nothing has a client, and each description without one says
    /// what it is and what to describe instead.
    #[test]
    fn what_has_no_client_says_why() {
        let all = packaged();
        if all.is_empty() {
            return;
        }
        let of = |file: &str| &all.iter().find(|(name, _)| name == file).expect(file).1;
        assert!(client_of(of("quiet_module")).is_some());
        let own = "rendered from the interface's own description: ";
        for (file, says) in [
            ("metrics_only_module", format!("{own}metrics_provider")),
            ("gauge_module", format!("{own}gauge")),
            ("idle_module", "the module has no contract of its own, so it has no client".into()),
            ("demo", "demo is a supporting schema and no contract, so it has no client".into()),
            ("logos", "the common schema is no contract, so it has no client".into()),
        ] {
            let why = client_gen::no_client(of(file)).expect(file);
            assert!(why.ends_with(&says), "{file}: {why}");
            assert_eq!(client_of(of(file)), None, "{file}");
        }
    }

    /// A client that an earlier renderer wrote and this one does not: `render` says so and leaves it,
    /// and `--check` names it.
    #[test]
    fn an_old_client_is_named_and_kept() {
        let Some(from) = std::env::var_os("LOGOS_SDK_DESCRIPTIONS") else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("logos-sdk-gen-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let input = Path::new(&from).join("gauge_module.lcnbd");
        let args = |check: bool| {
            let mut a = vec!["render".into(), "--out".into(), dir.to_str().unwrap().to_owned()];
            a.extend(check.then(|| "--check".to_owned()));
            a.push(input.to_str().unwrap().into());
            a
        };
        let d = read::read(&std::fs::read(&input).unwrap()).unwrap();
        run(&args(false)).unwrap();
        run(&args(true)).unwrap();
        assert_eq!(client_notes(&dir, &d).len(), 1);
        let old = dir.join("gauge_module_client.rs");
        std::fs::write(&old, "old").unwrap();
        run(&args(false)).unwrap();
        let notes = client_notes(&dir, &d);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes[1].contains("gauge_module_client.rs is out of date"), "{notes:?}");
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
        let e = run(&args(true)).unwrap_err();
        assert!(e.ends_with(": gauge_module_client.rs (no longer written)"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
