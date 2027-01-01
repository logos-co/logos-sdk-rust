//! Typed consumer client renderer (`<stem>_client.rs`) for `logos-sdk-gen`
//! (stepSDK-plan §3.5, §7.1 R5).
//!
//! For a description with a contract, a module's or an interface's, `<stem>_client.rs` emits, for that
//! contract:
//! - `CONTRACT_ROOT`, `SCHEMA_RESPONSE`, `METHOD_ROOT_<METHOD>` and `EVENT_ROOT_<EVENT>`, and
//!   `route_request()`, which asks for a route or a lease with them;
//! - `pub struct Client<T>` over a `T` that is a `logos_sdk::consumer::Route`, the default, or a
//!   `logos_sdk::lease::RouteLease` (`logos_sdk::consumer::Callee`);
//! - for every method:
//!   - `<bare>(&self, request) -> Result<Resp, Failure>` (blocking sync call),
//!   - `<bare>_async(&self, request, timeout_ms) -> AsyncCall<Resp>` (runtime-neutral future),
//!   - `prepare_<bare>(&self, request, timeout_ms, on_done) -> Result<PreparedCall, Failure>`
//!     (callback form);
//! - for every event:
//!   - `subscribe_<event>(&self, on_event, on_end) -> Result<T::Subscription, Failure>`.

use crate::model::{Description, Document, Place};
use crate::names::{camel, ident, lit, modules, split};
use crate::provider_gen::ProviderContext;
use crate::rust::ALLOWS;
use logos_sdk::common::logos::{
    SchemaCommitment, SchemaResponse, SchemaResponse_InterfaceSchemas_Item,
    SchemaResponse_SupportingSchemas_Item,
};
use logos_sdk::typed::{BoundedText, to_cbor};
use std::fmt::Write as _;

type R<T> = Result<T, String>;

fn decl_rust_path(ctx: &ProviderContext<'_>, doc: usize, qname: &str) -> R<String> {
    if let Some(p) = ctx.rust_type_at.get(&(doc, qname.to_owned(), Vec::new())) {
        return Ok(format!("t__::{p}"));
    }
    let (ns, local) = split(qname)?;
    let mut s = "t__::".to_owned();
    for m in modules(ns) {
        s.push_str(&m);
        s.push_str("::");
    }
    s.push_str(&camel(local));
    Ok(s)
}

fn method_ident(bare: &str) -> String {
    crate::names::method_ident(bare, crate::names::CLIENT_OWN)
}

/// [SPEC INTERFACE §5.1] A schema response larger than this cannot be exposed through a route.
const MAX_SCHEMA_RESPONSE: usize = 8 * 1024 * 1024;

/// [DECISIONS G1416] The contract that a client of the description is for, by its document's index: the
/// primary one, when that is a module's or an interface's. A supporting schema and the common schema are
/// no contracts, and a module binding may have interfaces only (INTERFACE l.572).
pub fn contract(d: &Description) -> Option<usize> {
    let primary = d.documents.iter().position(|x| x.place == Place::Primary)?;
    matches!(d.documents[primary].role.as_str(), "module" | "interface").then_some(primary)
}

/// Why a description has no client, and which descriptions have one instead; `None` if it has one.
pub fn no_client(d: &Description) -> Option<String> {
    if contract(d).is_some() {
        return None;
    }
    if let Some(x) = d.documents.iter().find(|x| x.place == Place::Primary) {
        return Some(if x.role == "common" {
            "the common schema is no contract, so it has no client".into()
        } else {
            format!("{} is a supporting schema and no contract, so it has no client", x.namespace)
        });
    }
    let why = "the module has no contract of its own, so it has no client";
    let interfaces: Vec<&str> = interfaces(d).map(|x| x.namespace.as_str()).collect();
    if interfaces.is_empty() {
        return Some(why.into());
    }
    let names = interfaces.join(", ");
    Some(format!(
        "{why}. Its interfaces have one each, rendered from the interface's own description: {names}"
    ))
}

fn interfaces(d: &Description) -> impl Iterator<Item = &Document> {
    d.documents.iter().filter(|x| x.place == Place::Interface)
}

/// [SPEC INTERFACE §5.1] The `logos.schema_response` of a route to the contract: its document, the
/// interfaces in (namespace, root) order and the supporting schemas in the description's, encoded as
/// common's `schemaResponse` (iface/surface.nim) is.
fn schema_response(d: &Description, primary: usize) -> R<Vec<u8>> {
    let text = |x: &Document| {
        let long = |_| format!("the document of {} is not 1 to 1048576 bytes", x.namespace);
        BoundedText::new(x.source.clone()).map_err(long)
    };
    let name = |x: &Document| {
        let long = |_| format!("the namespace {} is not 1 to 128 bytes", x.namespace);
        BoundedText::new(x.namespace.clone()).map_err(long)
    };
    let mut implemented: Vec<&Document> = interfaces(d).collect();
    implemented.sort_by(|a, b| (&a.namespace, a.root).cmp(&(&b.namespace, b.root)));
    let response = SchemaResponse {
        schema: text(&d.documents[primary])?,
        interface_schemas: implemented
            .into_iter()
            .map(|x| -> R<_> {
                Ok(SchemaResponse_InterfaceSchemas_Item {
                    commitment: SchemaCommitment { schema_root: x.root },
                    document: text(x)?,
                    namespace: name(x)?,
                })
            })
            .collect::<R<_>>()?,
        supporting_schemas: d
            .documents
            .iter()
            .filter(|x| x.place == Place::Supporting)
            .map(|x| -> R<_> {
                Ok(SchemaResponse_SupportingSchemas_Item {
                    commitment: SchemaCommitment { schema_root: x.root },
                    document: text(x)?,
                    namespace: name(x)?,
                })
            })
            .collect::<R<_>>()?,
    };
    let bytes = to_cbor(&response);
    if bytes.len() > MAX_SCHEMA_RESPONSE {
        return Err("the schema response is larger than 8 MiB".into());
    }
    Ok(bytes)
}

/// What a contract declares, by its Rust names: what a host app's bridge is written from.
#[derive(Clone, Debug)]
pub struct Facts {
    /// The contract's schema root.
    pub contract: [u8; 32],
    /// [SPEC INTERFACE §5.1] The `logos.schema_response` of a route to it.
    pub schema_response: Vec<u8>,
    pub methods: Vec<MethodFacts>,
    pub events: Vec<EventFacts>,
}

/// A method of the contract. Its types' paths begin below `<stem>_types`.
#[derive(Clone, Debug)]
pub struct MethodFacts {
    pub bare: String,
    /// The declaration's qualified name.
    pub name: String,
    pub root: [u8; 32],
    pub request: String,
    pub response: String,
    pub sensitive_request: bool,
    pub sensitive_response: bool,
}

impl MethodFacts {
    /// Whether it has a marked payload (DECISIONS G1421).
    pub fn marked(&self) -> bool {
        self.sensitive_request || self.sensitive_response
    }
}

/// An event of the contract.
#[derive(Clone, Debug)]
pub struct EventFacts {
    /// The complete event identifier.
    pub id: String,
    pub root: [u8; 32],
    pub payload: String,
}

impl EventFacts {
    /// Its name on a client.
    pub fn bare(&self) -> &str {
        event_name(&self.id)
    }
}

/// What the description's own contract declares; `None` where it has none ([`no_client`] says why).
pub fn facts(ctx: &ProviderContext<'_>) -> R<Option<Facts>> {
    let d = ctx.d;
    let Some(primary) = contract(d) else { return Ok(None) };
    let its = |doc: u32| doc as usize == primary;
    let path = |name: &str| {
        decl_rust_path(ctx, primary, name)
            .map(|p| p.strip_prefix("t__::").map(str::to_owned).unwrap_or(p))
    };
    let methods = d.surface.methods.iter().filter(|m| its(m.doc));
    let events = d.surface.events.iter().filter(|e| its(e.doc));
    Ok(Some(Facts {
        contract: d.documents[primary].root,
        schema_response: schema_response(d, primary)?,
        methods: methods
            .map(|m| {
                Ok(MethodFacts {
                    bare: m.bare.clone(),
                    name: m.name.clone(),
                    root: declaration_root(&d.documents[primary], &m.name)?,
                    request: path(&m.request)?,
                    response: path(&m.response)?,
                    sensitive_request: m.sensitive_request,
                    sensitive_response: m.sensitive_response,
                })
            })
            .collect::<R<_>>()?,
        events: events
            .map(|e| {
                Ok(EventFacts {
                    id: e.id.clone(),
                    root: declaration_root(&d.documents[primary], &e.id)?,
                    payload: path(&e.id)?,
                })
            })
            .collect::<R<_>>()?,
    }))
}

fn declaration_root(doc: &Document, name: &str) -> R<[u8; 32]> {
    let found = doc.declarations.iter().find(|x| x.name == name);
    found.map(|x| x.subtree).ok_or_else(|| format!("{name} is not declared"))
}

/// A byte string with a new source line after each of its line feeds. The escape that joins two source
/// lines drops the spaces before the second one's text, so a space there is written as a number.
pub(crate) fn byte_string(bytes: &[u8]) -> String {
    let mut o = String::from("b\"");
    let mut first = false;
    for (i, b) in bytes.iter().enumerate() {
        match b {
            b' ' if first => o.push_str("\\x20"),
            _ => o.extend(b.escape_ascii().map(char::from)),
        }
        first = *b == b'\n' && i + 1 < bytes.len();
        if first {
            o.push_str("\\\n    ");
        }
    }
    o.push('"');
    o
}

pub(crate) fn root_bytes(root: &[u8; 32]) -> String {
    let bytes: Vec<String> = root.iter().map(|b| format!("0x{b:02x}")).collect();
    format!("[{}]", bytes.join(", "))
}

/// What a route or a lease to the contract is asked for with. At the level of the client's module, so
/// that both `Client` and `Client<RouteLease>` are used beside the same names, and none of them takes a
/// name from the contract's methods.
fn asks(o: &mut String, d: &Description, primary: usize) -> R<()> {
    let doc = &d.documents[primary];
    let subtree = |name: &str| declaration_root(doc, name).map(|root| root_bytes(&root));
    let _ = writeln!(
        o,
        "/// The contract's schema root: a route or a lease is asked for by it.\n#[rustfmt::skip]\n\
         pub const CONTRACT_ROOT: [u8; 32] = {};\n\n\
         /// [SPEC INTERFACE §5.1] The `logos.schema_response` that a route to the contract carries.\n\
         #[rustfmt::skip]\n\
         pub const SCHEMA_RESPONSE: &[u8] = {};\n",
        root_bytes(&doc.root),
        byte_string(&schema_response(d, primary)?)
    );
    let its = |doc: u32| doc as usize == primary;
    let methods = d.surface.methods.iter().filter(|m| its(m.doc));
    let events = d.surface.events.iter().filter(|e| its(e.doc));
    let roots: Vec<(&str, &str, &str)> = methods
        .map(|m| ("method", m.name.as_str(), m.bare.as_str()))
        .chain(events.map(|e| ("event", e.id.as_str(), event_name(&e.id))))
        .collect();
    for (kind, name, bare) in roots {
        let _ = writeln!(
            o,
            "/// [SPEC RUNTIME §9.3.12] The declaration root of {kind} `{bare}`, for a list of\n\
             /// [`sdk__::runtime_control::logos::runtime_control::RouteAccess`].\n#[rustfmt::skip]\n\
             pub const {}_ROOT_{}: [u8; 32] = {};\n",
            kind.to_uppercase(),
            bare.replace('.', "_").to_uppercase(),
            subtree(name)?
        );
    }
    let _ = writeln!(
        o,
        "/// A request for a route or a lease to the contract, with access to all of it.\n\
         pub fn route_request() -> sdk__::lease::RouteRequest {{\n    \
         sdk__::lease::RouteRequest::new(CONTRACT_ROOT, SCHEMA_RESPONSE)\n\
         }}\n"
    );
    Ok(())
}

/// An event's name on the client: the one segment below its contract's namespace (INTERFACE §1.5), so no
/// two events of a contract have the same one.
fn event_name(id: &str) -> &str {
    id.rsplit('.').next().unwrap_or(id)
}

/// Renders `<stem>_client.rs`; `None` for a description without a contract ([`no_client`] says why).
///
/// [SPEC RUNTIME l.873-880] [DECISIONS G1416] A client is for one contract, the primary one of its
/// description. A module's surface has its interfaces' methods and events too, and a route to the
/// module's contract carries none of them (G1425).
pub fn render_client(ctx: &ProviderContext<'_>) -> R<Option<String>> {
    let d = ctx.d;
    let Some(primary) = contract(d) else { return Ok(None) };
    let its = |doc: u32| doc as usize == primary;
    let stem = &d.c.stem;

    let of = match &d.binding {
        Some(b) => format!("module {}", b.module),
        None => format!("interface {}", d.documents[primary].namespace),
    };
    let mut o = String::new();
    let _ = writeln!(
        o,
        "// {stem}_client.rs: typed consumer client for {of}, rendered by logos-sdk-gen\n\
         // from description format version 1. A sibling of {stem}_types. Do not edit."
    );
    for x in interfaces(d) {
        let _ = writeln!(
            o,
            "// Not here: the interface `{}`. Its client is rendered from its own description.",
            x.namespace
        );
    }
    let _ = writeln!(o, "{ALLOWS}\n");
    let _ = writeln!(o, "use super::{stem}_types as t__;");
    let _ = writeln!(o, "use {} as sdk__;\n", ctx.sdk);
    asks(&mut o, d, primary)?;

    let _ = writeln!(
        o,
        "/// Typed consumer client over a materialized [`sdk__::consumer::Route`], or over a\n\
         /// [`sdk__::lease::RouteLease`], which keeps the route open and makes a refused call once more.\n\
         #[derive(Clone, Debug)]\n\
         pub struct Client<T = sdk__::consumer::Route> {{\n    \
         on: T,\n\
         }}\n\n\
         impl Client {{\n    \
         /// Borrows the underlying route handle.\n    \
         pub fn route(&self) -> &sdk__::consumer::Route {{ &self.on }}\n\
         }}\n\n\
         impl Client<sdk__::lease::RouteLease> {{\n    \
         /// Borrows the underlying lease.\n    \
         pub fn lease(&self) -> &sdk__::lease::RouteLease {{ &self.on }}\n\
         }}\n\n\
         #[rustfmt::skip]\n\
         impl<T: sdk__::consumer::Callee> Client<T> {{\n    \
         /// Over a materialized route, or a lease.\n    \
         pub fn new(on: T) -> Self {{ Self {{ on }} }}\n"
    );

    for m in d.surface.methods.iter().filter(|m| its(m.doc)) {
        let bare_lit = lit(&m.bare);
        let fn_name = method_ident(&m.bare);
        let async_name = ident(&format!("{}_async", m.bare.replace('.', "_")));
        let prep_name = ident(&format!("prepare_{}", m.bare.replace('.', "_")));
        let req_ty = decl_rust_path(ctx, m.doc as usize, &m.request)?;
        let resp_ty = decl_rust_path(ctx, m.doc as usize, &m.response)?;
        let sreq = m.sensitive_request;
        let sresp = m.sensitive_response;
        let req_param =
            if sreq { format!("&sdk__::wipe::Sensitive<{req_ty}>") } else { format!("&{req_ty}") };
        let req_ref = if sreq { "request.expose()" } else { "request" };
        let resp_ret =
            if sresp { format!("sdk__::wipe::Sensitive<{resp_ty}>") } else { resp_ty.clone() };

        // Sync call
        if sresp {
            let _ = writeln!(
                o,
                "    /// Blocking call to `{}` (`{}`).\n    \
                 pub fn {fn_name}(&self, request: {req_param}) -> ::core::result::Result<{resp_ret}, sdk__::failure::Failure> {{\n        \
                 self.on.call_typed::<{req_ty}, {resp_ty}>({bare_lit}, {req_ref}, {sreq}, true).map(sdk__::wipe::Sensitive::new)\n    }}\n",
                m.bare, m.name
            );
        } else {
            let _ = writeln!(
                o,
                "    /// Blocking call to `{}` (`{}`).\n    \
                 pub fn {fn_name}(&self, request: {req_param}) -> ::core::result::Result<{resp_ret}, sdk__::failure::Failure> {{\n        \
                 self.on.call_typed::<{req_ty}, {resp_ty}>({bare_lit}, {req_ref}, {sreq}, false)\n    }}\n",
                m.bare, m.name
            );
        }

        // Async future call
        if sresp {
            let _ = writeln!(
                o,
                "    /// Asynchronous future call to `{}` (`{}`).\n    \
                 pub fn {async_name}(&self, request: {req_param}, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<{resp_ret}> {{\n        \
                 self.on.call_async_sensitive::<{req_ty}, {resp_ty}>({bare_lit}, {req_ref}, timeout_ms, {sreq})\n    }}\n",
                m.bare, m.name
            );
        } else {
            let _ = writeln!(
                o,
                "    /// Asynchronous future call to `{}` (`{}`).\n    \
                 pub fn {async_name}(&self, request: {req_param}, timeout_ms: ::core::option::Option<u64>) -> sdk__::consumer::AsyncCall<{resp_ret}> {{\n        \
                 self.on.call_async_typed::<{req_ty}, {resp_ty}>({bare_lit}, {req_ref}, timeout_ms, {sreq}, false)\n    }}\n",
                m.bare, m.name
            );
        }

        // Prepared callback call
        if sresp {
            let _ = writeln!(
                o,
                "    /// Prepares an asynchronous callback call to `{}` (`{}`).\n    \
                 pub fn {prep_name}(&self, request: {req_param}, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<{resp_ret}, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {{\n        \
                 self.on.prepare_typed::<{req_ty}, {resp_ty}>({bare_lit}, {req_ref}, timeout_ms, {sreq}, true, move |r__| on_done(r__.map(sdk__::wipe::Sensitive::new)))\n    }}\n",
                m.bare, m.name
            );
        } else {
            let _ = writeln!(
                o,
                "    /// Prepares an asynchronous callback call to `{}` (`{}`).\n    \
                 pub fn {prep_name}(&self, request: {req_param}, timeout_ms: ::core::option::Option<u64>, on_done: impl ::core::ops::FnOnce(::core::result::Result<{resp_ret}, sdk__::failure::Failure>) + Send + 'static) -> ::core::result::Result<sdk__::consumer::PreparedCall, sdk__::failure::Failure> {{\n        \
                 self.on.prepare_typed::<{req_ty}, {resp_ty}>({bare_lit}, {req_ref}, timeout_ms, {sreq}, false, on_done)\n    }}\n",
                m.bare, m.name
            );
        }
    }

    for e in d.surface.events.iter().filter(|e| its(e.doc)) {
        let fn_name = ident(&format!("subscribe_{}", event_name(&e.id)));
        let ev_ty = decl_rust_path(ctx, e.doc as usize, &e.id)?;
        let _ = writeln!(
            o,
            "    /// Subscribes to event `{}` (G339 1024 delivery bound).\n    \
             pub fn {fn_name}(&self, on_event: impl ::core::ops::Fn({ev_ty}) + Send + Sync + 'static, on_end: ::core::option::Option<sdk__::consumer::SubscriptionEndCallback>) -> ::core::result::Result<T::Subscription, sdk__::failure::Failure> {{\n        \
             self.on.subscribe::<{ev_ty}>(on_event, on_end)\n    }}\n",
            e.id
        );
    }

    let _ = writeln!(o, "}}");
    Ok(Some(o))
}
