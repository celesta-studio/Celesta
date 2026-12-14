// A plugin directory's manifest (celesta-plugin.json), from the plugin's
// plugin.json and what the build made. plugin.json gives the version; with a
// Cargo package it must match that package's version. plugin.json (or
// `--celesta`) gives the `celesta` range, with monorepo builds falling back
// to Celesta's own range when omitted (see range.ts).
import { createRequire } from 'node:module';

import { z } from 'zod';

import { celestaRange, isCargoRequirement, isSemver } from './range.ts';

type SpdxNode = { license: string; exception?: string } | { left: SpdxNode; right: SpdxNode };
const parseSpdx = createRequire(import.meta.url)('spdx-expression-parse') as (expression: string) => SpdxNode;

export { celestaRange };

/** A license outside the SPDX license list, which a `LicenseRef-*` identifier stands for. */
export interface LicenseRef {
  /** The license's name, for display. */
  name: string;
  /** Where its text or terms are: an `https://` URL. */
  url?: string;
}

/** plugin.json: what a plugin's source has. */
export interface PluginSource {
  id: string;
  /** The plugin's display name, as the editor shows it; the `id` when absent. */
  name?: string;
  /** Required; with `cargoPackage`, that package's version. */
  version?: string;
  /**
   * The Celesta versions the plugin works with, as a Cargo version
   * requirement such as `>=0.12.0` or `>=0.12.0, <0.13.0`, copied into the
   * manifest. Required for standalone builds unless `--celesta` overrides it;
   * monorepo builds fall back to Celesta's range when absent.
   */
  celesta?: string;
  /** What the plugin does, in a sentence, which the registry shows; Celesta ignores it. */
  description?: string;
  /** The plugin's page, an `https://` URL, which the registry links to; Celesta ignores it. */
  homepage?: string;
  /** The Cargo package of the plugin's process, and its binary unless `cargoBin` names another. */
  cargoPackage?: string;
  /**
   * The binary of `cargoPackage` the plugin's process is (a `[[bin]]` whose
   * `name` differs from the package's); `cargoPackage` when absent.
   */
  cargoBin?: string;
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
   * expression such as `(MIT OR Apache-2.0) AND LGPL-2.1-or-later`;
   * validated by {@link checkLicense}.
   */
  license?: string;
  /** What each `LicenseRef-*` identifier in `license` names. */
  licenseRefs?: Record<string, LicenseRef>;
  components?: Record<string, unknown>[];
  /** What a media plugin offers: its decoders, copied as they are. */
  media?: Record<string, unknown>;
  /**
   * The plugins whose modules it imports (`@celesta-plugin/<id>`), by id, to
   * Cargo version requirements; see {@link checkDependencies}.
   */
  dependencies?: Record<string, string>;
  /**
   * The operating systems it builds for (`"macos"`, `"linux"`, or `"windows"`);
   * on any other the build skips it. Absent, it builds everywhere. Not copied
   * into the manifest.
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

/** What the build made. */
export interface Built {
  /** The manifest's `celesta` range: plugin.json's / `--celesta`, or the build's default. */
  celesta: string;
  /** The workspace range `"workspace"` dependencies resolve to (defaults to `celesta`). */
  workspaceRange?: string;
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
  components?: Record<string, unknown>[];
  media?: Record<string, unknown>;
  /** The plugins it needs, by id, to the versions it works with; left out when there are none. */
  dependencies?: Record<string, string>;
  description?: string;
  homepage?: string;
}

/** Celesta's rule for a plugin id (`is_valid_id` in `crates/plugin-host/src/manifest.rs`). */
const PLUGIN_ID = /^[a-z0-9][a-z0-9._-]*$/;

/** The registry's rule for an id (`$defs.id` in `crates/registry-format/schema/v1/index.schema.json`). */
export const REGISTRY_ID_PATTERN = '^[a-z0-9][a-z0-9_-]*(\\.[a-z0-9][a-z0-9_-]*)?$';
const REGISTRY_ID = new RegExp(REGISTRY_ID_PATTERN);

const LICENSE_REF = /^LicenseRef-[A-Za-z0-9.-]+$/;
const SPDX_SPACING = /^[A-Za-z0-9.+:()-]+( [A-Za-z0-9.+:()-]+)*$/;
const SUPPORTED_OS = new Set(['macos', 'linux', 'windows']);
const WORKSPACE = 'workspace';
const CARGO_BIN_RULE = "cargoBin must be the name of a binary of cargoPackage: ASCII letters, digits, -, and _";
const AMBIENT_TYPES_RULE = "ambientTypes must be a .d.ts file in a folder of its own below the plugin's folder, such as types/ambient.d.ts";

const nonBlankString = (field: string) =>
  z.string({ error: `${field} must be a string with more than blanks in it` }).refine((s) => s.trim() !== '', {
    message: `${field} must be a string with more than blanks in it`,
  });

const httpsUrl = (field: string) =>
  z
    .string({ error: `${field} must be a URL that starts with https://` })
    .refine((s) => s.startsWith('https://') && URL.canParse(s), {
      message: `${field} must be a URL that starts with https://`,
    });

const plainObject = (error?: string) => z.record(z.string(), z.unknown(), error === undefined ? undefined : { error });

const PluginSourceSchema = z.strictObject({
  id: z
    .string({ error: 'id must be a non-empty string' })
    .min(1, 'id must be a non-empty string')
    .superRefine((id, ctx) => {
      if (!PLUGIN_ID.test(id)) {
        ctx.addIssue({
          code: 'custom',
          message: `id ${JSON.stringify(id)} may have only lowercase ASCII letters, digits, -, _, and ., starting with a letter or digit`,
        });
      }
      if (id === 'builtin') {
        ctx.addIssue({
          code: 'custom',
          message: 'the id "builtin" is reserved for the components Celesta has built in',
        });
      }
    }),
  name: nonBlankString('name').optional(),
  version: z.unknown().optional(),
  celesta: z
    .unknown()
    .optional()
    .superRefine((value, ctx) => {
      if (value === undefined) return;
      if (typeof value !== 'string' || !isCargoRequirement(value)) {
        ctx.addIssue({
          code: 'custom',
          message: `celesta is ${JSON.stringify(value)}, which is not a Cargo version requirement such as ">=0.11.0" or ">=0.11.0, <0.12.0" (no ||, hyphen ranges, or build metadata)`,
        });
      }
    }),
  description: nonBlankString('description').optional(),
  homepage: httpsUrl('homepage').optional(),
  cargoPackage: z.string().min(1).optional(),
  cargoBin: z
    .string({ error: CARGO_BIN_RULE })
    .regex(/^[A-Za-z0-9_-]+$/, CARGO_BIN_RULE)
    .optional(),
  module: z.string().min(1).optional(),
  roles: z.array(z.string()).optional(),
  licenses: z.array(z.string()).optional(),
  skills: z
    .array(z.string({ error: 'skills must be a list of folders' }).min(1, 'skills must be a list of folders'), {
      error: 'skills must be a list of folders',
    })
    .optional(),
  license: z.unknown().optional(),
  licenseRefs: z.unknown().optional(),
  components: z.array(plainObject('components must be a list of objects'), { error: 'components must be a list of objects' }).optional(),
  media: plainObject().optional(),
  dependencies: z.unknown().optional(),
  os: z
    .array(
      z
        .string({ error: 'os must be a list of operating systems, such as ["macos"]' })
        .min(1, 'os must be a list of operating systems, such as ["macos"]'),
      { error: 'os must be a list of operating systems, such as ["macos"]' },
    )
    .min(1, 'os must be a list of operating systems, such as ["macos"]')
    .optional()
    .superRefine((list, ctx) => {
      if (list === undefined) return;
      const unknown = list.find((name) => !SUPPORTED_OS.has(name));
      if (unknown !== undefined) {
        ctx.addIssue({
          code: 'custom',
          message: `os ${JSON.stringify(unknown)} is not a supported operating system ("macos", "linux", or "windows")`,
        });
      }
    }),
  hooks: z.string({ error: "hooks must be the path of the hooks module's entry" }).min(1, "hooks must be the path of the hooks module's entry").optional(),
  ambientTypes: z
    .unknown()
    .optional()
    .superRefine((value, ctx) => {
      if (value === undefined) return;
      try {
        if (typeof value !== 'string') throw new Error(AMBIENT_TYPES_RULE);
        ambientTypesParts(value);
      } catch (error) {
        ctx.addIssue({ code: 'custom', message: (error as Error).message });
      }
    }),
});

/** Validates `source` (read from `sourcePath`) against plugin.json's schema and rules. */
export function checkPluginSource(source: PluginSource, sourcePath: string): void {
  const result = PluginSourceSchema.safeParse(source);
  if (!result.success) {
    const issue = result.error.issues[0]!;
    if (issue.code === 'unrecognized_keys') {
      const keys = issue.keys;
      const allowed = Object.keys(PluginSourceSchema.shape).join(', ');
      throw new Error(`${sourcePath}: unknown key${keys.length === 1 ? '' : 's'} ${keys.join(', ')}; plugin.json may have ${allowed}`);
    }
    const field = issue.path.join('.');
    const root = issue.path[0] === undefined ? '' : String(issue.path[0]);
    const detail = field !== '' && !issue.message.startsWith(root) ? `${field}: ${issue.message}` : issue.message;
    throw new Error(`${sourcePath}: ${detail}`);
  }
  if (source.roles?.includes('content') && source.roles.includes('media')) {
    throw new Error(`${sourcePath}: a plugin is either content or media`);
  }
  checkLicense(source, sourcePath);
  if (source.module === undefined && source.components !== undefined && source.components.length > 0) {
    throw new Error(`${sourcePath}: components need a module to import them from`);
  }
  if (source.cargoBin !== undefined && source.cargoPackage === undefined) {
    throw new Error(`${sourcePath}: cargoBin names a binary of cargoPackage, which it has not`);
  }
  if (source.module === undefined && source.hooks === undefined && source.cargoPackage === undefined) {
    throw new Error(`${sourcePath}: it has neither a module, hooks, nor a cargoPackage to build`);
  }
}

/** Validates `source.dependencies`: registry plugin ids to Cargo version requirements. */
export function checkDependencies(
  source: Pick<PluginSource, 'id' | 'dependencies' | 'roles'>,
  sourcePath: string,
  followers: ReadonlySet<string> = new Set(),
): void {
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
    } else if (typeof requirement !== 'string' || !isCargoRequirement(requirement)) {
      throw new Error(
        `${sourcePath}: dependencies.${id} is ${JSON.stringify(requirement)}, which is not a Cargo version requirement such as "0.2" or ">=0.2.1, <0.4" (no ||, hyphen ranges, or build metadata)`,
      );
    }
  }
}

function spdxLicenses(node: SpdxNode): string[] {
  return 'license' in node ? [node.license] : [...spdxLicenses(node.left), ...spdxLicenses(node.right)];
}

/** Validates `source.license` as an SPDX expression (parsed by `spdx-expression-parse`) and `source.licenseRefs`. */
export function checkLicense(source: Pick<PluginSource, 'license' | 'licenseRefs'>, sourcePath: string): void {
  const license: unknown = source.license;
  const refs: unknown = source.licenseRefs;
  if (license === undefined) {
    if (refs !== undefined) throw new Error(`${sourcePath}: licenseRefs needs a license that names them`);
    return;
  }
  if (typeof license !== 'string' || !SPDX_SPACING.test(license)) {
    throw new Error(
      `${sourcePath}: license must be an SPDX license expression, such as "MIT OR Apache-2.0", with single spaces between its parts`,
    );
  }
  let parsed: SpdxNode;
  try {
    parsed = parseSpdx(license);
  } catch (error) {
    // spdx-expression-parse throws a TypeError on a truncated expression such as "MIT OR".
    const reason = error instanceof TypeError ? 'unexpected end of expression' : error instanceof Error ? error.message : String(error);
    throw new Error(`${sourcePath}: license must be an SPDX license expression (${reason})`);
  }
  if (refs !== undefined && (typeof refs !== 'object' || refs === null || Array.isArray(refs))) {
    throw new Error(`${sourcePath}: licenseRefs must be an object`);
  }
  const entries = Object.entries((refs ?? {}) as Record<string, unknown>);
  const named = new Set(spdxLicenses(parsed).filter((id) => id.startsWith('LicenseRef-')));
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

/** Whether `source` builds on the operating system `os`: it does without an `os` list. */
export function buildsOn(source: PluginSource, os: string): boolean {
  return source.os === undefined || source.os.includes(os);
}

/** Builds `celesta-plugin.json` from `source` and `built`. */
export function pluginManifest(
  source: PluginSource,
  { celesta, workspaceRange, cargoVersion, executable, skills }: Built,
  sourcePath: string,
  followers: ReadonlySet<string> = new Set(),
): PluginManifest {
  checkPluginSource(source, sourcePath);
  checkDependencies(source, sourcePath, followers);
  const dependencies = Object.entries(source.dependencies ?? {}).map(([id, requirement]) => [
    id,
    requirement === WORKSPACE ? (workspaceRange ?? celesta) : requirement,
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

/** The folder, relative to the plugin's folder, whose `.d.ts` files the build copies for `ambientTypes`. */
export function ambientTypesFolder(ambientTypes: string): string {
  return ambientTypesParts(ambientTypes).folder;
}

/** Validates `source.version` (strict semver, matching `cargoVersion` when `cargoPackage` is set). */
export function pluginVersion(
  { version, cargoPackage }: Pick<PluginSource, 'version' | 'cargoPackage'>,
  cargoVersion: string | undefined,
  sourcePath: string,
): string {
  if (version === undefined) throw new Error(`${sourcePath}: version is required`);
  const given: unknown = version;
  if (typeof given !== 'string' || given === '') {
    throw new Error(`${sourcePath}: version must be a non-empty string`);
  }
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

/** The name of the binary of `cargoPackage` the plugin's process is built from: `cargoBin`, or else `cargoPackage`. */
export function cargoBinary({ cargoPackage, cargoBin }: Pick<PluginSource, 'cargoPackage' | 'cargoBin'>): string | undefined {
  return cargoBin ?? cargoPackage;
}
