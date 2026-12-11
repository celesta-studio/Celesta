//! Writes the plugin's synthetic VRM 1.0 avatar, the small figure its tests
//! run on (`src/synthetic.rs`), to a file: a model to try the plugin with
//! when no other is at hand.
//!
//! ```sh
//! cargo run --manifest-path plugins/Cargo.toml -p celesta-plugin-vrm --example synthetic-avatar -- avatar.vrm
//! ```

use celesta_plugin_vrm::synthetic::SyntheticVrm;
use std::{env, fs, process};

fn main() {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: synthetic-avatar <output.vrm>");
        process::exit(2);
    };
    if let Err(error) = fs::write(&path, SyntheticVrm::avatar().glb()) {
        eprintln!("could not write {path}: {error}");
        process::exit(1);
    }
}
