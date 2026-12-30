//! Run with `cargo run -p recite-bevy --example reactive_harbour`.
//! Pass a project directory when running from a packaged crate.

use std::{env, path::PathBuf};

#[path = "reactive_harbour/scenario.rs"]
mod scenario;

fn main() -> scenario::Result<()> {
    let root = env::args_os().nth(1).map_or_else(
        || {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/realistic/reactive-harbour")
        },
        PathBuf::from,
    );
    scenario::run(&root)
}
