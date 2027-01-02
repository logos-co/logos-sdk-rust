# Logos Rust Module Kit (`MODULE-KIT`) Guide

This guide explains how to author, build, test, and package Logos modules using `logos-sdk-rust`
(stepSDK-plan §3, §6, §7.1 R6). For an app that contains the Runtime and calls modules, read
[HOST-APP.md](HOST-APP.md).

## 1. Toolchain & Dependencies

- **Pinned toolchain:** Rust `1.100.0` (edition 2024), with an **MSRV of `1.85.0`**.
- **Dependencies:** `logos-sdk` depends on **`std` only** — no `serde`, no `libc`, no proc-macro
  crates, no async runtime crates.
- **No author `unsafe`:** Every `extern "C"` entry point, callback trampoline, and C-ABI conversion
  lives in `logos-sdk` or in renderer-generated code under `generated/`. Author code sets
  `#![deny(unsafe_code)]` at the crate root and `#[allow(unsafe_code)]` only on `mod generated;`,
  enforced by `logos-rust-lint`.

## 2. Generating Bindings

1. Describe your CDDL contract with `lcn-common describe` (from `logos-sdk-common`):
   ```sh
   lcn-common describe --out:generated --module:my_module contracts/my_module.cddl
   ```
2. Render Rust bindings with `logos-sdk-gen`:
   ```sh
   logos-sdk-gen render --out src/generated generated/my_module.lcnbd
   # Add --async-api for confined / deferred providers exporting `_MODULE_async_api`:
   logos-sdk-gen render --async-api --out src/generated generated/my_module.lcnbd
   ```
   This writes:
   - `<stem>_types.rs`: typed structs/enums, deterministic CBOR codec, schema validators, `Event`
     impls, and `repr(C)` mirrors.
   - `<stem>_provider.rs`: both `Provider` (shared mode) and `ConfinedProvider` (confined mode).
   - `<stem>_client.rs`: typed consumer `Client` (`<method>`, `<method>_async`, `prepare_<method>`,
     `subscribe_<event>`) for the description's own contract, with `route_request()` and the constants
     to ask for a route to it (§7).
   - `<stem>_module.rs`, `<stem>.exports`, `<stem>.map`: exported C ABI symbols and export lists.

Commit generated files and check freshness in CI with `logos-sdk-gen render --check`. It names a
`<stem>_client.rs` too that the renderer no longer writes; `render` itself says so and deletes nothing.

The renderer refuses a description with a name that `describe` could not have written, naming the
field (G1072), so the names in another module's description cannot become code in your crate or
files outside `--out`. Render another module's description into a directory of its own: one whose
stem is your module's would replace your files there.

## 3. Shared Mode vs. Confined Mode

### Shared Mode (`SharedHooks<Runtime<MyModule>>`)
- Your module type must be `Send + Sync + 'static`; handlers take `&self` and run directly on the
  calling thread (INTERFACE §2.8).
- **Re-entrancy rule (INTERFACE l.1924):** Direct event subscribers may re-enter your module on the
  publishing thread. **Never call `services.publish(...)` while holding your own plain `Mutex`.**
- The per-instance **service thread** starts lazily on first need (handed-off prepared-call
  releases, deferred failure reports). A provider that never needs it spawns zero SDK threads.

### Confined Mode (`ConfinedHooks<ConfinedRuntime<MyModule>>`)
- Export `_MODULE_async_api` (`logos-sdk-gen render --async-api`).
- Each instance owns one module thread running the SDK's single-thread `std::task::Wake` executor.
  Your module type may be `!Send` (e.g. `Cell`, `RefCell`, `Rc`) — it is created, invoked,
  destroyed, and dropped exclusively on its module thread.
- Use `services.poster()` (`Send + Clone`) to post closures back from external threads. Posts after
  destroy are refused and dropped on the posting thread (G440).
- **G337 Publish Departure (Appendix A.4):** `services.publish(&ev)` enqueues into a dedicated
  publisher thread bounded at **64 events or 1 MiB**, returning `Ok(())` on enqueue or
  `Err(NOT_READY)` when full — it reports enqueue status, not the Runtime callback's answer. Use
  `services.publish_async(&ev).await` when you need the Runtime's delivery status.
- **Re-entry on the module thread (G337):** A direct subscriber of `inv.publish_scoped(...)` may call
  your module back on its module thread. The call runs inline, and other tasks may run while it
  waits: never hold a `RefCell` borrow across `publish_scoped`.
- **No blocking calls on the module thread:** Synchronous `Route::call_*` and `RouteSet::call_rc_*`
  are refused with `NOT_READY` on a confined module thread to prevent deadlocks; use async
  `<method>_async(...).await` or `prepare_*`.

## 4. Blocking Lanes

Long-running or CPU-bound work (proofs, Argon2id, blocking C FFI) runs on named **lanes** created
via `services.add_lane(LaneConfig { ... })?`. It starts all of the lane's workers, and fails with
`MODULE_ERROR` when one does not start, so that `init` fails rather than a later call. Configure it as
follows:
- Configure `workers`, `queue_bound`, `on_full` (`FullQueuePolicy::Wait` or `Refuse`), and
  `on_destroy` (`DestroyPolicy::Join` by default, or `Detach` only as a declared exception for
  libraries that cannot stop and run in their own process). `destroy` waits for the call into the Runtime
  that a detached job is in, refuses every later one with `NOT_READY`, and ends its wait for a prepared
  call's outcome with `CANCELLED`. If the call was not submitted yet, an `AsyncCall` ends with `NOT_READY`, and
  a `PreparedCall`'s handler is dropped unrun. Let the job make no synchronous `call_*` that may take long:
  nothing can cancel that, so `destroy` waits for the provider.
- On a `Wait` lane, backpressure blocks the submitting thread (which on a direct route is the
  consumer's thread).
- Blocking handlers **should periodically check `inv.is_cancelled()`** so Runtime drains finish
  without hitting forced teardown.
- An async handler can wait on `inv.cancelled()` instead. **Keep the future for as long as you
  wait.** One that is made for a single poll and dropped is never woken. (Up to v0.1.5 a dropped
  future's waker stayed and was woken.)
- Queued jobs cancelled before a worker picks them up are removed and answered `CANCELLED`.

## 5. Unified 5-Step Destroy Order (Fable S6)

Before `_MODULE_destroy` returns, confined mode executes:
1. Request teardown cancellation on every outstanding async invocation (G338).
2. Run the author's `destroy(&self)` on the module thread, where posted completions and publication
   replies still run — stop your underlying library here.
3. Close all lanes (queued jobs answered `NOT_READY`, running jobs joined or detached), then wait
   up to 2 s for remaining outstanding invocations and complete survivors `NOT_READY`.
4. Drain queued events and join the publisher thread, close the post gate and drop the remaining
   suspended tasks.
5. Drop the module value (`Drop`) on the module thread, as the last of your code to run. Then join the
   module thread and the service thread, end the uses of the Runtime's bindings (IF l.1956-1962), close
   every `RouteSet` that is still open, whose handlers are waited for, and release the SDK's remaining
   prepared calls. The raw pointer of `services.runtime_control()` is not counted as a use: it is null from
   here on, and `destroy` does not wait for what you do with it.

**Limit:** G609 puts the releases and the SDK's threads before the module's drop. Here they come after it,
because what your `Drop` gives back is handed to the service thread. So a completion handler of a prepared
call that you still hold may run during your `Drop` and after it. It owns what it captures; let it touch
nothing that `Drop` takes down, or drop the call in `destroy`.

Shared mode has no module thread, lanes or deferred invocations of its own, and its
`destroy(self)` takes the module, so steps 2 and 5 are one: the author's `destroy` and `Drop` run
first, while handed-off releases still run, then the rest of step 5 follows. Stop your own threads in
`destroy`. One that goes on is treated as a detached job is.

## 6. Panic Policy & Process Placement (Q4(a))

Every ABI entry, trampoline, lane worker, executor task, publisher, and service thread runs under
`catch_unwind`:
- On the first caught panic in a ready instance: the failing call answers `MODULE_ERROR`, the
  instance enters the failed state (every subsequent call answers `MODULE_ERROR`, a confined
  instance's calls in flight are answered `MODULE_ERROR` and their tasks dropped, queued lane jobs
  drain as `MODULE_ERROR`, running lane job results are replaced with `MODULE_ERROR`, and no posted
  closure, event, end or completion handler of yours starts any more; a task that awaits a consumer's
  call wakes with `MODULE_ERROR`), and the SDK submits one prepared `report_failure` call to Runtime
  Control carrying fixed text `"panic in \`<method>\`"` — never the panic payload.
- A panic in a callback that answers no call (a posted closure, an event, end or completion
  handler, an invocation's cancel hook, the waker of an executor of yours that the SDK wakes) fails the
  instance the same way. The report names the kind of callback.
- **Panic messages are not printed.** A panic's message can hold anything the code formatted into
  it, a marked payload included, so for a panic in guarded code (everything the SDK calls, and its own
  threads) the SDK's panic hook writes the location and a fixed text to standard error, with a
  backtrace under `RUST_BACKTRACE`. Any other panic goes to the hook that was there before. This holds
  for every module, marked or not. Two things are yours:
  - **Your own threads are not covered** (`std::thread::spawn`, tokio's workers) unless you mark them:
    call `logos_sdk::panic::guard_thread()` first on each, or
    `runtime_builder.on_thread_start(logos_sdk::panic::guard_thread)`. It catches nothing.
  - **A hook installed after the SDK's** (by your library, or by you) sees every panic with its
    payload. Call `logos_sdk::panic::reinstall_panic_hook(scope)` right after it is installed. Calling
    it again is harmless. Until that call, the other hook prints guarded panics too.
    - `HookScope::Guarded` keeps the other hook for unguarded panics. During the call, a panic on
      another thread can reach Rust's default hook, since the standard library cannot wrap a hook at
      once.
    - `HookScope::WholeLibrary` is for a library that starts threads you cannot mark, and for an abort
      profile: from then on no panic raised in your `cdylib` prints a message, guarded or not. The
      other hook is dropped. The scope holds for the process's life, but a hook installed later still
      needs another call.

  A library that installs its hook on a thread of its own must have done so before the call. A module
  that starts its library from `init` and waits for the answer calls it after the wait:

  ```rust
  std::thread::spawn(move || {
      library.start(config); // installs its own panic hook
      let _ = tx.send(());
  });
  let started = rx.recv_timeout(START_TIMEOUT);
  reinstall_panic_hook(HookScope::WholeLibrary); // after the wait, and before its `?`
  started.map_err(|_| Failure::module("the library did not start"))?;
  ```
- Marked fields use `Sensitive<T>`, which prints no value in `Debug`/`Display` and wipes on drop.
- **Abort profiles:** A module built with `panic = "unwind"` reports an unrecoverable failure itself
  (RUNTIME l.3654). One built with `panic = "abort"` ends its process at the first panic, and the
  Runtime detects that the realization failed (RUNTIME l.3657). Both conform. What an abort costs:
  - no call is answered `MODULE_ERROR`, and no `report_failure` is made;
  - neither your `destroy` nor any of the SDK's teardown runs;
  - the wipes owed on a failure path (INTERFACE l.361-362) do not run, so a host that holds secrets
    should have core dumps off.

  Only the panic hook runs, so call `reinstall_panic_hook(HookScope::WholeLibrary)` as above. Place such
  a module in its own process (`hosted_dynamic` / `placement = "process"`), never in `direct_dynamic`.

## 7. Consumers (`RouteSet` & Typed Clients)

- Create a `RouteSet` from `init.services` (`RouteSet::new` / `RouteSet::new_confined`).
- Open routes with `set.open_route(contract_root, schema_cbor, cardinality, on_route_end)` and
  wrap each `Route` in the generated `<stem>_client::Client::new(route)`.
  A route ends some day; a **route lease** keeps one usable (below).
- The client's module has what to ask for: `route_request()` gives a `RouteRequest` for `set.open(…)` or
  `set.lease(…)`, from `CONTRACT_ROOT` and `SCHEMA_RESPONSE`, the schema response that a route to the contract
  carries. `METHOD_ROOT_<METHOD>` and `EVENT_ROOT_<EVENT>` are the declaration roots for a route with less access;
  `lease::access_list` puts them in the order that the Runtime requires (RUNTIME §9.3.12):
  ```rust
  use logos_sdk::lease::access_list;
  use logos_sdk::runtime_control::logos::runtime_control::RouteAccess;
  use meter_module_client::{EVENT_ROOT_CHANGED_EVENT, METHOD_ROOT_READ};

  let request = meter_module_client::route_request().access(RouteAccess {
      methods: Some(access_list([METHOD_ROOT_READ])),
      publish_events: None,
      subscribe_events: Some(access_list([EVENT_ROOT_CHANGED_EVENT])),
  });
  ```
  A list left out (`None`) permits every declaration of its kind, and an empty one permits none.
- A client is for one contract, the primary one of its description. It has no call and no event of an interface that
  the module implements, since a route to the module's contract carries none (G1416, G1425); a comment at its top
  names each interface it leaves out. **An interface's client** comes from the interface's own description,
  whichever module implements it. Describe its CDDL file alone, with the supporting schemas it imports:
  ```bash
  lcn-common describe --out:generated --supporting:metrics_types.cddl metrics_source.cddl
  logos-sdk-gen render --out src/generated generated/metrics_source.lcnbd
  ```
  A consumer of a module and of its interface has two clients and two routes or leases, and needs a permission for
  each contract. A description without a contract for a client gets none, and `render` says what to describe instead:
  a module with interfaces only, a supporting schema, the common schema.
- Operations on one `Route` are serialized (IF §2.8), clones of it included: one waits for another
  thread's, and a synchronous call holds the route until it returns. Use one `Route` per thread for
  calls that should run at once. `release()` waits for the operation in progress and refuses the others.
- **Limit:** a route that a lane's synchronous call uses is held for the call's whole duration, so the
  module thread stops at its next operation on it, an async call's preparation or an unsubscription
  included, and everything else on that thread with it. Give the lane a route of its own.
- A route's event handlers and end handlers may not operate on that route (`NOT_READY`), except that an
  event handler may unsubscribe its own subscription. To end another one, do it after the handler
  returned (IF l.1937).
- **Do not close a `RouteSet`, or drop the last reference to it, inside an event, end or completion handler of
  one of its routes or calls** (IF l.1485, l.2043). Call its `close()` in your `destroy`, and give a handler a
  `Weak` of it. What the SDK does:
  - `Route::release()` in an event or end handler is deferred: the set's service thread runs it, or a confined
    module's module thread. Dropping a `Route` releases nothing, because its set keeps the route until
    `close()`.
  - `RouteSet::close()`, which a set's drop runs, is neither refused nor deferred in an event handler or a
    subscription's end handler. It releases the routes at once, and does not wait for the handler it runs in. A
    later `close()` from outside waits for that handler. The one inside may wait forever when a release of the
    handler's route is already under way, a deferred one included.
  - In a route's end handler, which runs inside the Runtime's callback, it is undefined: the Runtime's release
    waits for active callbacks, and may wait for this one forever.
  - In a completion handler of one of the set's own calls it is refused: one line on standard error says so,
    nothing has changed, and a later `close()` from outside does it all [IMPL]. When the last reference is dropped
    there, one line says so, and the set stays open until `destroy` closes it.
  - The same holds inside an operation on one of the set's own routes, on that operation's thread (IF l.1935)
    [IMPL]: in a synchronous call that re-entered your module, or when a route's release or a refused
    subscription drops the handler that holds the last reference.
  - Inside an operation on the Runtime Control binding (`call_rc_*`, `open_route`, a preparation there) a first
    close goes on and does it all.
- **Every `close()` waits** for the set's handlers and completions, and a later one for the first one's end. So
  call none while you hold a lock that a handler or a completion takes, nor inside a provider handler that a
  synchronous call on one of the set's routes waits for. A later `close()` inside a handler, a completion or an
  operation that re-entered your module, or on the first one's own thread, returns at once, because the first
  may wait for it.
- **`destroy` closes every set that is still open**, and waits for the handlers that closed or dropped theirs. Do
  not count on it: its handlers then run after your `destroy` and your `Drop`.
- A set that is closed and dropped only inside its own handlers stays with the instance until `destroy`: a small
  record and one ended thread for each such set.
- A close ends the set's preparations too: it waits for those on other threads, and a call prepared meanwhile is
  released unsubmitted and refused with `NOT_READY`.
- Every subscription enforces G339's **1024-event** delivery bound: exceeding 1024 waiting events
  drains queued events and ends the subscription with `MODULE_ERROR`.
- A successful unsubscription discards the events that are still queued (IF l.1408): no handler of that
  subscription begins after it, a handler's own unsubscription included. After a failed one nothing has
  changed: events go on reaching the handler, and the next `unsubscribe` asks the Runtime again [IMPL]. While
  one waits for the Runtime's answer, another of the same subscription is refused with `NOT_READY`.
- **When `unsubscribe()` answers OK or `Route::release()` returns, the handlers of what it ends have returned**
  (IF l.1416-1419, l.1434), also when the route's release or another unsubscription came first. A handler's own
  unsubscription does not wait for that handler. Nor does a second unsubscription, or a second release of the
  route, wait for the first one where that one may be waiting for it [IMPL]: in a call's completion handler, in a
  route's event or end handler, and in an operation that re-entered your module. A route's first release waits
  for every handler of the route, whoever ended a subscription before.
- A typed subscription also ends with `MODULE_ERROR` at an event that does not decode (IF l.1472). Here the
  queued events are dropped, because the lost one comes before them, and one line on standard error names the
  event. The cause is a fault that repeats, so subscribing again at once may loop. A raw subscription gets the
  bytes as they are.
- Keep a submitted `PreparedCall` until its completion ran, or until `destroy`. Dropping it releases it, and
  that cancels a call that has no outcome yet (IF l.2041): a call that is submitted and dropped at once may
  never reach its provider. An `AsyncCall<T>` is cancelled the same way when its future is dropped.
- **When `release()` or the drop of a `PreparedCall` returns, its completion handler has returned** (IF l.2041,
  l.2045), also when a `close()` or another thread's `release()` came first. The same holds for the drop of an
  `AsyncCall<T>`. So do neither while you hold a lock that the handler takes. The exceptions:
  - In the call's own completion handler the release is handed off.
  - In some places it does not wait for a release on another thread, because that one may be waiting for it
    [IMPL]: in another call's completion handler, in a route's event or end handler, and in an operation that
    re-entered your module. The last one is a method or handler of your module that runs nested in your module's
    own synchronous call, on the same thread. Its author cannot see that it does.
  - Nor does it where a release drops a handler that held the call: the destructor of what the handler captured
    runs inside that release.
- **What you end first you wait for in those places too.** So end nothing in a callback that has a handler or a
  completion waiting for that callback: in a call's completion handler, do not end the subscription whose handler
  drops that call, by `unsubscribe()`, by `Route::release()` of its route or by `close()` of its set. Each would
  wait for the other for ever.
- The handler of a call that was never submitted does not run (IF l.2040). The call's release drops it, and with
  it what it captured, on the thread that releases the call: yours, or the one that closes the set. The handler
  of a preparation that failed is dropped on your thread, after the operation. No `close()` and no `destroy`
  waits for such a drop on another thread.
- An `AsyncCall<T>` is prepared and submitted in one go. When a close or `destroy` comes between the two, it ends
  with `NOT_READY` [IMPL], like one that begins later: the call reached no provider.
- `PreparedCall` and `AsyncCall<T>` handle all four INTERFACE §2.9.1 release cases automatically
  (including dropping inside a completion callback via hand-off, wiping unconsumed marked results,
  and sweeping forgotten calls on `RouteSet::close()`).

### Route leases

A route ends: its authority expires, its session or its connection is lost. `logos_sdk::lease` keeps one route
usable instead, under the rules that every SDK shares: logos-sdk-common's `docs/ROUTE-LEASE.md` (R1-R12).

```rust
let lease = set
    .lease(meter_module_client::route_request())
    .on_replaced(|r| eprintln!("another handle, on a new route: {}", r.reopened))
    .start()?;
let meter = meter_module_client::Client::new(lease.clone());
let reading = meter.read(&ReadRequest { channel: 1 })?; // may renew, or open a new route, first
let changes = meter.subscribe_changed_event(|ev| changed(ev), None)?;
```

- **Making one.** A `RouteRequest` names the contract, and with its methods the provider, the access, the cardinality
  and the request key, which is for the first open only. The contract's client makes one with `route_request()`;
  `RouteRequest::new(root, schema)` is for a contract without one. `start` asks the Runtime nothing: the route opens at the
  first use. One lease is for one contract: an interface that the provider implements is a contract of its own, and
  takes a lease of its own (R1). `clock` is for tests: a wall clock and one that is never set, of which the smaller
  rest counts (R3).
  A `RouteLease` is `Clone`, `Send` and `Sync`. The set closes it with itself, and so does the drop of the last
  clone and the last subscription made through it.
- **Calls.** The generated client takes a lease where it takes a `Route`. When the handle refused the call with
  `NOT_AUTHORISED` or `NOT_READY`, which means that the provider never saw it, the lease makes it once more on
  another handle (R7). Any other failure is yours: the provider may have run the call. `prepare_<m>` prepares one
  call on one handle, which is not made again.
- **By hand.** `lease.route_for(needs)` gives a handle for one use that takes `needs`, or for any use when that is
  zero: do not keep it. `lease.call(needs, |route| …)` runs the closure on it, and once more on another one after a
  failure that `retry_is_safe` allows. The handle is taken before the closure runs, so that may begin a renewal.
- **Renewal.** It is due when less than a tenth of the validity, or 5 s, is left, and runs at the next use: nothing
  renews from a timer. It keeps the handle and its subscriptions wherever the Runtime applied it to them. After a
  renewal that failed or gained nothing the lease waits a quarter of what is left before the next one, and the handle
  serves meanwhile. Only when a renewal was refused and the handle is gone does it open a new route (R4). One renewal
  runs at a time, and serves every use that waits for it.
- **Subscriptions.** One made through the lease lasts as long as the lease: at a new handle the lease moves it there,
  then calls `on_replaced`. Events that wait for your handler stay, in order. Its end handler hears only the
  subscription's own end or the lease's, never a handle's. An event may come twice at a new handle, and nothing is
  replayed: read the state again where that matters. What you subscribed on a handle yourself you move in
  `on_replaced`. When the new handle refuses the subscription with `NOT_AUTHORISED`, `NOT_READY` or `TRANSPORT_ERROR`,
  the lease tries again: at the next new handle, and at a use after 1 s, then 2 s, up to 30 s. The old handle's part
  delivers until that handle ends. After that a refusal ends the subscription when it is at least the fifth in a row and
  comes 15 s or more after the first; its end handler hears that code (G1417). So with a use each second you hear of it
  after about 15 s. Any other refusal ends it at once.
- **A module that only listens** makes no calls, so nothing renews for it. Call `lease.renew_if_due()` about once a
  second from a thread of yours, and act on its failure: it is the only sign that the lease has nothing for you.
  `renew_now()` renews although nothing is due, for a provider that ends an admission without traffic. `left()` is
  what the handle still has, or `None` when there is no live one.
- **Callbacks** run one at a time and never under the lease's lock: on the module thread in confined mode; else on the
  thread of the use that found them due, or on a thread of the lease's where that one must not wait. In `on_replaced` a
  use of the lease gets the new handle and renews nothing. Each may close the lease, and `on_replaced` and `on_end` may
  close the set. `RouteSet::close()` returns when none of them runs on another thread; from inside one it returns at
  once. `lease.close()` waits for none. Handlers of a carried subscription, its end handler included, run on the
  subscription's own thread, in confined mode too. The lease's `on_end` is queued only when each of those end handlers
  has returned, so what one of them posts to the module thread is there before it. Give each of them a `Weak` of what
  holds the lease.
- **A call inside a handler of the lease's own route** is refused for that handle, and made on another one: each
  costs a renewal, a handle and a move. When the Runtime refuses the renewal, the call fails, and no second route is
  opened. Make the call after the handler. `<m>_async` waits for that by itself: made in a handler, it begins when it
  is polled.
- **Closing.** `lease.close()` releases the handles and closes the route by its name. From a callback or a handler,
  and on a module thread, it returns at once and the rest ends in the background; `close_async()` tells when. No
  callback hears it.

**In confined mode** nothing may block the module thread:

- `meter.read_async(&request, Some(timeout_ms)).await` waits for a handle that has `timeout_ms` left, which is the
  call's deadline too, and is made again as above. Give a deadline: a call that outlives its handle ends with
  `TRANSPORT_ERROR`. One longer than the route's validity can never be met, and answers `NOT_READY`.
- `lease.route_for(needs)` never waits there: it gives the current handle while that has the time, and else answers
  `NOT_READY` while the renewal, or the first open, runs behind it. `route_async` waits for it. The blocking calls
  and `renew_now` are refused with `NOT_READY` and start nothing; `renew_now_async` and `renew_if_due_async` have the
  renewal's answer. `renew_if_due` only begins it.
- `lease.close_async().await` ends when nothing of the lease runs any more.
- Make the set with `RouteSet::new_confined(&services)`. The module's stop waits for a handle that is being made,
  also when nobody closed the lease.

**Over a remote binding** (`set.connect_remote(…)`, then `RouteSet::over(&binding)`), a lease ends with the binding
(R11) and never gets a new admission by itself: connect again, make a new lease, and read your state again.

- Under Open Admission it ends with `NOT_AUTHORISED` when a renewal and an open were both refused and the handle has
  ended. The Runtimes keep an admission alive by themselves, and there is no deadline to ask for. It ends with
  `NOT_READY` when the binding is released. Each subscription's end handler runs first, then `on_end`, once. Every
  later use answers the same code.
- It can end so while the admission lives: your own Runtime may not use the remote one for a while, and the route runs
  out meanwhile. The lease cannot tell the two apart. Connect again: an admission that lives is shared.
- `binding.release()` does it all before it returns: it ends the leases, closes their routes, runs those callbacks,
  closes the sets over the binding, waits for what still runs, and gives the binding back.
- **On a confined module's thread, release with `release_async()`.** There, and inside a handler or a callback,
  `release()` cannot wait. It goes on in the background, calls no handler and no callback of yours any more, and
  writes one line on standard error. A drop of the binding calls none anywhere.
- When the module's stop finds a release unfinished, it does the rest itself. Once your `destroy` has run, none of your
  callbacks begins any more; the future of `release_async()` still ends, with `Ok`. Whatever they free, your `destroy`
  must free too.
- `connect_remote` waits up to 5 s for a release that still runs in the background, or it would get the admission
  that the release is about to give up. Inside a handler or a callback it does not wait: connect there when the
  future of `release_async()` has ended.
- Under Mutual Runtime Enrollment there is no admission: once the connection is lost each use fails with
  `TRANSPORT_ERROR`, and the lease goes on.

## 8. Packaging & Checks

Use `logos-sdk-rust.lib.mkLogosRustModule` in your module flake:
- Links Linux `cdylib`s with `-Wl,-z,defs`.
- Lets your export list alone decide what the library exports: pass the `.map` list on Linux and the
  `.exports` list on macOS. rustc's own list, which would also export a dependency's `#[no_mangle]`
  functions (a C-FFI crate's entry points), is left out of the link on both, so the exact-export rule
  below holds with such a dependency. The check `meter-module-host-planted` builds `meter_module` with
  one planted in the SDK crate.
- Runs `logos-module-check` (§4.4: no `libstdc++.so.6` unless `--shared-runtime --placement process`,
  exact exports, zero `STB_GNU_UNIQUE`, glibc floor, versioned undefineds, no `STATIC_TLS`/
  `TEXTREL`, `/nix/store` `RUNPATH`, non-executable `GNU_STACK`).
- Runs `logos-rust-lint` on author sources and `lcn-conform check` on the built artifact.

### Phones (Android and iOS)

Give `mkLogosRustModule` a `target`, one Rust triple, to build the module for a phone instead. A phone runs
one process, the app's, so `placement` stays `direct`. Each library gets logos-sdk-common's `mobile-audit`
(DECISIONS G910) in place of `logos-module-check`: its exports are its list's alone, it needs only the
platform's libraries, and it calls nothing that maps a library or starts a program (`dlopen`, `dlsym`,
`fork`, `exec*`, `posix_spawn*`, `system`, `popen`, ...). Rust's `std` itself references some of these
(`std::process` among them), so a module that uses those parts of `std` is refused, and the audit names
the symbol. `lcn-conform` does not run: nothing loads the library on the host. `logos-rust-lint` still
reads your sources. Phone libraries are built with Rust 1.100.0 alone; the MSRV is not shown for them.

- **Android**, `x86_64-linux-android` and `aarch64-linux-android`, for API 33 and later: a derivation, built
  on x86_64 Linux with logos-sdk-common's NDK, `android-ndk`. Pass the `.map` export list. The
  library is `lib/lib<name>.so`, beside `build.log` (the link line) and `audit.txt`. It is linked with
  `-z defs`, your list as its version script, its file name as its SONAME and 16 KiB pages, which
  Android 15 devices with 16 KiB pages need.
- **iOS**, `aarch64-apple-ios` (devices) and `aarch64-apple-ios-sim` (the simulator on Apple silicon), for
  iOS 15.0 and later: an app, run on a Mac with Xcode, since Nix does not pin Xcode. It uses the Xcode
  `xcode-select` names, whatever the caller's `DEVELOPER_DIR` and `SDKROOT` say, so it works from a Nix
  shell too. Pass the `.exports` list. `nix run <your flake>#<app> [DIR]` writes `DIR/lib<name>.dylib`,
  `build.log` and `audit.txt`. With `lintSrcDir`, your sources are linted before the build; a library
  that fails the audit is not written (`audit.txt` says why). The library is a plain dylib whose install
  name is `@rpath/lib<name>.dylib`. An app ships a module as an embedded framework (install name
  `@rpath/<name>.framework/<name>`), signed by the app: that shape comes with the mobile plan's M2.4.

On both, only your list decides what the library exports: rustc's own list, which would also export a
dependency's `#[no_mangle]` functions, is left out of the link. So an async module renders its lists with
`--async-api`, which puts its `_MODULE_async_api` symbol in them, and passes `asyncApiSymbol`: the audit
then requires the library to export it.

```nix
packages.x86_64-linux.my-module-android-arm64 = logos-sdk-rust.lib.mkLogosRustModule {
  system = "x86_64-linux";
  pname = "my-module";
  src = ./.;
  moduleName = "my_module";
  exportsFile = ./src/generated/my_module.map;
  target = "aarch64-linux-android";
};
apps.aarch64-darwin.build-ios-sim = {
  type = "app";
  program = nixpkgs.lib.getExe (logos-sdk-rust.lib.mkLogosRustModule {
    system = "aarch64-darwin";
    pname = "my-module";
    src = ./.;
    moduleName = "my_module";
    exportsFile = ./src/generated/my_module.exports;
    target = "aarch64-apple-ios-sim";
  });
};
```

This repository builds its test module `meter_module` that way: `meter-module-android-x86_64` and
`meter-module-android-arm64` are packages and checks on x86_64 Linux, and `nix run .#build-ios-meter-module
[DIR]` builds the two iOS libraries on a Mac. Beside them, a build with a `#[no_mangle]` function planted
in the SDK crate must still export `meter_module`'s list alone: the check `meter-module-android-x86_64-planted`,
and the app's last step, which builds into a temporary directory, so `DIR` holds the real libraries alone.
