// What publish-npm.mts needs to publish the packages npmPackages
// (version.mts) names: the checks a package must pass, the dist-tag a version
// goes to, what the registry already has (npm view), and the folder pnpm
// publishes, a copy of the package with the repository's license files
// added and its workspace dependencies given as versions, with what it packs
// (npm pack).
import { execFile, spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { promisify } from 'node:util';

const REPOSITORY = 'celesta-studio/Celesta';
const REPOSITORY_URL = /^git\+https:\/\/github\.com\/celesta-studio\/Celesta(\.git)?$/;

/** The npm scopes a published package may be in. */
export const SCOPES = ['@celesta.studio/', '@celesta-plugin/'];

/** The license files at the repository root that every package carries. */
export const LICENSE_FILES = ['LICENSE-MIT', 'LICENSE-APACHE'];

/** `version`'s major, minor and patch numbers. */
function numbers(version: string): [number, number, number] {
  const [major = 0, minor = 0, patch = 0] = version.split('-')[0]!.split('.').map(Number);
  return [major, minor, patch];
}

/** Whether release `a` comes before release `b` (pre-release parts left out). */
function isOlder(a: string, b: string): boolean {
  const [x, y] = [numbers(a), numbers(b)];
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i]! < y[i]!;
  return false;
}

/**
 * The dist-tag `version` goes to: `next` for a pre-release, so `latest`
 * stays a release; `latest` for a release, unless the registry's `latest` is
 * already a newer one, when a fix to an older line goes to
 * `release-<major>.<minor>` instead of taking `latest` back.
 */
export function distTag(version: string, latest?: string): string {
  if (version.includes('-')) return 'next';
  if (latest !== undefined && isOlder(version, latest)) {
    const [major, minor] = numbers(version);
    return `release-${major}.${minor}`;
  }
  return 'latest';
}

interface Manifest {
  name?: unknown;
  version?: unknown;
  private?: unknown;
  license?: unknown;
  files?: unknown;
  repository?: unknown;
}

/**
 * Checks that `manifest`, the package.json of `folder` (relative to the
 * repository root), may be published with Celesta `celestaVersion`: not
 * private, at Celesta's version, with a license and a files list, and with a
 * repository naming this repository, which npm's provenance checks the
 * workflow against, and the folder, which npm's page links to.
 */
export function checkPublishable(manifest: Manifest, folder: string, celestaVersion: string): void {
  const path = `${folder}/package.json`;
  if (manifest.private === true) throw new Error(`${path}: it is private`);
  const name = manifest.name;
  if (typeof name !== 'string' || !SCOPES.some((scope) => name.startsWith(scope))) {
    throw new Error(`${path}: name must be in the @celesta.studio or @celesta-plugin scope`);
  }
  if (manifest.version !== celestaVersion) {
    throw new Error(`${path}: version ${String(manifest.version)} is not Celesta's ${celestaVersion}; run node scripts/plugins/bump-version.mts`);
  }
  if (typeof manifest.license !== 'string' || manifest.license === '') throw new Error(`${path}: it has no license`);
  if (!Array.isArray(manifest.files) || manifest.files.length === 0) {
    throw new Error(`${path}: it has no files list, so npm would publish everything in the folder`);
  }
  const repository = manifest.repository as { url?: unknown; directory?: unknown } | undefined;
  if (typeof repository?.url !== 'string' || !REPOSITORY_URL.test(repository.url) || repository.directory !== folder) {
    throw new Error(`${path}: repository must be ${REPOSITORY} with directory ${folder}`);
  }
}

/** `npm view <spec> <field>`'s output. */
export type View = (spec: string, field: string) => Promise<string>;

const runView: View = async (spec, field) => {
  const { stdout } = await promisify(execFile)('npm', ['view', spec, field], { encoding: 'utf8', shell: process.platform === 'win32' });
  return stdout;
};

/** `view(spec, field)`'s answer, trimmed, or undefined when the registry has no such package or version. */
async function viewed(spec: string, field: string, view: View): Promise<string | undefined> {
  try {
    return (await view(spec, field)).trim() || undefined;
  } catch (error) {
    // Any other failure is thrown, so a network error never reads as "not there".
    if (/\bE404\b/.test(String((error as { stderr?: unknown }).stderr ?? ''))) return undefined;
    throw error;
  }
}

/**
 * Whether the registry already has `name` at `version`, so a rerun of the
 * release publishes only what an earlier one left.
 */
export async function isPublished(name: string, version: string, view: View = runView): Promise<boolean> {
  return (await viewed(`${name}@${version}`, 'version', view)) === version;
}

/** The version the registry's `latest` dist-tag of `name` points at, if it has the package. */
export async function latestVersion(name: string, view: View = runView): Promise<string | undefined> {
  return viewed(name, 'dist-tags.latest', view);
}

/** Whether pnpm `version` can publish through trusted publishing (12.12.1 or later). */
export function pnpmSupportsTrustedPublishing(version: string): boolean {
  return !isOlder(version.trim(), '12.12.1');
}

/**
 * The files `manifest`'s `main`, `types`, `exports` and `bin` point at that
 * `files` (the packed files) lacks, as packed paths: a package built only in
 * part, or whose files list leaves an entry point out.
 */
export function missingEntryPoints(
  manifest: { main?: unknown; types?: unknown; exports?: unknown; bin?: unknown },
  files: string[],
): string[] {
  const targets = new Set<string>();
  const collect = (value: unknown): void => {
    if (typeof value === 'string') targets.add(value.replace(/^\.\//, ''));
    else if (typeof value === 'object' && value !== null) for (const inner of Object.values(value)) collect(inner);
  };
  collect([manifest.main, manifest.types, manifest.exports, manifest.bin]);
  return [...targets].filter((target) => !files.includes(target)).sort();
}

/** The dependency fields a published package.json keeps. */
const DEPENDENCY_FIELDS = ['dependencies', 'peerDependencies', 'optionalDependencies'] as const;

/**
 * `spec`, a dependency given with pnpm's workspace protocol on a package
 * published at `version`, as the range the published package gives:
 * `workspace:*` is `version` itself,
 * `workspace:^` and `workspace:~` are `^version` and `~version`, and
 * `workspace:<range>` is the range. Any other spec is returned as it is.
 */
export function publishedRange(spec: string, version: string): string {
  if (!spec.startsWith('workspace:')) return spec;
  const range = spec.slice('workspace:'.length);
  if (range === '*') return version;
  if (range === '^' || range === '~') return `${range}${version}`;
  return range;
}

/**
 * The package.json pnpm publishes for `manifest` (read from `path`, which
 * errors name): each dependency on a workspace package given as the range of
 * the version `published` has for it, and without devDependencies, which a
 * package's users never install. `published` names the packages already
 * published, or published before this one, by name; a workspace dependency
 * on any other package is refused, as the published package could not be
 * installed.
 */
export function publishedManifest(
  manifest: Record<string, unknown>,
  published: ReadonlyMap<string, string>,
  path: string,
): Record<string, unknown> {
  const { devDependencies: _, ...rest } = manifest;
  const result: Record<string, unknown> = { ...rest };
  for (const field of DEPENDENCY_FIELDS) {
    const dependencies = manifest[field] as Record<string, string> | undefined;
    if (dependencies === undefined) continue;
    result[field] = Object.fromEntries(
      Object.entries(dependencies).map(([name, spec]) => {
        if (!spec.startsWith('workspace:')) return [name, spec];
        const version = published.get(name);
        if (version === undefined) {
          throw new Error(
            `${path}: its ${field} has ${name}, which is not published to npm: it is private, or comes after this package ` +
              '(npmPackages in scripts/plugins/version.mts)',
          );
        }
        return [name, publishedRange(spec, version)];
      }),
    );
  }
  return result;
}

/**
 * Copies the package in `folder` (relative to `root`), without its
 * node_modules, into a folder of its own under `into`, named after the
 * package (`<into>/@celesta.studio/math`), with the repository's license
 * files beside its package.json, and returns that folder, which pnpm
 * publishes. The package's own files list then decides what goes in. Its
 * package.json is {@link publishedManifest}'s, with `published`.
 */
export function stagePackage(root: string, folder: string, into: string, published: ReadonlyMap<string, string>): string {
  const source = join(root, folder);
  const manifest = JSON.parse(readFileSync(join(source, 'package.json'), 'utf8'));
  const path = `${folder}/package.json`;
  // Named after the package, not its folder: packages/x and plugins/x/js
  // would share a folder, and cpSync would merge them.
  const name: unknown = manifest.name;
  if (typeof name !== 'string' || !SCOPES.some((scope) => name.startsWith(scope)) || name.split('/').length !== 2) {
    throw new Error(`${path}: name must be in the @celesta.studio or @celesta-plugin scope`);
  }
  const stage = join(into, ...name.split('/'));
  if (existsSync(stage)) throw new Error(`${path}: ${name} is staged already`);
  cpSync(source, stage, {
    recursive: true,
    filter: (path) => !path.slice(source.length).split(/[\\/]/).some((part) => part === 'node_modules' || part === '.turbo'),
  });
  for (const file of LICENSE_FILES) copyFileSync(join(root, file), join(stage, file));
  writeFileSync(join(stage, 'package.json'), `${JSON.stringify(publishedManifest(manifest, published, path), null, 2)}\n`);
  return stage;
}

/**
 * The files the `/// <reference path="..." />` directives of the packed
 * declaration files (`files`, packed paths, in the package staged at
 * `stage`) point at that `files` lacks, as packed paths: a declaration of the
 * package's own, such as one for a file type, left out of its files list.
 */
export function missingReferences(stage: string, files: string[]): string[] {
  const missing = new Set<string>();
  for (const file of files.filter((path) => path.endsWith('.d.ts'))) {
    for (const [, target] of readFileSync(join(stage, file), 'utf8').matchAll(/^\/\/\/\s*<reference\s+path="([^"]+)"/gm)) {
      const packed = posix.normalize(posix.join(posix.dirname(file), target!));
      if (!files.includes(packed)) missing.add(packed);
    }
  }
  return [...missing].sort();
}

/**
 * The files `npm pack` would put in the package staged at `stage`, sorted.
 * No lifecycle script (`prepack`, `prepare`) runs.
 */
export function packedFiles(stage: string): string[] {
  const packed = spawnSync('npm', ['pack', '--dry-run', '--json', '--ignore-scripts'], { cwd: stage, encoding: 'utf8', shell: process.platform === 'win32' });
  if (packed.status !== 0) throw new Error(`npm pack failed in ${stage}: ${packed.stderr}`);
  const [result] = JSON.parse(packed.stdout) as { files: { path: string }[] }[];
  return (result?.files ?? []).map((file) => file.path).sort();
}
