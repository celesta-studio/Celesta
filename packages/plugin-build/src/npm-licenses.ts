// The license texts of the npm packages a plugin's module (js/index.js) and
// hooks (js/hooks.mjs) bundle, which a plugin built with the npm package
// ships under licenses/npm/<name>-<version>/, with their list in
// licenses/npm-packages.json, as it does for the crates its program is built
// from (rust-licenses.ts).
import { copyFileSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

/** An npm package a bundle took code from. */
export interface BundledPackage {
  name: string;
  version: string;
  license: string | null;
  repository: string | null;
  /** Its folder, absolute. */
  directory: string;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * An npm package name, `name` or `@scope/name` (with the capitals older
 * packages have; after a scope, the name may start with `.` or `_`).
 */
const NPM_NAME = /^(?:@[A-Za-z0-9~-][A-Za-z0-9._~-]*\/(?!\.\.?$)[A-Za-z0-9._~-]+|[A-Za-z0-9~-][A-Za-z0-9._~-]*)$/;
/** A version: semver's characters, no path separators. */
const NPM_VERSION = /^[0-9A-Za-z][0-9A-Za-z.+-]*$/;

function compare(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

/**
 * The npm packages a bundle took code from: the folder of each input path
 * under node_modules/ (the keys of esbuild's metafile `inputs`, relative to
 * `workingDirectory`), read from its package.json, once for each name and
 * version, sorted by name and version. Inputs outside node_modules/ (the
 * plugin's own files, and packages linked from a workspace) and those of
 * another namespace, such as `(disabled):…`, are left out.
 */
export function bundledPackages(inputs: Iterable<string>, workingDirectory: string): BundledPackage[] {
  const found = new Map<string, BundledPackage>();
  const read = new Set<string>();
  for (const input of inputs) {
    const path = input.split('\\').join('/');
    if (/^[^/]*:/.test(path) && !/^[A-Za-z]:\//.test(path)) continue;
    const at = path.lastIndexOf('node_modules/');
    if (at === -1 || (at > 0 && path[at - 1] !== '/')) continue;
    const rest = path.slice(at + 'node_modules/'.length).split('/');
    const name = rest[0]!.startsWith('@') ? `${rest[0]}/${rest[1]}` : rest[0]!;
    const directory = resolve(workingDirectory, path.slice(0, at), 'node_modules', name);
    if (read.has(directory)) continue;
    read.add(directory);
    const manifestPath = join(directory, 'package.json');
    let manifest: { name?: unknown; version?: unknown; license?: unknown; repository?: unknown };
    try {
      manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
    } catch (error) {
      throw new Error(`${manifestPath}: ${error instanceof Error ? error.message : String(error)}`);
    }
    if (typeof manifest.name !== 'string' || typeof manifest.version !== 'string') {
      throw new Error(`${manifestPath} has no name and version`);
    }
    // They name the package's folder under licenses/npm/, so they must stay one path segment.
    if (!NPM_NAME.test(manifest.name)) throw new Error(`${manifestPath}: ${JSON.stringify(manifest.name)} is not an npm package name`);
    if (!NPM_VERSION.test(manifest.version)) throw new Error(`${manifestPath}: ${JSON.stringify(manifest.version)} is not a package version`);
    const repository =
      typeof manifest.repository === 'string'
        ? manifest.repository
        : isObject(manifest.repository) && typeof manifest.repository.url === 'string'
          ? manifest.repository.url
          : null;
    const key = `${manifest.name}@${manifest.version}`;
    if (found.has(key)) continue;
    found.set(key, {
      name: manifest.name,
      version: manifest.version,
      license: typeof manifest.license === 'string' ? manifest.license : null,
      repository,
      directory,
    });
  }
  return [...found.values()].sort((a, b) => compare(a.name, b.name) || compare(a.version, b.version));
}

const LICENSE_NAME = /^(LICENSE|LICENCE|COPYING|NOTICE)/i;

/** A package's license and notice files in its folder, by name. */
export function npmLicenseTexts(directory: string): Map<string, string> {
  const texts = new Map<string, string>();
  for (const name of readdirSync(directory).sort()) {
    const path = join(directory, name);
    if (LICENSE_NAME.test(name) && (statSync(path, { throwIfNoEntry: false })?.isFile() ?? false)) texts.set(name, path);
  }
  return texts;
}

/** The folder under licenses/npm/ a package's texts go to: `@scope/name` as `@scope__name`. */
export function npmLicenseFolder({ name, version }: Pick<BundledPackage, 'name' | 'version'>): string {
  return `${name.replace('/', '__')}-${version}`;
}

/**
 * Writes the license texts of `packages` under `licenses`/npm/ and their
 * list (name, version, license, repository) as `licenses`/npm-packages.json.
 * Returns the packages that had no license file, which the list still names.
 */
export function writeNpmLicenses(packages: readonly BundledPackage[], licenses: string): string[] {
  const missing: string[] = [];
  const inventory = packages.map((pkg) => {
    const texts = npmLicenseTexts(pkg.directory);
    if (texts.size === 0) missing.push(`${pkg.name} ${pkg.version}`);
    else {
      const destination = join(licenses, 'npm', npmLicenseFolder(pkg));
      mkdirSync(destination, { recursive: true });
      for (const [file, path] of texts) copyFileSync(path, join(destination, file));
    }
    return { name: pkg.name, version: pkg.version, license: pkg.license, repository: pkg.repository };
  });
  mkdirSync(licenses, { recursive: true });
  writeFileSync(join(licenses, 'npm-packages.json'), `${JSON.stringify(inventory, null, 2)}\n`);
  return missing;
}
