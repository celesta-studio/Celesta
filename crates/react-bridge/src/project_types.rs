//! Installs and refreshes a project's `.celesta/` TypeScript support
//! directory from the template staged beside the runtime's `cli.js`
//! (`packages/cli/scripts/stage-project-types.mjs`).
//!
//! Entries always run against the bundled `react` and `@celesta.studio/*`, so
//! the project only needs matching declarations for editors and `tsc`.
//! Copying them from the running Celesta keeps them in step with the runtime
//! without a package registry or an install step.

use celesta_plugin_host::{
    DiscoveryError, InstalledPlugins, PluginEntry, RegistryContext, UserSettings,
    declared_plugin_ids, listed_project_plugin_paths, mark_project_root, project_root,
};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The directory created at a project root.
pub const PROJECT_TYPES_DIR: &str = ".celesta";

const TEMPLATE_DIR: &str = "project-types";
/// Content stamp written last, so an interrupted copy is redone later.
pub(crate) const STAMP: &str = "version.json";
const EXTENDS: &str = "./.celesta/tsconfig.json";

/// The support template staged next to `cli_script`.
pub fn project_types_template(cli_script: &Path) -> PathBuf {
    cli_script
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(TEMPLATE_DIR)
}

/// How the project root's `tsconfig.json` relates to `.celesta/tsconfig.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectTsconfig {
    /// No `tsconfig.json` existed; one extending the support config was written.
    Created,
    /// The existing `tsconfig.json` already extends the support config.
    Extends,
    /// The existing `tsconfig.json` was left alone and does not extend it yet.
    MissingExtends,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectTypesSetup {
    pub root: PathBuf,
    pub tsconfig: ProjectTsconfig,
}

/// Installs `.celesta/` for `entry`'s project and writes a root
/// `tsconfig.json` when there is none. The root is `project_root`'s: the
/// nearest folder from the entry's own up that holds `celesta.config.json`,
/// else the entry's folder. A `package.json` or `tsconfig.json` above the
/// entry does not move it, so nothing outside the project is written.
pub fn set_up_project_types(template: &Path, entry: &Path) -> io::Result<ProjectTypesSetup> {
    set_up_project_types_in(template, &project_root(entry))
}

/// Installs `.celesta/` in `root` and marks it as the project root with
/// `celesta.config.json` when it has none — for a folder the user chose,
/// maybe before the project has an entry. Marked, the folder stays the root
/// for entries in its subfolders too, so [`refresh_project_types`] keeps it
/// up to date from any of them.
pub fn set_up_project_folder(template: &Path, root: &Path) -> io::Result<ProjectTypesSetup> {
    let setup = set_up_project_types_in(template, root)?;
    mark_project_root(&setup.root)?;
    Ok(setup)
}

/// Installs `.celesta/` directly in `root` and writes a `tsconfig.json`
/// there when there is none. [`refresh_project_types`] keeps it up to date
/// from entries whose project root `root` is.
pub fn set_up_project_types_in(template: &Path, root: &Path) -> io::Result<ProjectTypesSetup> {
    let root = std::path::absolute(root)?;
    if !root.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} is not a folder", root.display()),
        ));
    }
    install(template, &root)?;
    let path = root.join("tsconfig.json");
    let tsconfig = match fs::read_to_string(&path) {
        Ok(text) if text.contains(".celesta/tsconfig.json") => ProjectTsconfig::Extends,
        Ok(_) => ProjectTsconfig::MissingExtends,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::write(&path, format!("{{\n  \"extends\": \"{EXTENDS}\"\n}}\n"))?;
            ProjectTsconfig::Created
        }
        Err(error) => return Err(error),
    };
    Ok(ProjectTypesSetup { root, tsconfig })
}

/// Re-copies `.celesta/` when a project that already has one was set up by a
/// different Celesta build, and puts `plugins`' declarations in it either
/// way (plugins come and go without a new build). Only the entry's project
/// root is looked at: a `.celesta/` in a folder above it belongs to another
/// project, or to none. Returns the refreshed root; projects that never
/// opted in, or a runtime without a template, are left untouched.
pub fn refresh_project_types(
    template: &Path,
    entry: &Path,
    plugins: &[PluginEntry],
) -> io::Result<Option<PathBuf>> {
    let Ok(expected) = fs::read(template.join(STAMP)) else {
        return Ok(None);
    };
    let root = project_root(entry);
    let stamp = root.join(PROJECT_TYPES_DIR).join(STAMP);
    if !stamp.is_file() {
        return Ok(None);
    }
    let refreshed = if fs::read(stamp)? == expected {
        None
    } else {
        install(template, &root)?;
        Some(root.clone())
    };
    install_plugin_types(&root.join(PROJECT_TYPES_DIR), plugins)?;
    Ok(refreshed)
}

/// Puts the declarations of the plugins `root`'s project can use in its
/// `.celesta/`, as [`install_plugin_types`] does, when its TypeScript
/// support is set up (`.celesta/version.json`); a project without it is
/// left alone. For the plugin commands, which change what the project can
/// use without a new Celesta build. Returns why some plugins may have been
/// left out, such as user settings or a `celesta.lock` that could not be
/// read, for the caller to warn about.
pub fn refresh_plugin_types(root: &Path) -> io::Result<Vec<String>> {
    let target = root.join(PROJECT_TYPES_DIR);
    if !target.join(STAMP).is_file() {
        return Ok(Vec::new());
    }
    let (plugins, problems) = installed_plugins(root);
    install_plugin_types(&target, &plugins)?;
    Ok(problems)
}

/// Every plugin on this computer `root`'s project could use, allowed or
/// not, turned off or not, its own plugin folders (`plugins.paths`) and its
/// lock's copies included, whether or not the user trusts the project:
/// only their declarations are copied, which run nothing. A project that
/// declares plugins it has not locked yet is no problem here, unlike for an
/// export.
///
/// Also returns what could not be read, leaving plugins out: the user's
/// settings (their plugin folders), the project's `plugins.paths`, or its
/// lock. A plugin folder skipped for its own reasons is not one of them.
fn installed_plugins(root: &Path) -> (Vec<PluginEntry>, Vec<String>) {
    let mut problems = Vec::new();
    let (settings, settings_error) = UserSettings::current();
    problems.extend(settings_error.map(|error| error.to_string()));
    let (registry, registry_errors) = RegistryContext::for_project(root);
    problems.extend(
        registry_errors
            .into_iter()
            .filter(|error| matches!(error, DiscoveryError::Lock(_)))
            .map(|error| error.to_string()),
    );
    let project = match listed_project_plugin_paths(root) {
        Ok(folders) => folders.existing,
        Err(error) => {
            problems.push(error.to_string());
            Vec::new()
        }
    };
    let plugins = InstalledPlugins::find_in(&[], &project, &settings, &registry)
        .0
        .plugins;
    (plugins, problems)
}

/// The file the support tsconfig's `types` names, which references the
/// ambient declarations of the plugins the project declares.
const AMBIENT_REFERENCES: &str = "node_modules/@types/celesta-plugins/index.d.ts";

/// Where [`install_plugin_types`] builds the new `plugins/` before it
/// replaces the old one, so a copy that fails leaves the old one whole.
const PLUGINS_STAGING: &str = ".plugins.new";

/// Copies each plugin's declarations to `target/plugins/<id>/index.d.ts`,
/// where the support tsconfig maps `@celesta-plugin/<id>`, replacing what
/// earlier plugins left. The other `.d.ts` files beside the manifest's
/// `types` and in folders below it come along in the same layout, since the
/// declarations of a module of several files import from one another. A
/// plugin whose `types` names no file has nothing to copy and is skipped.
///
/// The ambient declarations (`ambientTypes`) of the plugins the project in
/// `target`'s parent folder declares ([`declared_plugin_ids`]) go to
/// `target/plugins/<id>/ambient/`, with the `.d.ts` files beside them, and
/// [`AMBIENT_REFERENCES`] is rewritten to reference each, by id, so that the
/// project's TypeScript reads them whether or not an entry imports the plugin.
///
/// The new `plugins/` is built beside the old one and replaces it only once
/// every copy succeeded. Nothing is written through a symbolic link: a
/// project folder may come from someone else, and `target`, or a folder on
/// the way to [`AMBIENT_REFERENCES`], that is a link is refused, while a
/// link where `plugins/` or the references file goes is removed, not
/// followed.
pub fn install_plugin_types(target: &Path, plugins: &[PluginEntry]) -> io::Result<()> {
    fs::create_dir_all(target)?;
    require_folder(target)?;
    let staging = target.join(PLUGINS_STAGING);
    remove_entry(&staging)?;
    fs::create_dir(&staging)?;
    let declared = declared_plugin_ids(target.parent().unwrap_or(target), plugins);
    let mut references = BTreeMap::new();
    for plugin in plugins {
        // `discover` already skips bad ids; the id names a directory here.
        let id = &plugin.manifest.id;
        if !celesta_plugin_host::is_valid_id(id) {
            continue;
        }
        let destination = staging.join(id);
        if let Some(types) = plugin.types().filter(|types| is_plain_file(types)) {
            fs::create_dir_all(&destination)?;
            if let Some(folder) = types.parent() {
                copy_declarations(folder, &destination)?;
            }
            fs::copy(&types, destination.join("index.d.ts"))?;
        }
        // The first copy of an id, in search order, is the one that runs.
        if !declared.contains(id) || references.contains_key(id) {
            continue;
        }
        let Some(ambient) = plugin
            .ambient_types()
            .filter(|ambient| is_plain_file(ambient))
        else {
            continue;
        };
        let (Some(folder), Some(name)) = (ambient.parent(), ambient.file_name()) else {
            continue;
        };
        let into = destination.join("ambient");
        fs::create_dir_all(&into)?;
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && entry.file_name().to_string_lossy().ends_with(".d.ts")
            {
                fs::copy(entry.path(), into.join(entry.file_name()))?;
            }
        }
        references.insert(
            id.clone(),
            format!(
                "/// <reference path=\"../../../plugins/{id}/ambient/{}\" />\n",
                name.to_string_lossy()
            ),
        );
    }
    let directory = target.join("plugins");
    remove_entry(&directory)?;
    fs::rename(&staging, &directory)?;
    let text: String = references.into_values().collect();
    write_references(
        target,
        if text.is_empty() {
            "export {};\n".into()
        } else {
            text
        },
    )
}

/// Writes `text` to [`AMBIENT_REFERENCES`] under `target`, creating the
/// folders on the way. A folder on the way that is a symbolic link is
/// refused; a link where the file goes is replaced.
fn write_references(target: &Path, text: String) -> io::Result<()> {
    let file = target.join(AMBIENT_REFERENCES);
    let mut folder = target.to_path_buf();
    if let Some(parent) = Path::new(AMBIENT_REFERENCES).parent() {
        for part in parent.components() {
            folder.push(part);
            match fs::symlink_metadata(&folder) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(&folder)?,
                Err(error) => return Err(error),
                Ok(_) => require_folder(&folder)?,
            }
        }
    }
    remove_entry(&file)?;
    let mut created = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)?;
    io::Write::write_all(&mut created, text.as_bytes())
}

/// Fails unless `path` is a folder itself, not a symbolic link to one.
fn require_folder(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.is_dir() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{} is not a folder (a symbolic link is not followed)",
                path.display()
            ),
        ))
    }
}

/// Removes what is at `path`, if anything: a folder with everything in it,
/// or a file or symbolic link itself, never what a link points to.
fn remove_entry(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path),
        // Windows removes a link to a folder (or a junction) as a folder:
        // `remove_dir` takes the link itself, leaving what it points to.
        #[cfg(windows)]
        Ok(metadata)
            if std::os::windows::fs::FileTypeExt::is_symlink_dir(&metadata.file_type()) =>
        {
            fs::remove_dir(path)
        }
        Ok(_) => fs::remove_file(path),
    }
}

/// Whether `path` is a file itself, not a symbolic link or missing.
fn is_plain_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// Copies the `.d.ts` files in `from`, and in the folders below it, to the
/// same places under `to`. Symbolic links are skipped, so nothing outside
/// the plugin's folder is copied.
fn copy_declarations(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name();
        if kind.is_dir() {
            copy_declarations(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() && name.to_string_lossy().ends_with(".d.ts") {
            fs::create_dir_all(to)?;
            fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

fn install(template: &Path, root: &Path) -> io::Result<()> {
    let stamp = fs::read(template.join(STAMP)).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "TypeScript support files are missing from the Celesta runtime ({}): {error}",
                template.display()
            ),
        )
    })?;
    let target = root.join(PROJECT_TYPES_DIR);
    fs::create_dir_all(&target)?;
    match fs::remove_file(target.join(STAMP)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let modules = target.join("node_modules");
    if modules.exists() {
        fs::remove_dir_all(&modules)?;
    }
    copy_dir(&template.join("node_modules"), &modules)?;
    fs::copy(template.join("tsconfig.json"), target.join("tsconfig.json"))?;
    fs::write(
        target.join(".gitignore"),
        "# Generated by Celesta and refreshed when Celesta updates.\n*\n",
    )?;
    install_plugin_types(&target, &installed_plugins(root).0)?;
    fs::write(target.join(STAMP), stamp)
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let destination = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &destination)?;
        } else {
            fs::copy(entry.path(), destination)?;
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A new temporary folder, at `.0`, removed with everything in it when
    /// this drops.
    pub(crate) struct Scratch(
        pub(crate) PathBuf,
        #[expect(dead_code, reason = "held only to remove the folder when it drops")]
        tempfile::TempDir,
    );

    impl Scratch {
        pub(crate) fn new(name: &str) -> Self {
            let folder = tempfile::Builder::new()
                .prefix(&format!("celesta-project-types-{name}-"))
                .tempdir()
                .unwrap();
            Self(folder.path().to_owned(), folder)
        }

        /// A scratch folder that no `celesta.config.json` above puts inside
        /// another project, for a test of an entry without one: its project
        /// root is then its own folder, inside the scratch folder.
        ///
        /// # Panics
        ///
        /// When a folder above holds one: a stray `celesta.config.json` there
        /// is a mistake on the machine, not a reason to skip.
        pub(crate) fn unmarked(name: &str) -> Self {
            let scratch = Self::new(name);
            if let Some(marked) = scratch
                .0
                .ancestors()
                .skip(1)
                .find(|folder| celesta_plugin_host::has_project_config(folder))
            {
                panic!(
                    "{} holds celesta.config.json, so every temporary folder is inside \
                     that project; remove the file or point TMPDIR elsewhere",
                    marked.display()
                );
            }
            scratch
        }
    }

    pub(crate) fn write(path: &Path, contents: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    pub(crate) fn template(root: &Path, stamp: &str) -> PathBuf {
        let template = root.join("runtime/dist/project-types");
        write(&template.join(STAMP), stamp);
        write(&template.join("tsconfig.json"), "{}");
        write(
            &template.join("node_modules/@celesta.studio/react/dist/index.d.ts"),
            stamp,
        );
        template
    }

    #[test]
    fn copies_plugin_declarations_where_the_tsconfig_maps_them() {
        let scratch = Scratch::new("plugins");
        let plugin = scratch.0.join("installed/example");
        write(&plugin.join("js/index.d.ts"), "export declare const x: 1;");
        // A module of several files: index.d.ts re-exports from the others.
        write(
            &plugin.join("js/lipsync.d.ts"),
            "export declare const y: 2;",
        );
        write(
            &plugin.join("js/parts/shape.d.ts"),
            "export declare const z: 3;",
        );
        write(&plugin.join("js/index.js"), "export const x = 1;");
        let entry = PluginEntry {
            manifest: celesta_plugin_host::Manifest {
                dependencies: Default::default(),
                id: "example".into(),
                name: None,
                version: "0.1.0".into(),
                protocol: 1,
                celesta: Some("*".into()),
                executable: Default::default(),
                module: Some("js/index.js".into()),
                types: Some("js/index.d.ts".into()),
                hooks: None,
                ambient_types: None,
                components: Vec::new(),
                roles: vec![celesta_plugin_host::PluginRole::Content],
                media: None,
                skills: Vec::new(),
            },
            directory: plugin,
            source: celesta_plugin_host::PluginSource::Explicit,
            replaces: None,
            approved: None,
        };
        let target = scratch.0.join("project/.celesta");
        write(&target.join("plugins/old/index.d.ts"), "");

        install_plugin_types(&target, std::slice::from_ref(&entry)).unwrap();

        assert_eq!(
            fs::read_to_string(target.join("plugins/example/index.d.ts")).unwrap(),
            "export declare const x: 1;"
        );
        assert_eq!(
            fs::read_to_string(target.join("plugins/example/lipsync.d.ts")).unwrap(),
            "export declare const y: 2;"
        );
        assert_eq!(
            fs::read_to_string(target.join("plugins/example/parts/shape.d.ts")).unwrap(),
            "export declare const z: 3;"
        );
        // Declarations only: the module itself is not copied.
        assert!(!target.join("plugins/example/index.js").exists());
        // A plugin no longer installed loses its declarations.
        assert!(!target.join("plugins/old").exists());
    }

    /// A plugin directory `id` under `folder` with ambient declarations
    /// (types/ambient.d.ts referencing types/colors.d.ts), and module
    /// declarations when `types`.
    fn ambient_plugin(folder: &Path, id: &str, types: bool) -> PluginEntry {
        let directory = folder.join(id);
        write(
            &directory.join("types/ambient.d.ts"),
            "/// <reference path=\"./colors.d.ts\" />\ndeclare module '*.palette';",
        );
        write(&directory.join("types/colors.d.ts"), "type Colors = 1;");
        write(&directory.join("types/notes.txt"), "not a declaration");
        if types {
            write(&directory.join("js/index.d.ts"), "export {};");
        }
        PluginEntry {
            manifest: celesta_plugin_host::Manifest {
                dependencies: Default::default(),
                id: id.into(),
                name: None,
                version: "0.1.0".into(),
                protocol: 1,
                celesta: Some("*".into()),
                executable: Default::default(),
                module: types.then(|| "js/index.js".into()),
                types: types.then(|| "js/index.d.ts".into()),
                hooks: Some("js/hooks.mjs".into()),
                ambient_types: Some("types/ambient.d.ts".into()),
                components: Vec::new(),
                roles: vec![celesta_plugin_host::PluginRole::Content],
                media: None,
                skills: Vec::new(),
            },
            directory,
            source: celesta_plugin_host::PluginSource::Explicit,
            replaces: None,
            approved: None,
        }
    }

    const REFERENCES: &str = "node_modules/@types/celesta-plugins/index.d.ts";

    #[test]
    fn installs_ambient_declarations_of_declared_plugins_only() {
        let scratch = Scratch::new("ambient");
        let project = scratch.0.join("project");
        write(
            &project.join(celesta_plugin_host::PROJECT_CONFIG),
            r#"{ "plugins": { "dependencies": { "palette": "0.1" } } }"#,
        );
        let installed = scratch.0.join("installed");
        let plugins = [
            ambient_plugin(&installed, "palette", true),
            ambient_plugin(&installed, "other", true),
        ];
        let target = project.join(PROJECT_TYPES_DIR);

        install_plugin_types(&target, &plugins).unwrap();

        let ambient = target.join("plugins/palette/ambient");
        assert!(ambient.join("ambient.d.ts").is_file());
        assert!(ambient.join("colors.d.ts").is_file());
        assert!(!ambient.join("notes.txt").exists());
        // Not declared: its module's declarations, for imports, but no ambient ones.
        assert!(target.join("plugins/other/index.d.ts").is_file());
        assert!(!target.join("plugins/other/ambient").exists());
        assert_eq!(
            fs::read_to_string(target.join(REFERENCES)).unwrap(),
            "/// <reference path=\"../../../plugins/palette/ambient/ambient.d.ts\" />\n"
        );
    }

    #[test]
    fn a_plugin_with_ambient_types_and_no_module_is_installed() {
        let scratch = Scratch::new("ambient-only");
        let project = scratch.0.join("project");
        write(
            &project.join(celesta_plugin_host::PROJECT_CONFIG),
            r#"{ "plugins": { "dependencies": { "palette": "0.1" } } }"#,
        );
        let plugins = [ambient_plugin(
            &scratch.0.join("installed"),
            "palette",
            false,
        )];
        let target = project.join(PROJECT_TYPES_DIR);

        install_plugin_types(&target, &plugins).unwrap();

        assert!(
            target
                .join("plugins/palette/ambient/ambient.d.ts")
                .is_file()
        );
        assert!(!target.join("plugins/palette/index.d.ts").exists());
    }

    #[test]
    fn the_reference_file_is_rewritten_when_a_plugin_is_removed() {
        let scratch = Scratch::new("ambient-removed");
        let project = scratch.0.join("project");
        write(
            &project.join(celesta_plugin_host::PROJECT_CONFIG),
            r#"{ "plugins": { "dependencies": { "palette": "0.1" } } }"#,
        );
        let plugins = [ambient_plugin(
            &scratch.0.join("installed"),
            "palette",
            true,
        )];
        let target = project.join(PROJECT_TYPES_DIR);
        install_plugin_types(&target, &plugins).unwrap();

        install_plugin_types(&target, &[]).unwrap();

        assert_eq!(
            fs::read_to_string(target.join(REFERENCES)).unwrap(),
            "export {};\n"
        );
        assert!(!target.join("plugins/palette").exists());
    }

    /// A plugin `id` in `folder` whose declarations are `js/index.d.ts`.
    fn typed_plugin(folder: &Path, id: &str) -> PluginEntry {
        let mut plugin = ambient_plugin(folder, id, true);
        plugin.manifest.ambient_types = None;
        plugin
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_copy_leaves_the_previous_declarations_whole() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new("staging");
        let target = scratch.0.join("project").join(PROJECT_TYPES_DIR);
        fs::create_dir_all(&target).unwrap();
        let good = typed_plugin(&scratch.0.join("plugins"), "good");
        install_plugin_types(&target, std::slice::from_ref(&good)).unwrap();
        // Declarations that cannot be read fail the copy.
        let bad = typed_plugin(&scratch.0.join("plugins"), "bad");
        let unreadable = bad.directory.join("js/index.d.ts");
        fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(&unreadable).is_ok() {
            return; // Running as root, which reads it anyway.
        }

        assert!(install_plugin_types(&target, &[bad, good]).is_err());

        assert!(target.join("plugins/good/index.d.ts").is_file());
        assert!(!target.join("plugins/bad").exists());
    }

    #[test]
    fn a_plugin_whose_types_file_is_missing_is_skipped() {
        let scratch = Scratch::new("missing");
        let target = scratch.0.join("project").join(PROJECT_TYPES_DIR);
        fs::create_dir_all(&target).unwrap();
        let missing = typed_plugin(&scratch.0.join("plugins"), "missing");
        fs::remove_file(missing.directory.join("js/index.d.ts")).unwrap();
        let good = typed_plugin(&scratch.0.join("plugins"), "good");

        install_plugin_types(&target, &[missing, good]).unwrap();

        assert!(target.join("plugins/good/index.d.ts").is_file());
        assert!(!target.join("plugins/missing").exists());
    }

    #[cfg(unix)]
    #[test]
    fn nothing_is_written_through_a_symbolic_link() {
        use std::os::unix::fs::symlink;
        let scratch = Scratch::new("links");
        let outside = scratch.0.join("outside");
        write(&outside.join("index.d.ts"), "keep");
        let plugin = typed_plugin(&scratch.0.join("plugins"), "example");

        // A link where `plugins/` goes is removed, not followed.
        let target = scratch.0.join("one").join(PROJECT_TYPES_DIR);
        fs::create_dir_all(&target).unwrap();
        symlink(&outside, target.join("plugins")).unwrap();
        install_plugin_types(&target, std::slice::from_ref(&plugin)).unwrap();
        assert!(target.join("plugins/example/index.d.ts").is_file());
        assert_eq!(
            fs::read_to_string(outside.join("index.d.ts")).unwrap(),
            "keep"
        );
        assert!(!outside.join("example").exists());

        // A folder on the way to the references file that is a link is
        // refused, and what it points to is left alone.
        let target = scratch.0.join("two").join(PROJECT_TYPES_DIR);
        fs::create_dir_all(target.join("node_modules/@types")).unwrap();
        symlink(&outside, target.join("node_modules/@types/celesta-plugins")).unwrap();
        assert!(install_plugin_types(&target, std::slice::from_ref(&plugin)).is_err());
        assert_eq!(
            fs::read_to_string(outside.join("index.d.ts")).unwrap(),
            "keep"
        );

        // A link where the references file goes is replaced.
        let target = scratch.0.join("three").join(PROJECT_TYPES_DIR);
        fs::create_dir_all(target.join("node_modules/@types/celesta-plugins")).unwrap();
        symlink(
            outside.join("index.d.ts"),
            target.join("node_modules/@types/celesta-plugins/index.d.ts"),
        )
        .unwrap();
        install_plugin_types(&target, std::slice::from_ref(&plugin)).unwrap();
        assert_eq!(
            fs::read_to_string(outside.join("index.d.ts")).unwrap(),
            "keep"
        );

        // `.celesta` itself that is a link is refused.
        let linked = scratch.0.join("four").join(PROJECT_TYPES_DIR);
        fs::create_dir_all(linked.parent().unwrap()).unwrap();
        symlink(&outside, &linked).unwrap();
        assert!(install_plugin_types(&linked, std::slice::from_ref(&plugin)).is_err());
        assert!(!outside.join(PLUGINS_STAGING).exists());
        assert_eq!(
            fs::read_to_string(outside.join("index.d.ts")).unwrap(),
            "keep"
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_link_where_plugins_goes_is_replaced_on_windows() {
        use std::os::windows::fs::symlink_dir;
        let scratch = Scratch::new("windows-link");
        let outside = scratch.0.join("outside");
        write(&outside.join("index.d.ts"), "keep");
        let target = scratch.0.join("project").join(PROJECT_TYPES_DIR);
        fs::create_dir_all(&target).unwrap();
        if symlink_dir(&outside, target.join("plugins")).is_err() {
            return; // Creating links needs Developer Mode or an administrator.
        }
        let plugin = typed_plugin(&scratch.0.join("plugins"), "example");

        install_plugin_types(&target, std::slice::from_ref(&plugin)).unwrap();

        assert!(
            !fs::symlink_metadata(target.join("plugins"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(target.join("plugins/example/index.d.ts").is_file());
        assert_eq!(
            fs::read_to_string(outside.join("index.d.ts")).unwrap(),
            "keep"
        );
        assert!(!outside.join("example").exists());
    }

    #[test]
    fn set_up_includes_plugins_from_plugins_paths() {
        let scratch = Scratch::unmarked("ambient-paths");
        let template = template(&scratch.0, "1");
        let project = scratch.0.join("project");
        write(
            &project.join(celesta_plugin_host::PROJECT_CONFIG),
            r#"{ "plugins": { "paths": ["plugins"], "dependencies": { "registry-only": "1" } } }"#,
        );
        let plugin = ambient_plugin(&project.join("plugins"), "palette", true);
        write(
            &plugin.directory.join("celesta-plugin.json"),
            &serde_json::json!({
                "id": "palette", "version": "0.1.0", "protocol": 1,
                "celesta": format!("={}", celesta_plugin_host::CELESTA_VERSION),
                "module": "js/index.js", "types": "js/index.d.ts",
                "hooks": "js/hooks.mjs", "ambientTypes": "types/ambient.d.ts",
            })
            .to_string(),
        );

        // The project declares a plugin it has not locked: set-up still works.
        set_up_project_types_in(&template, &project).unwrap();

        let target = project.join(PROJECT_TYPES_DIR);
        assert!(
            target
                .join("plugins/palette/ambient/ambient.d.ts")
                .is_file()
        );
        assert_eq!(
            fs::read_to_string(target.join(REFERENCES)).unwrap(),
            "/// <reference path=\"../../../plugins/palette/ambient/ambient.d.ts\" />\n"
        );
    }

    #[test]
    fn template_sits_beside_the_cli_script() {
        assert_eq!(
            project_types_template(Path::new("Resources/react/dist/cli.js")),
            Path::new("Resources/react/dist/project-types")
        );
    }

    #[test]
    fn set_up_installs_support_files_and_creates_a_tsconfig() {
        let scratch = Scratch::unmarked("create");
        let template = template(&scratch.0, "v1");
        let project = scratch.0.join("video");
        write(&project.join("main.tsx"), "");

        let setup = set_up_project_types(&template, &project.join("main.tsx")).unwrap();

        assert_eq!(
            setup,
            ProjectTypesSetup {
                root: project.clone(),
                tsconfig: ProjectTsconfig::Created,
            }
        );
        let support = project.join(PROJECT_TYPES_DIR);
        assert_eq!(fs::read_to_string(support.join(STAMP)).unwrap(), "v1");
        assert!(support.join(".gitignore").is_file());
        assert!(support.join("tsconfig.json").is_file());
        assert!(
            support
                .join("node_modules/@celesta.studio/react/dist/index.d.ts")
                .is_file()
        );
        assert!(
            fs::read_to_string(project.join("tsconfig.json"))
                .unwrap()
                .contains(EXTENDS)
        );
    }

    #[test]
    fn set_up_uses_the_folder_with_project_settings_and_keeps_its_tsconfig() {
        let scratch = Scratch::new("existing");
        let template = template(&scratch.0, "v1");
        let project = scratch.0.join("video");
        write(&project.join(celesta_plugin_host::PROJECT_CONFIG), "{}");
        write(
            &project.join("tsconfig.json"),
            "{ \"compilerOptions\": {} }",
        );
        write(&project.join("src/main.tsx"), "");

        let setup = set_up_project_types(&template, &project.join("src/main.tsx")).unwrap();

        assert_eq!(setup.root, project);
        assert_eq!(setup.tsconfig, ProjectTsconfig::MissingExtends);
        assert_eq!(
            fs::read_to_string(project.join("tsconfig.json")).unwrap(),
            "{ \"compilerOptions\": {} }"
        );
        assert!(!project.join("src").join(PROJECT_TYPES_DIR).exists());
    }

    #[test]
    fn set_up_does_not_climb_to_a_package_or_tsconfig_above_the_entry() {
        let scratch = Scratch::unmarked("package-above");
        let template = template(&scratch.0, "v1");
        // As in a home folder that happens to hold these files.
        write(&scratch.0.join("package.json"), "{}");
        write(&scratch.0.join("tsconfig.json"), "{}");
        let project = scratch.0.join("video");
        write(&project.join("main.tsx"), "");

        let setup = set_up_project_types(&template, &project.join("main.tsx")).unwrap();

        assert_eq!(setup.root, project);
        assert!(project.join(PROJECT_TYPES_DIR).join(STAMP).is_file());
        assert!(!scratch.0.join(PROJECT_TYPES_DIR).exists());
        assert_eq!(
            fs::read_to_string(scratch.0.join("tsconfig.json")).unwrap(),
            "{}"
        );
    }

    #[test]
    fn set_up_folder_installs_without_an_entry_and_marks_the_root() {
        let scratch = Scratch::new("folder");
        let old = template(&scratch.0.join("old"), "v1");
        let project = scratch.0.join("video");
        // A package root above the chosen folder must not redirect it.
        write(&scratch.0.join("package.json"), "{}");
        fs::create_dir_all(&project).unwrap();

        let setup = set_up_project_folder(&old, &project).unwrap();

        assert_eq!(
            setup,
            ProjectTypesSetup {
                root: project.clone(),
                tsconfig: ProjectTsconfig::Created,
            }
        );
        assert!(project.join(PROJECT_TYPES_DIR).join(STAMP).is_file());
        assert!(
            fs::read_to_string(project.join("tsconfig.json"))
                .unwrap()
                .contains(EXTENDS)
        );
        // The chosen folder is marked as the project root.
        assert!(celesta_plugin_host::has_project_config(&project));

        // An entry written in a subfolder later is kept up to date.
        let new = template(&scratch.0.join("new"), "v2");
        assert_eq!(
            refresh_project_types(&new, &project.join("src/main.tsx"), &[]).unwrap(),
            Some(project.clone())
        );
    }

    #[test]
    fn set_up_in_rejects_a_missing_folder() {
        let scratch = Scratch::new("missing-folder");
        let template = template(&scratch.0, "v1");
        let error = set_up_project_types_in(&template, &scratch.0.join("nope")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn refresh_updates_only_projects_set_up_by_another_build() {
        let scratch = Scratch::unmarked("refresh");
        let old = template(&scratch.0.join("old"), "v1");
        let new = template(&scratch.0.join("new"), "v2");
        let project = scratch.0.join("video");
        let entry = project.join("src/main.tsx");
        write(&entry, "");

        assert_eq!(refresh_project_types(&new, &entry, &[]).unwrap(), None);
        assert!(!project.join(PROJECT_TYPES_DIR).exists());

        // Without project settings the entry's own folder is the root.
        let root = project.join("src");
        set_up_project_types(&old, &entry).unwrap();
        write(
            &root.join(PROJECT_TYPES_DIR).join("node_modules/stale.d.ts"),
            "",
        );
        assert_eq!(refresh_project_types(&old, &entry, &[]).unwrap(), None);
        assert_eq!(
            refresh_project_types(&new, &entry, &[]).unwrap(),
            Some(root.clone())
        );

        let support = root.join(PROJECT_TYPES_DIR);
        assert_eq!(fs::read_to_string(support.join(STAMP)).unwrap(), "v2");
        assert_eq!(
            fs::read_to_string(support.join("node_modules/@celesta.studio/react/dist/index.d.ts"))
                .unwrap(),
            "v2"
        );
        assert!(!support.join("node_modules/stale.d.ts").exists());
    }

    #[test]
    fn refresh_leaves_support_files_above_the_project_root_alone() {
        let scratch = Scratch::unmarked("above");
        let new = template(&scratch.0.join("new"), "v2");
        // Support files another project, or a stray setup, left in a folder
        // above the entry's project root.
        let above = scratch.0.join("home");
        write(&above.join(PROJECT_TYPES_DIR).join(STAMP), "v1");
        let entry = above.join("video/main.tsx");
        write(&entry, "");

        assert_eq!(refresh_project_types(&new, &entry, &[]).unwrap(), None);
        assert_eq!(
            fs::read_to_string(above.join(PROJECT_TYPES_DIR).join(STAMP)).unwrap(),
            "v1"
        );
        assert!(!above.join(PROJECT_TYPES_DIR).join("plugins").exists());
    }

    #[test]
    fn refresh_without_a_template_leaves_the_project_alone() {
        let scratch = Scratch::new("no-template");
        let project = scratch.0.join("video");
        write(&project.join(PROJECT_TYPES_DIR).join(STAMP), "v1");
        let missing = scratch.0.join("missing");
        assert_eq!(
            refresh_project_types(&missing, &project.join("main.tsx"), &[]).unwrap(),
            None
        );
    }
}
