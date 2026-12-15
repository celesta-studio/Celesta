//! The user's Celesta settings that decide what code Celesta may run: the
//! projects the user trusts, the plugins they allowed and turned off, and
//! the folders of plugins they added. They live in
//! `settings.json` in the user's Celesta settings folder
//! ([`user_settings_path`]), written whole and replaced atomically, and keep
//! keys this build does not know so that another build's settings survive.

use crate::locations::unsafe_reason;
use celesta_registry_format::Hash;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// The file in the user's Celesta settings folder.
pub const SETTINGS_FILE: &str = "settings.json";

/// The user's Celesta settings folder: `%APPDATA%\Celesta` on Windows,
/// `~/Library/Application Support/Celesta` on macOS, and
/// `$XDG_CONFIG_HOME/celesta` (by default `~/.config/celesta`) elsewhere.
/// `None` when the platform's variables are missing or not absolute.
pub fn user_settings_dir() -> Option<PathBuf> {
    user_settings_dir_from(std::env::consts::OS, |name| std::env::var_os(name))
}

fn user_settings_dir_from(os: &str, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name: &str| {
        var(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    match os {
        "windows" => absolute("APPDATA").map(|dir| dir.join("Celesta")),
        "macos" => absolute("HOME").map(|home| {
            home.join("Library")
                .join("Application Support")
                .join("Celesta")
        }),
        _ => absolute("XDG_CONFIG_HOME")
            .or_else(|| absolute("HOME").map(|home| home.join(".config")))
            .map(|config| config.join("celesta")),
    }
}

/// Where the user's settings are read from and written to.
pub fn user_settings_path() -> Option<PathBuf> {
    user_settings_dir().map(|dir| dir.join(SETTINGS_FILE))
}

/// A plugin the user allowed to run, as it was then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowedPlugin {
    pub id: String,
    /// Its directory, links resolved.
    pub directory: PathBuf,
    /// Its files' fingerprint (see [`crate::fingerprint`]); another means
    /// the plugin changed and is asked about again.
    pub fingerprint: String,
}

/// One plugin: its id in its directory (links resolved).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginKey {
    pub id: String,
    pub directory: PathBuf,
}

impl PluginKey {
    pub fn new(id: &str, directory: &Path) -> Self {
        Self {
            id: id.to_owned(),
            directory: resolved(directory),
        }
    }
}

/// A plugin the registry client installed for the user: which version, and
/// the hash of the installed folder (see `celesta_registry_format::tree_hash`)
/// it was verified as, so a changed folder is noticed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPlugin {
    pub id: String,
    pub version: semver::Version,
    pub tree_hash: Hash,
    /// The ids of the plugins that needed it installed, when it was
    /// installed only as their dependency; absent when the user chose it.
    #[serde(rename = "for", default, skip_serializing_if = "Vec::is_empty")]
    pub needed_for: Vec<String>,
    /// Keys a newer build wrote, kept as they were.
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    /// Project roots, links resolved, whose code Celesta may run: their
    /// entries are evaluated and their own plugins used. Each covers its own
    /// project, not the projects in folders below it.
    #[serde(default)]
    pub trusted_projects: Vec<PathBuf>,
    /// Plugins that need allowing (from the user's folder, a folder they
    /// added, or a project) the user allowed to run.
    #[serde(default)]
    pub allowed_plugins: Vec<AllowedPlugin>,
    /// Plugins the user turned off: they do not run until turned on again.
    #[serde(default)]
    pub disabled_plugins: Vec<PluginKey>,
    /// More folders of plugins the user added, searched after their plugin
    /// folder (see [`crate::search_paths`]).
    #[serde(default)]
    pub plugin_folders: Vec<PathBuf>,
    /// The plugins the registry client installed for the user.
    #[serde(default)]
    pub registry_plugins: Vec<RegistryPlugin>,
    /// Whether the editor looks for a newer Celesta (see `celesta-update`).
    /// Read leniently: users edit it by hand, and a mistake in it must not
    /// make the whole file unreadable (and with it the projects they
    /// trust). Left out of the file while it holds the defaults, so a later
    /// build's defaults reach users who never changed it.
    #[serde(
        default,
        deserialize_with = "UpdateSettings::lenient",
        skip_serializing_if = "UpdateSettings::is_default"
    )]
    pub updates: UpdateSettings,
    /// Keys a newer build wrote, kept as they were.
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

/// `updates` in `settings.json`: whether release packages of the editor
/// look for a newer Celesta on their own, and whether pre-releases count.
/// A missing key keeps its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    /// `false` stops the checks the editor makes on its own; it then sends
    /// no update request unless the user asks for one.
    #[serde(default = "default_check")]
    pub check: bool,
    /// Offer pre-releases too.
    #[serde(default)]
    pub prerelease: bool,
}

fn default_check() -> bool {
    true
}

impl UpdateSettings {
    /// `updates` as the user may have written it: an object whose fields
    /// that are not booleans keep their defaults, `true` or `false` alone
    /// as `check`, and anything else as the defaults.
    fn lenient<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let defaults = Self::default();
        Ok(match value {
            serde_json::Value::Bool(check) => Self { check, ..defaults },
            serde_json::Value::Object(fields) => {
                let flag = |name: &str, default: bool| {
                    fields
                        .get(name)
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(default)
                };
                Self {
                    check: flag("check", defaults.check),
                    prerelease: flag("prerelease", defaults.prerelease),
                }
            }
            _ => defaults,
        })
    }

    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check: default_check(),
            prerelease: false,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("could not read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{path} is not a Celesta settings file: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("{0}; Celesta will not trust what it says")]
    Unsafe(String),
    #[error("could not write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("there is no settings folder (the platform's home or settings variable is not set)")]
    NoFolder,
    #[error("{} is not an absolute path", .0.display())]
    RelativeFolder(PathBuf),
}

/// Creates `folder` and its missing parents, on Unix readable and writable
/// by the user alone (0700) whatever the umask, as Celesta later refuses
/// folders other users can change. Folders that exist are left as they are.
pub fn create_private_dir_all(folder: &Path) -> io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(folder)
}

/// `path` with links resolved, or as given (absolute) when it does not exist.
fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

impl UserSettings {
    /// Reads `path`; a missing file is empty settings. On Unix a file other
    /// users can change is refused, since it decides what code runs.
    pub fn load(path: &Path) -> Result<Self, SettingsError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => {
                return Err(SettingsError::Read {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        if let Some(reason) = unsafe_reason(path) {
            return Err(SettingsError::Unsafe(reason));
        }
        let mut settings: Self =
            serde_json::from_str(&text).map_err(|source| SettingsError::Parse {
                path: path.to_path_buf(),
                source,
            })?;
        settings.normalize();
        Ok(settings)
    }

    /// Puts what was read in the form this build writes, so comparisons
    /// mean the same folder: folders that are not absolute (an empty one
    /// would cover every path) are dropped, and the rest have their links
    /// resolved.
    fn normalize(&mut self) {
        self.trusted_projects.retain(|folder| folder.is_absolute());
        for folder in &mut self.trusted_projects {
            *folder = resolved(folder);
        }
        self.allowed_plugins
            .retain(|allowed| allowed.directory.is_absolute());
        for allowed in &mut self.allowed_plugins {
            allowed.directory = resolved(&allowed.directory);
        }
        // A plugin turned off is matched by its resolved folder, so one
        // written another way would quietly be on again.
        self.disabled_plugins
            .retain(|disabled| disabled.directory.is_absolute());
        for disabled in &mut self.disabled_plugins {
            disabled.directory = resolved(&disabled.directory);
        }
        self.plugin_folders.retain(|folder| folder.is_absolute());
    }

    /// Writes the settings to `path` whole, through a temporary file
    /// renamed over it, so a reader never sees half of them. On Unix the
    /// file and any folder made for it are the user's alone, whatever the
    /// umask, since `load` refuses settings others can change.
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        let write = |source| SettingsError::Write {
            path: path.to_path_buf(),
            source,
        };
        let folder = path.parent().ok_or_else(|| {
            write(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the settings file has no folder",
            ))
        })?;
        create_private_dir_all(folder).map_err(write)?;
        let text = serde_json::to_string_pretty(self).map_err(|error| write(error.into()))?;
        // A new temporary file is 0600 on Unix whatever the umask, and is
        // removed when dropped, so a failed write or rename leaves nothing.
        let mut temporary = tempfile::Builder::new()
            .prefix(".settings.")
            .suffix(".tmp")
            .tempfile_in(folder)
            .map_err(write)?;
        io::Write::write_all(&mut temporary, (text + "\n").as_bytes()).map_err(write)?;
        temporary.as_file().sync_all().map_err(write)?;
        temporary
            .persist(path)
            .map(drop)
            .map_err(|error| write(error.error))
    }

    /// Reads the user's settings, applies `change`, and writes them back.
    pub fn update(change: impl FnOnce(&mut Self)) -> Result<Self, SettingsError> {
        let path = user_settings_path().ok_or(SettingsError::NoFolder)?;
        let mut settings = Self::load(&path)?;
        change(&mut settings);
        settings.save(&path)?;
        Ok(settings)
    }

    /// The user's settings, or empty ones with why they could not be read.
    pub fn current() -> (Self, Option<SettingsError>) {
        match user_settings_path().map(|path| Self::load(&path)) {
            Some(Ok(settings)) => (settings, None),
            Some(Err(error)) => (Self::default(), Some(error)),
            None => (Self::default(), None),
        }
    }

    /// Whether `folder` is a trusted project folder. Only the folder itself
    /// is: a project found inside a trusted one (its own
    /// `celesta.config.json`) is another project, asked about on its own.
    pub fn is_trusted(&self, folder: &Path) -> bool {
        let folder = resolved(folder);
        self.trusted_projects.contains(&folder)
    }

    /// Trusts `folder` from now on.
    pub fn trust(&mut self, folder: &Path) {
        if !self.is_trusted(folder) {
            self.trusted_projects.push(resolved(folder));
        }
    }

    /// Whether the plugin with `id` in `directory` was allowed as it is now
    /// (`fingerprint`), allowed before it changed, or never allowed.
    pub fn allowance(&self, id: &str, directory: &Path, fingerprint: &str) -> Allowance {
        let directory = resolved(directory);
        match self
            .allowed_plugins
            .iter()
            .find(|allowed| allowed.id == id && allowed.directory == directory)
        {
            Some(allowed) if allowed.fingerprint == fingerprint => Allowance::Allowed,
            Some(_) => Allowance::Changed,
            None => Allowance::New,
        }
    }

    /// Whether the user turned the plugin with `id` in `directory` off.
    pub fn is_disabled(&self, id: &str, directory: &Path) -> bool {
        self.disabled_plugins
            .contains(&PluginKey::new(id, directory))
    }

    /// Turns the plugin with `id` in `directory` on or off.
    pub fn set_enabled(&mut self, id: &str, directory: &Path, enabled: bool) {
        let key = PluginKey::new(id, directory);
        self.disabled_plugins.retain(|disabled| *disabled != key);
        if !enabled {
            self.disabled_plugins.push(key);
        }
    }

    /// Adds `folder` to the folders searched for plugins. It must be
    /// absolute: a relative folder would depend on where Celesta starts.
    pub fn add_plugin_folder(&mut self, folder: &Path) -> Result<(), SettingsError> {
        if !folder.is_absolute() {
            return Err(SettingsError::RelativeFolder(folder.to_path_buf()));
        }
        if !self.plugin_folders.iter().any(|known| known == folder) {
            self.plugin_folders.push(folder.to_path_buf());
        }
        Ok(())
    }

    pub fn remove_plugin_folder(&mut self, folder: &Path) {
        self.plugin_folders.retain(|known| known != folder);
    }

    /// Allows the plugin as it is now, replacing an earlier allowance.
    pub fn allow(&mut self, id: &str, directory: &Path, fingerprint: &str) {
        let directory = resolved(directory);
        self.allowed_plugins
            .retain(|allowed| !(allowed.id == id && allowed.directory == directory));
        self.allowed_plugins.push(AllowedPlugin {
            id: id.to_owned(),
            directory,
            fingerprint: fingerprint.to_owned(),
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allowance {
    Allowed,
    /// Allowed once, but its files changed since.
    Changed,
    New,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_default_to_checking_releases_only() {
        let settings: UserSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(
            settings.updates,
            UpdateSettings {
                check: true,
                prerelease: false
            }
        );
        assert_eq!(UserSettings::default().updates, settings.updates);
    }

    #[test]
    fn a_partial_updates_object_keeps_the_other_default() {
        let settings: UserSettings =
            serde_json::from_str(r#"{"updates":{"check":false}}"#).unwrap();
        assert_eq!(
            settings.updates,
            UpdateSettings {
                check: false,
                prerelease: false
            }
        );
    }

    #[test]
    fn a_mistyped_updates_value_keeps_the_rest_of_the_settings() {
        // `"updates": false` is the first guess at turning checks off: it
        // turns them off, and the user's trust in projects survives.
        let settings: UserSettings =
            serde_json::from_str(r#"{"trustedProjects":["/work/film"],"updates":false}"#).unwrap();
        assert_eq!(settings.trusted_projects, [PathBuf::from("/work/film")]);
        assert!(!settings.updates.check);
        // A field of the wrong type keeps its default; the other field reads.
        let settings: UserSettings = serde_json::from_str(
            r#"{"trustedProjects":["/work/film"],"updates":{"check":"false","prerelease":true}}"#,
        )
        .unwrap();
        assert_eq!(settings.trusted_projects, [PathBuf::from("/work/film")]);
        assert_eq!(
            settings.updates,
            UpdateSettings {
                check: true,
                prerelease: true
            }
        );
        let settings: UserSettings =
            serde_json::from_str(r#"{"trustedProjects":["/work/film"],"updates":"off"}"#).unwrap();
        assert_eq!(settings.trusted_projects, [PathBuf::from("/work/film")]);
        assert_eq!(settings.updates, UpdateSettings::default());
    }

    #[test]
    fn default_updates_are_not_written() {
        // Saving another choice does not pin today's defaults in the file.
        let written = serde_json::to_value(UserSettings::default()).unwrap();
        assert!(written.get("updates").is_none(), "{written}");
        let off = UserSettings {
            updates: UpdateSettings {
                check: false,
                prerelease: false,
            },
            ..UserSettings::default()
        };
        let written = serde_json::to_value(off).unwrap();
        assert_eq!(written["updates"]["check"], serde_json::json!(false));
    }

    #[test]
    fn updates_round_trip_beside_unknown_keys() {
        let text = r#"{"updates":{"check":false,"prerelease":true},"futureKey":[1]}"#;
        let settings: UserSettings = serde_json::from_str(text).unwrap();
        let again = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            again["updates"],
            serde_json::json!({"check": false, "prerelease": true})
        );
        assert_eq!(again["futureKey"], serde_json::json!([1]));
        assert!(!settings.other.contains_key("updates"));
    }

    #[test]
    fn the_settings_folder_follows_each_platform() {
        let vars = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| OsString::from(value))
            }
        };
        if cfg!(windows) {
            assert_eq!(
                user_settings_dir_from(
                    "windows",
                    vars(&[("APPDATA", r"C:\Users\u\AppData\Roaming")])
                ),
                Some(PathBuf::from(r"C:\Users\u\AppData\Roaming\Celesta"))
            );
        } else {
            assert_eq!(
                user_settings_dir_from("linux", vars(&[("HOME", "/home/u")])),
                Some(PathBuf::from("/home/u/.config/celesta"))
            );
            assert_eq!(
                user_settings_dir_from(
                    "linux",
                    vars(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "/c")])
                ),
                Some(PathBuf::from("/c/celesta"))
            );
            assert_eq!(
                user_settings_dir_from("macos", vars(&[("HOME", "/Users/u")])),
                Some(PathBuf::from(
                    "/Users/u/Library/Application Support/Celesta"
                ))
            );
        }
        for os in ["windows", "macos", "linux"] {
            assert_eq!(
                user_settings_dir_from(os, vars(&[("APPDATA", "a"), ("HOME", "h")])),
                None
            );
        }
    }

    #[test]
    fn trust_covers_the_project_folder_alone() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("project");
        std::fs::create_dir_all(project.join("nested")).unwrap();
        let mut settings = UserSettings::default();
        assert!(!settings.is_trusted(&project));
        settings.trust(&project);
        settings.trust(&project);
        assert_eq!(settings.trusted_projects.len(), 1);
        assert!(settings.is_trusted(&project));
        // A project inside it is another project.
        assert!(!settings.is_trusted(&project.join("nested")));
        assert!(!settings.is_trusted(root.path()));
        // A sibling whose name starts the same is another folder.
        let sibling = root.path().join("project-other");
        std::fs::create_dir_all(&sibling).unwrap();
        assert!(!settings.is_trusted(&sibling));
    }

    #[test]
    fn allowances_follow_the_fingerprint() {
        let root = tempfile::tempdir().unwrap();
        let mut settings = UserSettings::default();
        let dir = root.path();
        assert_eq!(settings.allowance("p", dir, "sha256:a"), Allowance::New);
        settings.allow("p", dir, "sha256:a");
        assert_eq!(settings.allowance("p", dir, "sha256:a"), Allowance::Allowed);
        assert_eq!(settings.allowance("p", dir, "sha256:b"), Allowance::Changed);
        // The same id elsewhere is another plugin.
        assert_eq!(
            settings.allowance("p", &dir.join("other"), "sha256:a"),
            Allowance::New
        );
        settings.allow("p", dir, "sha256:b");
        assert_eq!(settings.allowed_plugins.len(), 1);
    }

    #[test]
    fn plugins_turn_off_and_folders_are_added() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let mut settings = UserSettings::default();
        assert!(!settings.is_disabled("p", dir));
        settings.set_enabled("p", dir, false);
        settings.set_enabled("p", dir, false);
        assert!(settings.is_disabled("p", dir));
        assert_eq!(settings.disabled_plugins.len(), 1);
        assert!(!settings.is_disabled("q", dir));
        settings.set_enabled("p", dir, true);
        assert!(!settings.is_disabled("p", dir));

        settings.add_plugin_folder(dir).unwrap();
        settings.add_plugin_folder(dir).unwrap();
        assert_eq!(settings.plugin_folders, [dir.to_path_buf()]);
        assert!(matches!(
            settings.add_plugin_folder(Path::new("relative")),
            Err(SettingsError::RelativeFolder(_))
        ));
        settings.remove_plugin_folder(dir);
        assert!(settings.plugin_folders.is_empty());
    }

    #[test]
    fn settings_round_trip_and_keep_unknown_keys() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("nested").join(SETTINGS_FILE);
        assert_eq!(UserSettings::load(&path).unwrap(), UserSettings::default());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{ "trustedProjects": [], "fromANewerBuild": { "x": 1 } }"#,
        )
        .unwrap();
        let mut settings = UserSettings::load(&path).unwrap();
        settings.trust(root.path());
        settings.save(&path).unwrap();
        let again = UserSettings::load(&path).unwrap();
        assert_eq!(again, settings);
        assert_eq!(again.other["fromANewerBuild"]["x"], 1);
        // No temporary file is left behind.
        let files: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(files, [SETTINGS_FILE]);
    }

    #[test]
    fn registry_plugins_keep_for_and_unknown_keys() {
        let text = format!(
            r#"{{"id":"voicevox","version":"0.12.1","treeHash":"sha256:{}","for":["sharevox"],"extra":1}}"#,
            "07".repeat(32)
        );
        let plugin: RegistryPlugin = serde_json::from_str(&text).unwrap();
        assert_eq!(plugin.needed_for, ["sharevox"]);
        assert_eq!(plugin.other["extra"], 1);
        let again: serde_json::Value = serde_json::to_value(&plugin).unwrap();
        assert_eq!(again["for"], serde_json::json!(["sharevox"]));
        assert_eq!(again["extra"], 1);
        // Chosen by the user: no `for` key.
        let chosen = RegistryPlugin {
            needed_for: Vec::new(),
            ..plugin
        };
        assert!(!serde_json::to_string(&chosen).unwrap().contains("\"for\""));
    }

    #[test]
    fn registry_plugins_round_trip_in_settings() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(SETTINGS_FILE);
        // Settings from before the key existed load with none.
        std::fs::write(&path, r#"{ "trustedProjects": [] }"#).unwrap();
        assert!(
            UserSettings::load(&path)
                .unwrap()
                .registry_plugins
                .is_empty()
        );
        let settings = UserSettings {
            registry_plugins: vec![RegistryPlugin {
                needed_for: Default::default(),
                other: Default::default(),
                id: "acme/charts".to_owned(),
                version: "1.2.3".parse().unwrap(),
                tree_hash: Hash([7; 32]),
            }],
            ..UserSettings::default()
        };
        settings.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"registryPlugins\""), "{text}");
        assert!(text.contains("\"treeHash\""), "{text}");
        assert_eq!(UserSettings::load(&path).unwrap(), settings);
    }

    #[test]
    fn unreadable_settings_say_why() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(SETTINGS_FILE);
        std::fs::write(&path, "{").unwrap();
        assert!(matches!(
            UserSettings::load(&path),
            Err(SettingsError::Parse { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn settings_others_can_change_are_refused() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(SETTINGS_FILE);
        std::fs::write(&path, "{}").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666)).unwrap();
        assert!(matches!(
            UserSettings::load(&path),
            Err(SettingsError::Unsafe(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn saved_settings_are_the_users_alone() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("celesta");
        let path = folder.join(SETTINGS_FILE);
        UserSettings::default().save(&path).unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        // Without explicit modes a umask such as 002 leaves them group
        // writable, and the next load refuses them.
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&folder), 0o700);
        UserSettings::load(&path).unwrap();
    }

    #[test]
    fn a_failed_save_leaves_no_temporary_file() {
        let root = tempfile::tempdir().unwrap();
        // A folder that is not empty where the file should go: the rename
        // over it fails on every platform.
        let path = root.path().join(SETTINGS_FILE);
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("kept"), "").unwrap();
        assert!(matches!(
            UserSettings::default().save(&path),
            Err(SettingsError::Write { .. })
        ));
        let names: Vec<_> = std::fs::read_dir(root.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [SETTINGS_FILE]);
    }

    #[test]
    fn folders_read_are_absolute_and_resolved() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(SETTINGS_FILE);
        let project = root.path().join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            &path,
            serde_json::json!({
                // An empty folder would cover every path; a relative one
                // would depend on the current directory.
                "trustedProjects": ["", "relative", project],
                "allowedPlugins": [
                    { "id": "p", "directory": "relative", "fingerprint": "sha256:a" },
                    { "id": "q", "directory": project, "fingerprint": "sha256:b" },
                ],
                // Written another way than this build would, but the same
                // folder: still off.
                "disabledPlugins": [
                    { "id": "q", "directory": project.join("..").join("project") },
                    { "id": "r", "directory": "relative" },
                ],
                "pluginFolders": ["relative", project],
            })
            .to_string(),
        )
        .unwrap();
        let settings = UserSettings::load(&path).unwrap();
        assert_eq!(settings.trusted_projects, [resolved(&project)]);
        assert!(!settings.is_trusted(&root.path().join("elsewhere")));
        assert!(settings.is_trusted(&project));
        assert_eq!(settings.allowed_plugins.len(), 1);
        assert_eq!(
            settings.allowance("q", &project, "sha256:b"),
            Allowance::Allowed
        );
        assert!(settings.is_disabled("q", &project));
        assert_eq!(settings.disabled_plugins.len(), 1);
        assert_eq!(settings.plugin_folders, std::slice::from_ref(&project));
    }
}
