//! A host app's bridge in Rust (`logos-sdk-gen bridge`), from its `.bridge` file ([`bridge_read`](crate::bridge_read);
//! DECISIONS G1420, G1421) and the descriptions of the contracts that it names.
//!
//! What is the same for every app is `logos_sdk::host`. Written here is what differs, one directory for a bridge:
//! - `mod.rs`: the bridge's type, one type for each binding with the methods and the events that the file lists, the
//!   Runtime Control methods that the app calls, and the symbol table of the bridge's module;
//! - `<stem>_types.rs` for each contract, as `render` writes it.
//!
//! A route request names exactly the file's lists, since the rules made from the same file allow exactly those: a Runtime
//! refuses a route that asks for one method more. The descriptions can be other files than the ones that
//! `lcn-common bridge` read, so each is held against the `.bridge` file here.

use crate::bridge_read::{Binding, Bridge, Reach};
use crate::client_gen::{EventFacts, Facts, MethodFacts, byte_string, root_bytes};
use crate::model::Description;
use crate::names::{camel, ident, lit, method_ident};
use crate::rules::shown;
use crate::rust::{self, ALLOWS, Settings};
use std::collections::HashMap;
use std::fmt::Write as _;

type R<T> = Result<T, String>;

/// Runtime Control's description, as logos-sdk-common has it; a check compares the two.
pub const RUNTIME_CONTROL: &[u8] = include_bytes!("generated/logos_runtime_control.lcnbd");

/// [IMPL] The names that the bridge's type has for itself: such an alias takes a trailing `_`.
const BRIDGE_OWN: &[&str] = &["builder", "clone", "runtime_control", "wait_ready", "wake"];
/// [IMPL] The same for a binding's type and its contract's methods.
const BOUND_OWN: &[&str] = &["clone"];

/// A binding's description, as the command line gives it.
#[derive(Clone, Debug)]
pub struct Given {
    pub alias: String,
    /// The file's name, for a refusal.
    pub file: String,
    pub description: Description,
}

struct Bound<'a> {
    binding: &'a Binding,
    facts: Facts,
    stem: &'a str,
    types: String,
}

impl Bound<'_> {
    fn local(&self) -> bool {
        self.binding.reach == Reach::Local
    }

    /// The accessor's name and the type's.
    fn names(&self) -> (String, String) {
        let alias = self.binding.alias.as_str();
        (method_ident(alias, BRIDGE_OWN), camel(alias))
    }

    fn methods(&self, listed: bool) -> impl Iterator<Item = &MethodFacts> {
        let its = move |m: &&MethodFacts| self.binding.methods.contains(&m.root) == listed;
        self.facts.methods.iter().filter(its)
    }

    fn events(&self, listed: bool) -> impl Iterator<Item = &EventFacts> {
        let its = move |e: &&EventFacts| self.binding.events.contains(&e.root) == listed;
        self.facts.events.iter().filter(its)
    }

    /// The names of its functions, each with what it is in the contract.
    fn functions(&self) -> impl Iterator<Item = (String, String)> {
        let method =
            |m: &MethodFacts| (method_ident(&m.bare, BOUND_OWN), format!("the method {}", m.bare));
        let event = |e: &EventFacts| (event_ident(e), format!("the event {}", e.bare()));
        self.methods(true).map(method).chain(self.events(true).map(event))
    }
}

fn event_ident(e: &EventFacts) -> String {
    ident(&format!("subscribe_{}", e.bare()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// [SPEC INTERFACE §2.1] The `<module-C>` component of a module's symbols: an underscore before another one, or at the
/// end, is `_U`.
fn module_c(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name.chars().peekable();
    while let Some(c) = rest.next() {
        out.push(c);
        if c == '_' && rest.peek().is_none_or(|next| *next == '_') {
            out.push('U');
        }
    }
    out
}

/// Binds each of the file's bindings to its description, or says why not.
fn bind<'a>(
    b: &'a Bridge,
    source: &str,
    given: &'a [Given],
    settings: &Settings,
) -> R<Vec<Bound<'a>>> {
    for (i, g) in given.iter().enumerate() {
        if !b.bindings.iter().any(|x| x.alias.as_str() == g.alias) {
            return Err(format!("no binding of {source} has the alias {}", shown(&g.alias)));
        }
        if given[..i].iter().any(|other| other.alias == g.alias) {
            return Err(format!("--bind:{} is given twice", g.alias));
        }
    }
    let mut out: Vec<Bound<'a>> = Vec::new();
    let mut stems: HashMap<&str, &str> = HashMap::new();
    for x in &b.bindings {
        let alias = x.alias.as_str();
        let Some(g) = given.iter().find(|g| g.alias == alias) else {
            return Err(format!(
                "the binding {alias}: no description; give --bind:{alias}=DESCRIPTION.lcnbd"
            ));
        };
        let refuse = |why: String| Err(format!("the binding {alias}: {why}"));
        // [IMPL] A route there needs a connection of its own first.
        if x.reach == Reach::OpenAdmission {
            return refuse("the reach open-admission is not there yet in Rust".into());
        }
        let stem = g.description.c.stem.as_str();
        if stem == b.module.as_str() {
            return refuse(format!("{} has the name of the bridge's own module, {stem}", g.file));
        }
        let rendered = rust::render(&g.description, settings)?;
        let Some(facts) = rendered.facts else {
            let why = crate::client_gen::no_client(&g.description).unwrap_or_default();
            return refuse(format!("{}: {why}", g.file));
        };
        let contract = x.contract.schema_root;
        if facts.contract != contract {
            return refuse(format!(
                "{} describes another contract ({}) than {source} was made from ({}); make both from one description",
                g.file,
                hex(&facts.contract),
                hex(&contract)
            ));
        }
        let methods: Vec<[u8; 32]> = facts.methods.iter().map(|m| m.root).collect();
        let events: Vec<[u8; 32]> = facts.events.iter().map(|e| e.root).collect();
        for (roots, has, kind) in
            [(&x.methods, &methods, "a method"), (&x.events, &events, "an event")]
        {
            if let Some(root) = roots.iter().find(|root| !has.contains(root)) {
                return refuse(format!(
                    "{source} names {kind} ({}) that its contract does not have",
                    hex(root)
                ));
            }
        }
        let bound = Bound { binding: x, facts, stem, types: rendered.types };
        // [DECISIONS G1421] A route to another Runtime carries no marked payload.
        if let Some(m) = bound.methods(true).find(|m| m.marked() && !bound.local()) {
            return refuse(format!(
                "the method {} has a marked payload, which may not leave this Runtime",
                m.bare
            ));
        }
        // [IMPL] The compiler would refuse it too, but in code that nobody wrote.
        let mut functions = HashMap::new();
        for (name, what) in bound.functions() {
            if let Some(other) = functions.insert(name.clone(), what.clone()) {
                return refuse(format!(
                    "{other} and {what} would both be the function {name}; {source} can name only one of them"
                ));
            }
        }
        if let Some(other) = stems.insert(stem, alias) {
            return Err(format!(
                "the bindings {other} and {alias} have types of one name, {stem}_types, for two contracts"
            ));
        }
        out.push(bound);
    }
    Ok(out)
}

/// The Runtime Control methods that the file names.
fn runtime_control(b: &Bridge) -> R<Vec<MethodFacts>> {
    if b.runtime_control.is_empty() {
        return Ok(Vec::new());
    }
    let d = crate::read::read(RUNTIME_CONTROL)
        .map_err(|e| format!("Runtime Control's description: {e}"))?;
    let facts = rust::render(&d, &Settings::default())?.facts;
    let known = facts.ok_or("Runtime Control's description has no contract")?.methods;
    b.runtime_control
        .iter()
        .map(|m| {
            let m = m.as_str();
            let found = known.iter().find(|k| k.bare == m).cloned();
            found.ok_or_else(|| format!("Runtime Control has no method {}", shown(m)))
        })
        .collect()
}

/// No two types of `mod.rs` have one name.
fn check_types(b: &Bridge, bound: &[Bound<'_>]) -> R<()> {
    let own = camel(b.module.as_str());
    let other = bound.iter().find(|x| x.names().1 == own).map(|x| x.binding.alias.as_str());
    if let Some(alias) = other {
        return Err(format!(
            "the module {} and the binding {alias} are both the type {own}: name one of them otherwise",
            b.module
        ));
    }
    if b.runtime_control.is_empty() {
        return Ok(());
    }
    let what = if own == "RuntimeControl" {
        format!("the module cannot be called {}", b.module)
    } else if let Some(x) = bound.iter().find(|x| x.names().1 == "RuntimeControl") {
        format!("a binding cannot be called {}", x.binding.alias)
    } else {
        return Ok(());
    };
    Err(format!("{what}: the bridge has the type RuntimeControl of its own"))
}

fn names<'a>(all: impl Iterator<Item = &'a str>) -> String {
    let all: Vec<String> = all.map(|n| format!("`{n}`")).collect();
    if all.is_empty() { "none".into() } else { all.join(", ") }
}

/// Lines of documentation, each at most 110 columns.
fn docs(o: &mut String, indent: &str, text: &str) {
    let mut line = String::new();
    for word in text.split(' ') {
        if !line.is_empty() && line.len() + word.len() > 105 {
            let _ = writeln!(o, "{}", format!("{indent}/// {line}").trim_end());
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    let _ = writeln!(o, "{}", format!("{indent}/// {line}").trim_end());
}

/// A method that makes a call: `on` takes it, and the types' paths begin with `types`.
fn call(o: &mut String, m: &MethodFacts, types: &str) {
    let (request, response) =
        (format!("{types}::{}", m.request), format!("{types}::{}", m.response));
    let (takes, body) = if m.sensitive_request {
        (format!("&sdk__::wipe::Sensitive<{request}>"), "request.expose()")
    } else {
        (format!("&{request}"), "request")
    };
    let (gives, call) = if m.sensitive_response {
        (format!("sdk__::wipe::Sensitive<{response}>"), "call_sensitive")
    } else {
        (response.clone(), "call")
    };
    let _ = writeln!(
        o,
        "\n    /// `{}`. Nothing is sent before the [`Call`](sdk__::host::Call) is awaited, waited for or started.\n    \
         pub fn {}(&self, request: {takes}) -> sdk__::host::Call<{gives}> {{\n        \
         self.0.{call}::<{request}, {response}>({}, {body}, {})\n    }}",
        m.name,
        method_ident(&m.bare, BOUND_OWN),
        lit(&m.bare),
        m.sensitive_request
    );
}

fn bound_type(o: &mut String, x: &Bound<'_>, source: &str) {
    let (_, name) = x.names();
    let types = format!("self::{}_types", x.stem);
    let place = if x.local() { "in this Runtime" } else { "on another Runtime behind the facade" };
    docs(
        o,
        "",
        &format!(
            "The binding `{}`: the contract of `{}`, {place}. It stays usable: each use finds the present run of the bridge's module.",
            x.binding.alias, x.stem
        ),
    );
    let (away, others): (Vec<_>, Vec<_>) = x.methods(false).partition(|m| m.marked() && !x.local());
    let others = others.iter().map(|m| m.bare.as_str());
    let missing: Vec<&str> = others.chain(x.events(false).map(|e| e.id.as_str())).collect();
    if !missing.is_empty() {
        let text = names(missing.into_iter());
        docs(o, "", "");
        docs(o, "", &format!("Not here, since {source} leaves them out: {text}."));
    }
    if !away.is_empty() {
        let text = names(away.iter().map(|m| m.bare.as_str()));
        docs(o, "", "");
        docs(
            o,
            "",
            &format!("Not here, since their marked payloads may not leave this Runtime: {text}."),
        );
    }
    let _ = write!(
        o,
        "#[derive(Clone, Debug)]\npub struct {name}(sdk__::host::Bound);\n\n\
         #[rustfmt::skip]\nimpl {name} {{"
    );
    let mut body = String::new();
    for m in x.methods(true) {
        call(&mut body, m, &types);
    }
    for e in x.events(true) {
        let _ = writeln!(
            body,
            "\n    /// The event `{}`. It returns at once: `on_end` tells a refusal as well as a later end.\n    \
             pub fn {}(&self, on_event: impl ::core::ops::FnMut({types}::{}) + ::core::marker::Send + 'static, on_end: impl ::core::ops::FnOnce(sdk__::failure::ErrorCode) + ::core::marker::Send + 'static) -> sdk__::host::Subscription {{\n        \
             self.0.subscribe(on_event, on_end)\n    }}",
            e.id,
            event_ident(e),
            e.payload
        );
    }
    let _ =
        write!(o, "{}}}\n\n", body.replacen("\n\n", "\n", usize::from(body.starts_with("\n\n"))));
}

fn spec(x: &Bound<'_>) -> String {
    let roots = |roots: &[[u8; 32]]| {
        let each: Vec<String> = roots.iter().map(root_bytes).collect();
        format!("&[{}]", each.join(", "))
    };
    format!(
        "    sdk__::host::BindingSpec {{\n        \
         alias: {},\n        \
         contract: {},\n        \
         schema: {},\n        \
         methods: {},\n        \
         events: {},\n        \
         facade: {},\n    }},\n",
        lit(x.binding.alias.as_str()),
        root_bytes(&x.binding.contract.schema_root),
        byte_string(&x.facts.schema_response),
        roots(&x.binding.methods),
        roots(&x.binding.events),
        !x.local()
    )
}

/// The files of a bridge, by name. `source` is the `.bridge` file's name.
pub fn render(
    b: &Bridge,
    source: &str,
    given: &[Given],
    settings: &Settings,
) -> R<Vec<(String, String)>> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._+-".contains(c);
    if source.is_empty() || !source.chars().all(plain) {
        return Err("the bridge file's name is written into the rendered files' comments, so it \
                    holds only [A-Za-z0-9._+-]"
            .into());
    }
    let bound = bind(b, source, given, settings)?;
    let calls = runtime_control(b)?;
    check_types(b, &bound)?;
    let module = b.module.as_str();
    let own = camel(module);

    let mut o = String::new();
    let _ = writeln!(
        o,
        "// The host app's bridge `{module}`, rendered by logos-sdk-gen from {source} (bridge format version 1).\n\
         // Do not edit.\n{ALLOWS}\n"
    );
    let mut stems: Vec<&str> = bound.iter().map(|x| x.stem).collect();
    stems.sort_unstable();
    for stem in stems {
        let _ = writeln!(o, "#[rustfmt::skip]\npub mod {stem}_types;");
    }
    let _ = writeln!(o, "\nuse {} as sdk__;\n", settings.sdk_path);

    docs(
        &mut o,
        "",
        &format!(
            "The app's bridge `{module}`: the small module through which the app calls other modules. Make one before the \
             Runtime starts, and give it to the Runtime, which keeps it until its shutdown is over. A clone is the same \
             bridge, and any thread may use it ([`logos_sdk::host`](sdk__::host))."
        ),
    );
    let _ = write!(
        o,
        "#[derive(Clone, Debug)]\npub struct {own}(sdk__::host::Bridge);\n\n\
         #[rustfmt::skip]\nimpl {own} {{\n    \
         /// What the bridge is made with. `NOT_READY` from its `build` while the process has this bridge already.\n    \
         pub fn builder() -> sdk__::host::Builder<Self> {{ sdk__::host::Builder::new() }}\n\n    \
         /// Waits until the module runs and every binding can be used ([`Bridge::wait_ready`](sdk__::host::Bridge::wait_ready)).\n    \
         pub fn wait_ready(&self, timeout: ::core::time::Duration) -> ::core::result::Result<(), sdk__::failure::Failure> {{ self.0.wait_ready(timeout) }}\n\n    \
         /// Looks at every binding now: the app came to the front, or the network changed. It waits for nothing.\n    \
         pub fn wake(&self) {{ self.0.wake(); }}\n"
    );
    for (i, x) in bound.iter().enumerate() {
        let (accessor, name) = x.names();
        let methods = names(x.methods(true).map(|m| m.bare.as_str()));
        let events = names(x.events(true).map(|e| e.id.as_str()));
        let _ = writeln!(o);
        docs(
            &mut o,
            "    ",
            &format!("`{}`. Methods: {methods}. Events: {events}.", x.binding.alias),
        );
        let _ =
            writeln!(o, "    pub fn {accessor}(&self) -> {name} {{ {name}(self.0.bound({i})) }}");
    }
    if !calls.is_empty() {
        let _ = writeln!(
            o,
            "\n    /// The Runtime's own methods that the app calls: {}.\n    \
             pub fn runtime_control(&self) -> RuntimeControl {{ RuntimeControl(self.0.runtime_control()) }}",
            names(calls.iter().map(|m| m.bare.as_str()))
        );
    }
    o.push_str("}\n\n");
    for x in &bound {
        bound_type(&mut o, x, source);
    }
    if !calls.is_empty() {
        let mut body = String::new();
        for m in &calls {
            call(&mut body, m, "sdk__::runtime_control");
        }
        let _ = write!(
            o,
            "/// The Runtime Control methods that {source} names.\n\
             #[derive(Clone, Debug)]\npub struct RuntimeControl(sdk__::host::BoundControl);\n\n\
             #[rustfmt::skip]\nimpl RuntimeControl {{{body}}}\n\n"
        );
    }

    let c = module_c(module);
    let symbols = ["name", "init", "destroy"].map(|s| format!("logos_{c}_MODULE_{s}"));
    let entries: String = symbols
        .iter()
        .map(|s| {
            format!(
                "    unsafe {{ sdk__::host::NativeSymbol::new(c\"{s}\", {s} as *const ()) }},\n"
            )
        })
        .collect();
    let exports: Vec<String> = ["name", "init", "destroy"]
        .iter()
        .zip(&symbols)
        .map(|(k, s)| format!("({k:?}, {s:?})"))
        .collect();
    let _ = write!(
        o,
        "#[rustfmt::skip]\nstatic BINDINGS: &[sdk__::host::BindingSpec] = &[\n{}];\n\n\
         #[rustfmt::skip]\nstatic MODULE: sdk__::module::Binding = sdk__::module::Binding {{ module: c{}, exports: &[{}], call_surface: ::core::option::Option::None, accepts_admission_reference: false, methods: &[] }};\n\n\
         static SLOT: sdk__::host::Slot = sdk__::host::Slot::new();\n\n\
         // [SPEC INTERFACE §2.6] The symbols of the bridge's module, which the Runtime gets by their addresses: no library\n\
         // exports them, and two bridges in one app do not meet.\n\
         type Hooks__ = sdk__::host::Hooks<{own}>;\n\n\
         #[rustfmt::skip]\nextern \"C\" fn {name}() -> *const ::core::ffi::c_char {{ MODULE.module.as_ptr() }}\n\n\
         #[rustfmt::skip]\nunsafe extern \"C\" fn {init}(input: *const sdk__::abi::c::logos_module_init_input_t, out_context: *mut *mut sdk__::abi::c::logos_module_context_t) -> sdk__::abi::c::logos_result_t {{\n    \
         // SAFETY: the Runtime's arguments, passed on unchanged.\n    \
         unsafe {{ <Hooks__ as sdk__::module::Hooks>::init(&MODULE, input, out_context) }}\n}}\n\n\
         #[rustfmt::skip]\nunsafe extern \"C\" fn {destroy}(module: *mut sdk__::abi::c::logos_module_context_t) {{\n    \
         // SAFETY: the Runtime's argument, passed on unchanged.\n    \
         unsafe {{ <Hooks__ as sdk__::module::Hooks>::destroy(&MODULE, module) }}\n}}\n\n\
         // SAFETY: the three functions above, which have their symbols' signatures.\n\
         static SYMBOLS: [sdk__::host::NativeSymbol; 3] = [\n{entries}];\n\n\
         static TABLE: sdk__::host::NativeBinding = sdk__::host::NativeBinding::new(c{}, &SYMBOLS);\n\n\
         #[rustfmt::skip]\nimpl sdk__::host::HostBridge for {own} {{\n    \
         fn bindings() -> &'static [sdk__::host::BindingSpec] {{ BINDINGS }}\n    \
         fn slot() -> &'static sdk__::host::Slot {{ &SLOT }}\n    \
         fn native() -> &'static sdk__::host::NativeBinding {{ &TABLE }}\n    \
         fn of(bridge: sdk__::host::Bridge) -> Self {{ {own}(bridge) }}\n    \
         fn bridge(&self) -> &sdk__::host::Bridge {{ &self.0 }}\n}}\n",
        bound.iter().map(spec).collect::<String>(),
        lit(module),
        exports.join(", "),
        lit(module),
        name = symbols[0],
        init = symbols[1],
        destroy = symbols[2],
    );

    let mut files = vec![("mod.rs".to_owned(), o)];
    files.extend(bound.into_iter().map(|x| (format!("{}_types.rs", x.stem), x.types)));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge_read::{self, tests as read_tests, tests::at};
    use crate::client_gen;
    use crate::read;
    use logos_sdk::typed::BoundedText;

    /// The packaged description `name`.
    fn describe(alias: &str, name: &str) -> Given {
        let dir = std::env::var_os("LOGOS_SDK_DESCRIPTIONS").expect("the packaged descriptions");
        let file = format!("{name}.lcnbd");
        let bytes = std::fs::read(std::path::Path::new(&dir).join(&file)).unwrap();
        Given { alias: alias.into(), file, description: read::read(&bytes).unwrap() }
    }

    /// Common's example, and the descriptions of the four bindings that this renderer takes.
    fn example() -> Option<(Bridge, Vec<Given>)> {
        let whole = bridge_read::read(&read_tests::example()?).unwrap();
        let given = [
            ("meter", "meter_module"),
            ("probe", "conform_probe"),
            ("ledger", "ledger_module"),
            ("sensor", "sensor_module"),
        ];
        Some((whole, given.iter().map(|(alias, name)| describe(alias, name)).collect()))
    }

    /// The example without the binding whose reach this renderer does not take.
    fn ours() -> Option<(Bridge, Vec<Given>)> {
        let (mut b, given) = example()?;
        b.bindings.retain(|x| x.reach != Reach::OpenAdmission);
        Some((b, given))
    }

    fn write(b: &Bridge, given: &[Given], name: &str) -> R<String> {
        render(b, name, given, &Settings::default()).map(|files| files[0].1.clone())
    }

    fn text<const A: u64, const B: u64>(s: &str) -> BoundedText<A, B> {
        BoundedText::new(s).unwrap()
    }

    fn marked_root(d: &Description, bare: &str) -> [u8; 32] {
        let facts = rust::render(d, &Settings::default()).unwrap().facts.unwrap();
        facts.methods.iter().find(|m| m.bare == bare && m.marked()).unwrap().root
    }

    #[test]
    fn a_bridge_has_what_its_file_lists_and_nothing_more() {
        let Some((b, given)) = ours() else { return };
        let files = render(&b, "app.bridge", &given, &Settings::default()).unwrap();
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        let types = ["meter_module", "conform_probe", "ledger_module", "sensor_module"];
        let want: Vec<String> = types.iter().map(|t| format!("{t}_types.rs")).collect();
        assert_eq!(names[0], "mod.rs");
        assert_eq!(names[1..], want);
        let text = &files[0].1;
        for (binding, given) in b.bindings.iter().zip(&given) {
            let ty = camel(binding.alias.as_str());
            let (_, rest) = text.split_once(&format!("\nimpl {ty} {{\n")).unwrap();
            let body = rest.split_once("\n}\n").unwrap().0;
            let rendered = rust::render(&given.description, &Settings::default()).unwrap();
            let facts: client_gen::Facts = rendered.facts.unwrap();
            for m in &facts.methods {
                let listed = binding.methods.contains(&m.root);
                let has = body.contains(&format!("pub fn {}(&self, request", m.bare));
                assert_eq!(has, listed, "{ty}.{}", m.bare);
            }
            for e in &facts.events {
                let listed = binding.events.contains(&e.root);
                let has = body.contains(&format!("pub fn subscribe_{}(", e.bare()));
                assert_eq!(has, listed, "{ty}: {}", e.id);
            }
        }
        assert!(text.contains("may not leave this Runtime: `seal`."));
    }

    /// The file against the descriptions that the command line gives.
    #[test]
    fn a_description_that_does_not_fit_the_file_is_refused() {
        let Some((whole, all)) = example() else { return };
        let (ours, _) = ours().unwrap();
        type Change<'a> = &'a dyn Fn(&mut Bridge, &mut Vec<Given>);
        let rule = |what: &str, words: &str, change: Change<'_>| {
            let (mut b, mut given) = (ours.clone(), all.clone());
            change(&mut b, &mut given);
            match write(&b, &given, "app.bridge") {
                Ok(_) => panic!("{what}: not refused"),
                Err(e) => assert!(e.contains(words), "{what}: {e}\n    not with: {words}"),
            }
        };
        let open = "the binding far_beacon: the reach open-admission is not there yet in Rust";
        rule("the reach open-admission", open, &|b, given| {
            *b = whole.clone();
            given.push(describe("far_beacon", "beacon_module"));
        });
        let none = "the binding probe: no description; give --bind:probe=";
        rule("no description", none, &|_, given| drop(given.remove(1)));
        rule("an alias that the file has not", "has the alias \"watch\"", &|_, given| {
            given.push(describe("watch", "meter_module"));
        });
        rule("one alias twice", "--bind:meter is given twice", &|_, given| {
            given.push(given[0].clone());
        });
        let other = "the binding meter: sensor_module.lcnbd describes another contract";
        rule("another contract's description", other, &|_, given| {
            given[0] = describe("meter", "sensor_module");
        });
        let none = "the binding meter: idle_module.lcnbd: the module has no contract of its own";
        rule("a description without a contract", none, &|_, given| {
            given[0] = describe("meter", "idle_module");
        });
        let method = "the binding meter: app.bridge names a method (";
        rule("a method that the contract has not", method, &|b, _| {
            let m = at(b, "ledger").methods[0];
            at(b, "meter").methods.push(m);
        });
        rule("an event that the contract has not", "app.bridge names an event (", &|b, _| {
            let e = at(b, "ledger").events[0];
            at(b, "meter").events.push(e);
        });
        rule("an event's root among the methods", method, &|b, _| {
            at(b, "meter").methods = at(b, "meter").events.clone();
        });
        rule(
            "a marked method behind the facade",
            "the method seal has a marked payload",
            &|b, given| {
                at(b, "ledger").methods.push(marked_root(&given[2].description, "seal"));
            },
        );
        // By renaming a method: no contract of ours has such names.
        let twice = "the binding meter: the method subscribe_changed_event and the event changed_event \
                     would both be the function subscribe_changed_event; app.bridge can name only one of them";
        rule("a method that is called as an event's function", twice, &|b, given| {
            let facts = rust::render(&given[0].description, &Settings::default()).unwrap().facts;
            let (facts, its) = (facts.unwrap(), at(b, "meter"));
            let event = facts.events.iter().find(|e| its.events.contains(&e.root)).unwrap().bare();
            let method = facts.methods.iter().find(|m| its.methods.contains(&m.root)).unwrap();
            let methods = &mut given[0].description.surface.methods;
            methods.iter_mut().find(|m| m.name == method.name).unwrap().bare =
                format!("subscribe_{event}");
        });
        // Two versions of one module's contract.
        let types = "have types of one name, meter_module_types, for two contracts";
        rule("two contracts of one module", types, &|b, given| {
            let mut second = at(b, "meter").clone();
            second.alias = text("sensor");
            second.contract.schema_root[0] ^= 1;
            given[3] = describe("sensor", "meter_module");
            given[3].description.documents[0].root[0] ^= 1;
            *at(b, "sensor") = second;
        });
        let control = "Runtime Control has no method \"list_everything\"";
        rule("a Runtime Control method that there is not", control, &|b, _| {
            b.runtime_control = vec![text("list_everything")];
        });
        let name = "the binding meter: meter_module.lcnbd has the name of the bridge's own module";
        rule("a module called as one of its contracts", name, &|b, _| {
            b.module = text("meter_module")
        });
        rule("a module called as a binding", "are both the type Meter", &|b, _| {
            b.module = text("meter")
        });
        let own = "the module cannot be called runtime_control";
        rule("a module called as the bridge's own type", own, &|b, _| {
            b.module = text("runtime_control")
        });
        let own = "a binding cannot be called runtime_control";
        rule("a binding called as it", own, &|b, given| {
            at(b, "sensor").alias = text("runtime_control");
            given[3].alias = "runtime_control".into();
        });
        for name in ["a\nb", "a*/b", ""] {
            let e = write(&ours, &all, name).unwrap_err();
            assert!(e.contains("holds only [A-Za-z0-9._+-]"), "{name:?}: {e}");
        }
    }

    /// [DECISIONS G1421] A marked payload stays in this Runtime, where it may be called.
    #[test]
    fn a_marked_method_is_taken_in_this_runtime() {
        let Some((mut b, given)) = ours() else { return };
        let seal = marked_root(&given[2].description, "seal");
        let ledger = at(&mut b, "ledger");
        ledger.reach = Reach::Local;
        ledger.methods.push(seal);
        let text = write(&b, &given, "app.bridge").unwrap();
        assert!(text.contains("pub fn seal(&self, request: &sdk__::wipe::Sensitive<"), "no seal");
        assert!(!text.contains("marked payloads"), "left out as well");
    }

    /// An alias may be a name that the bridge's type has for itself, or a keyword.
    #[test]
    fn an_alias_gives_way_to_the_bridges_own_names() {
        let Some((mut b, given)) = ours() else { return };
        b.bindings.truncate(1);
        b.runtime_control.clear();
        for (alias, accessor, ty) in [
            ("wake", "wake_", "Wake"),
            ("runtime_control", "runtime_control_", "RuntimeControl"),
            ("type", "r#type", "Type"),
            ("self", "self_", "Self_"),
        ] {
            b.bindings[0].alias = text(alias);
            let given = [Given { alias: alias.into(), ..given[0].clone() }];
            let text = write(&b, &given, "app.bridge").unwrap();
            let want = format!("pub fn {accessor}(&self) -> {ty} {{ {ty}(self.0.bound(0)) }}");
            assert!(text.contains(&want), "{alias}: no {want}");
        }
    }

    /// [SPEC INTERFACE §2.1] The examples of the module-name projection.
    #[test]
    fn a_modules_name_in_its_symbols() {
        for (name, c) in [("vault_module", "vault_module"), ("a__b", "a_U_b"), ("a_", "a_U")] {
            assert_eq!(module_c(name), c);
        }
    }
}
