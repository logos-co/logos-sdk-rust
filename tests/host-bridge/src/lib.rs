//! The bridges of two host apps, rendered from descriptions of logos-sdk-common (`flake.nix`, `testBridges`): a check
//! writes them again and compares. What they do is in `tests/`.

#[rustfmt::skip]
#[path = "../rendered/app_bridge/mod.rs"]
pub mod app_bridge;
#[rustfmt::skip]
#[path = "../rendered/names/mod.rs"]
pub mod names;
