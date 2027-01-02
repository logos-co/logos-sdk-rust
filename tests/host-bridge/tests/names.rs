//! A bridge whose aliases are Rust keywords or names of the bridge type's own.

use host_bridge::names::{self, Names};
use logos_sdk::failure::ErrorCode;

/// Each accessor is there under the name that its alias becomes, and gives its own type.
#[test]
fn a_bridge_takes_aliases_that_are_keywords_or_its_own_names() {
    let b = Names::builder().build().unwrap();
    let _: names::Type = b.r#type();
    let _: names::Self_ = b.self_();
    let _: names::Async = b.r#async();
    let _: names::Builder = b.builder_();
    let _: names::Clone = b.clone_();
    let _: names::RuntimeControl = b.runtime_control_();
    let _: names::WaitReady = b.wait_ready_();
    let _: names::Wake = b.wake_();
    let _: names::Bridge = b.bridge();
    let _: names::Hooks = b.hooks();
    let _: names::Send = b.send();
    let _: names::Call = b.call();
    // The bridge's own are what they were.
    b.wake();
    assert_eq!(
        b.clone().wait_ready(std::time::Duration::ZERO).unwrap_err().code(),
        ErrorCode::NotReady
    );
}
