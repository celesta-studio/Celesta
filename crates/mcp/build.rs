//! Finds the Celesta skills that `src/docs.rs` embeds. A published crate
//! cannot reach outside its own folder, so `scripts/bundle-crate-files.mjs`
//! copies the docs into `bundled/` before `cargo publish`. Only a crate at
//! `crates/mcp` reads the repository's copy.

use std::path::PathBuf;

fn main() {
    let manifest =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let repository = manifest
        .ancestors()
        .nth(2)
        .filter(|_| manifest.ends_with("crates/mcp"))
        .map(|root| root.join("skills").join("celesta"));
    let dir = repository
        .filter(|dir| dir.join("SKILL.md").is_file())
        .unwrap_or_else(|| manifest.join("bundled").join("skills").join("celesta"));
    assert!(
        dir.join("SKILL.md").is_file(),
        "the celesta skill is missing from {}: run `node scripts/bundle-crate-files.mjs` before packaging",
        dir.display()
    );
    println!("cargo::rerun-if-changed={}", dir.display());
    println!(
        "cargo::rerun-if-changed={}",
        dir.with_file_name("celesta-from-remotion").display()
    );
    println!("cargo::rustc-env=CELESTA_SKILL_DIR={}", dir.display());
}
