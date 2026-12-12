// A plugin directory's manifest (celesta-plugin.json), from the plugin's
// plugin.json and what the build made. plugin.json gives the version. A
// plugin with a process gives the same version in its Cargo package; the two
// are bumped together, and a plugin whose versions differ is refused. The
// manifest's `celesta` range is the build's to give: Celesta's own plugins
// take it from the Celesta they are built with, so it does not drift by
// hand, and a plugin built with the npm package gives it in plugin.json,
// which the build checks (see range.ts).
import { parseRequirement } from './range.ts';

/** plugin.json: what a plugin's source has. */
export interface PluginSource {
  id: string;
  /** The plugin's display name, as the editor shows it; the `id` when absent. */
  name?: string;
  /** Required; with `cargoPackage`, that package's version. */
  version?: string;
  /**
   * The Celesta versions the plugin works with, as a Cargo version
   * requirement such as `>=0.11.0, <0.12.0`, copied into the manifest. Only
   * a plugin built with `@celesta.studio/plugin-build` gives it: Celesta's
   * own build writes the range of the Celesta it builds with.
   */
  celesta?: string;
  /** What the plugin does, in a sentence, which the registry shows; Celesta ignores it. */
  description?: string;
  /** The plugin's page, an `https://` URL, which the registry links to; Celesta ignores it. */
  homepage?: string;
  /** The Cargo package, and binary, of the plugin's process. */
  cargoPackage?: string;
  /** The component module's entry, relative to the plugin's folder. */
  module?: string;
  /** What the plugin is to Celesta (`content` when absent, or `media`). */
  roles?: string[];
  /** Files, relative to the plugin's folder, copied by name into licenses/. */
  licenses?: string[];
  /** Agent Skill folders, relative to the plugin's folder, each holding a SKILL.md; copied into skills/. */
  skills?: string[];
  /**
   * The license the plugin is distributed under, as an SPDX license
   * expression such as `(MIT OR Apache-2.0) AND LGPL-2.1-or-later`. The
   * registry checks it when the plugin is published; see {@link checkLicense}.
   */
  license?: string;
  /** What each `LicenseRef-*` identifier in `license` names. */
  licenseRefs?: Record<string, LicenseRef>;
  components?: object[];
  /** What a media plugin offers: its decoders, copied as they are. */
  media?: object;
  /**
   * The plugins whose modules it imports (`@celesta-plugin/<id>`), by id, to
   * Cargo version requirements; see {@link checkDependencies}.
   */
  dependencies?: Record<string, string>;
  /**
   * The operating systems it builds for, as `std::env::consts::OS` names
   * (such as `["macos"]`); on any other the build skips it. Absent, it builds
   * everywhere. Not copied into the manifest.
   */
  os?: string[];
  /**
   * The hooks module's entry, relative to the plugin's folder: its default
   * export is the plugin's hooks (`@celesta.studio/plugin-kit`). Built into
   * js/hooks.mjs with everything but Node's built-in modules bundled in.
   */
  hooks?: string;
  /**
   * Ambient declarations (`declare module '*.palette'`) for what the hooks make
   * importable: a .d.ts file in a folder of its own below the plugin's folder,
   * whose .d.ts files are copied into types/ with their names.
   */
  ambientTypes?: string;
}

/** A license outside the SPDX license list, which a `LicenseRef-*` identifier stands for. */
export interface LicenseRef {
  /** The license's name, for display. */
  name: string;
  /** Where its text or terms are: an `https://` URL. */
  url?: string;
}

/** What the build made. */
export interface Built {
  /**
   * The manifest's `celesta` range: {@link celestaRange} of the Celesta a
   * first-party plugin is built with, or the range plugin.json gives.
   */
  celesta: string;
  /** The version of `cargoPackage`, from Cargo. */
  cargoVersion?: string;
  /** Each platform's process, as `<os>-<arch>` to a path. */
  executable?: Record<string, string>;
  /** The names of the skills copied into skills/. */
  skills?: string[];
}

/** celesta-plugin.json. */
export interface PluginManifest {
  id: string;
  name?: string;
  version: string;
  /** 2 for a plugin with the `media` role, 1 for the rest. */
  protocol: 1 | 2;
  /** The Celesta versions it works with: {@link Built.celesta}. */
  celesta: string;
  roles?: string[];
  license?: string;
  licenseRefs?: Record<string, LicenseRef>;
  /** The skill folders, `skills/<name>`, each holding a SKILL.md. */
  skills?: string[];
  executable?: Record<string, string>;
  module?: 'js/index.js';
  types?: 'js/index.d.ts';
  /** The hooks module, which Celesta imports while it bundles an entry. */
  hooks?: 'js/hooks.mjs';
  /** Ambient declarations a project's TypeScript support includes for what the hooks make importable. */
  ambientTypes?: `types/${string}`;
  components?: object[];
  media?: object;
  /** The plugins it needs, by id, to the versions it works with; left out when there are none. */
  dependencies?: Record<string, string>;
  description?: string;
  homepage?: string;
}

/** The keys plugin.json may have, as PluginSource lists them. */
const PLUGIN_SOURCE_KEYS = [
  'id',
  'name',
  'version',
  'celesta',
  'description',
  'homepage',
  'cargoPackage',
  'module',
  'roles',
  'licenses',
  'skills',
  'license',
  'licenseRefs',
  'components',
  'media',
  'dependencies',
  'os',
  'hooks',
  'ambientTypes',
];

/**
 * Celesta's rule for a plugin id (`is_valid_id` in
 * `crates/plugin-host/src/manifest.rs`): lowercase ASCII letters, digits, `-`,
 * `_`, and `.`, starting with a letter or digit. The build names the plugin's
 * folder under `dist/` after it, so the rule also keeps that folder there.
 */
const PLUGIN_ID = /^[a-z0-9][a-z0-9._-]*$/;

/**
 * Checks that the plugin `source` (read from `sourcePath`, which errors name)
 * has only the keys PluginSource lists, so a misspelt one is not skipped
 * without a word, has an `id` Celesta accepts (see {@link PLUGIN_ID}) other
 * than `builtin`, which Celesta keeps for its built-in components, does not
 * take both the `content` and `media` roles, has `components`, if any, as a
 * list of objects, and has something to build: a module, a Cargo package, or
 * both, and a module for any components, since Celesta skips a plugin
 * listing components it cannot import (an empty `components` list, which
 * Celesta accepts, needs none). Its `license` and `licenseRefs` are checked
 * by {@link checkLicense}.
 */
export function checkPluginSource(source: PluginSource, sourcePath: string): void {
  const unknown = Object.keys(source).filter((key) => !PLUGIN_SOURCE_KEYS.includes(key));
  if (unknown.length > 0) {
    throw new Error(
      `${sourcePath}: unknown key${unknown.length === 1 ? '' : 's'} ${unknown.join(', ')}; plugin.json may have ${PLUGIN_SOURCE_KEYS.join(', ')}`,
    );
  }
  // plugin.json is read as JSON, so `id` and `components` may be anything at all.
  const id: unknown = source.id;
  if (typeof id !== 'string' || id === '') {
    throw new Error(`${sourcePath}: id must be a non-empty string`);
  }
  if (!PLUGIN_ID.test(id)) {
    throw new Error(
      `${sourcePath}: id ${JSON.stringify(id)} may have only lowercase ASCII letters, digits, -, _, and ., starting with a letter or digit`,
    );
  }
  if (id === 'builtin') {
    throw new Error(`${sourcePath}: the id "builtin" is reserved for the components Celesta has built in`);
  }
  const name: unknown = source.name;
  if (name !== undefined && (typeof name !== 'string' || name.trim() === '')) {
    throw new Error(`${sourcePath}: name must be a string with more than blanks in it`);
  }
  if (source.roles?.includes('content') && source.roles.includes('media')) {
    throw new Error(`${sourcePath}: a plugin is either content or media`);
  }
  const celesta: unknown = source.celesta;
  if (celesta !== undefined) {
    if (typeof celesta !== 'string' || !REQUIREMENT.test(celesta)) {
      throw new Error(
        `${sourcePath}: celesta is ${JSON.stringify(celesta)}, which is not a Cargo version requirement such as ">=0.11.0, <0.12.0" (no ||, hyphen ranges, or build metadata)`,
      );
    }
    parseRequirement(celesta);
  }
  const description: unknown = source.description;
  if (description !== undefined && (typeof description !== 'string' || description.trim() === '')) {
    throw new Error(`${sourcePath}: description must be a string with more than blanks in it`);
  }
  const homepage: unknown = source.homepage;
  if (homepage !== undefined && (typeof homepage !== 'string' || !homepage.startsWith('https://') || !URL.canParse(homepage))) {
    throw new Error(`${sourcePath}: homepage must be a URL that starts with https://`);
  }
  checkLicense(source, sourcePath);
  const components: unknown = source.components;
  if (
    components !== undefined &&
    !(Array.isArray(components) && components.every((entry) => typeof entry === 'object' && entry !== null && !Array.isArray(entry)))
  ) {
    throw new Error(`${sourcePath}: components must be a list of objects`);
  }
  const skills: unknown = source.skills;
  if (skills !== undefined && !(Array.isArray(skills) && skills.every((entry) => typeof entry === 'string' && entry !== ''))) {
    throw new Error(`${sourcePath}: skills must be a list of folders`);
  }
  const os: unknown = source.os;
  if (os !== undefined && !(Array.isArray(os) && os.length > 0 && os.every((name) => typeof name === 'string' && name !== ''))) {
    throw new Error(`${sourcePath}: os must be a list of operating systems, such as ["macos"]`);
  }
  // A misspelt system ("macOS", "darwin") would match no host and drop the
  // plugin from every build without a word.
  const unknownOs = (os as string[] | undefined)?.find((name) => !OPERATING_SYSTEMS.has(name));
  if (unknownOs !== undefined) {
    throw new Error(
      `${sourcePath}: os ${JSON.stringify(unknownOs)} is not an operating system Rust names (std::env::consts::OS), such as "macos", "linux", or "windows"`,
    );
  }
  const noComponents = source.components === undefined || source.components.length === 0;
  if (source.module === undefined && !noComponents) {
    throw new Error(`${sourcePath}: components need a module to import them from`);
  }
  if (source.module === undefined && source.hooks === undefined && source.cargoPackage === undefined) {
    throw new Error(`${sourcePath}: it has neither a module, hooks, nor a cargoPackage to build`);
  }
  const hooks: unknown = source.hooks;
  if (hooks !== undefined && (typeof hooks !== 'string' || hooks === '')) {
    throw new Error(`${sourcePath}: hooks must be the path of the hooks module's entry`);
  }
  const ambientTypes: unknown = source.ambientTypes;
  if (ambientTypes !== undefined) {
    try {
      if (typeof ambientTypes !== 'string') throw new Error(AMBIENT_TYPES_RULE);
      ambientTypesParts(ambientTypes);
    } catch (error) {
      throw new Error(`${sourcePath}: ${(error as Error).message}`);
    }
  }
}

/**
 * The registry's rule for an id (`is_registry_id`): one part, or two joined
 * by `.`. The pattern of `$defs.id` in the registry index's schema
 * (`crates/registry-format/schema/v1/index.schema.json`), which a test keeps
 * this copy equal to; the package carries no schema file.
 */
export const REGISTRY_ID_PATTERN = '^[a-z0-9][a-z0-9_-]*(\\.[a-z0-9][a-z0-9_-]*)?$';
const REGISTRY_ID = new RegExp(REGISTRY_ID_PATTERN);

/**
 * A Cargo version requirement (`semver::VersionReq`) as the registry takes
 * one: no `||`, hyphen ranges, or build metadata. The schema's
 * `$defs.requirement`, kept equal to it as {@link REGISTRY_ID_PATTERN} is.
 */
export const REQUIREMENT_PATTERN =
  '^([ ]*[*xX][ ]*|[ ]*((=|<=|>=|<|>|~|\\^)[ ]*)?(0|[1-9][0-9]{0,18})(\\.(0|[1-9][0-9]{0,18})(\\.(0|[1-9][0-9]{0,18})(-(0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)(\\.(0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*)?|\\.[*xX])?|\\.[*xX](\\.[*xX])?)?[ ]*(,[ ]*((=|<=|>=|<|>|~|\\^)[ ]*)?(0|[1-9][0-9]{0,18})(\\.(0|[1-9][0-9]{0,18})(\\.(0|[1-9][0-9]{0,18})(-(0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)(\\.(0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*)?|\\.[*xX])?|\\.[*xX](\\.[*xX])?)?[ ]*){0,31})$';
const REQUIREMENT = new RegExp(REQUIREMENT_PATTERN);

/**
 * The requirement a plugin that follows Celesta's version gives for another
 * such plugin; the build writes {@link celestaRange} in its place.
 */
const WORKSPACE = 'workspace';

/**
 * Checks the `dependencies` of the plugin `source` (read from `sourcePath`,
 * which errors name): an object whose keys are plugin ids, by Celesta's rule
 * and the registry's (at most one `.`), other than `builtin` and the plugin's
 * own, and whose values are Cargo version requirements the registry takes. A
 * key starting with `@` names a runtime package, which a plugin does not
 * depend on. `"workspace"` is taken only from a plugin in `followers` (the
 * ids of the plugins that follow Celesta's version) for another one there.
 * A media plugin has none: it runs as a program of its own and cannot import
 * a plugin's module.
 */
export function checkDependencies(
  source: Pick<PluginSource, 'id' | 'dependencies' | 'roles'>,
  sourcePath: string,
  followers: ReadonlySet<string>,
): void {
  // plugin.json is read as JSON, so `dependencies` may be anything at all.
  const dependencies: unknown = source.dependencies;
  if (dependencies === undefined) return;
  if (typeof dependencies !== 'object' || dependencies === null || Array.isArray(dependencies)) {
    throw new Error(`${sourcePath}: dependencies must be an object of plugin ids to version requirements`);
  }
  if (source.roles?.includes('media') && Object.keys(dependencies).length > 0) {
    throw new Error(`${sourcePath}: ${source.id} is a media plugin; media plugins cannot have dependencies`);
  }
  for (const [id, requirement] of Object.entries(dependencies)) {
    if (id.startsWith('@')) {
      throw new Error(
        `${sourcePath}: dependencies has ${id}: runtime packages ship with Celesta; the manifest's celesta range covers them`,
      );
    }
    if (!PLUGIN_ID.test(id) || !REGISTRY_ID.test(id)) {
      throw new Error(
        `${sourcePath}: dependencies has ${JSON.stringify(id)}, which is not a plugin id: lowercase ASCII letters, digits, -, and _, starting with a letter or digit, in one part or two joined by .`,
      );
    }
    if (id === 'builtin') {
      throw new Error(`${sourcePath}: dependencies has builtin, the components Celesta has built in, which need no dependency`);
    }
    if (id === source.id) {
      throw new Error(`${sourcePath}: dependencies has ${id}, the plugin itself`);
    }
    if (requirement === WORKSPACE) {
      if (!followers.has(source.id) || !followers.has(id)) {
        throw new Error(
          `${sourcePath}: dependencies.${id} is "${WORKSPACE}", which only a plugin that follows Celesta's version gives, for another such plugin`,
        );
      }
    } else if (typeof requirement !== 'string' || !REQUIREMENT.test(requirement)) {
      throw new Error(
        `${sourcePath}: dependencies.${id} is ${JSON.stringify(requirement)}, which is not a Cargo version requirement such as "0.2" or ">=0.2.1, <0.4" (no ||, hyphen ranges, or build metadata)`,
      );
    }
  }
}

/** `LicenseRef-` and an SPDX idstring: letters, digits, `.`, and `-`. */
const LICENSE_REF = /^LicenseRef-[A-Za-z0-9.-]+$/;

/**
 * Checks the shape of `source`'s `license` and `licenseRefs` (read from
 * `sourcePath`, which errors name): `license` is an SPDX license expression's
 * characters with single spaces, and `licenseRefs` has an entry, with a
 * `name` and at most an `https://` `url`, for each `LicenseRef-*` identifier
 * the expression names and for nothing else. It does not parse the
 * expression, so that the build needs no installed package: the registry
 * refuses an invalid one when the plugin is published, and this repository's
 * tests parse its own plugins'.
 */
export function checkLicense(source: Pick<PluginSource, 'license' | 'licenseRefs'>, sourcePath: string): void {
  // plugin.json is read as JSON, so both may be anything at all.
  const license: unknown = source.license;
  const refs: unknown = source.licenseRefs;
  if (license === undefined) {
    if (refs !== undefined) throw new Error(`${sourcePath}: licenseRefs needs a license that names them`);
    return;
  }
  if (typeof license !== 'string' || !/^[A-Za-z0-9.+:()-]+( [A-Za-z0-9.+:()-]+)*$/.test(license)) {
    throw new Error(
      `${sourcePath}: license must be an SPDX license expression, such as "MIT OR Apache-2.0", with single spaces between its parts`,
    );
  }
  if (refs !== undefined && (typeof refs !== 'object' || refs === null || Array.isArray(refs))) {
    throw new Error(`${sourcePath}: licenseRefs must be an object`);
  }
  const entries = Object.entries((refs ?? {}) as Record<string, unknown>);
  const named = new Set(license.split(/[ ()]+/).filter((part) => part.startsWith('LicenseRef-')));
  for (const [id, entry] of entries) {
    if (!LICENSE_REF.test(id)) {
      throw new Error(`${sourcePath}: licenseRefs key ${JSON.stringify(id)} is not LicenseRef- and letters, digits, ., or -`);
    }
    if (!named.has(id)) {
      throw new Error(`${sourcePath}: licenseRefs has ${id}, which license does not name`);
    }
    if (typeof entry !== 'object' || entry === null || Array.isArray(entry)) {
      throw new Error(`${sourcePath}: licenseRefs.${id} must be an object with a name`);
    }
    const unknown = Object.keys(entry).filter((key) => key !== 'name' && key !== 'url');
    if (unknown.length > 0) {
      throw new Error(`${sourcePath}: licenseRefs.${id} has the unknown key${unknown.length === 1 ? '' : 's'} ${unknown.join(', ')}`);
    }
    const { name, url } = entry as { name?: unknown; url?: unknown };
    if (typeof name !== 'string' || name.trim() === '') {
      throw new Error(`${sourcePath}: licenseRefs.${id}.name must be a string with more than blanks in it`);
    }
    if (url !== undefined && (typeof url !== 'string' || !url.startsWith('https://'))) {
      throw new Error(`${sourcePath}: licenseRefs.${id}.url must start with https://`);
    }
  }
  const missing = [...named].filter((id) => !entries.some(([key]) => key === id));
  if (missing.length > 0) {
    throw new Error(`${sourcePath}: licenseRefs has no entry for ${missing.join(', ')}, which license names`);
  }
}

/**
 * The `std::env::consts::OS` values `os` may list: a hand-kept copy of Rust's,
 * which a new value Rust adds has to be added to.
 */
const OPERATING_SYSTEMS: ReadonlySet<string> = new Set([
  'aix',
  'android',
  'cygwin',
  'dragonfly',
  'emscripten',
  'espidf',
  'freebsd',
  'fuchsia',
  'haiku',
  'hermit',
  'horizon',
  'hurd',
  'illumos',
  'ios',
  'l4re',
  'linux',
  'macos',
  'netbsd',
  'nto',
  'nuttx',
  'openbsd',
  'psp',
  'redox',
  'rtems',
  'solaris',
  'solid_asp3',
  'teeos',
  'trusty',
  'tvos',
  'uefi',
  'visionos',
  'vita',
  'vxworks',
  'wasi',
  'watchos',
  'windows',
  'xous',
  'zkvm',
]);

/** Whether `source` builds on the operating system `os` (`std::env::consts::OS`): it does without an `os` list. */
export function buildsOn(source: PluginSource, os: string): boolean {
  return source.os === undefined || source.os.includes(os);
}

/**
 * The manifest of the plugin `source` (read from `sourcePath`, which errors
 * name) once `built`, with `built.celesta` as its `celesta` range (not
 * plugin.json's, which the build has already checked and passed as that).
 * Its dependencies are checked with `followers`, the ids of the plugins that
 * follow Celesta's version (see {@link checkDependencies}), and each
 * `"workspace"` among them becomes the manifest's `celesta` range.
 */
export function pluginManifest(
  source: PluginSource,
  { celesta, cargoVersion, executable, skills }: Built,
  sourcePath: string,
  followers: ReadonlySet<string> = new Set(),
): PluginManifest {
  checkPluginSource(source, sourcePath);
  checkDependencies(source, sourcePath, followers);
  const dependencies = Object.entries(source.dependencies ?? {}).map(([id, requirement]) => [
    id,
    requirement === WORKSPACE ? celesta : requirement,
  ]);
  return {
    id: source.id,
    version: pluginVersion(source, cargoVersion, sourcePath),
    protocol: source.roles?.includes('media') ? 2 : 1,
    celesta,
    ...(source.name !== undefined ? { name: source.name } : {}),
    ...(source.license !== undefined ? { license: source.license } : {}),
    ...(source.licenseRefs !== undefined && Object.keys(source.licenseRefs).length > 0 ? { licenseRefs: source.licenseRefs } : {}),
    ...(source.roles ? { roles: source.roles } : {}),
    ...(skills !== undefined && skills.length > 0 ? { skills: skills.map((name) => `skills/${name}`) } : {}),
    ...(executable ? { executable } : {}),
    ...(source.module !== undefined ? { module: 'js/index.js', types: 'js/index.d.ts' } : {}),
    ...(source.hooks !== undefined ? { hooks: 'js/hooks.mjs' } : {}),
    ...(source.ambientTypes !== undefined ? { ambientTypes: builtAmbientTypes(source.ambientTypes) } : {}),
    ...(source.components ? { components: source.components } : {}),
    ...(source.media ? { media: source.media } : {}),
    ...(dependencies.length > 0 ? { dependencies: Object.fromEntries(dependencies) } : {}),
    ...(source.description !== undefined ? { description: source.description } : {}),
    ...(source.homepage !== undefined ? { homepage: source.homepage } : {}),
  };
}

/** Where the build puts the ambient declarations `ambientTypes` names: `types/` and the file's own name. */
export function builtAmbientTypes(ambientTypes: string): `types/${string}` {
  return `types/${ambientTypesParts(ambientTypes).name}`;
}

/**
 * `ambientTypes`, split into its folder (relative to the plugin's folder,
 * with `/` separators) and its file name; undefined unless it is a `.d.ts`
 * file in a folder below the plugin's folder, without `..` or an absolute
 * start.
 */
function ambientTypesParts(ambientTypes: string): { folder: string; name: string } {
  const parts = ambientTypes.split(/[\\/]/).filter((part) => part !== '' && part !== '.');
  const name = parts.pop();
  if (
    name === undefined ||
    !name.endsWith('.d.ts') ||
    parts.length === 0 ||
    parts.includes('..') ||
    /^[\\/]/.test(ambientTypes) ||
    ambientTypes.includes(':')
  ) {
    throw new Error(AMBIENT_TYPES_RULE);
  }
  return { folder: parts.join('/'), name };
}

const AMBIENT_TYPES_RULE = "ambientTypes must be a .d.ts file in a folder of its own below the plugin's folder, such as types/ambient.d.ts";

/** The folder, relative to the plugin's folder, whose `.d.ts` files the build copies for `ambientTypes`. */
export function ambientTypesFolder(ambientTypes: string): string {
  return ambientTypesParts(ambientTypes).folder;
}

/**
 * plugin.json's version, once it is checked: it must be a non-empty string,
 * and with a `cargoPackage` it must be `cargoVersion`, that package's version.
 */
export function pluginVersion(
  { version, cargoPackage }: Pick<PluginSource, 'version' | 'cargoPackage'>,
  cargoVersion: string | undefined,
  sourcePath: string,
): string {
  if (version === undefined) {
    throw new Error(`${sourcePath}: version is required`);
  }
  // plugin.json is read as JSON, so `version` may be anything at all.
  const given: unknown = version;
  if (typeof given !== 'string' || given === '') {
    throw new Error(`${sourcePath}: version must be a non-empty string`);
  }
  // It names the download (<id>-<version>-<target>.zip), and the registry takes semver versions alone.
  if (!isSemver(given)) {
    throw new Error(`${sourcePath}: version ${JSON.stringify(given)} is not a semver version`);
  }
  if (cargoPackage !== undefined) {
    if (cargoVersion === undefined) {
      throw new Error(`${sourcePath}: Cargo gave no version for the package ${cargoPackage}`);
    }
    if (cargoVersion !== version) {
      throw new Error(`${sourcePath}: version ${version} differs from the Cargo package ${cargoPackage}'s ${cargoVersion}`);
    }
  }
  return version;
}

/** A semver version: its major, minor, and patch, its pre-release, and its build metadata. */
const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z.-]+))?(?:\+([0-9A-Za-z.-]+))?$/;

/**
 * Whether `identifiers` (a pre-release, or with `numeric` false build
 * metadata) are dot-separated identifiers as semver allows them: none empty,
 * and with `numeric`, none all digits with a leading zero.
 */
function validIdentifiers(identifiers: string, numeric: boolean): boolean {
  return identifiers
    .split('.')
    .every((identifier) => identifier !== '' && !(numeric && /^0\d+$/.test(identifier)));
}

/** Whether `version` is a semver version, such as 1.2.3, 1.2.3-beta.1, or 1.2.3+build.5. */
function isSemver(version: string): boolean {
  const match = SEMVER.exec(version);
  if (match === null) return false;
  const [, , , , pre, build] = match;
  return (pre === undefined || validIdentifiers(pre, true)) && (build === undefined || validIdentifiers(build, false));
}

/**
 * The `celesta` range of a plugin built against Celesta `version`: that
 * version (without build metadata) up to the next release that may break it,
 * as Cargo's `^` reads (the next patch below 0.1, the next minor below 1.0,
 * the next major from it), such as `>=0.9.0, <0.10.0`. Celesta's
 * `celesta_range_for` (`crates/plugin-host/src/manifest.rs`) suggests the
 * same.
 */
export function celestaRange(version: string): string {
  if (!isSemver(version)) throw new Error(`Celesta's version ${JSON.stringify(version)} is not a semver version`);
  const [, major, minor, patch, pre] = SEMVER.exec(version)!;
  const next =
    major === '0' && minor === '0'
      ? `0.0.${Number(patch) + 1}`
      : major === '0'
        ? `0.${Number(minor) + 1}.0`
        : `${Number(major) + 1}.0.0`;
  return `>=${major}.${minor}.${patch}${pre === undefined ? '' : `-${pre}`}, <${next}`;
}
