# Logos Core in a Rust app

This guide is for the author of an app in Rust that contains the Logos Core Runtime and uses modules. It builds one:
[`examples/host-app`](../examples/host-app), which counts with a module and hears that module's events. The SDK's checks
build that directory and run the app, and compare the code on this page with it.

To write a *module* in Rust, read [MODULE-KIT.md](MODULE-KIT.md). How the same app looks in C++, with a provider on
another machine, is in
[STANDALONE-APP.md](https://github.com/logos-co/logos-core-nim/blob/master/docs/STANDALONE-APP.md) of logos-core-nim.

**Where it works.** Linux on x86_64 and macOS on Apple silicon. The flake has Linux on aarch64 too, but nobody has tried it
there yet, nor on Windows or on phones.

1. [What an app has](#1-what-an-app-has)
2. [The bridge: what the app may call](#2-the-bridge-what-the-app-may-call)
3. [Starting and ending the Runtime](#3-starting-and-ending-the-runtime)
4. [Using a module](#4-using-a-module)
5. [Threads, and an app with a window](#5-threads-and-an-app-with-a-window)
6. [The state of a binding](#6-the-state-of-a-binding)
7. [The configuration](#7-the-configuration)
8. [Building it](#8-building-it)
9. [A provider on another Runtime](#9-a-provider-on-another-runtime)
10. [When something does not work](#10-when-something-does-not-work)

## 1. What an app has

| Part | What it is | Who writes it |
|---|---|---|
| `liblogos_runtime` | the Runtime, with its authority and its orchestrator | logos-core-nim |
| the bridge | a small module inside the app. Every call of the app goes through it | generated, from a list of yours |
| the bridge's rules | the permissions for exactly that list | generated, from the same list |
| the configuration | which modules run, and what each may do | your app: `app/src/config.rs` in the example |
| the modules | libraries beside the app | you, or others |

Two crates, and no `unsafe` in your code:

- `logos-runtime` starts and ends the Runtime.
- `logos-sdk` has what the generated bridge stands on.

An app calls only through its bridge. The Runtime's own C functions start and stop it and do nothing else, because a
call, a subscription and a route belong to a module `[SPEC RUNTIME §13]`. All of the bridge is our own choice `[IMPL]`:
the specs know no host app's bridge.

## 2. The bridge: what the app may call

The list, in the app's `flake.nix`:

<!-- examples/host-app/flake.nix -->
```nix
          bridge = logos-sdk-rust.lib.mkLogosRustHostBridge {
            inherit system;
            moduleName = "app_bridge";
            bindings.counter.description = "${generated}/counter_module.lcnbd";
          };
          rules = pkgs.runCommand "host-app-rules" { nativeBuildInputs = [ core.lcn-app-config ]; } ''
            lcn-app-config bridge ${bridge}/app_bridge.bridge --instance:bridge --local:counter=counter --out:$out
          '';
```

It makes `app_bridge.bridge`, a file that names each contract, method and event. The code and the rules both come from
it, so they cannot differ. A difference would be hard to find: a route that is refused, or an event that never arrives,
with no error anywhere.

Each binding has a name of your choice, here `counter`, and:

| Attribute | Meaning | Left out |
|---|---|---|
| `description` | the contract's `.lcnbd`, from `lcn-common describe` | |
| `methods`, `events` | lists of names. An empty list means none | everything in the contract |
| `reach` | `"local"`, or `"facade"` for a provider on another Runtime ([§9](#9-a-provider-on-another-runtime)) | `"local"` |

Beside `bindings` the function takes `runtimeControl`, the Runtime's own methods that the app calls itself (such as
`[ "list_modules" ]`), and `sdkPath`, if the SDK is not `::logos_sdk` in your crate.

**What is generated**, in the directory `app_bridge`, a module of your crate:

- `AppBridge`, with one method for each binding. `bridge.counter()` has one method for each method in the list, and
  `subscribe_<event>` for each event. What is not in the list is not in the code, so a call that would be refused does
  not compile.
- `counter_module_types`, the contract's requests, responses and events.

The generator refuses what cannot work, such as `open-admission`, and behind a facade it leaves out a method with a
marked payload, with a comment that says so.

**Include it like this.** The generated code has `unsafe` in it, for the C ABI. Yours need not:

<!-- examples/host-app/app/src/main.rs -->
```rust
#![deny(unsafe_code)]

mod config;
#[allow(unsafe_code)]
#[rustfmt::skip]
mod generated {
    pub mod app_bridge;
    pub mod lcn_orchestrator_types;
}
```

Without `#[rustfmt::skip]` your next `cargo fmt` rewrites the generated files.

## 3. Starting and ending the Runtime

<!-- examples/host-app/app/src/main.rs -->
```rust
    let bridge = AppBridge::builder()
        .on_state(|_, binding, state| {
            if let BindingState::Failing { failure, .. } = state {
                eprintln!("[bridge] {binding} fails: {}", why(failure.clone()));
            }
        })
        .build()
        .map_err(why)?;
    let mut runtime = Runtime::builder(&configuration).bridge(&bridge).start()?;
    let used = use_the_module(&bridge);
    runtime.shutdown()?;
    used
```

- **The bridge comes first**, and one of a kind is in a process at a time: `build` answers `NOT_READY` while there is
  another `AppBridge`. It is a handle. A clone is the same bridge, and any thread may use it.
- **`start` returns** when the Runtime's authority and orchestrator are ready. The modules may come later.
- **`shutdown` ends everything in the right order**: calls that are under way end, the modules stop, and only then is
  anything freed. You can drop bridges, calls and subscriptions whenever you like. The Runtime holds what it still uses.
- **A call under way answers `CANCELLED` or `TRANSPORT_ERROR`** when the Runtime shuts down: the bridge gives it up, the
  Runtime ends its route, and the first of the two counts. So do not take `CANCELLED` as the one sign of your own
  shutdown.
- **Dropping the `Runtime`** shuts it down too, and can only print what went wrong. Where nothing may wait, as on a marked
  window's thread, the drop asks for the shutdown and returns, and a thread of its own waits and frees. If the process ends
  before that thread is done, the modules are cut off. So call `shutdown`.
- After a clean end you can start another Runtime with the same bridge.

**If the end fails, the process must end.** A method of a module in the app's own process cannot be interrupted. If one
does not return, the Runtime gives up after its grace (10 s) and answers `MODULE_ERROR`. Then code still runs that nobody can
stop, and `Error::must_exit` is true. Nothing was freed, so nothing breaks while you save your work. Then:

<!-- examples/host-app/app/src/main.rs -->
```rust
    let Err(e) = run() else { return ExitCode::SUCCESS };
    eprintln!("host-app: {e}");
    if e.downcast_ref::<logos_runtime::Error>().is_some_and(logos_runtime::Error::must_exit) {
        // A module may still run that nobody can end.
        exit_at_once(1);
    }
    ExitCode::FAILURE
```

`exit_at_once` runs no destructor and nothing that a C library registered for the end, which `std::process::exit` and a
return from `main` would do beside the running code. A start can fail like this too, so `?` and one place to look at the
error is the simplest form.

## 4. Using a module

<!-- examples/host-app/app/src/main.rs -->
```rust
    // Until the bridge runs and the module has a route.
    app.wait_ready(Duration::from_secs(15)).map_err(why)?;

    let counter = app.counter();
    let (tell, ticks) = mpsc::channel();
    let subscription = counter.subscribe_ticked_event(
        move |tick| {
            let _ = tell.send(tick);
        },
        |code| eprintln!("[bridge] no more ticks: {code}"),
    );
    subscription.wait_made(Duration::from_secs(5)).map_err(why)?;

    let key = BoundedText::new("orders")?;
    for step in [10, 25, 5] {
        let request = IncrementRequest { key: key.clone(), step };
        let answer = counter.increment(&request).wait().map_err(why)?;
        let tick = ticks.recv_timeout(Duration::from_secs(5))?;
        println!("{} + {step} = {}, and the event says {}", answer.key, answer.total, tick.total);
    }
```

**A method returns a `Call`**, which has not been made yet. `.timeout(…)` gives it a deadline. Then take the answer in one
of three ways:

| | |
|---|---|
| `call.wait()` | blocks this thread |
| `call.await` | on any executor. Dropping the future gives the call up |
| `call.start(\|answer\| …)` | returns at once. The callback gets the answer, unless you drop the `Pending` that you got |

- No call holds up another, and a long one holds up no subscription.
- While the route is renewed, a call waits for that in the background and is then sent. Its deadline begins when it is
  sent.
- **Keep a deadline below the time that a route lives.** That is `decision_validity_ms` in your rules, 10 minutes in the
  example. A longer one can never be met: the call is not sent and answers `NOT_READY`, each time.
- A call that was given up, or that ended with `TIMEOUT`, `CANCELLED` or `TRANSPORT_ERROR`, may have reached the provider
  all the same.
- At most 1,024 calls are under way at a time. The next one answers `NOT_READY`.
- **A marked payload** is erased wherever the bridge had a copy of it, however the call ends. A marked answer comes as
  `Sensitive<…>`, which erases it when you drop it. The request that you made is yours: call `wipe()` on it, or make it in
  a `Sensitive`.

**A subscription** is there as soon as `subscribe_…` returns. It goes on for as long as you keep the value, or for ever
after `detach()`. `wait_made` waits until the Runtime has taken it, if you need to know that nothing is missed from here
on. The second closure hears why it ended, if it ended by itself: also if the Runtime refused it. Do not subscribe again
in it at once, because a refusal may last.

**A `Failure`** has a `code()` and perhaps a `message()`. Its `Debug` prints the code alone, and it has no `Display`: a
message can hold something of a payload that the contract marks as sensitive. So you decide where messages go:

<!-- examples/host-app/app/src/main.rs -->
```rust
/// A `Failure` prints its code alone, for its message may hold something of a marked payload. This contract has none.
fn why(failure: Failure) -> String {
    format!("{}: {}", failure.code(), failure.message().unwrap_or("no message"))
}
```

## 5. Threads, and an app with a window

These wait, and say so by their name: `Call::wait`, `wait_ready`, `wait_made`, `start`, `shutdown`, `wait_for_shutdown`.
Everything else returns at once. So on a window's thread use `.start(…)` or `.await`, `subscribe_…`, and `drop`.

**Mark the window's thread** once, and what waits is refused there with `NOT_READY` instead of freezing the window:

```rust
let _mark = logos_sdk::host::no_wait_thread();
```

**Where your closures run:**

| Closure | Thread |
|---|---|
| an event handler, and its `on_end` | the subscription's own, one at a time |
| `on_state`, the answer of `.start(…)`, the waker of your executor at `.await`, and the `on_end` of a subscription that was refused | one thread for all of the bridge's callbacks, one after the other |

- In all of them what waits is refused, and a slow one delays the next. Hand the value to the window and return.
- None of them may wait for the thread that shuts the Runtime down: the shutdown waits for a handler that runs.

**Panics.**

- A panic in one of these closures fails the bridge's module, as in every module
  ([MODULE-KIT.md §6](MODULE-KIT.md#6-panic-policy--process-placement-q4a)). In `on_state` it does not. Your panic hook
  does not hear of it. A note on standard error has the place and not the message, which could hold a marked payload.
- Every other panic of your app comes to your own hook as it is. It does not matter whether you set the hook before or
  after you build the bridge. Only, a hook that you set afterwards also sees the panics in those closures, with their
  messages. `logos_sdk::panic::reinstall_panic_hook(HookScope::Guarded)` right after it puts the SDK's before it again.
- **With `panic = "abort"`** in your app's profile no panic can be caught. One in a closure then ends the whole app at
  once: no module is stopped, no call is answered and nothing is erased. The bridge needs nothing else of `unwind`, but
  keep Rust's default if a mistake in a handler should not take the app with it.

**When a screen closes**, drop its `Subscription` and its `Pending`. That waits for nothing. After it none of their
closures begins, but for one that runs, or is about to, at that moment on another thread. So a closure owns what it uses,
or holds it as a `Weak`.

**The end** may take the 10 s of the grace, so `shutdown` belongs on another thread than the window's. Let `main` wait for
that thread after the window has closed. `request_shutdown(&self)` only asks, and any thread may do that, also one that
handles signals.

## 6. The state of a binding

`on_state` hears the bridge, the binding's name and a `BindingState` whenever it changes, also while the app does
nothing: each route is looked at every second.

| What it says | What it means | What the app does |
|---|---|---|
| `Ready { count, .. }` with a new `count` | the bridge's module has started (again). The subscriptions of before are over | subscribes, and reads the state that it shows |
| `Ready` with `events_may_be_missing` | subscriptions go on, but events may have been lost | reads that state again, and subscribes to nothing |
| `Ready` with neither | a failure has passed, and nothing was lost | shows that it works again |
| `Failing { failure, .. }` | a renewal or a new route failed. It ends nothing | shows it at most. Calls may fail |

Subscribe on a new `count` and nowhere else, or you hear events twice. The callback gets the bridge for that. Do not keep
a clone of the bridge in it: the bridge would hold itself.

Two gaps go unsaid. When a new route refuses a carried subscription for some seconds and then takes it, the events of
that time are lost although `Ready` came before. And when the connection to another Runtime dies without a sign, `Ready`
can come without `events_may_be_missing`.

Call `bridge.wake()` when the app comes to the front or the network has changed: every route is then looked at now.

## 7. The configuration

The Runtime takes one value, `logos-core-nim.app-config.v1`
([HOST-CONFIG.md](https://github.com/logos-co/logos-core-nim/blob/master/docs/HOST-CONFIG.md)).
[`app/src/config.rs`](../examples/host-app/app/src/config.rs) makes it, and is meant to be copied. You give it the app's
directory, the bridge's rules and the modules:

<!-- examples/host-app/app/src/main.rs -->
```rust
    let app = App {
        state,
        module_host: &bundle.join("bin/logos-module-host"),
        bridge: &bridge,
        modules: &[Module {
            instance: "counter",
            name: "counter_module",
            library: bundle.join(format!("lib/libcounter_module{}", env::consts::DLL_SUFFIX)),
            digest: cbor::unhex(digest.trim()).ok_or("counter_module.b3 is no digest")?,
            contract: counter_module_types::PRIMARY_ROOT,
            hosted: true,
        }],
    };
```

- **`hosted: true`** gives the module a process of its own. If it crashes or never returns, your app goes on, and can
  always end. Use it wherever the system lets an app start processes.
- **`digest`** is the library's BLAKE3-256. The Runtime loads no other bytes.
- **`state`** belongs to one Runtime at a time. A second one is refused.
- **Permissions.** A module may do nothing that no rule allows. The example's module calls nobody, so the only rules are
  the bridge's and those of the authority and the orchestrator. A module that calls another one needs rules of its own
  ([AUTHORITY-POLICY.md](https://github.com/logos-co/logos-core-nim/blob/master/docs/AUTHORITY-POLICY.md)).
- `core_version` is in the rules. The Runtime refuses the configuration if its library is of another version.

## 8. Building it

```bash
nix run . -- ./state
```

```text
orders + 10 = 10, and the event says 10
orders + 25 = 35, and the event says 35
orders + 5 = 40, and the event says 40
orders = 40
```

The flake has one input, `logos-sdk-rust`, and takes the core from that one's lock: the version that the SDK was tested
with. It makes the types and the bridge, builds the module with `mkLogosRustModule` and the app with
`buildRustPackage`, and puts everything beside the program: `bin/`, `lib/` and `share/host-app/`.

- **The Runtime's library must be found at the start.** The example links with an rpath:
  `RUSTFLAGS = "-C link-arg=-Wl,-rpath,${runtime}/lib"`. An app that ships without Nix puts the library beside the
  program and uses `$ORIGIN/../lib` (Linux) or `@executable_path/../lib` (macOS).
- **`nix develop`** puts links to the generated files and the SDK into the checkout, so `cargo check` and your editor
  work there. `.gitignore` has their names.
- `SIGPIPE` must be ignored, as Rust's `main` leaves it. If your `main` is in another language, see to that before the
  start.

Without Nix the steps are those of [`nix/host-bridge.nix`](../nix/host-bridge.nix): `lcn-common bridge` and
`logos-sdk-gen bridge`.

## 9. A provider on another Runtime

The binding gets `reach = "facade"`, and nothing else changes in the code. The configuration gets an entry in
`remote.facades`, and the operator of the other Runtime has to agree to the app. Neither side types an address: each
makes a file for the other.
[APP-BRIDGE.md](https://github.com/logos-co/logos-core-nim/blob/master/docs/APP-BRIDGE.md#a-provider-behind-a-facade)
has the steps, and [`tests/host-rows/rows/src/setup.rs`](../tests/host-rows/rows/src/setup.rs) does them in Rust for
two Runtimes on one machine.

- The Runtime's library must have the transport in it: build it with `-d:lcnInProcessRemote`, as `tests/host-rows`
  does. Core's own package leaves it out.
- While the other Runtime is away, calls fail and `on_state` says `Failing`. When it is back, the same subscriptions go
  on, and `Ready` says `events_may_be_missing`.
- If it stands still without closing the connection, nothing says so until a call's own deadline. Give such calls a
  `.timeout(…)`.
- A provider that anybody may use (Open Admission) is not for a bridge. Write a module that calls it, and let the app
  call that module.

## 10. When something does not work

| What you see | Why |
|---|---|
| `wait_ready`: `NOT_AUTHORISED … : counter` | The rules refuse the route. They were made from another `.bridge` file, or for another instance than the configuration has |
| `wait_ready`: `NOT_READY … : counter` after the whole time | The module has not started. Its own failure is on standard error |
| A call: `NOT_READY` | The bridge's module does not run (before the start, after the end), what waits was called where nothing may, or 1,024 calls are under way. The message says which |
| No event arrives, and no error | The provider has no rule to publish. The bridge's rules have one: see that all of them are in the policy |
| The start: `MODULE_ERROR` with a path in it, in a container or a Nix build on Linux | The Runtime starts only a `logos-module-host` that belongs to you or to root, and that nobody else can write. Copy it |
| `cannot open shared object file: liblogos_runtime` | The rpath, [§8](#8-building-it) |
