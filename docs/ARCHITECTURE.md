# `logos-sdk-rust` Architecture Guide

> **Audience:** module authors writing a Logos module in Rust, contributors to this SDK, and reviewers who need to know what crosses the C ABI and how.
>
> **Specification baseline:** logos-lips `draft/logos-core-module-specs` at `91b1e4cd` plus the provisional `[D32]` `shared-module-host` overlay (`98328ef0` rebased onto `91b1e4cd`, awaiting spec-owner acceptance) — C mapping revision 8, Runtime Control vtable ABI v6, Invocation Context ABI v2. The SDK takes that revision from the binding descriptions of `logos-sdk-common`; every rendered file names it in its `CONTEXT` (`spec_revision`).
>
> **Companion documents:** [MODULE-KIT.md](MODULE-KIT.md) (the author's guide), [HOST-APP.md](HOST-APP.md) (the guide for an app that contains the Runtime), [R1.md](R1.md) and [R2.md](R2.md) (records of the first two build steps, as they were then), and `logos-sdk-common`'s `docs/ROUTE-LEASE.md`.

---

## Table of Contents

1. [Purpose, Scope & Position](#1-purpose-scope--position)
2. [Specification-to-Code Traceability](#2-specification-to-code-traceability)
3. [Source Layout](#3-source-layout)
4. [Build: Cargo & Nix](#4-build-cargo--nix)
5. [Code Generation (`logos-sdk-gen`)](#5-code-generation-logos-sdk-gen)
6. [The Module Author's View](#6-the-module-authors-view)
7. [Rust Specifics](#7-rust-specifics)
8. [Known Limits](#8-known-limits)
9. [Deep-Dive Documentation Index](#9-deep-dive-documentation-index)

---

## 1. Purpose, Scope & Position

### What This Repository Is

`logos-sdk-rust` lets a module author write a Logos module in Rust alone. The module is a `cdylib` that exports the module lifecycle symbols of LOGOS-MODULE-INTERFACE §2.6 itself, with no Nim runtime inside it. It also lets an app in Rust contain the Logos Core Runtime and call modules. It has three crates:

- **`logos-sdk`** (`crates/logos-sdk`): the runtime every module links. It holds the ABI mirror of `logos_types.h`, a Logos deterministic CBOR codec, a schema validator, failures and per-thread diagnostics, response allocation and call arenas, the wipe and `Sensitive<T>`, the panic policy, the two provider modes (shared and confined), the confined executor, blocking lanes, a service thread, and the consumer (`RouteSet`, `Route`, typed calls and subscriptions).
- **`logos-sdk-gen`** (`crates/logos-sdk-gen`): a command-line renderer. It reads a binding description (`.lcnbd`) and writes Rust source: types and codecs, the provider traits and dispatch, a typed client, the exported C symbols, and the export lists. From a `.bridge` file it writes a host app's bridge.
- **`logos-runtime`** (`crates/logos-runtime`): a safe wrapper of the six Host Embedding functions of `liblogos_runtime` [SPEC RUNTIME §13]. Only an app links it.

The repository also holds two Nix functions: `lib.mkLogosRustModule`, which builds and checks a module in the author's own flake, for the host or for Android and iOS, and `lib.mkLogosRustHostBridge`, which makes an app's bridge.

### What It Is Not

- **Not a Runtime.** It implements no Runtime, loader, transport or daemon. The core (`logos-core-nim`) loads the module and hands it the Runtime's bindings at `_MODULE_init`. The core appears here only in the end-to-end check, through `logosd-nim`.
- **Not a contract compiler.** The renderer formats and never derives: the type graph, encoding plans, schema roots, call-surface descriptor, configuration roots and symbol names all come from the binding description that `lcn-common describe` (in `logos-sdk-common`) produces from the CDDL contract. The Rust SDK contains no BLAKE3 code; `blake3` appears only as the hash-suite name it checks in a description's context.
- **Not dependent on outside crates.** `Cargo.lock` lists only workspace packages. There is no `serde`, `libc`, `zeroize`, async runtime or proc-macro crate; the CBOR codec and the wipe are the SDK's own. `crates/logos-sdk/Cargo.toml` requires that a new dependency go to planning first.
- **Not published to crates.io** (`publish = false` in the workspace manifest). Modules take it from Git through Nix.

### Position Relative to `logos-sdk-common` and the Core

```mermaid
flowchart TB
  subgraph Common["logos-sdk-common (flake input, v0.1.13)"]
    DESCRIBE["lcn-common describe\n(CDDL -> .lcnbd binding description)"]
    TYPESH["logos_types.h\n(INTERFACE §5.2)"]
    VECTORS["oracle CBOR vectors,\ncanonical export lists,\nlcn-conform, mobile-audit, NDK"]
    COMMONDESC["logos_common.lcnbd\n(common schema surface)"]
  end

  subgraph ThisRepo["logos-sdk-rust"]
    GEN["logos-sdk-gen render\n(crates/logos-sdk-gen)"]
    SDK["logos-sdk runtime\n(crates/logos-sdk)"]
    HELPER["lib.mkLogosRustModule\n(nix/mkLogosRustModule.nix)"]
  end

  subgraph Module["A Rust module (cdylib)"]
    RENDERED["src/generated/*\n(types, provider, client, module, .map/.exports)"]
    AUTHOR["author code\n(#![deny(unsafe_code)])"]
  end

  subgraph Core["logos-core-nim (via logosd-nim in tests)"]
    LOADER["Loader / logos-module-host\n(dlopen, _MODULE_init with Runtime vtables)"]
  end

  DESCRIBE -->|".lcnbd"| GEN
  COMMONDESC -->|"vendored, checked byte-equal"| SDK
  TYPESH -->|"layout checks only"| SDK
  VECTORS -->|"checks only"| HELPER
  GEN --> RENDERED
  SDK --> RENDERED
  AUTHOR --> RENDERED
  HELPER -->|"builds + checks"| Module
  LOADER -->|"loads, binds Runtime Control,\ninvocation access, publish"| Module
```

`logos-sdk-common` enters only as a flake input (`flake.nix`, `logos-sdk-common.url = "github:logos-co/logos-sdk-common"`); `nixpkgs` follows common's. What the build and checks take from it:

| From `logos-sdk-common` | Used for |
|---|---|
| `logos_common.lcnbd` (the common schema surface, INTERFACE §5) | Vendored as `crates/logos-sdk/src/generated/logos_common.lcnbd`, embedded as `COMMON_DESCRIPTION`; its context is the SDK's pins (`crates/logos-sdk-gen/src/read.rs`). `goldensCurrent` checks it is byte-equal to common's. |
| Common and Runtime Control descriptions | Rendered into `crates/logos-sdk/src/generated/logos_types.rs` and `logos_runtime_control_types.rs`, committed and re-checked. |
| `logos_types.h` | The `layout-*`, `golden-layout-*`, `exports-*` and `abi-host-*` checks. Not used by a module build. |
| Oracle vectors (`tests/vectors/cbor/decode.json`) | The `oracle` check of the CBOR decoder. |
| Packaged `.lcnbd` descriptions and their canonical `.exports`/`.map` lists | The goldens, and the check that rendered export lists equal common's. |
| `lcn-common`, `lcn-conform`, `android-ndk`, `mobile-audit` | `describe --check`, conformance of built modules, Android builds, phone audits. |

The core is not linked. No crate has a `build.rs`, a `links` key or a `-l` flag. The flake also locks `logos-sdk-nim` (`v0.2.4`) and `logosd-nim` (`v0.2.3`, which brings `logos-core-nim` `v0.2.3`): they build Nim fixture modules and run the `hosted` check, where Rust and Nim modules call each other under a real `logosd`.

---

## 2. Specification-to-Code Traceability

Section numbers are those of the specifications at `91b1e4cd`.

| Specification section | What the SDK does | Where |
|---|---|---|
| INTERFACE §2.6 Module Lifecycle Symbols | Generated `extern "C"` symbols forwarding to the `Hooks` trait | `<stem>_module.rs` (rendered), `crates/logos-sdk/src/module.rs` |
| INTERFACE §2.4 Method Mapping, §2.5 Event Type Mapping | `_CALL_` entries with C parameters; typed events | `<stem>_module.rs`, `<stem>_types.rs` (`pub mod C`), `convert.rs` |
| INTERFACE §2.7 Memory Management, §2.7.1 Response Owners, §2.7.2 Generated Typed Response Cleanup | Dispatch response blocks freed by `_MODULE_free`; call arenas behind a `logos_response_owner_t` | `alloc.rs`, `arena.rs` |
| INTERFACE §2.8 Native ABI Concurrency | Shared mode (handlers on the caller's thread) and confined mode (one module thread) | `provider.rs`, `async_provider.rs`, `executor.rs` |
| INTERFACE §2.9 Asynchronous Invocation (§2.9.1 Consumer Calls, §2.9.2 Provider Completion, §2.9.3 Protected Invocation Context) | `AsyncCall<T>`, prepared calls; `_MODULE_async_api` with `submit` and `request_cancel`; `Invocation` | `consumer.rs`, `async_provider.rs` |
| INTERFACE §1.2.1, §1.4.1 Sensitive Payloads | `Sensitive<T>` in generated signatures; wiping of buffers, failures and decoder scratch | `wipe.rs`, `failure.rs`, `cbor/` |
| INTERFACE §4.4 Deterministic CBOR, §4.5 Validation, §4.5.1 Value Nesting | The codec and the description-driven validator | `cbor/`, `schema.rs`, `typed.rs` |
| INTERFACE §4.6 Contract Outcomes and Invocation Failures | `Failure`, ten `ErrorCode`s, normalization before the ABI | `failure.rs` |
| INTERFACE §5.1, §5.2 Common Schema Surface and `logos_types.h` | The `abi` mirror and the rendered common types | `abi.rs`, `generated/logos_types.rs` |
| RUNTIME §7.3 Module Event Publishing, §7.3.1 Invocation-Scoped Events | `Services::publish`, `publish_scoped`; the confined publisher thread | `provider.rs`, `executor.rs` |
| RUNTIME §7.5 Calling Other Modules, §9.3.13 Route Establishment And Renewal | `RouteSet::open_route` (`establish_route` + `materialize_route`), `renew_route` / `renew_route_response` (`? session`), `connect_remote` (remote RC binding), `close_route`; `request_key` | `consumer.rs` |
| RUNTIME §8.1 Module Initialization Inputs | Checks of the init input before the author's `init` | `provider.rs`, `async_provider.rs` |
| RUNTIME §10.1 Module Failure and Restart | One `report_failure` after a caught panic | `panic.rs`, `report.rs` |
| CONFIGURATION §6 Startup Delivery, §8 Live Reconfiguration | Typed configuration at `init`; `apply_configuration` for live configuration | rendered `<stem>_provider.rs`, `provider.rs` |
| SYSTEM BCP §6 Module Kit (informative) | The repository as a whole: generator, bindings, runtime library, template, build and test integration, documentation | — |

---

## 3. Source Layout

| Path | Role |
|---|---|
| `crates/logos-sdk/src/abi.rs` | Mirror of every typedef, struct, union, function pointer and constant of `logos_types.h` at C mapping revision 8; `pub mod c` gives the C names. |
| `crates/logos-sdk/src/cbor/` | Logos deterministic CBOR: strict decoder and canonical encoder. |
| `crates/logos-sdk/src/schema.rs`, `typed.rs`, `convert.rs` | The validator over description tables; codec traits (`Encode`, `FromValid`, `Typed`), bounded text and bytes; C ↔ value conversion. |
| `crates/logos-sdk/src/failure.rs`, `diag.rs` | Failures and their normalization; per-thread diagnostic buffers. |
| `crates/logos-sdk/src/alloc.rs`, `arena.rs`, `wipe.rs` | Response blocks, call arenas and response owners; `secure_zero`, `Wipe`, `Sensitive<T>`. |
| `crates/logos-sdk/src/panic.rs`, `report.rs` | The catch at every entry, the failed state, the panic hook; the prepared `report_failure`. |
| `crates/logos-sdk/src/module.rs`, `bindings.rs` | The `Hooks` trait the exported symbols call; `Unimplemented`; the Runtime's bindings. |
| `crates/logos-sdk/src/provider.rs` | Shared mode: `SharedHooks`, `ModuleInit`, `Services`. |
| `crates/logos-sdk/src/async_provider.rs`, `executor.rs`, `lanes.rs`, `service.rs`, `threads.rs` | Confined mode: `ConfinedHooks`, `Invocation`, the single-thread executor and publisher, blocking lanes, the service thread. |
| `crates/logos-sdk/src/consumer.rs` | `RouteSet`, `Route`, `Subscription`, `PreparedCall`, `AsyncCall<T>`, `RemoteBinding`, request keys. |
| `crates/logos-sdk/src/lease_term.rs` | A route lease's decisions as plain values, without I/O: what is left on two clocks, when a renewal is due, the pause, what an answer means. |
| `crates/logos-sdk/src/lease.rs` | `RouteLease`, its futures and its subscriptions. `lease_mock.rs` and `lease_tests.rs` are its tests, against a mock Runtime. |
| `crates/logos-sdk/src/host.rs`, `host/` | What a host app's bridge stands on. `host.rs`: the builder, the states, what may not wait, the module's symbols. `run.rs`: one run of the bridge's module, its routes and their threads. `call.rs` and `event.rs`: calls and subscriptions. `tests.rs`: its tests, against the lease's mock Runtime. |
| `crates/logos-runtime/src/` | `lib.rs`: the wrapper of the six functions. `stand_in.rs` and `tests.rs`: its tests, with functions of their own under the six names. |
| `crates/logos-sdk/src/generated/` | The vendored common description and the rendered common and Runtime Control types. |
| `crates/logos-sdk/tests/` | Both modes entered through their ABI hooks against a mock Runtime; the panic-hook tests and their abort probe (`examples/panic_abort.rs`). |
| `crates/logos-sdk-gen/src/` | `main.rs` (CLI), `read.rs` and `reader.rs` (the description reader, itself rendered into `generated/`), `rules.rs` (the rule for each name), `model.rs`, `rust.rs`, `provider_gen.rs`, `client_gen.rs`, `names.rs`; `bridge_read.rs` and `bridge_gen.rs` for a host app's bridge. |
| `tests/modules/*` | Ten test modules, each a `cdylib`: shared mode `meter`, `shapes`, `tuner` (live configuration), `metrics-only`, `idle`, `coverage`, `watch` (a consumer, with a route lease); confined mode with `_MODULE_async_api` `sensor`, `conform-probe` and `watch-confined` (a route lease on a module's thread). |
| `tests/goldens`, `tests/goldens-2021`, `tests/sdk-path`, `tests/sdk-reexport` | The renderer's output for every packaged description, compiled in editions 2024 and 2021 and under `--sdk-path`. |
| `tests/abi-probe`, `tests/c` | A test library with C entries over the runtime, and C hosts (`abi_host.c`, `exports_host.c`). |
| `tests/hosted/test_hosted.py` | The end-to-end run under `logosd`, `logosctl` and `logos-module-host`. |
| `tests/host-bridge` | A generated bridge and one with awkward names (`rendered/`), and the first one's tests against the mock Runtime. |
| `tests/host-rows` | A generated bridge in the real core, with its authority. Each row is a process (`rows/src/main.rs`). |
| `examples/host-app` | The guide's app, with a flake of its own. |
| `tools/sdk-checks` | Layout probes, oracle vectors, decoder and validator differential runs. |
| `tools/logos-module-check.py`, `tools/logos-rust-lint.py` | Checks of a built library and of an author's sources. |
| `nix/mkLogosRustModule.nix`, `nix/mobile.nix`, `nix/build-ios-module.sh` | The packaging helper; Android (a derivation) and iOS (an app that runs Xcode). |
| `nix/cbor_verdicts.nim`, `nix/desc_tools.nim` | The Nim side of the differential runs and the C headers of rendered contracts, built inside common's `lcn-common` derivation. |
| `nix/host-bridge.nix` | `lib.mkLogosRustHostBridge`. |
| `template/` | A module skeleton (not a workspace member). |

---

## 4. Build: Cargo & Nix

### Cargo Workspace

The workspace (`Cargo.toml`, resolver 3) has 20 members: the three crates, `tools/sdk-checks`, `tests/host-bridge`, the four golden crates, `tests/abi-probe`, and the ten test modules. Shared settings:

- Edition 2024; `rust-version = "1.85"` (edition 2024's first release); licence `MIT OR Apache-2.0`; every crate has the version of the last release tag.
- `panic = "unwind"` in both the release and dev profiles, so the SDK's catch can keep the failed state (§7.3).
- Lints: `unsafe_op_in_unsafe_fn = "deny"`, `missing_debug_implementations = "warn"`, `clippy::undocumented_unsafe_blocks = "warn"`; flake builds set `RUSTFLAGS="-D warnings"`.
- One feature, `logos-sdk/test-hooks`, for failure injection in the SDK's own tests. No crate has a `build.rs`.

### Nix Flake

The flake defines `x86_64-linux`, `aarch64-linux` and `aarch64-darwin`. Toolchains come from `rust-overlay`: Rust 1.100.0 builds and lints, Rust 1.85.0 proves the minimum version. Cargo always runs `--offline --locked`.

| Output | Contents |
|---|---|
| `packages` | `default` (the workspace built and tested on 1.100.0), `msrv` (the same on 1.85.0), `logos-sdk-gen`, `logos-module-check`, `logos-rust-lint`, `descriptions`, `rendered`, `desc-tools`, `kit-verdicts`, `abort-probe`, `nim-fixtures`, `host-rows`; on x86_64 Linux also `meter-module-android-x86_64` and `-arm64`. |
| `apps` | `build-ios-meter-module` (aarch64-darwin only). |
| `lib.mkLogosRustModule` | The packaging helper (below). |
| `lib.mkLogosRustHostBridge` | A host app's bridge: the Rust sources, and the `.bridge` file for its rules ([HOST-APP.md](HOST-APP.md)). |
| `checks` | `test-1.100.0`, `test-1.85.0`, `fmt`, `clippy`, `rustLint`, `goldensCurrent`, `layout-*`, `golden-layout-*`, `exports-*`, `oracle`, `differential`, `validators`, `abi-host-*`, `conform-*`, `module-check-*`, `hosted`, `guide`, `hostExample`, `hostRows`, and the planted-symbol and Android builds (§7.8). |
| `devShells.default` | The lint toolchain. |

CI runs `nix flake check` for every push (`.github/workflows/ci.yml`), on `ubuntu-latest` (x86_64-linux) and `macos-latest` (aarch64-darwin). At night, and on demand, it runs `cargo miri test -p logos-sdk` on a pinned nightly Rust (`nightly.yml`), on `master`'s newest commit unless a nightly has passed there. Each push's run shows a warning when the last night was not green. `aarch64-linux` has no CI job.

### `lib.mkLogosRustModule`

A module flake calls `logos-sdk-rust.lib.mkLogosRustModule` with its source, `moduleName`, `libName`, export list (`exportsFile`), and optionally `descFile`, `asyncApiSymbol`, `placement`, `sharedRuntime`, `cargoLock`, `lintSrcDir`, `profile`, `tests` and a phone `target`. On the host it:

- links Linux libraries with `-Wl,-z,defs`;
- drops rustc's own export list (version script on Linux, `-exported_symbols_list` on macOS) and passes the module's list instead, so a dependency's `#[no_mangle]` function cannot leak into the exports;
- runs `logos-module-check` on the result and, given `lintSrcDir`, `logos-rust-lint` on the sources;
- exposes `lcn-conform check` as `passthru.conformCheck`, a separate derivation built on request when `descFile` is given.

With a `target` it builds for a phone instead (§7.7).

---

## 5. Code Generation (`logos-sdk-gen`)

### Input: the Binding Description

The author does not hand CDDL to this SDK. `lcn-common describe --out:generated --module:<name> contracts/<name>.cddl` (in `logos-sdk-common`) canonicalizes the contract, computes its identities, and writes a binding description: Logos deterministic CBOR, format `logos-binding-description`, version 1. The renderer reads it in a fixed order (`read.rs`): a strict CBOR decode; `format`, then `version`, by name; the format's schema; every name against its rule (`rules.rs`, G1072); the model; then the context, field by field, against the SDK's pins (spec revision, commitment-model revision, hash profile, hash suite, common root, C mapping revision). A description from another revision is refused, not rendered.

The format types every name as plain text, and the renderer writes names into Rust source, file names and export lists. So before anything is rendered, each text field of the description is checked against the rule for its kind: a schema field name, a qualified schema name (a namespace, a bare method name and an event name at most 128 bytes), a module name, a C identifier (the stem among them, so the rendered files stay in `--out`), a C type, a def key, an arm label, the two header names, and a document's `model_id`, which must be the context's commitment model. A refusal names the field by its path in the format, as `c.defs[3].members[0].ctype`. A description that `describe` wrote always passes. Free text (a document's source, a literal's text) is only ever written as an escaped string literal.

The reader does not check that the description's numbers agree: a request member's parameter, a node's document, a definition's index. A description whose numbers do not agree stops the renderer at a lookup; `main.rs` takes that as a refusal that names the place, exit status 1, and writes nothing, for the files are written only after all of them are rendered (A428-SR-13). A fault of the renderer's own stops it the same way, so the refusal names both causes; with `RUST_BACKTRACE` set, Rust's own report comes first.

```bash
logos-sdk-gen render [--out DIR] [--sdk-path PATH] [--async-api] [--check] FILE.lcnbd
```

`--sdk-path` names the SDK in generated code (default `::logos_sdk`), for crates that reach it through a re-export. `--async-api` adds `_MODULE_async_api` to the module file and both export lists. `--check` writes nothing and fails, naming each stale file.

### Outputs

| File | Contents |
|---|---|
| `<stem>_types.rs` | Types (map → struct, choice → enum, arrays, bounded text and bytes, newtypes, boxed back-edges), each with `Encode`, `FromValid`, `Wipe` and `Typed`; `Event` for events; schema tables; `CONTEXT`; `EXPORTS`; `pub mod C`, the `repr(C)` mirror with each method's function type. |
| `<stem>_probe.rs`, `<stem>_probe.c` | The two sides of the layout probe. |
| `<stem>_provider.rs` | The `Provider` and `ConfinedProvider` traits, C ↔ value converters, `Runtime<M>` and `ConfinedRuntime<M>`. |
| `<stem>_client.rs` | For the description's primary contract, a module's or an interface's (G1416): a typed `Client` with `<m>`, `<m>_async`, `prepare_<m>`, `subscribe_<event>`; beside it `CONTRACT_ROOT`, `SCHEMA_RESPONSE`, `METHOD_ROOT_<M>`, `EVENT_ROOT_<E>` and `route_request()`. |
| `<stem>_module.rs` | The exported symbols (§6.2). |
| `<stem>.exports`, `<stem>.map` | The macOS export list and the version script (`local: *`). |

Generated code is plain source, not macro output: it is what a derive macro would write, so the SDK needs no proc-macro crate. Each file starts with an `#![allow(...)]` list so it compiles cleanly under stricter crate lints, and modules include it under `#[rustfmt::skip]`.

### What the Renderer Does Not Do

It computes no hash. Schema roots, the call-surface descriptor (for example the `CALL_SURFACE` bytes in a rendered module file) and configuration roots are copied from the description. The client's `SCHEMA_RESPONSE` is encoded from the documents that the description carries; a test compares it and every root in a client with common's own. The roots therefore always equal what `lcn-common` computed from the mirrored spec text, and the Rust SDK cannot drift from it.

### Names

Method identifiers that would clash with the SDK's own get a trailing `_`: `init`, `destroy`, and (only for a module with live configuration) `apply_configuration` in the provider traits and dispatch; `new`, `route` and `lease` on the client (`names.rs`). `route_request()` and the constants stand in the client's module, not on the type, so they take no name from a contract. The wire name stays the contract's.

### Self-Hosting and Freshness

The renderer's own description reader is rendered output (`crates/logos-sdk-gen/src/generated/`), and `goldensCurrent` checks that rendering it again gives the same file. The same check re-renders every golden, the `--sdk-path` golden, the SDK's two rendered type files and the two `--async-api` module files, runs `lcn-common describe --check` on every description, and compares each binding's export lists with common's canonical ones.

---

## 6. The Module Author's View

### A Minimal Module

The template (`template/src/lib.rs`) keeps author code free of `unsafe` and confines the generated glue to one module:

```rust
#![deny(unsafe_code)]

#[allow(unsafe_code)]
#[rustfmt::skip]
mod generated {
    pub mod my_module_types;
    pub mod my_module_provider;
    pub mod my_module_module;

    // Shared mode:
    pub type Hooks = logos_sdk::provider::SharedHooks<
        my_module_provider::Runtime<crate::MyModule>,
    >;
}
```

(In the template these lines are comments until the author has a contract.) A working shared-mode provider, from `tests/modules/meter-module/src/lib.rs`:

```rust
pub type Hooks = logos_sdk::provider::SharedHooks<meter_module_provider::Runtime<imp::Meter>>;

impl Provider for Meter {
    fn init(init: ModuleInit) -> Result<Self, Failure> {
        Ok(Meter { services: init.services, state_dir: init.state_dir, reads: AtomicU64::new(0) })
    }

    fn read(&self, request: ReadRequest) -> Result<ReadResponse, Failure> { /* ... */ }
}
```

A confined module names `ConfinedHooks<ConfinedRuntime<M>>`, renders with `--async-api`, may hold `!Send` state, and writes handlers as futures (`tests/modules/sensor-module/src/lib.rs`):

```rust
fn configure(self: Rc<Self>, _inv: Invocation, request: ConfigureRequest)
    -> Pin<Box<dyn Future<Output = Result<ConfigureResponse, Failure>> + 'static>>
```

### Exported Symbols

`<stem>_module.rs` defines every symbol of the description's export list as `#[unsafe(no_mangle)] extern "C"` with the header's signature: `logos_<module>_MODULE_{name, init, destroy, call_surface, dispatch, free}`, `logos_<module>_CALL_<ns>_<Method>` per method, `_MODULE_apply_configuration` for a module with live configuration, and `_MODULE_async_api` when rendered with `--async-api`. `_MODULE_name` and `_MODULE_call_surface` return description data; every other symbol forwards to `<Hooks as logos_sdk::module::Hooks>`, which `SharedHooks` and `ConfinedHooks` implement.

### Lifecycle

```mermaid
sequenceDiagram
  autonumber
  participant RT as Runtime (core Loader or Module Host)
  participant SYM as Generated symbols (<stem>_module.rs)
  participant SDK as logos-sdk (SharedHooks / ConfinedHooks)
  participant M as Author's module

  RT->>SYM: _MODULE_init(input, out_context)
  SYM->>SDK: Hooks::init
  SDK->>SDK: check ABI versions, sizes, Runtime Control,<br/>invocation access, publish, configuration, state_dir
  SDK->>M: Provider::init(ModuleInit) under catch
  M-->>SDK: Ok(module) / Err(Failure)
  SDK-->>RT: LOGOS_OK + context, or a normalized failure

  RT->>SYM: _MODULE_dispatch(context, method, request CBOR)
  SYM->>SDK: decode + validate request
  SDK->>M: handler(request) (caller's thread, or module thread when confined)
  M-->>SDK: Result<Response, Failure>
  SDK-->>RT: encoded, checked response block (freed by _MODULE_free)

  opt live configuration
    RT->>SYM: _MODULE_apply_configuration(context, config)
    SDK->>M: Provider::apply_configuration(typed config)
  end

  RT->>SYM: _MODULE_destroy(context)
  SDK->>M: destroy, then Drop
  SDK->>SDK: join SDK threads, end binding uses,<br/>close RouteSets, release prepared calls
```

- **Init** (RUNTIME §8.1). `SharedHooks::init` and `ConfinedHooks::init` check the init input in a fixed order (ABI version and size, the Runtime Control binding including `schema_root == EXPECTED_RC_SCHEMA_ROOT` before any RC call, invocation access, `publish` when the module declares events, the configuration bytes, a UTF-8 `state_dir`) and that configuration is present exactly when the module declares a configuration schema. On any mismatch, `*out_context` is written null and the corresponding error (`LOGOS_ERR_VERSION_MISMATCH` for ABI/schema-root mismatches) is returned. Only then does it call the author's `init`, which receives `ModuleInit { services, state_dir, configuration, configuration_revision }`; a configured module also receives its typed, validated configuration (CONFIGURATION §6). In confined mode `init` runs on the module thread.
- **Dispatch.** `_MODULE_dispatch` decodes and validates the request against the description's tables, calls the handler, then encodes the response and validates it before it crosses the ABI. A typed `_CALL_` entry converts the C arguments to values, validates them, and returns the response in a call arena (§7.1).
- **Asynchronous providers** (INTERFACE §2.9.2, §2.9.3). In confined mode `ConfinedHooks` exports a static `LogosAsyncProviderApi { submit, request_cancel }`. An invocation already cancelled when it arrives is answered `CANCELLED` before dispatch. Handlers see an `Invocation` with `is_cancelled`, a `cancelled()` future, cancel hooks, the caller, `publish_scoped` and completion.
- **Events** (RUNTIME §7.3, §7.3.1). `Services::publish` publishes instance-wide; `publish_scoped` publishes in the current invocation's scope. In confined mode `publish` enqueues to a publisher thread bounded at 64 events or 1 MiB and answers `NOT_READY` when full; `publish_async` waits for the Runtime's answer.
- **Live configuration** (CONFIGURATION §8). `Provider::apply_configuration` exists only for a module with live configuration; the default answers that the module does not support it.
- **Destroy.** Confined mode follows a five-step order: cancel outstanding invocations; run the author's `destroy` on the module thread; close the lanes and wait up to 2 s for remaining invocations, completing survivors `NOT_READY`; drain the publisher; drop the module value on the module thread, then join the SDK's threads, end the uses of the Runtime's bindings, close open `RouteSet`s and release the SDK's prepared calls. In shared mode `destroy(self)` takes the module, so the author's `destroy` and `Drop` run first, then the rest.

### Calling Other Modules

A module that consumes another contract opens routes through Runtime Control (RUNTIME §7.5, §9.3.13):

- `RouteSet::new(services)` (or `new_confined`) wraps the module's Runtime Control binding.
- `open_route(contract_root, schema_cbor, cardinality, on_route_end)` calls `establish_route` with a fresh `request_key` and then `materialize_route` for each route, giving `Route` handles. The generated client's module has the contract root and the schema bytes; `open(RouteRequest)` takes both as its `route_request()`. `renew_route` and `close_route` are explicit.
- `set.lease(RouteRequest)` gives a `RouteLease`, which keeps one route usable under `logos-sdk-common`'s ROUTE-LEASE.md (R1–R12): it renews, moves its subscriptions to a new handle, and opens the route again once it is gone.
- A rendered `Client::new(on)` gives typed `<m>`, `<m>_async`, `prepare_<m>` and `subscribe_<event>` over a `Route` or a `RouteLease` (the sealed trait `Callee`).
- `connect_remote(endpoint, root)` gives a `RemoteBinding`, and `RouteSet::over(&binding)` a set over it. The binding's release ends its leases and closes its sets first.

Calls go through the materialized route's own functions, not through Runtime Control: Runtime Control establishes and renews the route, and the request and response travel over the route to the provider (a direct call, or the local or remote transport the Runtime selected). A request key is `rs-` followed by 128 random bits from the operating system (`arc4random_buf` on Apple, Android and the BSDs, `getentropy` on Linux), with a counter and clock fallback.

---

## 7. Rust Specifics

### 7.1 Memory & Ownership Across the ABI

- **Dispatch responses** (INTERFACE §2.7) are copied into a C-allocator block with a 16-byte length header. `_MODULE_free` zeroes and frees it, from any thread; a null pointer is a no-op. `malloc`, `calloc` and `free` are declared `extern "C"` directly, without `libc`.
- **Typed `_CALL_` responses** (INTERFACE §2.7.1, §2.7.2) live in a `CallArena` of zeroed, 16-byte-aligned C-allocator blocks. On success `into_owner()` returns a `logos_response_owner_t` whose release frees the whole chain on any thread; on failure the arena is dropped before the call returns; empty outputs point to static storage.
- **Inputs** with null text, counts above `i32::MAX`, or a nonzero length with a null pointer are refused.
- **Diagnostics** for a `logos_result_t` (message and detail) live in per-thread fixed buffers, zeroed at each entry and at thread exit, and valid until the next entry on that thread.
- **Route-call responses** are copied out and the Runtime's buffer is released through the route's `release_response`.

### 7.2 Marked (`_sensitive`) Payloads

INTERFACE §1.2.1 and §1.4.1 require that a marked payload not survive in memory or reach a log. The SDK uses its own `secure_zero` (volatile writes and a compiler fence) instead of a crate. `Vec<u8>` and `String` are wiped to their capacity. `Sensitive<T>` wipes on drop, prints no value in `Debug` and has no `Display`; generated traits and clients take and return `Sensitive<T>` for marked requests and responses. Failures wipe their message and detail on drop, response blocks and arena blocks are zeroed before they are freed, and the decoder wipes its scratch buffers.

### 7.3 Errors & Panics

- **Failures** (INTERFACE §4.6). `ErrorCode` covers the ten Logos codes; `LogosErrorCode` is a transparent integer, so an unknown code is representable, and an unknown provider status becomes `MODULE_ERROR`. Before a failure crosses the ABI its message is clipped to 512 bytes at a UTF-8 boundary, and a malformed failure (an `OK` code, a NUL, a detail anywhere but on `INVALID_PARAMS`) becomes a bare `MODULE_ERROR`.
- **Panics.** Both profiles unwind. Every exported entry, trampoline and SDK thread runs under `catch` (`catch_unwind`). A caught panic answers `MODULE_ERROR` with the fixed text "panic in `<method>`", marks the instance failed (every later call answers `MODULE_ERROR`), and submits one prepared `report_failure` to Runtime Control (RUNTIME §10.1). A panic in `init` fails `init` without a report; one in `destroy` is logged and destroy completes. The panic's payload is never read.
- **The panic hook.** Rust's default hook would print the panic message, which can hold a marked value, to standard error. The first `catch` installs the SDK's own hook for this `cdylib`: it prints the location and a fixed text for panics inside `catch` or on SDK threads, and leaves other panics to the previous hook. Threads the author starts are covered only after `guard_thread()`, or for the whole library with `HookScope::WholeLibrary`; a hook the author installs later needs `reinstall_panic_hook`.
- **What cannot be caught** ends the process: a crate built with `panic = "abort"`, a panic during unwinding, a stack overflow, an allocation failure. A module built to abort still conforms but loses its `MODULE_ERROR` answers, reports, teardown and wipes; it belongs in a process of its own, and the `hosted` check proves an aborting module ends only its own Module Host. Phone builds must unwind.
- **Broken ABI preconditions** (a caller that breaks the header's contract) are not module failures: the SDK writes one line to standard error and aborts.

The exported functions are `extern "C"`, not `"C-unwind"`. Since Rust 1.81 a panic unwinding out of an `extern "C"` function aborts; the SDK does not rely on that, because nothing unwinds past its `catch`.

### 7.4 Threading & Async

| Mode | Who runs the author's code | SDK threads |
|---|---|---|
| **Shared** (`SharedHooks`) | The Runtime's calling thread; the module type is `Send + Sync + 'static` | At most one per instance: a lazy service thread `lcn-svc-<name>` for handed-off releases and deferred reports |
| **Confined** (`ConfinedHooks`) | One module thread `lcn-mod-<module>` running the SDK's single-thread executor (`std::task::Wake`); the module may be `!Send` | The module thread, a publisher thread `lcn-pub-<module>`, blocking lanes, the service thread |

- **Posting.** `Poster` (`Send + Clone`) posts closures onto the module thread; posts are refused after destroy.
- **Blocking lanes** run blocking work off the module thread: named pools `lcn-lane-<name>-<i>` with `workers` (default 2), `queue_bound` (default 64), `Wait` or `Refuse` when full, and `Join` or `Detach` at close.
- **Consumers.** Each subscription gets its own delivery thread `lcn-sub-<id>`, with a queue of 1,024 events. `AsyncCall<T>` is a runtime-neutral future: it works on the confined executor, `tokio`, or any `Waker`-based executor. A synchronous route call from the confined module thread is refused with `NOT_READY`, so the module thread never blocks on another module.
- **Route leases.** One renewal or open runs at a time. A use that may block runs it on its own thread. On a module thread it is a prepared Runtime Control call, and `materialize_route`, which has no asynchronous form, runs on a thread that the instance knows and its stop waits for. `on_replaced` and `on_end` run on the module thread in confined mode, and never under a lock of the SDK's.
- The SDK has no async-runtime dependency; the confined executor is its own.

### 7.5 FFI & ABI Boundaries

- **Header.** `abi.rs` mirrors `logos_types.h` (INTERFACE §5.2) at C mapping revision 8 (`logos_value_commitment_t`, tagged-union `logos_caller_view_t` with `LOGOS_CALLER_ADMISSION`, `logos_runtime_control_vtable_t` with `schema_root`). The `layout-*` checks generate a C probe from the Rust mirror, compile it against common's header with `_Static_assert`s, diff the figures, and require that every type and macro of the header is covered. The probe guards data layout, not function signatures.
- **ABI versions** are checked exactly and struct sizes at least to the version's extent: the Runtime Control vtable at version 6 (plus exact `schema_root` equality against `EXPECTED_RC_SCHEMA_ROOT`), the init input and route vtable at version 3, the invocation context at version 2 (rejecting `LOGOS_CALLER_ADMISSION` unless the provider opted into `accepts_admission_reference: true`), and the async call and async provider at version 1.
- **Symbols.** Only generated code and the SDK use `#[unsafe(no_mangle)]` and `extern "C"`. What a library exports is decided at the link by the module's own list (version script on Linux and Android, export list on macOS and iOS), never by rustc's list; the planted-symbol checks build a module with a stray `#[no_mangle]` function in the SDK crate and require that it is not exported.

### 7.6 `unsafe` Code

Author code carries `#![deny(unsafe_code)]`, and only `mod generated` is allowed `unsafe`. `logos-rust-lint` refuses `unsafe`, `extern "C"`/`"C-unwind"`, `no_mangle` and `allow(unsafe_code)` outside `generated/`. Inside the SDK, `unsafe_op_in_unsafe_fn` is denied and undocumented `unsafe` blocks are warnings, which the flake turns into errors.

### 7.7 Mobile Targets

`mkLogosRustModule` with a `target` builds a phone library. A phone runs one process, the app's, so `placement` stays `direct` (RUNTIME §5.2).

| Platform | Targets | How |
|---|---|---|
| Android, API 33+ | `x86_64-linux-android`, `aarch64-linux-android` | A Nix derivation on x86_64 Linux with common's NDK: `-z defs`, the `.map` list as version script, SONAME, 16 KiB pages; outputs `lib/lib<name>.so`, `build.log`, `audit.txt`, `panic.txt`. Built in CI. |
| iOS 15.0+ | `aarch64-apple-ios`, `aarch64-apple-ios-sim` | An app (`writeShellApplication`) that runs the Mac's Xcode, which Nix does not pin; a plain dylib with install name `@rpath/lib<name>.dylib`. Not run in CI. |

Each phone library gets common's `mobile-audit` instead of `logos-module-check`: exactly its export list, only platform libraries, and no `dlopen`, `dlsym`, `fork`, `exec*`, `posix_spawn*`, `system` or `popen`. A module that uses parts of `std` that reference those (such as `std::process`) is refused. The build checks the profile reports `panic="unwind"`. `lcn-conform` does not run, since nothing loads the library on the build host. `tests = true` builds the crate's test binaries for the target; nothing in this repository runs them. There is no `x86_64-apple-ios` target, and the minimum Rust version is not proven for phones.

### 7.8 Testing

| Check | What it proves |
|---|---|
| `test-1.100.0`, `test-1.85.0` | Unit and integration tests, debug and release, on both toolchains. |
| Hook-level tests (`crates/logos-sdk/tests`) | Both modes entered through their ABI hooks against a mock Runtime; panic hooks in child processes, including an abort build. |
| `oracle`, `differential`, `validators` | The CBOR decoder against common's 231 oracle vectors; decoder and validator against the Nim kit's, on seeded random inputs. |
| `layout-*`, `golden-layout-*`, `abi-host-*`, `exports-*` | C layout against `logos_types.h`; C hosts driving the library across threads; exact exports through `dlopen`. |
| `conform-*`, `module-check-*` | `lcn-conform check` on the test modules, and `consumer` on the two watch modules, with every lease row; the built-library check. |
| `hosted` | Real `logosd`, `logosctl` and `logos-module-host`: direct and hosted lifecycle, sync and async calls, declared errors, the panic policy with restart disabled and with backoff, abort isolation, and routes Rust ↔ Rust, Rust ↔ Nim and Nim ↔ Rust. |
| `hostRows` | A generated bridge in the real core with its real authority: starts, late providers, renewals, calls that are given up, ends while a call is under way, and a provider on a second Runtime that goes and comes back. |
| `guide`, `hostExample` | The guide's code is the example's, and the example runs. |
| Planted-symbol and Android checks | Export control under a stray `#[no_mangle]`; the Android builds and their audits. |
| Miri (CI, at night) | `cargo miri test -p logos-sdk` on a pinned nightly Rust; process-spawning tests are skipped under Miri. |

No sanitizer runs in the flake or CI.

---

## 8. Known Limits

- **Route lease.** A module that only listens renews from a thread of its own: the SDK has no timer. On a module thread the first `route_for` always answers `NOT_READY`. A deadline longer than the route's validity is never met. A blocking call inside a handler of the lease's own route costs a renewal and a new handle each time. At a new handle the same event may come twice, and nothing is replayed.
- **Description format version 1 only.** A description of another version or another spec revision is refused.
- **Destroy order in confined mode.** The SDK's releases and threads end after the module's `Drop`, so a completion handler of a prepared call the module still holds may run during or after `Drop`; such a handler should own what it captures, or the module should drop the call in `destroy`.
- **Lanes.** A route used by a lane's synchronous call is held for the whole call; give a lane its own route. `destroy` cannot cancel a long synchronous call running in a lane job.
- **Confined `publish`** reports whether the event was queued, not the Runtime's answer; use `publish_async` for that.
- **Closing a `RouteSet` from its own handlers** is deferred, refused or undefined depending on where it happens (MODULE-KIT §7).
- **Typed subscriptions** end with `MODULE_ERROR` at an event that does not decode.
- **Panics** on author threads and under hooks installed later are not covered until `guard_thread` or `reinstall_panic_hook`; abort builds lose answers, reports, teardown and wipes.
- **Host apps.** The bridge and `logos-runtime` are proven on Linux and macOS, not on phones or Windows. A bridge reaches no public provider (Open Admission).
- **Phones.** Android builds only on x86_64 Linux; iOS needs an unpinned Xcode and is not built in CI; no x86_64 simulator; frameworks are not built yet (plain dylibs only).
- **Platforms.** The flake defines no Windows system, and CI builds none.
- **Sanitizers.** None run in the flake or CI; Miri covers the `logos-sdk` crate, at night.

### Documentation Drift Noticed While Writing This Guide

These disagree with the code and are left for a separate change:

- [MODULE-KIT.md](MODULE-KIT.md) says `mkLogosRustModule` runs `logos-rust-lint` and `lcn-conform`; it runs the lint only when given `lintSrcDir`, and conformance only as `passthru.conformCheck` when given `descFile`. Its §8 does not mention `profile`, `cargoLock`, `tests` or the phone build's `panic.txt`.
- [R2.md](R2.md), `crates/logos-sdk-gen/src/main.rs` and `crates/logos-sdk/src/lib.rs` say `lcn-gen describe`; the tool is `lcn-common describe`. `main.rs`'s doc comment omits `--async-api`, which its usage text has.
- `nix/cbor_verdicts.nim`, `nix/desc_tools.nim` and a `flake.nix` comment say these are built in core's `lcn-gen` derivation at `ce16e2e`; they are built in `logos-sdk-common`'s `lcn-common` derivation and import `logos_sdk_common`. The `flake.nix` header still says it covers R1 and R2 only.
- `tests/goldens/src/lib.rs` lists description paths from the core's old layout (unused).

---

## 9. Deep-Dive Documentation Index

| Document | Topic |
|---|---|
| [MODULE-KIT.md](MODULE-KIT.md) | The author's guide: toolchain, generating bindings, shared and confined modes, lanes, the destroy order, the panic policy and process placement, consumers, packaging and checks, phones. |
| [HOST-APP.md](HOST-APP.md) | An app in Rust that contains the Runtime: its bridge, the start and the end, threads, the configuration, building it. |
| [R1.md](R1.md), [R2.md](R2.md) | Records of the runtime pieces and the renderer as first built. |
| [`../template/README.md`](../template/README.md) | Starting a module from the template. |
| `logos-sdk-common`: `docs/ROUTE-LEASE.md` | The route-lease rules every SDK follows. |
| `logos-core-nim`: `docs/ARCHITECTURE.md` | The core that loads and binds a module. |
