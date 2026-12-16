//! Celesta's side of plugins: finds plugin directories
//! (`celesta-plugin.json`) in the locations every part of Celesta shares
//! ([`search_paths`], [`InstalledPlugins`]), decides which may run without
//! asking ([`UserSettings`], [`InstalledPlugins::allowed_by`]), and runs
//! each plugin a renderer needs in a process of its own, speaking
//! `celesta_plugin::protocol` with it. Install a [`PluginHost`] with
//! `GpuRenderer::with_content_provider`. Media plugins
//! ([`InstalledPlugins::media`]) are started by `celesta_media` instead.

mod advisories;
mod approval;
mod child;
mod console;
mod host;
mod kill;
mod locations;
mod lock;
mod lock_check;
mod manifest;
mod media;
mod project;
mod registry;
mod settings;
mod skill_sync;
mod skills;
pub mod stderr;

pub use advisories::{
    ADVISORIES_CACHE, advisories_stale, blocking_advisory, cached_advisories,
    load_cached_advisories,
};
pub use approval::{
    Allowed, DependencyState, PendingPlugin, UnmetDependency, fingerprint, from_the_internet,
    zone_is_internet, zone_text,
};
pub use child::{DeadlineFrom, HELLO_TIMEOUT, PluginChild, RequestError};
pub use console::without_console_window;
pub use host::PluginHost;
pub use kill::{PluginKillHandle, PluginKillSwitch, kill_every_plugin};
pub use locations::{
    PluginSource, SearchPath, bundled_plugin_dir, registry_cache_dir, registry_store_dir,
    search_paths, unsafe_reason, user_plugin_dir,
};
pub use lock::{
    LOCK_FILE, LOCK_FORMAT, LOCK_FORMAT_DEPENDENCIES, LocalPlugin, LockError, LockedArtifact,
    LockedPlugin, Lockfile, Requirer,
};
pub use lock_check::{LockProblem, check_lock};
pub use manifest::{
    CELESTA_VERSION, ComponentInfo, ComponentSource, DiscoveryError, InstalledPlugins, MANIFEST,
    Manifest, PLUGIN_PATH_ENV, PLUGINS_ENV, PluginEntry, PluginRole, RuntimePlugins,
    WAITING_PLUGIN_PATH_ENV, celesta_range_for, celesta_range_includes, discover, discover_in,
    is_contained_path, is_valid_id, manifest_path, platform, plugin_paths,
};
pub use media::{
    CODEC_PROGRAM_PREFIX, MANIFEST_FLAG, MediaAudioEncoderEntry, MediaDecoderEntry, MediaDiscovery,
    MediaManifest, MediaMuxerEntry, MediaOrigin, MediaPlugin, MediaVideoEncoderEntry,
    RESERVED_PLUGIN_ID, SkippedMedia, codec_family,
};
pub use project::{
    ListedPluginFolders, PROJECT_CONFIG, ProjectConfigError, ProjectDependencies, RELEASE_TARGETS,
    agent_skills_enabled, declared_plugin_ids, has_project_config, listed_project_plugin_paths,
    mark_project_root, project_dependencies, project_plugin_paths, project_root,
    project_root_of_dir,
};
pub use registry::{ProjectLock, RegistryContext, is_build, probe_registry_plugin};
pub use settings::{
    Allowance, AllowedPlugin, RegistryPlugin, SETTINGS_FILE, SettingsError, UpdateSettings,
    UserSettings, create_private_dir_all, user_settings_dir, user_settings_path,
};
pub use skill_sync::{
    SkillChange, SkillList, SkillState, SkillStatus, SyncMode, SyncOptions, SyncReport,
    list_skills, sync_skills,
};
pub use skills::{
    PluginSkill, ProjectSkills, SKILL_MARKER, SKILL_TARGETS, SkillError, SkillInfo, SkillMarker,
    is_skill_name, project_skills, read_project_skills, read_skill, skill_hash,
};
