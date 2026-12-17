//! Which plugins may run without asking the user first. Plugins from the
//! user's folder, a folder the user added, or a project run only once the
//! user allowed them as
//! they are now: a plugin's fingerprint covers its manifest and every file
//! the manifest names (its programs, module, and declarations), so changing
//! one of those, as an update does, is asked about again. Other files in the
//! plugin's folder are not part of it. Plugins named explicitly and the
//! ones bundled with Celesta are not asked about. A file downloaded from
//! the internet is marked so the question can say so (the Mark of the Web
//! on Windows, the quarantine attribute on macOS).

use crate::locations::PluginSource;
use crate::lock::Lockfile;
use crate::manifest::{DiscoveryError, InstalledPlugins, MANIFEST, PluginEntry, WaitingImports};
use crate::settings::{Allowance, UserSettings};
use semver::VersionReq;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

impl PluginSource {
    /// Whether plugins from here run only once the user allowed them. Every
    /// source is decided here by name, so a new one has to be.
    pub fn needs_allowance(self) -> bool {
        match self {
            Self::Project | Self::User | Self::Folder => true,
            // A store plugin's check is its tree hash, which discovery
            // compares with the one recorded at install (see
            // `crate::RegistryContext`).
            Self::Explicit | Self::Locked | Self::Registry | Self::Bundled => false,
        }
    }
}

/// `sha256:` and the hash of `entry`'s manifest and of every file it names
/// (a missing one as empty), each with its path, in a fixed order.
pub fn fingerprint(entry: &PluginEntry) -> io::Result<String> {
    let manifest = &entry.manifest;
    let mut named: Vec<&String> = manifest
        .executable
        .values()
        .chain(&manifest.module)
        .chain(&manifest.types)
        .chain(&manifest.hooks)
        .chain(&manifest.ambient_types)
        .collect();
    named.sort();
    named.dedup();
    let mut hash = Sha256::new();
    add(
        &mut hash,
        MANIFEST,
        Some(File::open(entry.directory.join(MANIFEST))?),
    )?;
    for name in named {
        match File::open(entry.file(name)) {
            Ok(file) => add(&mut hash, name, Some(file))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => add(&mut hash, name, None)?,
            Err(error) => return Err(error),
        }
    }
    Ok(format!("sha256:{}", lower_hex(&hash.finalize())))
}

/// Adds `name` and the contents of `file` (none as empty) to `hash`, a
/// piece at a time so a large file is never held whole. Lengths come first,
/// so no two different lists hash alike.
fn add(hash: &mut Sha256, name: &str, file: Option<File>) -> io::Result<()> {
    hash.update((name.len() as u64).to_le_bytes());
    hash.update(name.as_bytes());
    let Some(mut file) = file else {
        hash.update(0u64.to_le_bytes());
        return Ok(());
    };
    hash.update(file.metadata()?.len().to_le_bytes());
    let mut buffer = [0; 64 * 1024];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => hash.update(&buffer[..read]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

impl PluginEntry {
    /// Whether its files are still those the user allowed
    /// ([`PluginEntry::approved`]); always, for a plugin that was not
    /// allowed for its fingerprint. The error says why it may not run.
    pub fn check_approved(&self) -> Result<(), String> {
        let Some(approved) = &self.approved else {
            return Ok(());
        };
        match fingerprint(self) {
            Ok(current) if current == *approved => Ok(()),
            Ok(_) => Err(format!(
                "{} changed since you allowed it; reload plugins to allow it again",
                self.directory.display()
            )),
            Err(error) => Err(format!(
                "{} could not be checked against what you allowed: {error}",
                self.directory.display()
            )),
        }
    }
}

/// Two lowercase hex digits a byte, as `{:x}` wrote a digest before sha2
/// 0.11, so the fingerprints saved in the settings still match.
fn lower_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Whether `path` was downloaded from the internet, as far as the platform
/// records it: on Windows, a Mark of the Web (`Zone.Identifier`) naming the
/// internet or an untrusted zone; on macOS, the quarantine attribute
/// (`com.apple.quarantine`, whatever its flags) that browsers and Archive
/// Utility set and Gatekeeper checks. Elsewhere, and for files without the
/// mark, `false`.
pub fn from_the_internet(path: &Path) -> bool {
    #[cfg(windows)]
    {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        std::fs::read(stream).is_ok_and(|bytes| zone_is_internet(&zone_text(&bytes)))
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: both names are NUL-terminated; a null buffer of size 0
        // asks only for the value's size.
        let size = unsafe {
            libc::getxattr(
                path.as_ptr(),
                c"com.apple.quarantine".as_ptr(),
                std::ptr::null_mut(),
                0,
                0,
                0,
            )
        };
        size >= 0
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = path;
        false
    }
}

/// A `Zone.Identifier` stream's bytes as text. The format names no
/// encoding: browsers write ASCII, but a tool may write UTF-16 (with its
/// byte-order mark) or a local code page in a URL line; the `ZoneId` line is
/// ASCII in all of them, so reading the rest loosely keeps it.
pub fn zone_text(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            String::from_utf16_lossy(&units)
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Whether a `Zone.Identifier` stream's text names zone 3 (internet) or 4
/// (restricted).
pub fn zone_is_internet(text: &str) -> bool {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("ZoneId="))
        .any(|zone| matches!(zone.trim(), "3" | "4"))
}

/// Marks `path` as a browser marks a download (`com.apple.quarantine`), for
/// tests here and in [`crate::child`].
#[cfg(all(test, target_os = "macos"))]
pub(crate) fn set_quarantine(path: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    let value = b"0081;00000000;Safari;";
    // SAFETY: both strings are NUL-terminated and `value` outlives the call.
    let result = unsafe {
        libc::setxattr(
            path.as_ptr(),
            c"com.apple.quarantine".as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        )
    };
    assert_eq!(result, 0, "{}", io::Error::last_os_error());
}

/// A plugin that waits for the user to allow it.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingPlugin {
    pub entry: PluginEntry,
    pub fingerprint: String,
    /// Allowed once, but changed since.
    pub changed: bool,
    /// Its manifest or a file it names came from the internet.
    pub from_the_internet: bool,
}

impl PendingPlugin {
    fn new(entry: PluginEntry, fingerprint: String, changed: bool) -> Self {
        let manifest = &entry.manifest;
        let from_the_internet = std::iter::once(MANIFEST)
            .chain(manifest.executable.values().map(String::as_str))
            .chain(manifest.module.as_deref())
            .chain(manifest.types.as_deref())
            .chain(manifest.hooks.as_deref())
            .chain(manifest.ambient_types.as_deref())
            .any(|name| from_the_internet(&entry.file(name)));
        Self {
            entry,
            fingerprint,
            changed,
            from_the_internet,
        }
    }
}

/// What may run of what was found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Allowed {
    /// What may run now.
    pub plugins: InstalledPlugins,
    /// What waits for the user, in search order.
    pub pending: Vec<PendingPlugin>,
    /// What the user turned off, in search order.
    pub disabled: Vec<PluginEntry>,
    /// Plugins whose files could not be read to fingerprint them, and why.
    pub unreadable: Vec<String>,
    /// What would run but for a dependency that cannot.
    pub unmet: Vec<UnmetDependency>,
}

/// A plugin kept from running because a plugin it depends on cannot run
/// within its requirement.
#[derive(Clone, Debug, PartialEq)]
pub struct UnmetDependency {
    pub entry: PluginEntry,
    /// The id it depends on.
    pub dependency: String,
    /// The versions of it the plugin accepts.
    pub requirement: VersionReq,
    pub found: DependencyState,
}

/// What runs with the id a plugin depends on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DependencyState {
    /// Nothing: no plugin has the id, or each that has it is turned off or
    /// was skipped.
    Missing,
    /// This version, outside the requirement (or not a version at all).
    Version(String),
    /// A plugin that waits for the user's approval.
    Waiting,
}

impl UnmetDependency {
    /// The error that says why it does not run. When it is the copy `lock`
    /// (the project's) locks and the lock does not pin the dependency
    /// within the requirement, such as a lock written before the plugin
    /// needed it, its message tells how to fix it with `celesta plugin
    /// update`.
    pub fn error(&self, lock: Option<&Lockfile>) -> DiscoveryError {
        let id = &self.entry.manifest.id;
        let locked = lock.is_some_and(|lock| match self.entry.source {
            PluginSource::Locked => lock.plugins.contains_key(id),
            PluginSource::Project => lock.local.contains_key(id),
            _ => false,
        });
        let pinned = lock.is_some_and(|lock| {
            lock.version(&self.dependency)
                .is_some_and(|version| self.requirement.matches(version))
        });
        DiscoveryError::UnmetDependency {
            path: self.entry.directory.clone(),
            id: id.clone(),
            dependency: self.dependency.clone(),
            requirement: self.requirement.clone(),
            found: self.found.clone(),
            locked,
            update: locked && !pinned,
        }
    }
}

impl InstalledPlugins {
    /// Sorts these into the plugins `settings` allows to run, the ones that
    /// wait for the user (see [`PluginSource::needs_allowance`]), and the
    /// ones the user turned off. A plugin that waits or is off does not run.
    /// One that is off gives way to the next plugin with its id, which
    /// discovery ([`InstalledPlugins::find_with`]) lists after it; one that
    /// waits does not, so a plugin the user has not allowed is not silently
    /// replaced by another. The
    /// waiting ones are also the result's [`InstalledPlugins::waiting`], for
    /// the React runtime to stand in for ([`WaitingImports::StandIn`]).
    pub fn allowed_by(self, settings: &UserSettings) -> Allowed {
        self.allowed_allowing(settings, &[])
    }

    /// [`InstalledPlugins::allowed_by`], with the plugins whose id is in
    /// `allow` allowed for this run as they are now, without asking. A
    /// plugin the user turned off stays off.
    pub fn allowed_allowing(self, settings: &UserSettings, allow: &[String]) -> Allowed {
        let mut allowed = Allowed::default();
        allowed.plugins.waiting_imports = WaitingImports::StandIn;
        for entry in self.plugins {
            if settings.is_disabled(&entry.manifest.id, &entry.directory) {
                allowed.disabled.push(entry);
                continue;
            }
            if !entry.source.needs_allowance() || allow.contains(&entry.manifest.id) {
                allowed.plugins.plugins.push(entry);
                continue;
            }
            let fingerprint = match fingerprint(&entry) {
                Ok(fingerprint) => fingerprint,
                Err(error) => {
                    allowed.unreadable.push(format!(
                        "{} was skipped: its files could not be read: {error}",
                        entry.directory.display()
                    ));
                    continue;
                }
            };
            match settings.allowance(&entry.manifest.id, &entry.directory, &fingerprint) {
                Allowance::Allowed => allowed.plugins.plugins.push(PluginEntry {
                    approved: Some(fingerprint),
                    ..entry
                }),
                Allowance::Changed => {
                    allowed
                        .pending
                        .push(PendingPlugin::new(entry, fingerprint, true))
                }
                Allowance::New => {
                    allowed
                        .pending
                        .push(PendingPlugin::new(entry, fingerprint, false))
                }
            }
        }
        allowed.plugins.waiting = allowed
            .pending
            .iter()
            .map(|pending| pending.entry.clone())
            .collect();
        allowed.stop_unmet();
        allowed
    }
}

impl Allowed {
    /// Moves each plugin with a dependency that does not run within its
    /// requirement from `plugins` to `unmet`, again until none moves, so a
    /// plugin needing a stopped one stops too.
    fn stop_unmet(&mut self) {
        loop {
            let unmet: Vec<UnmetDependency> = self
                .plugins
                .plugins
                .iter()
                .filter_map(|entry| self.unmet_dependency(entry))
                .collect();
            if unmet.is_empty() {
                return;
            }
            self.plugins.plugins.retain(|entry| {
                !unmet
                    .iter()
                    .any(|unmet| unmet.entry.manifest.id == entry.manifest.id)
            });
            self.unmet.extend(unmet);
        }
    }

    /// `entry`'s first dependency that does not run within its requirement.
    fn unmet_dependency(&self, entry: &PluginEntry) -> Option<UnmetDependency> {
        entry
            .manifest
            .dependencies
            .iter()
            .find_map(|(dependency, requirement)| {
                Some(UnmetDependency {
                    entry: entry.clone(),
                    dependency: dependency.clone(),
                    requirement: requirement.clone(),
                    found: self.unmet_state(dependency, requirement)?,
                })
            })
    }

    /// What runs with `id`, unless it is a version within `requirement`.
    fn unmet_state(&self, id: &str, requirement: &VersionReq) -> Option<DependencyState> {
        let running = self
            .plugins
            .plugins
            .iter()
            .find(|entry| entry.manifest.id == id);
        match running {
            Some(entry) => {
                let version = &entry.manifest.version;
                let within = semver::Version::parse(version)
                    .is_ok_and(|version| requirement.matches(&version));
                (!within).then(|| DependencyState::Version(version.clone()))
            }
            None if self
                .pending
                .iter()
                .any(|pending| pending.entry.manifest.id == id) =>
            {
                Some(DependencyState::Waiting)
            }
            None => Some(DependencyState::Missing),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locations::SearchPath;
    use crate::manifest::discover_in;

    /// A `celesta` range this Celesta is in.
    const COMPATIBLE: &str = concat!("=", env!("CARGO_PKG_VERSION"));

    fn plugin(directory: &Path, id: &str) {
        std::fs::create_dir_all(directory.join("js")).unwrap();
        std::fs::write(
            directory.join(MANIFEST),
            serde_json::json!({ "id": id, "version": "1", "protocol": 1, "celesta": COMPATIBLE, "module": "js/index.js" })
                .to_string(),
        )
        .unwrap();
        std::fs::write(directory.join("js/index.js"), "export {};").unwrap();
    }

    fn found(root: &Path, source: PluginSource) -> InstalledPlugins {
        let (plugins, errors) = discover_in(&[SearchPath {
            path: root.to_path_buf(),
            source,
        }]);
        assert!(errors.is_empty(), "{errors:?}");
        InstalledPlugins {
            plugins,
            ..InstalledPlugins::default()
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_quarantined_file_came_from_the_internet() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("program");
        std::fs::write(&file, b"x").unwrap();
        assert!(!from_the_internet(&file));
        set_quarantine(&file);
        assert!(from_the_internet(&file));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_missing_file_did_not_come_from_the_internet() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!from_the_internet(&dir.path().join("missing")));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn an_unmarked_folder_or_a_path_with_a_nul_did_not_come_from_the_internet() {
        use std::os::unix::ffi::OsStrExt;
        let dir = tempfile::tempdir().unwrap();
        assert!(!from_the_internet(dir.path()));
        assert!(!from_the_internet(Path::new(std::ffi::OsStr::from_bytes(
            b"a\0b"
        ))));
    }

    #[test]
    fn digests_are_written_as_lowercase_hex() {
        // SHA-256 of "abc" (FIPS 180-2), as the saved fingerprints spell it.
        assert_eq!(
            lower_hex(&Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn fingerprints_change_with_the_files() {
        let root = tempfile::tempdir().unwrap();
        plugin(&root.path().join("p"), "p");
        let entry = || found(root.path(), PluginSource::User).plugins.remove(0);
        let first = fingerprint(&entry()).unwrap();
        assert!(first.starts_with("sha256:"));
        assert_eq!(fingerprint(&entry()).unwrap(), first);
        std::fs::write(root.path().join("p/js/index.js"), "export const x = 1;").unwrap();
        let module_changed = fingerprint(&entry()).unwrap();
        assert_ne!(module_changed, first);

        // The program, for this platform or another, and the manifest itself.
        let (os, arch) = crate::platform();
        let manifest = |executable: serde_json::Value, version: &str| {
            std::fs::write(
                root.path().join("p").join(MANIFEST),
                serde_json::json!({
                    "id": "p", "version": version, "protocol": 1, "celesta": COMPATIBLE,
                    "module": "js/index.js", "executable": executable,
                })
                .to_string(),
            )
            .unwrap();
        };
        std::fs::create_dir_all(root.path().join("p/bin")).unwrap();
        std::fs::write(root.path().join("p/bin/p"), "one").unwrap();
        manifest(serde_json::json!({ format!("{os}-{arch}"): "bin/p" }), "1");
        let with_program = fingerprint(&entry()).unwrap();
        assert_ne!(with_program, module_changed);
        std::fs::write(root.path().join("p/bin/p"), "two").unwrap();
        let program_changed = fingerprint(&entry()).unwrap();
        assert_ne!(program_changed, with_program);
        std::fs::write(root.path().join("p/bin/other"), "x").unwrap();
        manifest(
            serde_json::json!({ format!("{os}-{arch}"): "bin/p", "plan9-mips": "bin/other" }),
            "1",
        );
        let other_platform = fingerprint(&entry()).unwrap();
        assert_ne!(other_platform, program_changed);
        manifest(
            serde_json::json!({ format!("{os}-{arch}"): "bin/p", "plan9-mips": "bin/other" }),
            "2",
        );
        assert_ne!(fingerprint(&entry()).unwrap(), other_platform);
    }

    #[test]
    fn fingerprints_change_with_the_hooks_and_ambient_declarations() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("p");
        std::fs::create_dir_all(directory.join("js")).unwrap();
        std::fs::create_dir_all(directory.join("types")).unwrap();
        std::fs::write(directory.join("js/hooks.mjs"), "export default {};").unwrap();
        std::fs::write(directory.join("types/ambient.d.ts"), "").unwrap();
        std::fs::write(
            directory.join(MANIFEST),
            serde_json::json!({
                "id": "p", "version": "1", "protocol": 1, "celesta": COMPATIBLE,
                "hooks": "js/hooks.mjs", "ambientTypes": "types/ambient.d.ts",
            })
            .to_string(),
        )
        .unwrap();
        let entry = || found(root.path(), PluginSource::User).plugins.remove(0);
        let first = fingerprint(&entry()).unwrap();
        std::fs::write(
            directory.join("js/hooks.mjs"),
            "export default { bundler() {} };",
        )
        .unwrap();
        let hooks_changed = fingerprint(&entry()).unwrap();
        assert_ne!(hooks_changed, first);
        std::fs::write(
            directory.join("types/ambient.d.ts"),
            "declare module '*.palette';",
        )
        .unwrap();
        assert_ne!(fingerprint(&entry()).unwrap(), hooks_changed);
    }

    #[test]
    fn a_plugin_whose_files_cannot_be_read_neither_runs_nor_waits() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("p");
        // The module is a folder, which cannot be read as a file anywhere.
        std::fs::create_dir_all(directory.join("js")).unwrap();
        std::fs::write(
            directory.join(MANIFEST),
            serde_json::json!({ "id": "p", "version": "1", "protocol": 1, "celesta": COMPATIBLE, "module": "js" })
                .to_string(),
        )
        .unwrap();
        let allowed = found(root.path(), PluginSource::User).allowed_by(&UserSettings::default());
        assert!(allowed.plugins.plugins.is_empty());
        assert!(allowed.pending.is_empty());
        assert_eq!(allowed.unreadable.len(), 1, "{:?}", allowed.unreadable);
    }

    #[test]
    fn a_zone_stream_reads_whatever_its_encoding() {
        assert!(zone_is_internet(&zone_text(
            b"[ZoneTransfer]\r\nZoneId=3\r\n"
        )));
        // A local code page in a URL line is not UTF-8.
        assert!(zone_is_internet(&zone_text(
            b"[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=C:\\\x83\x5c\r\n"
        )));
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "[ZoneTransfer]\r\nZoneId=3\r\n"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        assert!(zone_is_internet(&zone_text(&utf16)));
        assert!(!zone_is_internet(&zone_text(
            b"[ZoneTransfer]\r\nZoneId=2\r\n"
        )));
    }

    #[test]
    fn user_and_project_plugins_wait_until_allowed() {
        let root = tempfile::tempdir().unwrap();
        plugin(&root.path().join("p"), "p");
        let mut settings = UserSettings::default();

        for source in [PluginSource::Explicit, PluginSource::Bundled] {
            let allowed = found(root.path(), source).allowed_by(&settings);
            assert_eq!(allowed.plugins.plugins.len(), 1, "{source:?}");
            assert!(allowed.pending.is_empty());
        }
        for source in [
            PluginSource::User,
            PluginSource::Project,
            PluginSource::Folder,
        ] {
            let allowed = found(root.path(), source).allowed_by(&settings);
            assert!(allowed.plugins.plugins.is_empty(), "{source:?}");
            assert_eq!(allowed.pending.len(), 1);
            assert!(!allowed.pending[0].changed);
            // The runtime stands in for it, and does not load it.
            assert_eq!(allowed.plugins.waiting, [allowed.pending[0].entry.clone()]);
            assert_eq!(allowed.plugins.waiting_imports, WaitingImports::StandIn);
            let runtime: serde_json::Value =
                serde_json::from_str(&allowed.plugins.runtime().plugins).unwrap();
            assert_eq!(runtime["plugins"], serde_json::json!({}));
            assert_eq!(
                runtime["waiting"]["p"]["directory"],
                root.path().join("p").to_string_lossy().as_ref()
            );
        }

        let pending = found(root.path(), PluginSource::User)
            .allowed_by(&settings)
            .pending
            .remove(0);
        settings.allow("p", &pending.entry.directory, &pending.fingerprint);
        let allowed = found(root.path(), PluginSource::User).allowed_by(&settings);
        assert_eq!(allowed.plugins.plugins.len(), 1);

        // Turned off: it neither runs nor waits.
        let mut off = settings.clone();
        off.set_enabled("p", &root.path().join("p"), false);
        let allowed = found(root.path(), PluginSource::User).allowed_by(&off);
        assert!(allowed.plugins.plugins.is_empty() && allowed.pending.is_empty());
        assert!(allowed.plugins.waiting.is_empty());
        assert_eq!(allowed.disabled.len(), 1);

        // Changed since it was allowed: asked again, as a change.
        std::fs::write(root.path().join("p/js/index.js"), "export const x = 1;").unwrap();
        let allowed = found(root.path(), PluginSource::User).allowed_by(&settings);
        assert!(allowed.plugins.plugins.is_empty());
        assert!(allowed.pending[0].changed);
    }

    #[test]
    fn an_allowed_plugin_is_checked_again_before_it_runs() {
        let root = tempfile::tempdir().unwrap();
        plugin(&root.path().join("p"), "p");
        let explicit =
            found(root.path(), PluginSource::Explicit).allowed_by(&UserSettings::default());
        assert_eq!(explicit.plugins.plugins[0].approved, None);

        let mut settings = UserSettings::default();
        let pending = found(root.path(), PluginSource::User)
            .allowed_by(&settings)
            .pending
            .remove(0);
        settings.allow("p", &pending.entry.directory, &pending.fingerprint);
        let entry = found(root.path(), PluginSource::User)
            .allowed_by(&settings)
            .plugins
            .plugins
            .remove(0);
        assert_eq!(entry.approved, Some(pending.fingerprint));
        assert_eq!(entry.check_approved(), Ok(()));

        // Replaced while the editor stays open: refused until allowed again.
        std::fs::write(root.path().join("p/js/index.js"), "export const x = 1;").unwrap();
        let error = entry.check_approved().unwrap_err();
        assert!(error.contains("changed since you allowed it"), "{error}");
        assert_eq!(explicit.plugins.plugins[0].check_approved(), Ok(()));
    }

    /// What `settings` lets run of the plugins in `roots`, searched in order,
    /// as discovery and the app sort them.
    fn allowed_in(roots: &[(&Path, PluginSource)], settings: &UserSettings) -> Allowed {
        let paths: Vec<SearchPath> = roots
            .iter()
            .map(|(root, source)| SearchPath {
                path: root.to_path_buf(),
                source: *source,
            })
            .collect();
        let (plugins, errors) = crate::manifest::discover_in_with(
            &paths,
            |entry| settings.is_disabled(&entry.manifest.id, &entry.directory),
            None,
            &crate::registry::StoreSearch::default(),
        );
        assert!(errors.is_empty(), "{errors:?}");
        InstalledPlugins {
            plugins,
            ..InstalledPlugins::default()
        }
        .allowed_by(settings)
    }

    fn directories(entries: &[PluginEntry]) -> Vec<&Path> {
        entries
            .iter()
            .map(|entry| entry.directory.as_path())
            .collect()
    }

    #[test]
    fn a_plugin_turned_off_gives_way_to_the_next_with_its_id() {
        let (user, bundled) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        plugin(&user.path().join("ffmpeg"), "ffmpeg");
        plugin(&bundled.path().join("ffmpeg"), "ffmpeg");
        let roots = [
            (user.path(), PluginSource::User),
            (bundled.path(), PluginSource::Bundled),
        ];
        let mut settings = UserSettings::default();
        let pending = allowed_in(&roots, &settings).pending.remove(0);
        settings.allow("ffmpeg", &pending.entry.directory, &pending.fingerprint);

        // On, it hides the bundled one.
        let allowed = allowed_in(&roots, &settings);
        assert_eq!(
            directories(&allowed.plugins.plugins),
            [user.path().join("ffmpeg")]
        );

        // Off, the bundled one runs in its place, and both are listed.
        settings.set_enabled("ffmpeg", &user.path().join("ffmpeg"), false);
        let allowed = allowed_in(&roots, &settings);
        assert_eq!(directories(&allowed.disabled), [user.path().join("ffmpeg")]);
        assert_eq!(
            directories(&allowed.plugins.plugins),
            [bundled.path().join("ffmpeg")]
        );
        assert!(allowed.pending.is_empty());

        // Every one with the id off: nothing with it runs.
        settings.set_enabled("ffmpeg", &bundled.path().join("ffmpeg"), false);
        let allowed = allowed_in(&roots, &settings);
        assert!(allowed.plugins.plugins.is_empty());
        assert_eq!(allowed.disabled.len(), 2);
    }

    #[test]
    fn the_plugin_used_in_place_of_one_turned_off_is_asked_about_as_ever() {
        let (user, folder, bundled) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        for root in [&user, &folder, &bundled] {
            plugin(&root.path().join("p"), "p");
        }
        let roots = [
            (user.path(), PluginSource::User),
            (folder.path(), PluginSource::Folder),
            (bundled.path(), PluginSource::Bundled),
        ];
        let mut settings = UserSettings::default();
        settings.set_enabled("p", &user.path().join("p"), false);
        // The added folder's takes its place, and waits; waiting, it does not
        // give way to the bundled one.
        let allowed = allowed_in(&roots, &settings);
        assert_eq!(directories(&allowed.disabled), [user.path().join("p")]);
        assert_eq!(allowed.pending.len(), 1);
        assert_eq!(allowed.pending[0].entry.directory, folder.path().join("p"));
        assert!(allowed.plugins.plugins.is_empty());
    }

    #[test]
    fn a_waiting_plugin_does_not_give_way() {
        let (user, bundled) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        plugin(&user.path().join("p"), "p");
        plugin(&bundled.path().join("p"), "p");
        let roots = [
            (user.path(), PluginSource::User),
            (bundled.path(), PluginSource::Bundled),
        ];
        let allowed = allowed_in(&roots, &UserSettings::default());
        assert_eq!(
            directories(&allowed.plugins.waiting),
            [user.path().join("p")]
        );
        assert!(allowed.plugins.plugins.is_empty());
    }

    #[test]
    fn a_plugin_turned_off_behind_the_one_used_is_not_listed() {
        let (bundled, user) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        plugin(&bundled.path().join("p"), "p");
        plugin(&user.path().join("p"), "p");
        // Searched first, the bundled one takes the id; the one after it was
        // never in use, turned off or not.
        let roots = [
            (bundled.path(), PluginSource::Bundled),
            (user.path(), PluginSource::User),
        ];
        let mut settings = UserSettings::default();
        settings.set_enabled("p", &user.path().join("p"), false);
        let allowed = allowed_in(&roots, &settings);
        assert_eq!(
            directories(&allowed.plugins.plugins),
            [bundled.path().join("p")]
        );
        assert!(allowed.disabled.is_empty());
    }

    #[test]
    fn command_line_discovery_runs_only_what_the_app_or_the_command_allowed() {
        let root = tempfile::tempdir().unwrap();
        // Discovery also reads the real user's folders: an id none uses.
        let id = "approval-test-command-line";
        plugin(&root.path().join("p"), id);
        let mut settings = UserSettings {
            plugin_folders: vec![root.path().to_path_buf()],
            ..UserSettings::default()
        };
        let find = |settings: &UserSettings, allow: &[&str]| {
            let allow: Vec<String> = allow.iter().map(|id| id.to_string()).collect();
            InstalledPlugins::find_allowing(&[], &allow, settings)
        };
        let runs = |found: &InstalledPlugins| found.plugins.iter().any(|e| e.manifest.id == id);
        let waits = |found: &InstalledPlugins| found.waiting.iter().any(|e| e.manifest.id == id);
        let said_it_waits = |errors: &[DiscoveryError], was_changed: bool| {
            errors.iter().any(|error| {
                matches!(error, DiscoveryError::WaitsForApproval { id: waiting, changed, .. }
                    if waiting == id && *changed == was_changed)
            })
        };

        // Not allowed yet: skipped, saying how to allow it, and an entry
        // importing it fails rather than leaving its layers out.
        let (found, errors) = find(&settings, &[]);
        assert!(!runs(&found) && waits(&found));
        assert!(said_it_waits(&errors, false), "{errors:?}");
        let message = errors
            .iter()
            .find(|error| matches!(error, DiscoveryError::WaitsForApproval { id: waiting, .. } if waiting == id))
            .unwrap()
            .to_string();
        assert!(
            message.contains(&format!("--allow-plugin {id}")),
            "{message}"
        );
        assert_eq!(found.waiting_imports, WaitingImports::Fail);
        assert_eq!(found.runtime().waiting_imports, WaitingImports::Fail);

        // `--allow-plugin` runs it as it is, for this run only.
        let (found, errors) = find(&settings, &[id]);
        assert!(runs(&found) && !waits(&found), "{errors:?}");
        assert!(!said_it_waits(&errors, false));
        assert!(settings.allowed_plugins.is_empty());

        // Allowed in the app: it runs.
        let entry = find(&settings, &[])
            .0
            .waiting
            .into_iter()
            .find(|entry| entry.manifest.id == id)
            .unwrap();
        settings.allow(id, &entry.directory, &fingerprint(&entry).unwrap());
        let (found, errors) = find(&settings, &[]);
        assert!(runs(&found), "{errors:?}");

        // Changed since: it waits again, as a change.
        std::fs::write(root.path().join("p/js/index.js"), "export const x = 1;").unwrap();
        let (found, errors) = find(&settings, &[]);
        assert!(!runs(&found) && waits(&found));
        assert!(said_it_waits(&errors, true), "{errors:?}");

        // Turned off in the app: `--allow-plugin` does not turn it on, and
        // still names a plugin that was found.
        settings.set_enabled(id, &entry.directory, false);
        let (found, errors) = find(&settings, &[id]);
        assert!(!runs(&found) && !waits(&found));
        assert!(
            !errors
                .iter()
                .any(|error| matches!(error, DiscoveryError::UnknownAllowance { .. })),
            "{errors:?}"
        );

        // Named explicitly, it needs no approval.
        let (found, errors) = InstalledPlugins::find_allowing(
            &[root.path().to_path_buf()],
            &[],
            &UserSettings::default(),
        );
        assert!(runs(&found), "{errors:?}");

        // An id no plugin has is reported once.
        let none = "approval-test-command-line-none";
        let (_, errors) = find(&UserSettings::default(), &[none, none]);
        assert_eq!(
            errors
                .iter()
                .filter(
                    |error| matches!(error, DiscoveryError::UnknownAllowance { id } if id == none)
                )
                .count(),
            1,
            "{errors:?}"
        );
    }

    /// Writes plugin `id` at `version` into `root`'s folder of that name,
    /// needing each of `dependencies` (id and requirement).
    fn plugin_needing(root: &Path, id: &str, version: &str, dependencies: &[(&str, &str)]) {
        let directory = root.join(id);
        std::fs::create_dir_all(directory.join("js")).unwrap();
        let dependencies: serde_json::Map<String, serde_json::Value> = dependencies
            .iter()
            .map(|&(id, requirement)| (id.to_owned(), requirement.into()))
            .collect();
        std::fs::write(
            directory.join(MANIFEST),
            serde_json::json!({
                "id": id, "version": version, "protocol": 1, "celesta": COMPATIBLE,
                "module": "js/index.js", "dependencies": dependencies,
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(directory.join("js/index.js"), "export {};").unwrap();
    }

    fn ids(entries: &[PluginEntry]) -> Vec<&str> {
        entries
            .iter()
            .map(|entry| entry.manifest.id.as_str())
            .collect()
    }

    /// The unmet dependencies as dependent, dependency, and what was found.
    fn unmet(allowed: &Allowed) -> Vec<(&str, &str, &DependencyState)> {
        allowed
            .unmet
            .iter()
            .map(|unmet| {
                (
                    unmet.entry.manifest.id.as_str(),
                    unmet.dependency.as_str(),
                    &unmet.found,
                )
            })
            .collect()
    }

    #[test]
    fn a_plugin_whose_dependency_is_missing_does_not_run() {
        let root = tempfile::tempdir().unwrap();
        plugin_needing(
            root.path(),
            "sharevox",
            "0.12.0",
            &[("voicevox", "^0.12.0")],
        );
        let roots = [(root.path(), PluginSource::Bundled)];
        let allowed = allowed_in(&roots, &UserSettings::default());
        assert!(allowed.plugins.plugins.is_empty());
        assert_eq!(
            unmet(&allowed),
            [("sharevox", "voicevox", &DependencyState::Missing)]
        );
        assert_eq!(
            allowed.unmet[0].requirement,
            semver::VersionReq::parse("^0.12.0").unwrap()
        );
        assert_eq!(
            allowed.unmet[0].error(None).to_string(),
            format!(
                "{} was skipped: it needs voicevox ^0.12.0, and no plugin voicevox can run",
                root.path().join("sharevox").display()
            )
        );

        // With the dependency there, both run.
        plugin_needing(root.path(), "voicevox", "0.12.1", &[]);
        let allowed = allowed_in(&roots, &UserSettings::default());
        assert_eq!(ids(&allowed.plugins.plugins), ["sharevox", "voicevox"]);
        assert!(allowed.unmet.is_empty());
    }

    #[test]
    fn a_dependency_outside_the_requirement_stops_the_dependent() {
        let root = tempfile::tempdir().unwrap();
        plugin_needing(
            root.path(),
            "sharevox",
            "0.12.0",
            &[("voicevox", "^0.12.0")],
        );
        plugin_needing(root.path(), "voicevox", "0.11.0", &[]);
        let allowed = allowed_in(
            &[(root.path(), PluginSource::Bundled)],
            &UserSettings::default(),
        );
        assert_eq!(ids(&allowed.plugins.plugins), ["voicevox"]);
        assert_eq!(
            unmet(&allowed),
            [(
                "sharevox",
                "voicevox",
                &DependencyState::Version("0.11.0".to_owned())
            )]
        );
        assert_eq!(
            allowed.unmet[0].error(None).to_string(),
            format!(
                "{} was skipped: it needs voicevox ^0.12.0, and voicevox 0.11.0 is the one that runs",
                root.path().join("sharevox").display()
            )
        );
    }

    #[test]
    fn a_waiting_dependency_stops_the_dependent() {
        let (bundled, user) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        plugin_needing(
            bundled.path(),
            "sharevox",
            "0.12.0",
            &[("voicevox", "^0.12.0")],
        );
        plugin_needing(user.path(), "voicevox", "0.12.0", &[]);
        let roots = [
            (bundled.path(), PluginSource::Bundled),
            (user.path(), PluginSource::User),
        ];
        let allowed = allowed_in(&roots, &UserSettings::default());
        assert!(allowed.plugins.plugins.is_empty());
        assert_eq!(ids(&allowed.plugins.waiting), ["voicevox"]);
        assert_eq!(
            unmet(&allowed),
            [("sharevox", "voicevox", &DependencyState::Waiting)]
        );
        assert_eq!(
            allowed.unmet[0].error(None).to_string(),
            format!(
                "{} was skipped: it needs voicevox ^0.12.0, and voicevox waits for your approval; allow it in the app's Plugins tab; celesta-exporter also takes --allow-plugin voicevox",
                bundled.path().join("sharevox").display()
            )
        );
    }

    /// Why the lock's `user` 1.0.0, needing `dep ^1`, does not run, with
    /// `lock` as the project's lock and `dep` at `dep_version` in a project
    /// folder (waiting for approval), if any.
    fn locked_user_skipped(lock: &Lockfile, dep_version: Option<&str>) -> String {
        let (locked, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        plugin_needing(locked.path(), "user", "1.0.0", &[("dep", "^1")]);
        if let Some(version) = dep_version {
            plugin_needing(project.path(), "dep", version, &[]);
        }
        let paths = [
            SearchPath {
                path: locked.path().to_path_buf(),
                source: PluginSource::Bundled,
            },
            SearchPath {
                path: project.path().to_path_buf(),
                source: PluginSource::Project,
            },
        ];
        let (mut plugins, errors) = crate::manifest::discover_in_with(
            &paths,
            |_| false,
            None,
            &crate::registry::StoreSearch::default(),
        );
        assert!(errors.is_empty(), "{errors:?}");
        // As discovery marks the copy the lock names.
        for entry in &mut plugins {
            if entry.manifest.id == "user" {
                entry.source = PluginSource::Locked;
            }
        }
        let allowed = InstalledPlugins {
            plugins,
            ..InstalledPlugins::default()
        }
        .allowed_by(&UserSettings::default());
        assert_eq!(allowed.unmet.len(), 1, "{:?}", allowed.unmet);
        let message = allowed.unmet[0].error(Some(lock)).to_string();
        let prefix = format!(
            "{} was skipped: it needs dep ^1, and ",
            locked.path().join("user").display()
        );
        message
            .strip_prefix(&prefix)
            .unwrap_or_else(|| panic!("{message}"))
            .to_owned()
    }

    /// A lock of `user` 1.0.0 needing `dep ^1`, and of `dep` at `dep`, if
    /// any.
    fn user_lock(dep: Option<&str>) -> Lockfile {
        let hash = celesta_registry_format::Hash([1; 32]);
        let mut plugins: Vec<crate::registry::tests::Locked> = vec![("user", "1.0.0", &[])];
        let targets = [("any", hash)];
        if let Some(version) = dep {
            plugins.push(("dep", version, &targets));
        }
        let mut lock = crate::registry::tests::lock(&plugins);
        if dep.is_some() {
            lock.plugins.get_mut("user").unwrap().dependencies =
                std::collections::BTreeMap::from([("dep".to_owned(), "^1".parse().unwrap())]);
        }
        lock
    }

    #[test]
    fn a_waiting_dependency_asks_to_allow_it_rather_than_update() {
        let mut lock = user_lock(None);
        lock.local.insert(
            "dep".to_owned(),
            crate::lock::LocalPlugin {
                dependencies: Default::default(),
                path: "plugins/dep".to_owned(),
                version: "1.0.0".parse().unwrap(),
                other: Default::default(),
            },
        );
        let rest = locked_user_skipped(&lock, Some("1.0.0"));
        assert_eq!(
            rest,
            "dep waits for your approval; allow it in the app's Plugins tab; celesta-exporter also takes --allow-plugin dep"
        );
    }

    #[test]
    fn a_dependency_the_lock_pins_within_the_requirement_names_no_update() {
        let rest = locked_user_skipped(&user_lock(Some("1.2.0")), None);
        assert_eq!(rest, "no plugin dep can run");
    }

    #[test]
    fn a_dependency_the_lock_does_not_pin_within_the_requirement_names_the_update() {
        // A format 1 lock, written before `user` needed `dep`.
        let rest = locked_user_skipped(&user_lock(None), None);
        assert_eq!(
            rest,
            "no plugin dep can run; run `celesta plugin update user`"
        );

        // A lock entry outside what the manifest asks for, such as a stale
        // one.
        let rest = locked_user_skipped(&user_lock(Some("2.0.0")), None);
        assert_eq!(
            rest,
            "no plugin dep can run; run `celesta plugin update user`"
        );
    }

    #[test]
    fn a_chain_stops_together() {
        let root = tempfile::tempdir().unwrap();
        plugin_needing(root.path(), "a", "1.0.0", &[("b", "^1")]);
        plugin_needing(root.path(), "b", "1.0.0", &[("c", "^1")]);
        plugin_needing(root.path(), "other", "1.0.0", &[]);
        let allowed = allowed_in(
            &[(root.path(), PluginSource::Bundled)],
            &UserSettings::default(),
        );
        assert_eq!(ids(&allowed.plugins.plugins), ["other"]);
        let mut stopped = unmet(&allowed);
        stopped.sort_by_key(|&(id, ..)| id);
        assert_eq!(
            stopped,
            [
                ("a", "b", &DependencyState::Missing),
                ("b", "c", &DependencyState::Missing)
            ]
        );
    }

    #[test]
    fn a_turned_off_dependency_counts_as_missing() {
        let root = tempfile::tempdir().unwrap();
        plugin_needing(
            root.path(),
            "sharevox",
            "0.12.0",
            &[("voicevox", "^0.12.0")],
        );
        plugin_needing(root.path(), "voicevox", "0.12.0", &[]);
        let mut settings = UserSettings::default();
        settings.set_enabled("voicevox", &root.path().join("voicevox"), false);
        let allowed = allowed_in(&[(root.path(), PluginSource::Bundled)], &settings);
        assert!(allowed.plugins.plugins.is_empty());
        assert_eq!(ids(&allowed.disabled), ["voicevox"]);
        assert_eq!(
            unmet(&allowed),
            [("sharevox", "voicevox", &DependencyState::Missing)]
        );
    }

    #[test]
    fn the_mark_of_the_web_names_internet_zones() {
        assert!(zone_is_internet(
            "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.com/\r\n"
        ));
        assert!(zone_is_internet("[ZoneTransfer]\nZoneId=4\n"));
        assert!(!zone_is_internet("[ZoneTransfer]\nZoneId=1\n"));
        assert!(!zone_is_internet("[ZoneTransfer]\nZoneId=2\n"));
        assert!(!zone_is_internet(""));
    }

    #[cfg(windows)]
    #[test]
    fn a_marked_file_is_from_the_internet() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("index.js");
        std::fs::write(&file, "").unwrap();
        assert!(!from_the_internet(&file));
        let mut stream = file.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        assert!(from_the_internet(&file));
    }
}
