//! An app that contains the Logos Core Runtime. It counts with `counter_module` and hears the module's events.
#![deny(unsafe_code)]

mod config;
#[allow(unsafe_code)]
#[rustfmt::skip]
mod generated {
    pub mod app_bridge;
    pub mod lcn_orchestrator_types;
}

use config::{App, Module, configuration, encode};
use generated::app_bridge::AppBridge;
use generated::app_bridge::counter_module_types::{self, counter::*};
use logos_runtime::{Runtime, exit_at_once};
use logos_sdk::cbor::{self, DecodeOptions};
use logos_sdk::failure::Failure;
use logos_sdk::host::BindingState;
use logos_sdk::typed::BoundedText;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;
use std::{env, fs, path};

fn main() -> ExitCode {
    let Err(e) = run() else { return ExitCode::SUCCESS };
    eprintln!("host-app: {e}");
    if e.downcast_ref::<logos_runtime::Error>().is_some_and(logos_runtime::Error::must_exit) {
        // A module may still run that nobody can end.
        exit_at_once(1);
    }
    ExitCode::FAILURE
}

fn run() -> Result<(), Box<dyn Error>> {
    let state = env::args_os().nth(1).ok_or("usage: host-app STATE_DIR")?;
    let configuration = app_configuration(&path::absolute(state)?)?;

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
}

/// What the app does with its modules. All of this may wait, so none of it is for a window's thread.
fn use_the_module(app: &AppBridge) -> Result<(), Box<dyn Error>> {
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
    let now =
        counter.get(&GetRequest { key }).timeout(Duration::from_secs(2)).wait().map_err(why)?;
    println!("{} = {}", now.key, now.total);
    Ok(())
}

/// A `Failure` prints its code alone, for its message may hold something of a marked payload. This contract has none.
fn why(failure: Failure) -> String {
    format!("{}: {}", failure.code(), failure.message().unwrap_or("no message"))
}

/// What is beside the program: `bin/`, `lib/` and `share/host-app/` (flake.nix).
fn app_configuration(state: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    let program = env::current_exe()?;
    let bundle: PathBuf = program.ancestors().nth(2).ok_or("the program is in no bundle")?.into();
    let share = bundle.join("share/host-app");
    let bridge = cbor::decode(&fs::read(share.join("bridge.cbor"))?, &DecodeOptions::STRICT)?;
    let digest = fs::read_to_string(share.join("counter_module.b3"))?;
    fs::create_dir_all(state)?;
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
    Ok(encode(&configuration(&app)?)?)
}
