//! Sibling programs built independently by the per-package test runner: the
//! one way every plugin's tests find `celesta-codec-<id>` beside their own
//! test binary.
#![allow(dead_code)]

use celesta_media::{MediaProcess, ProviderFactory};
use std::path::{Path, PathBuf};

/// The Cargo profile folder (`target/debug`, say) the running test was built
/// into: above `deps/<test>` before Cargo 1.100, and above
/// `build/<package>/<hash>/out/<test>` in Cargo 1.100's build directory.
fn profile_dir() -> PathBuf {
    let executable = std::env::current_exe().unwrap();
    let folder = executable.parent().unwrap();
    let named = |path: &Path, name: &str| path.file_name().is_some_and(|own| own == name);
    let mut ancestors = folder.ancestors();
    if named(folder, "out") && ancestors.nth(3).is_some_and(|build| named(build, "build")) {
        ancestors.next().unwrap().to_path_buf()
    } else {
        folder.parent().unwrap().to_path_buf()
    }
}

/// The built program `celesta-codec-<id>` in the target directory.
pub fn executable(id: &str) -> PathBuf {
    let program = profile_dir().join(format!(
        "celesta-codec-{id}{}",
        std::env::consts::EXE_SUFFIX
    ));
    assert!(
        program.is_file(),
        "build the codec programs first: {}",
        program.display()
    );
    program
}

/// Starts [`executable`]`(id)` in its own folder, as Celesta starts a media
/// plugin.
pub fn factory(id: &str) -> ProviderFactory {
    let executable = executable(id);
    let directory = executable.parent().unwrap().to_path_buf();
    MediaProcess::factory(executable, directory)
}
