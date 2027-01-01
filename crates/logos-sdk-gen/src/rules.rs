//! [G1072] The reader refuses a name that `describe` could not have written (A428-SR-01,
//! A428-SR-03). Description format version 1 types every name as plain text, and its schema
//! language has no patterns, so the format's schema alone lets any text through. This renderer
//! derives nothing again: it writes the description's names into Rust source, file names and
//! export lists. So every text field of the format is checked here against its rule, after the
//! format's schema and before anything is rendered, and a refusal names the field by its path in
//! the format.
//!
//! The rules, one per kind of field (Fable's audit triage §2; `LCN-COMMON.md` keeps the table):
//! - a field name (`fields[].name`, `path[].field`, a plan's `field`) is one schema identifier
//!   segment, `[a-z](_?[a-z0-9])*` [SPEC INTERFACE l.268-269];
//! - a namespace, a declaration, request, response, event or bare method name, a reference's
//!   `target`, a half's `name` and the configuration's `root` are segments joined by `.`
//!   [SPEC INTERFACE l.270]; a namespace, a bare method name and an event name have at most 128
//!   bytes [SPEC INTERFACE l.273, l.299, l.400];
//! - `binding.module` and a document's `module_name` are module names, `[a-z][a-z0-9_]*`, at most
//!   64 bytes, without `_call_` or `_publish_` [SPEC RUNTIME §1.3]; `logos_` only in a system
//!   description [SPEC RUNTIME §1.3, INTERFACE §1.3];
//! - every C name (the stem, C namespaces and components, type, tag, kind, case, member,
//!   parameter, macro and constant names, `raw`, `local_stem`, typedefs, symbols, `async_api`,
//!   the context markers) is a C identifier, `[A-Za-z_][A-Za-z0-9_]*`. So the stem has no `/`
//!   and no `.`, and the files rendered for it stay in the output directory (A428-SR-03);
//! - a C type (`ctype`, `aliased`, `element`) is `(const )?` and a C identifier, then any number
//!   of `*` or ` const*`;
//! - a def key (`key`, `target`, `list_target`, `needs[]`) is a qualified name, then optionally
//!   `#` and `[A-Za-z0-9_]+`;
//! - an arm label is a C identifier or decimal digits;
//! - `headers` is exactly `<stem>_types.h`, `logos_types.h`; for the common schema alone,
//!   `logos_types.h`;
//! - a document's `model_id` is the context's `commitment_model`.
//!
//! Free text (a document's `source`, a literal's text) has no rule: the renderer writes it only
//! as an escaped Rust string literal (`names::lit`). A macro's or constant's `value` has none
//! either: this renderer never writes it, and must escape or derive it again if it starts to.
//! The context's pinned texts are compared with the SDK's pins after this (`read::check_context`).

use crate::format_types::lcn::description as f;

/// A refused text: where it is, what it holds, and the rule it breaks.
#[derive(Debug)]
pub struct Refusal {
    /// The path's parts, innermost first.
    path: Vec<String>,
    /// The text, as the error shows it.
    text: String,
    /// What the field must be.
    rule: &'static str,
}

impl Refusal {
    /// `field` empty: the text is an element of a list of texts, which `each` names.
    fn new(field: &str, text: &str, rule: &'static str) -> Refusal {
        let path = if field.is_empty() { Vec::new() } else { vec![field.to_owned()] };
        Refusal { path, text: shown(text), rule }
    }

    /// The same refusal, one level out.
    fn at(mut self, part: impl Into<String>) -> Refusal {
        self.path.push(part.into());
        self
    }

    /// The field's path in the format, as `c.defs[3].members[0].ctype`.
    pub fn field(&self) -> String {
        self.path.iter().rev().map(String::as_str).collect::<Vec<_>>().join(".")
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} is {}, not {} [G1072]", self.field(), self.text, self.rule)
    }
}

/// At most 64 characters of `s`, escaped as a Rust string literal: a refused text can hold a
/// line break or a terminal control.
pub(crate) fn shown(s: &str) -> String {
    const MAX: usize = 64;
    match s.char_indices().nth(MAX) {
        Some((i, _)) => format!("{:?}…", &s[..i]),
        None => format!("{s:?}"),
    }
}

type Res = Result<(), Refusal>;

/// A rule for one kind of text field.
struct Rule {
    /// What the field must be, as a refusal says it.
    what: &'static str,
    ok: fn(&str) -> bool,
}

const FIELD_NAME: Rule = Rule { what: "a field name, [a-z](_?[a-z0-9])*", ok: segment };
const QUALIFIED: Rule = Rule {
    what: "a qualified schema name, [a-z](_?[a-z0-9])* segments joined by .",
    ok: qualified,
};
const NAMESPACE: Rule = Rule {
    what: "a namespace, [a-z](_?[a-z0-9])* segments joined by . of at most 128 bytes",
    ok: qualified_128,
};
const EVENT: Rule = Rule {
    what: "an event name, [a-z](_?[a-z0-9])* segments joined by . of at most 128 bytes",
    ok: qualified_128,
};
const BARE: Rule = Rule {
    what: "a bare method name, [a-z](_?[a-z0-9])* segments joined by . of at most 128 bytes",
    ok: qualified_128,
};
const MODULE: Rule = Rule {
    what: "a module name, [a-z][a-z0-9_]* of at most 64 bytes without _call_ or _publish_",
    ok: module_name,
};
const C_IDENT: Rule = Rule { what: "a C identifier, [A-Za-z_][A-Za-z0-9_]*", ok: c_ident };
const C_TYPE: Rule = Rule {
    what: "a C type, (const )? and a C identifier, then * or  const* any times",
    ok: c_type,
};
const DEF_KEY: Rule = Rule {
    what: "a def key, a qualified schema name and optionally # and [A-Za-z0-9_]+",
    ok: def_key,
};
const LABEL: Rule = Rule { what: "an arm label, a C identifier or decimal digits", ok: label };

/// One schema identifier segment [SPEC INTERFACE l.268-269]: lowercase ASCII letters, digits and
/// underscores, beginning with a letter, ending with a letter or digit, no consecutive
/// underscores.
pub(crate) fn segment(s: &str) -> bool {
    let b = s.as_bytes();
    let word = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    match b.split_first() {
        Some((first, rest)) if first.is_ascii_lowercase() => {
            let mut after_underscore = false;
            for c in rest {
                if *c == b'_' {
                    if after_underscore {
                        return false;
                    }
                    after_underscore = true;
                } else if word(c) {
                    after_underscore = false;
                } else {
                    return false;
                }
            }
            !after_underscore
        }
        _ => false,
    }
}

/// Segments joined by `.` [SPEC INTERFACE l.270].
fn qualified(s: &str) -> bool {
    s.split('.').all(segment)
}

fn qualified_128(s: &str) -> bool {
    s.len() <= 128 && qualified(s)
}

/// A flat runtime module name [SPEC RUNTIME §1.3].
pub(crate) fn module_name(s: &str) -> bool {
    let b = s.as_bytes();
    (1..=64).contains(&b.len())
        && b[0].is_ascii_lowercase()
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
        && !s.contains("_call_")
        && !s.contains("_publish_")
}

fn c_ident(s: &str) -> bool {
    let b = s.as_bytes();
    match b.split_first() {
        Some((first, rest)) => {
            (first.is_ascii_alphabetic() || *first == b'_')
                && rest.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
        }
        None => false,
    }
}

/// `(const )?` and a C identifier, then any number of `*` or ` const*`.
fn c_type(s: &str) -> bool {
    let s = s.strip_prefix("const ").unwrap_or(s);
    let end = s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(s.len());
    let (name, mut rest) = s.split_at(end);
    if !c_ident(name) {
        return false;
    }
    while !rest.is_empty() {
        rest = match rest.strip_prefix('*').or_else(|| rest.strip_prefix(" const*")) {
            Some(r) => r,
            None => return false,
        };
    }
    true
}

/// A qualified name, then optionally `#` and `[A-Za-z0-9_]+`: an inline type's C path.
fn def_key(s: &str) -> bool {
    match s.split_once('#') {
        Some((owner, path)) => {
            qualified(owner)
                && !path.is_empty()
                && path.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        }
        None => qualified(s),
    }
}

fn label(s: &str) -> bool {
    c_ident(s) || (!s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
}

fn text(field: &str, s: &str, rule: &Rule) -> Res {
    if (rule.ok)(s) { Ok(()) } else { Err(Refusal::new(field, s, rule.what)) }
}

fn opt(field: &str, s: Option<&String>, rule: &Rule) -> Res {
    s.map_or(Ok(()), |s| text(field, s, rule))
}

/// Each element of `xs`, its refusal at `name[i]`.
fn each<T>(name: &str, xs: &[T], mut check: impl FnMut(&T) -> Res) -> Res {
    for (i, x) in xs.iter().enumerate() {
        check(x).map_err(|r| r.at(format!("{name}[{i}]")))?;
    }
    Ok(())
}

/// Every text field of `d` against its rule, before anything is rendered.
pub fn check(d: &f::Description) -> Result<(), Refusal> {
    each("c_context_markers", &d.context.c_context_markers, |m| text("", m, &C_IDENT))
        .map_err(|r| r.at("context"))?;
    if let Some(b) = &d.binding {
        binding(b, d.system).map_err(|r| r.at("binding"))?;
    }
    let model = &d.context.commitment_model;
    each("documents", &d.documents, |x| document(x, d.system, model))?;
    if let Some(c) = &d.configuration {
        let in_cfg = || -> Res {
            document(&c.document, d.system, model).map_err(|r| r.at("document"))?;
            text("root", &c.root, &QUALIFIED)
        };
        in_cfg().map_err(|r| r.at("configuration"))?;
    }
    surface(&d.surface).map_err(|r| r.at("surface"))?;
    layout(&d.c, is_common_schema(d)).map_err(|r| r.at("c"))
}

/// The common schema's own description: one document, of role `common`.
fn is_common_schema(d: &f::Description) -> bool {
    matches!(&d.documents[..], [x] if x.role == f::Document_Role::Common)
}

/// A module name, and `logos_` only in a system description.
fn module(field: &str, s: &str, system: bool) -> Res {
    text(field, s, &MODULE)?;
    if s.starts_with("logos_") && !system {
        return Err(Refusal::new(field, s, "a module name outside logos_, which is reserved"));
    }
    Ok(())
}

fn binding(b: &f::Binding, system: bool) -> Res {
    module("module", b.module.as_str(), system)?;
    text("module_c", &b.module_c, &C_IDENT)?;
    each("exports", &b.exports, |s| text("name", &s.name, &C_IDENT))?;
    opt("async_api", b.async_api.as_ref(), &C_IDENT)
}

fn document(d: &f::Document, system: bool, commitment_model: &str) -> Res {
    text("namespace", &d.namespace, &NAMESPACE)?;
    text("c_namespace", &d.c_namespace, &C_IDENT)?;
    if let Some(m) = &d.module_name {
        module("module_name", m, system)?;
    }
    if d.model_id != commitment_model {
        return Err(Refusal::new("model_id", &d.model_id, "the context's commitment model"));
    }
    each("declarations", &d.declarations, declaration)?;
    each("c_constants", &d.c_constants, |m| text("name", &m.name, &C_IDENT))
}

fn declaration(x: &f::Declaration) -> Res {
    match x {
        f::Declaration::LcnNsDescriptionMethodDeclaration(m) => {
            text("name", &m.name, &QUALIFIED)?;
            text("request", &m.request, &QUALIFIED)?;
            text("response", &m.response, &QUALIFIED)
        }
        f::Declaration::LcnNsDescriptionBodyDeclaration(b) => {
            let rule = if b.kind == f::BodyDeclaration_Kind::Event { &EVENT } else { &QUALIFIED };
            text("name", &b.name, rule)?;
            node(&b.body).map_err(|r| r.at("body"))
        }
    }
}

fn node(n: &f::Node) -> Res {
    match n {
        f::Node::Primitive(_) | f::Node::Literal(_) => Ok(()),
        f::Node::Map(m) => each("fields", &m.fields, |x| {
            text("name", &x.name, &FIELD_NAME)?;
            node(&x.node).map_err(|r| r.at("node"))
        }),
        f::Node::List(l) => node(&l.element).map_err(|r| r.at("element")),
        f::Node::Tuple(t) => each("items", &t.items, node),
        f::Node::Choice(c) => {
            each("arms", &c.arms, node)?;
            plan(&c.plan).map_err(|r| r.at("plan"))
        }
        f::Node::LocalReference(r) => text("target", &r.target, &QUALIFIED),
        f::Node::ImportedReference(r) => text("target", &r.target, &QUALIFIED),
    }
}

fn plan(p: &f::Plan) -> Res {
    match p {
        f::Plan::Leaf(_) => Ok(()),
        f::Plan::Test(t) => {
            opt("field", t.field.as_ref(), &FIELD_NAME)?;
            each("branches", &t.branches, |b| match &b.next {
                Some(next) => plan(next).map_err(|r| r.at("next")),
                None => Ok(()),
            })
        }
    }
}

fn surface(s: &f::Surface) -> Res {
    each("methods", &s.methods, |m| {
        text("bare", &m.bare, &BARE)?;
        text("name", &m.name, &QUALIFIED)?;
        text("namespace", &m.namespace, &NAMESPACE)?;
        text("request", &m.request, &QUALIFIED)?;
        text("response", &m.response, &QUALIFIED)
    })?;
    each("events", &s.events, |e| {
        text("id", &e.id, &EVENT)?;
        text("namespace", &e.namespace, &NAMESPACE)
    })
}

fn path(p: &[f::Segment]) -> Res {
    each("path", p, |s| match s {
        f::Segment::Field(x) => text("field", &x.field, &FIELD_NAME),
        _ => Ok(()),
    })
}

fn member(m: &f::CMember) -> Res {
    text("name", &m.name, &C_IDENT)?;
    text("raw", &m.raw, &C_IDENT)?;
    text("ctype", &m.ctype, &C_TYPE)?;
    opt("element", m.element.as_ref(), &C_TYPE)?;
    opt("target", m.target.as_ref(), &DEF_KEY)?;
    opt("list_target", m.list_target.as_ref(), &DEF_KEY)?;
    path(&m.path)
}

fn case(k: &f::CCase) -> Res {
    text("name", &k.name, &C_IDENT)?;
    text("label", &k.label, &LABEL)
}

fn def(d: &f::CDef) -> Res {
    match d {
        f::CDef::Alias(a) => {
            text("key", &a.key, &DEF_KEY)?;
            text("type_name", &a.type_name, &C_IDENT)?;
            text("local_stem", &a.local_stem, &C_IDENT)?;
            text("aliased", &a.aliased, &C_TYPE)?;
            each("needs", &a.needs, |k| text("", k, &DEF_KEY))
        }
        f::CDef::Struct(s) => {
            text("key", &s.key, &DEF_KEY)?;
            path(&s.path)?;
            text("type_name", &s.type_name, &C_IDENT)?;
            text("local_stem", &s.local_stem, &C_IDENT)?;
            text("tag", &s.tag, &C_IDENT)?;
            each("members", &s.members, member)
        }
        f::CDef::Choice(x) => {
            text("key", &x.key, &DEF_KEY)?;
            path(&x.path)?;
            text("type_name", &x.type_name, &C_IDENT)?;
            text("local_stem", &x.local_stem, &C_IDENT)?;
            text("tag", &x.tag, &C_IDENT)?;
            each("members", &x.members, member)?;
            text("kind_name", &x.kind_name, &C_IDENT)?;
            each("cases", &x.cases, case)
        }
        f::CDef::Enum(e) => {
            text("key", &e.key, &DEF_KEY)?;
            path(&e.path)?;
            text("type_name", &e.type_name, &C_IDENT)?;
            text("local_stem", &e.local_stem, &C_IDENT)?;
            each("cases", &e.cases, case)
        }
    }
}

fn layout(c: &f::CLayout, common_schema: bool) -> Res {
    text("stem", &c.stem, &C_IDENT)?;
    let headers = if common_schema {
        vec!["logos_types.h".to_owned()]
    } else {
        vec![format!("{}_types.h", c.stem), "logos_types.h".to_owned()]
    };
    if c.headers != headers {
        let what = if common_schema {
            "the common schema's header, [\"logos_types.h\"]"
        } else {
            "the headers [\"<stem>_types.h\", \"logos_types.h\"]"
        };
        return Err(Refusal {
            path: vec!["headers".into()],
            text: format!("{:?}", c.headers),
            rule: what,
        });
    }
    each("constraints", &c.constraints, |k| {
        text("name", &k.name, &C_IDENT)?;
        text("aliased", &k.aliased, &C_TYPE)
    })?;
    each("defs", &c.defs, def)?;
    each("macros", &c.macros, |m| text("name", &m.name, &C_IDENT))?;
    each("halves", &c.halves, |h| {
        text("name", &h.name, &QUALIFIED)?;
        text("local_stem", &h.local_stem, &C_IDENT)?;
        each("members", &h.members, member)
    })?;
    each("methods", &c.methods, |m| {
        text("component", &m.component, &C_IDENT)?;
        text("name", &m.name, &QUALIFIED)?;
        text("bare", &m.bare, &BARE)?;
        text("request", &m.request, &QUALIFIED)?;
        text("response", &m.response, &QUALIFIED)?;
        text("fn_typedef", &m.fn_typedef, &C_IDENT)?;
        opt("call", m.call.as_ref(), &C_IDENT)?;
        each("params", &m.params, |p| {
            text("name", &p.name, &C_IDENT)?;
            text("ctype", &p.ctype, &C_TYPE)
        })
    })?;
    each("module_constants", &c.module_constants, |m| text("name", &m.name, &C_IDENT))?;
    each("module_symbols", &c.module_symbols, |s| text("name", &s.name, &C_IDENT))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{read, reader};
    use logos_sdk::cbor::{self, DecodeOptions, Value};
    use logos_sdk::schema::{self, Node};
    use logos_sdk::typed::{self, BoundedText, Typed};
    use std::collections::BTreeSet;

    #[test]
    fn the_rules() {
        for s in ["a", "a1", "a_b", "abc_1d"] {
            assert!(segment(s), "{s}");
        }
        for s in ["", "A", "1a", "_a", "a_", "a__b", "a-b", "a.b", "a\n"] {
            assert!(!segment(s), "{s:?}");
        }
        assert!(qualified("logos.error_code") && qualified("a"));
        for s in ["", "a..b", ".a", "a.", "a.B"] {
            assert!(!qualified(s), "{s:?}");
        }
        assert!(qualified_128(&"a".repeat(128)) && !qualified_128(&"a".repeat(129)));
        for s in ["x", "storage_module", "a__b", "x_", &"a".repeat(64)] {
            assert!(module_name(s), "{s}");
        }
        for s in ["", "X", "1x", "_x", "a-b", "a_call_b", "a_publish_b", &"a".repeat(65)] {
            assert!(!module_name(s), "{s:?}");
        }
        for s in ["_x", "X1", "logos_x_t"] {
            assert!(c_ident(s), "{s}");
        }
        for s in ["", "1x", "a b", "a\n", "a/b", "a.b", "é"] {
            assert!(!c_ident(s), "{s:?}");
        }
        for s in ["uint8_t", "const char*", "x**", "logos_x_t* const*", "const logos_x_t* const*"] {
            assert!(c_type(s), "{s}");
        }
        for s in ["", "const ", "*", "int x", "x *", "char*;", "volatile x", "x const", "x*\n"] {
            assert!(!c_type(s), "{s:?}");
        }
        for s in ["a.b", "a.b#C_x", "a#0"] {
            assert!(def_key(s), "{s}");
        }
        for s in ["", "a.b#", "a.b#c d", "a.b#c#d", "A#b", "#b"] {
            assert!(!def_key(s), "{s:?}");
        }
        for s in ["0", "12", "Text", "MODULE_ERROR", "lcn_NS_description_Node"] {
            assert!(label(s), "{s}");
        }
        for s in ["", "1a", "a b", "-1"] {
            assert!(!label(s), "{s:?}");
        }
    }

    fn common() -> f::Description {
        let v = cbor::decode(logos_sdk::COMMON_DESCRIPTION, &DecodeOptions::STRICT).unwrap();
        reader::decode(&v).unwrap()
    }

    fn member(name: &str) -> f::CMember {
        f::CMember {
            array_size: None,
            by_pointer: false,
            ctype: "logos_x_Item_t".into(),
            element: Some("const logos_x_Item_t*".into()),
            list_target: Some("x.item".into()),
            name: name.into(),
            path: vec![f::Segment::Field(f::Segment_Field { field: name.into() })],
            raw: name.into(),
            recursive: false,
            role: f::CMember_Role::Value,
            target: Some("x.item#Inner".into()),
        }
    }

    fn case() -> f::CCase {
        f::CCase { arm: 0, label: "Text".into(), name: "LOGOS_X_KIND_TEXT".into(), value: 0 }
    }

    /// Where `full` put its parts.
    struct At {
        /// The declaration with every kind of node, in `documents[0]`.
        decl: usize,
        /// The alias, struct, choice and enum defs, in that order.
        defs: usize,
    }

    /// The common description with a part of every kind it lacks: a binding, a configuration, a
    /// declaration with every kind of node and both kinds of text literal, a def of each kind, a
    /// macro, a half, a method with a parameter, a surface method and event, and module constants
    /// and symbols.
    fn full() -> (f::Description, At) {
        let mut d = common();
        let text = |s: &str| f::Node::LocalReference(f::Node_LocalReference { target: s.into() });
        d.binding = Some(f::Binding {
            accepts_admission_reference: None,
            async_api: Some("x_module_async_api".into()),
            call_surface: None,
            exports: vec![f::Symbol { kind: f::Symbol_Kind::Name, name: "x_module_name".into() }],
            module: BoundedText::new("x_module").unwrap(),
            module_c: "x_module".into(),
            provider: true,
        });
        let mut cfg = d.documents[0].clone();
        cfg.module_name = Some("x_module".into());
        d.configuration =
            Some(f::Configuration { document: cfg, live: false, root: "x.settings".into() });
        let plan = f::Plan::Test(f::Plan_Test {
            branches: vec![f::Branch {
                next: Some(f::Plan::Test(f::Plan_Test {
                    branches: vec![f::Branch {
                        next: None,
                        outcome: f::Outcome::Literal(f::Outcome_Literal {
                            literal: f::PlanLiteral::Tstr(f::PlanLiteral_Tstr {
                                value_text: "text".into(),
                            }),
                        }),
                    }],
                    field: Some("kind".into()),
                    test: f::Plan_Test_Test::Arm3,
                })),
                outcome: f::Outcome::Absent(f::Outcome_Absent {}),
            }],
            field: None,
            test: f::Plan_Test_Test::Arm0,
        });
        let choice = f::Node::Choice(f::Node_Choice { arms: vec![text("x.item")], plan });
        let list = f::Node::List(Box::new(f::Node_List { element: Box::new(choice) }));
        let imported = f::Node::ImportedReference(f::Node_ImportedReference {
            document: f::Node_ImportedReference_Document::Common,
            root: [0; 32],
            subtree: [0; 32],
            target: "logos.error_code".into(),
        });
        let tuple = f::Node::Tuple(f::Node_Tuple { items: vec![imported] });
        let field = |name: &str, node| f::Field { name: name.into(), node, optional: false };
        let tag = f::Node::Literal(f::Node_Literal {
            literal: f::Literal::LcnNsDescriptionTextLiteral(f::TextLiteral {
                value_text: "tick".into(),
            }),
        });
        let body = f::Node::Map(f::Node_Map {
            fields: vec![field("items", list), field("pair", tuple), field("tag", tag)],
            order: vec![0, 1, 2],
        });
        let decls = &mut d.documents[0].declarations;
        let decl = decls.len();
        decls.push(f::Declaration::LcnNsDescriptionBodyDeclaration(f::BodyDeclaration {
            body,
            kind: f::BodyDeclaration_Kind::Event,
            name: "x.ticked_event".into(),
            subtree: [0; 32],
        }));
        decls.push(f::Declaration::LcnNsDescriptionMethodDeclaration(f::MethodDeclaration {
            name: "x.do".into(),
            request: "x.do_request".into(),
            response: "x.do_response".into(),
            sensitive_request: false,
            sensitive_response: false,
            subtree: [0; 32],
        }));
        let defs = d.c.defs.len();
        d.c.defs.push(f::CDef::Alias(f::CDef_Alias {
            aliased: "const uint8_t*".into(),
            doc: 0,
            key: "x.bytes".into(),
            local_stem: "Bytes".into(),
            needs: vec!["x.item".into()],
            type_name: "logos_x_Bytes_t".into(),
        }));
        let path = vec![f::Segment::Field(f::Segment_Field { field: "items".into() })];
        d.c.defs.push(f::CDef::Struct(f::CDef_Struct {
            doc: 0,
            forward: false,
            key: "x.item".into(),
            local_stem: "Item".into(),
            members: vec![member("a")],
            path: path.clone(),
            tag: "logos_x_Item".into(),
            type_name: "logos_x_Item_t".into(),
        }));
        d.c.defs.push(f::CDef::Choice(f::CDef_Choice {
            cases: vec![case()],
            doc: 0,
            forward: false,
            key: "x.item#Kind".into(),
            kind_name: "logos_x_Kind_KIND_t".into(),
            local_stem: "Kind".into(),
            members: vec![member("text")],
            path: path.clone(),
            tag: "logos_x_Kind".into(),
            type_name: "logos_x_Kind_t".into(),
        }));
        d.c.defs.push(f::CDef::Enum(f::CDef_Enum {
            cases: vec![case()],
            doc: 0,
            key: "x.code".into(),
            local_stem: "Code".into(),
            path,
            type_name: "logos_x_Code_t".into(),
        }));
        d.c.constraints
            .push(f::CConstraint { aliased: "const char*".into(), name: "logos_tstr_x_t".into() });
        d.c.macros.push(f::CDocMacro { doc: 0, name: "LOGOS_X_A".into(), value: "1".into() });
        d.c.halves.push(f::CHalf {
            doc: 0,
            local_stem: "Do_request".into(),
            members: vec![member("a")],
            name: "x.do_request".into(),
        });
        d.c.methods.push(f::CMethod {
            bare: "do".into(),
            call: Some("x_module_CALL_x_Do".into()),
            component: "x_Do".into(),
            doc: 0,
            fn_typedef: "logos_x_Do_FN_t".into(),
            name: "x.do".into(),
            params: vec![f::CParam {
                array_size: None,
                ctype: "const logos_x_Item_t* const*".into(),
                member: None,
                name: "items".into(),
                role: f::CParam_Role::RequestMember,
            }],
            request: "x.do_request".into(),
            response: "x.do_response".into(),
        });
        d.c.module_constants
            .push(f::CMacro { name: "X_MODULE_NAME".into(), value: "\"x\"".into() });
        d.c.module_symbols
            .push(f::Symbol { kind: f::Symbol_Kind::Init, name: "x_module_init".into() });
        d.surface.methods.push(f::SurfaceCall {
            bare: "do".into(),
            contract: [0; 32],
            doc: 0,
            name: "x.do".into(),
            namespace: "x".into(),
            request: "x.do_request".into(),
            response: "x.do_response".into(),
            sensitive_request: false,
            sensitive_response: false,
        });
        d.surface.events.push(f::SurfaceEmit {
            contract: [0; 32],
            doc: 0,
            id: "x.ticked_event".into(),
            namespace: "x".into(),
        });
        (d, At { decl, defs })
    }

    fn body<'a>(d: &'a mut f::Description, at: &At) -> &'a mut f::Node_Map {
        match &mut d.documents[0].declarations[at.decl] {
            f::Declaration::LcnNsDescriptionBodyDeclaration(f::BodyDeclaration {
                body: f::Node::Map(m),
                ..
            }) => m,
            _ => unreachable!(),
        }
    }

    fn choice<'a>(d: &'a mut f::Description, at: &At) -> &'a mut f::Node_Choice {
        match &mut body(d, at).fields[0].node {
            f::Node::List(l) => match &mut *l.element {
                f::Node::Choice(c) => c,
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }
    }

    fn method_decl<'a>(d: &'a mut f::Description, at: &At) -> &'a mut f::MethodDeclaration {
        match &mut d.documents[0].declarations[at.decl + 1] {
            f::Declaration::LcnNsDescriptionMethodDeclaration(m) => m,
            _ => unreachable!(),
        }
    }

    fn def<T>(
        d: &mut f::Description,
        i: usize,
        pick: impl FnOnce(&mut f::CDef) -> &mut T,
    ) -> &mut T {
        pick(&mut d.c.defs[i])
    }

    macro_rules! variant {
        ($v:ident) => {
            |x: &mut f::CDef| match x {
                f::CDef::$v(y) => y,
                _ => unreachable!(),
            }
        };
    }

    /// One text field set to a bad value, and the path the refusal names.
    type Case = (String, Box<dyn Fn(&mut f::Description, &At)>);

    fn set(path: impl Into<String>, f: impl Fn(&mut f::Description, &At) + 'static) -> Case {
        (path.into(), Box::new(f))
    }

    /// [G1072] Each text field, set to a text its rule refuses, is refused by its path, and the
    /// description is refused for nothing else: the full description passes.
    #[test]
    fn each_field_is_refused_by_its_path() {
        let (d0, at) = full();
        check(&d0).unwrap();
        let (n, a, s, c, e) = (at.decl, at.defs, at.defs + 1, at.defs + 2, at.defs + 3);
        let long = "a".repeat(129);
        let bad = "x\n#[used] static X: u8 = 0;\n//";
        let cases: Vec<Case> = vec![
            // a field name
            set(format!("documents[0].declarations[{n}].body.fields[0].name"), |d, at| {
                body(d, at).fields[0].name = "Items".into();
            }),
            set(
                format!(
                    "documents[0].declarations[{n}].body.fields[0].node.element.plan.branches[0].next.field"
                ),
                |d, at| match &mut choice(d, at).plan {
                    f::Plan::Test(t) => match &mut t.branches[0].next {
                        Some(f::Plan::Test(t)) => t.field = Some("a__b".into()),
                        _ => unreachable!(),
                    },
                    f::Plan::Leaf(_) => unreachable!(),
                },
            ),
            set(format!("c.defs[{s}].path[0].field"), move |d, _| {
                def(d, s, variant!(Struct)).path[0] =
                    f::Segment::Field(f::Segment_Field { field: "a b".into() });
            }),
            set(format!("c.defs[{s}].members[0].path[0].field"), move |d, _| {
                def(d, s, variant!(Struct)).members[0].path[0] =
                    f::Segment::Field(f::Segment_Field { field: "_a".into() });
            }),
            // qualified names, and the 128-byte limits
            set("documents[0].namespace", |d, _| d.documents[0].namespace = "logos..x".into()),
            set("documents[0].namespace", {
                let long = long.clone();
                move |d, _| d.documents[0].namespace = long.clone()
            }),
            set(format!("documents[0].declarations[{n}].name"), |d, at| {
                match &mut d.documents[0].declarations[at.decl] {
                    f::Declaration::LcnNsDescriptionBodyDeclaration(b) => {
                        b.name = format!("x.{}_event", "a".repeat(121));
                    }
                    f::Declaration::LcnNsDescriptionMethodDeclaration(_) => unreachable!(),
                }
            }),
            set(format!("documents[0].declarations[{}].name", n + 1), |d, at| {
                method_decl(d, at).name = "x.Do".into();
            }),
            set(format!("documents[0].declarations[{}].request", n + 1), |d, at| {
                method_decl(d, at).request = "x.do request".into();
            }),
            set(format!("documents[0].declarations[{}].response", n + 1), |d, at| {
                method_decl(d, at).response = "".into();
            }),
            set(
                format!(
                    "documents[0].declarations[{n}].body.fields[0].node.element.arms[0].target"
                ),
                |d, at| {
                    choice(d, at).arms[0] = f::Node::LocalReference(f::Node_LocalReference {
                        target: "x.item;".into(),
                    });
                },
            ),
            set(
                format!("documents[0].declarations[{n}].body.fields[1].node.items[0].target"),
                |d, at| match &mut body(d, at).fields[1].node {
                    f::Node::Tuple(t) => match &mut t.items[0] {
                        f::Node::ImportedReference(r) => r.target = "logos/error_code".into(),
                        _ => unreachable!(),
                    },
                    _ => unreachable!(),
                },
            ),
            set("configuration.root", |d, _| d.configuration.as_mut().unwrap().root = "x.".into()),
            set("configuration.document.namespace", |d, _| {
                d.configuration.as_mut().unwrap().document.namespace = "X".into();
            }),
            set("surface.methods[0].bare", {
                let long = long.clone();
                move |d, _| d.surface.methods[0].bare = long.clone()
            }),
            set("surface.methods[0].name", |d, _| d.surface.methods[0].name = "x.do()".into()),
            set("surface.methods[0].namespace", |d, _| {
                d.surface.methods[0].namespace = "x-y".into()
            }),
            set("surface.methods[0].request", |d, _| d.surface.methods[0].request = "x.".into()),
            set("surface.methods[0].response", |d, _| d.surface.methods[0].response = ".x".into()),
            set("surface.events[0].id", {
                let long = long.clone();
                move |d, _| d.surface.events[0].id = long.clone()
            }),
            set("surface.events[0].namespace", |d, _| d.surface.events[0].namespace = "x y".into()),
            set("c.halves[0].name", |d, _| d.c.halves[0].name = "x.Do_request".into()),
            set("c.methods[0].name", |d, _| d.c.methods[0].name = "x::do".into()),
            set("c.methods[0].bare", |d, _| d.c.methods[0].bare = "do\n".into()),
            set("c.methods[0].request", |d, _| d.c.methods[0].request = "x.do_request_".into()),
            set("c.methods[0].response", |d, _| d.c.methods[0].response = "x.1do".into()),
            // module names
            set("binding.module", |d, _| {
                d.binding.as_mut().unwrap().module = BoundedText::new("x_call_y").unwrap();
            }),
            set("binding.module", |d, _| {
                d.system = false;
                d.binding.as_mut().unwrap().module = BoundedText::new("logos_x").unwrap();
            }),
            set("binding.module", |d, _| {
                d.binding.as_mut().unwrap().module = BoundedText::new("x\nmodule").unwrap();
            }),
            set("configuration.document.module_name", |d, _| {
                d.configuration.as_mut().unwrap().document.module_name = Some("x_publish_y".into());
            }),
            set("documents[0].module_name", |d, _| {
                d.documents[0].module_name = Some("X".into());
            }),
            // C identifiers
            set("context.c_context_markers[0]", |d, _| {
                d.context.c_context_markers[0] = "LOGOS C".into();
            }),
            set("binding.module_c", |d, _| {
                d.binding.as_mut().unwrap().module_c = "x-module".into()
            }),
            set("binding.exports[0].name", |d, _| {
                d.binding.as_mut().unwrap().exports[0].name = "x_module_name;".into();
            }),
            set("binding.async_api", |d, _| {
                d.binding.as_mut().unwrap().async_api = Some("1x".into());
            }),
            set("documents[0].c_namespace", |d, _| d.documents[0].c_namespace = "x.y".into()),
            set("c.stem", |d, _| d.c.stem = "../victim/victim_module".into()),
            set("c.stem", |d, _| d.c.stem = "/abs/x".into()),
            set(format!("c.defs[{a}].type_name"), move |d, _| {
                def(d, a, variant!(Alias)).type_name = "logos_x_t y".into();
            }),
            set(format!("c.defs[{a}].local_stem"), move |d, _| {
                def(d, a, variant!(Alias)).local_stem = "".into();
            }),
            set(format!("c.defs[{s}].tag"), move |d, _| {
                def(d, s, variant!(Struct)).tag = "{".into()
            }),
            set(format!("c.defs[{c}].kind_name"), move |d, _| {
                def(d, c, variant!(Choice)).kind_name = "k-t".into();
            }),
            set(format!("c.defs[{c}].cases[0].name"), move |d, _| {
                def(d, c, variant!(Choice)).cases[0].name = "A B".into();
            }),
            set(format!("c.defs[{e}].cases[0].name"), move |d, _| {
                def(d, e, variant!(Enum)).cases[0].name = "0".into();
            }),
            set(format!("c.defs[{c}].members[0].name"), move |d, _| {
                def(d, c, variant!(Choice)).members[0].name = "a;".into();
            }),
            set(format!("c.defs[{s}].members[0].raw"), move |d, _| {
                def(d, s, variant!(Struct)).members[0].raw = "a\"".into();
            }),
            set("c.halves[0].local_stem", |d, _| d.c.halves[0].local_stem = "Do request".into()),
            set("c.halves[0].members[0].name", |d, _| d.c.halves[0].members[0].name = "".into()),
            set("c.macros[0].name", |d, _| d.c.macros[0].name = "LOGOS X".into()),
            set("documents[0].c_constants[0].name", |d, _| {
                d.documents[0]
                    .c_constants
                    .insert(0, f::CMacro { name: "A(".into(), value: "1".into() });
            }),
            set("c.constraints[0].name", |d, _| d.c.constraints[0].name = "t*".into()),
            set("c.methods[0].component", |d, _| d.c.methods[0].component = "x Do".into()),
            set("c.methods[0].fn_typedef", |d, _| d.c.methods[0].fn_typedef = "(*f)".into()),
            set("c.methods[0].call", |d, _| d.c.methods[0].call = Some("x.call".into())),
            set("c.methods[0].params[0].name", |d, _| d.c.methods[0].params[0].name = "*p".into()),
            set("c.module_constants[0].name", |d, _| d.c.module_constants[0].name = "X\n".into()),
            set("c.module_symbols[0].name", |d, _| d.c.module_symbols[0].name = "x init".into()),
            // C types
            set(format!("c.defs[{s}].members[0].ctype"), move |d, _| {
                def(d, s, variant!(Struct)).members[0].ctype = "int x; int".into();
            }),
            set(format!("c.defs[{s}].members[0].element"), move |d, _| {
                def(d, s, variant!(Struct)).members[0].element = Some("x[2]".into());
            }),
            set(format!("c.defs[{a}].aliased"), move |d, _| {
                def(d, a, variant!(Alias)).aliased = "struct x".into();
            }),
            set("c.constraints[0].aliased", |d, _| d.c.constraints[0].aliased = "char *".into()),
            set("c.methods[0].params[0].ctype", |d, _| {
                d.c.methods[0].params[0].ctype = "void (*)(void)".into();
            }),
            // def keys
            set(format!("c.defs[{s}].key"), move |d, _| {
                def(d, s, variant!(Struct)).key = "x.item#".into()
            }),
            set(format!("c.defs[{e}].key"), move |d, _| def(d, e, variant!(Enum)).key = "X".into()),
            set(format!("c.defs[{a}].needs[0]"), move |d, _| {
                def(d, a, variant!(Alias)).needs[0] = "x.item#a b".into();
            }),
            set(format!("c.defs[{s}].members[0].target"), move |d, _| {
                def(d, s, variant!(Struct)).members[0].target = Some("x.item#A#B".into());
            }),
            set(format!("c.defs[{c}].members[0].list_target"), move |d, _| {
                def(d, c, variant!(Choice)).members[0].list_target = Some("x/item".into());
            }),
            // labels
            set(format!("c.defs[{c}].cases[0].label"), move |d, _| {
                def(d, c, variant!(Choice)).cases[0].label = "1a".into();
            }),
            // headers
            set("c.headers", move |d, _| d.c.headers[0] = bad.into()),
            set("c.headers", |d, _| d.c.headers.push("logos_types.h".into())),
            // model_id
            set("documents[0].model_id", |d, _| d.documents[0].model_id = "another model".into()),
            set("configuration.document.model_id", |d, _| {
                d.configuration.as_mut().unwrap().document.model_id = "".into();
            }),
        ];
        for (path, mutate) in &cases {
            let mut d = d0.clone();
            mutate(&mut d, &at);
            let r = check(&d).expect_err(path);
            assert_eq!(&r.field(), path, "{r}");
            assert!(!r.to_string().contains('\n'), "{r}");
        }
    }

    /// A description that is not the common schema's has its own header first.
    #[test]
    fn a_contract_has_its_own_header() {
        let (mut d, _) = full();
        d.documents.push(d.documents[0].clone());
        d.documents[1].role = f::Document_Role::Module;
        d.c.stem = "x_module".into();
        assert_eq!(check(&d).unwrap_err().field(), "c.headers");
        d.c.headers = vec!["x_module_types.h".into(), "logos_types.h".into()];
        check(&d).unwrap();
        d.c.headers.reverse();
        assert_eq!(check(&d).unwrap_err().field(), "c.headers");
    }

    /// Free text has no rule: a document's source and a literal's text are written escaped.
    #[test]
    fn free_text_passes() {
        let (mut d, at) = full();
        d.documents[0].source = "\"\n}\u{0007}".into();
        body(&mut d, &at).fields[0].node = f::Node::Literal(f::Node_Literal {
            literal: f::Literal::LcnNsDescriptionTextLiteral(f::TextLiteral {
                value_text: "\"); evil(); (\"".into(),
            }),
        });
        check(&d).unwrap();
    }

    /// The scan's two shapes, read from bytes: text that becomes code (A428-SR-01) and a stem
    /// that leaves the output directory (A428-SR-03) are refused before anything is rendered.
    #[test]
    fn the_scans_descriptions_are_refused() {
        let refusal = |mutate: &dyn Fn(&mut f::Description)| {
            let mut d = common();
            mutate(&mut d);
            read::read(&typed::to_cbor(&d)).unwrap_err()
        };
        let e =
            refusal(&|d| d.c.headers[0] = "evil_types.h\n#[used] static X: u8 = 0;\n///".into());
        assert!(e.starts_with("c.headers is [\"evil_types.h\\n#[used]"), "{e}");
        let e = refusal(&|d| d.c.stem = "../generated_victim/victim_module".into());
        assert!(
            e.starts_with("c.stem is \"../generated_victim/victim_module\", not a C identifier"),
            "{e}"
        );
        let e = refusal(&|d| match &mut d.documents[0].declarations[0] {
            f::Declaration::LcnNsDescriptionBodyDeclaration(b) => {
                b.name = "logos.thing; pub fn injected() {} pub struct rest".into();
            }
            f::Declaration::LcnNsDescriptionMethodDeclaration(m) => {
                m.name = "logos.thing; pub fn injected() {} pub struct rest".into();
            }
        });
        assert!(e.starts_with("documents[0].declarations[0].name is "), "{e}");
    }

    /// A text field of the format: its map, by the address of the map's fields, and its name.
    type TextField = (usize, &'static str);

    fn map_of(n: &'static Node) -> usize {
        match n {
            Node::Map(fields) => fields.as_ptr() as usize,
            Node::Ref(n) => map_of(n),
            _ => unreachable!("not a map"),
        }
    }

    /// A text, or a list of texts.
    fn is_text(n: &Node) -> bool {
        match n {
            Node::Text(_) => true,
            Node::List(n) | Node::Ref(n) => is_text(n),
            _ => false,
        }
    }

    /// Every text field of the format's schema, lists of texts included.
    fn format_text_fields() -> BTreeSet<TextField> {
        let mut fields = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut work = vec![f::Description::schema()];
        while let Some(n) = work.pop() {
            if !seen.insert(n as *const Node as usize) {
                continue;
            }
            match n {
                Node::Map(fs) => {
                    for x in fs.iter() {
                        if is_text(x.node) {
                            fields.insert((fs.as_ptr() as usize, x.name));
                        }
                        work.push(x.node);
                    }
                }
                Node::List(n) | Node::Ref(n) => work.push(n),
                Node::Tuple(items) => work.extend(items.iter().copied()),
                Node::Choice(arms, _) => work.extend(arms.iter().copied()),
                _ => {}
            }
        }
        fields
    }

    /// Calls `found` on each text of `v` whose schema node is a text, with its path and its field.
    /// A text the schema gives as a literal (`format`, a role, a kind) is one of the format's
    /// constants and is passed over.
    fn each_text(
        node: &'static Node,
        v: &mut Value,
        path: &str,
        field: Option<TextField>,
        found: &mut dyn FnMut(&str, TextField, &mut Value),
    ) {
        match (node, &mut *v) {
            (Node::Ref(n), _) => each_text(n, v, path, field, found),
            (Node::Text(_), Value::Text { .. }) => found(path, field.unwrap(), v),
            (Node::Map(fs), Value::Map(entries)) => {
                for (k, x) in entries.iter_mut() {
                    let k = k.as_str().unwrap();
                    let fd = fs.iter().find(|fd| fd.name == k).unwrap();
                    let at = if path.is_empty() { k.to_owned() } else { format!("{path}.{k}") };
                    each_text(fd.node, x, &at, Some((fs.as_ptr() as usize, fd.name)), found);
                }
            }
            (Node::List(n), Value::Array(xs)) => {
                for (i, x) in xs.iter_mut().enumerate() {
                    each_text(n, x, &format!("{path}[{i}]"), field, found);
                }
            }
            (Node::Tuple(items), Value::Array(xs)) => {
                for (i, (n, x)) in items.iter().zip(xs.iter_mut()).enumerate() {
                    each_text(n, x, &format!("{path}[{i}]"), field, found);
                }
            }
            (Node::Choice(arms, _), _) => {
                let arm = schema::select_arm(node, v).unwrap();
                each_text(arms[arm], v, path, field, found);
            }
            _ => {}
        }
    }

    /// [G1072] The rules are complete (Fable's review of Round A, §1). `full()` holds every text
    /// field of the format, and each of its texts, set to one that no rule passes, is refused, by
    /// its own path, except in the eight fields that have no rule: the three pins the context
    /// check compares (`read::check_context`), the free texts (a document's `source`, both
    /// literals' `value_text`), and the C values the renderer never writes.
    #[test]
    fn every_text_field_has_a_rule() {
        let (d, _) = full();
        let v0 = cbor::decode(&typed::to_cbor(&d), &DecodeOptions::STRICT).unwrap();
        let root = f::Description::schema();
        let mut texts = Vec::new();
        each_text(root, &mut v0.clone(), "", None, &mut |path, field, _| {
            texts.push((path.to_owned(), field));
        });
        let seen: BTreeSet<TextField> = texts.iter().map(|(_, field)| *field).collect();
        let missing: Vec<&str> =
            format_text_fields().difference(&seen).map(|(_, name)| *name).collect();
        assert!(missing.is_empty(), "full() has no text in these fields: {missing:?}");

        let context = map_of(f::Context::schema());
        let exempt: [TextField; 8] = [
            (context, "spec_revision"),
            (context, "hash_profile"),
            (context, "hash_suite"),
            (map_of(f::Document::schema()), "source"),
            (map_of(f::TextLiteral::schema()), "value_text"),
            (map_of(f::PlanLiteral_Tstr::schema()), "value_text"),
            (map_of(f::CMacro::schema()), "value"),
            (map_of(f::CDocMacro::schema()), "value"),
        ];
        for x in &exempt {
            assert!(seen.contains(x), "full() has no {}", x.1);
        }
        for (k, (path, field)) in texts.iter().enumerate() {
            let mut v = v0.clone();
            let mut i = 0;
            each_text(root, &mut v, "", None, &mut |_, _, x| {
                if i == k {
                    *x = Value::text("a b\n");
                }
                i += 1;
            });
            let d = reader::decode(&v).unwrap_or_else(|e| panic!("{path}: {e}"));
            match check(&d) {
                Ok(()) => assert!(exempt.contains(field), "{path} has no rule"),
                Err(r) => {
                    assert!(!exempt.contains(field), "{path} is refused: {r}");
                    // The model id is checked against the context's commitment model, and the
                    // headers as a whole.
                    let named = if *field == (context, "commitment_model") {
                        "documents[0].model_id"
                    } else if path.starts_with("c.headers[") {
                        "c.headers"
                    } else {
                        path
                    };
                    assert_eq!(r.field(), named, "{path}: {r}");
                }
            }
        }
        eprintln!("{} texts, {} fields", texts.len(), seen.len());
    }
}
