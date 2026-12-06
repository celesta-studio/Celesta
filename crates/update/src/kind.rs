//! What kind of installation this build is, as its packaging recorded it.

/// How a release package was installed, which decides whether it checks for
/// updates and, later, how it is updated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallKind {
    /// `Celesta.app` from the macOS disk image.
    MacosApp,
    /// The Windows installer or its zip, which hold the same files.
    Windows,
    /// The Linux command-line archive.
    LinuxArchive,
}

/// The kind a `CELESTA_UPDATE_KIND` value names; `None` for anything else.
pub fn parse_kind(value: &str) -> Option<InstallKind> {
    match value {
        "macos-app" => Some(InstallKind::MacosApp),
        "windows" => Some(InstallKind::Windows),
        "linux-archive" => Some(InstallKind::LinuxArchive),
        _ => None,
    }
}

/// The kind this build was packaged as. Release packages set
/// `CELESTA_UPDATE_KIND` when they are compiled; source builds, `cargo
/// install`, and the container image do not, and never check.
pub fn install_kind() -> Option<InstallKind> {
    option_env!("CELESTA_UPDATE_KIND").and_then(parse_kind)
}

/// The running Celesta's version.
pub fn current_version() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("the package version is semver")
}

/// The `User-Agent` of every request: the version and nothing else.
pub fn user_agent() -> String {
    format!("Celesta/{}", env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_kinds_parse() {
        assert_eq!(parse_kind("macos-app"), Some(InstallKind::MacosApp));
        assert_eq!(parse_kind("windows"), Some(InstallKind::Windows));
        assert_eq!(parse_kind("linux-archive"), Some(InstallKind::LinuxArchive));
    }

    #[test]
    fn unknown_kinds_do_not_check() {
        assert_eq!(parse_kind(""), None);
        assert_eq!(parse_kind("Windows"), None);
        assert_eq!(parse_kind("docker"), None);
    }

    #[test]
    fn a_test_build_has_no_kind() {
        // Tests are never built with CELESTA_UPDATE_KIND.
        assert_eq!(install_kind(), None);
    }

    #[test]
    fn the_user_agent_names_only_the_version() {
        assert_eq!(
            user_agent(),
            format!("Celesta/{}", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn the_current_version_is_the_workspace_version() {
        assert_eq!(current_version().to_string(), env!("CARGO_PKG_VERSION"));
    }
}
