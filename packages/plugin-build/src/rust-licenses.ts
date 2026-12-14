// The license texts of the crates a plugin's program is built from, which a
// plugin built with the npm package ships under licenses/rust/<name>-<version>/,
// with their list in licenses/rust-packages.json, as Celesta's own packages
// do for the crates they ship (scripts/package-macos.py's collect_licenses).
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

/** The parts of `cargo metadata --format-version 1` (with dependencies) read here. */
export interface CargoGraph {
  packages: {
    id: string;
    name: string;
    version: string;
    manifest_path: string;
    license?: string | null;
    license_file?: string | null;
    repository?: string | null;
  }[];
  resolve: { nodes: { id: string; deps: { pkg: string; dep_kinds: { kind: string | null }[] }[] }[] };
  workspace_members: string[];
}

/**
 * `cargo metadata` with dependencies for `manifest`, resolved for the Rust
 * target `triple` with the Cargo feature flags `features` (those the program
 * was built with), run with `$CARGO` (or `cargo`) in `cwd`. Cargo reads
 * every dependency's manifest, so run it after the build has fetched them.
 */
export function cargoGraph(manifest: string, triple: string, { cwd, features = [] }: { cwd?: string; features?: readonly string[] } = {}): CargoGraph {
  const cargo = process.env.CARGO ?? 'cargo';
  const args = ['metadata', '--format-version', '1', '--locked', '--filter-platform', triple, '--manifest-path', manifest, ...features];
  const result = spawnSync(cargo, args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 256 * 1024 * 1024 });
  if (result.error) throw new Error(`${cargo} metadata failed: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`${cargo} metadata failed for ${manifest}`);
  return JSON.parse(result.stdout) as CargoGraph;
}

/**
 * The packages the program of the workspace member `cargoPackage` is built
 * from: what its normal and build dependencies reach, sorted by package id,
 * without the package itself, whose licenses are plugin.json's `licenses`.
 * A dependency it has only for its tests is not shipped.
 */
export function shippedPackages(graph: CargoGraph, cargoPackage: string): CargoGraph['packages'] {
  const root = graph.packages.find(({ id, name }) => name === cargoPackage && graph.workspace_members.includes(id));
  if (root === undefined) throw new Error(`cargo metadata has no workspace member ${cargoPackage}`);
  const nodes = new Map(graph.resolve.nodes.map((node) => [node.id, node]));
  const reached = new Set<string>();
  const pending = [root.id];
  while (pending.length > 0) {
    const id = pending.pop()!;
    if (reached.has(id)) continue;
    reached.add(id);
    for (const dependency of nodes.get(id)?.deps ?? []) {
      if (dependency.dep_kinds.some(({ kind }) => kind !== 'dev')) pending.push(dependency.pkg);
    }
  }
  reached.delete(root.id);
  return graph.packages.filter(({ id }) => reached.has(id)).sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
}

const LICENSE_NAME = /^(LICENSE|COPYING|NOTICE)/i;

/**
 * A crate's license and notice files, by the name they are copied under:
 * those in its folder, the file its manifest names (`license_file`), and
 * those one folder down (code it vendors), prefixed with that folder's name.
 * Links are followed: a crate may link a license file from its workspace.
 */
export function licenseTexts(directory: string, licenseFile?: string | null): Map<string, string> {
  const isFile = (path: string) => statSync(path, { throwIfNoEntry: false })?.isFile() ?? false;
  const isDirectory = (path: string) => statSync(path, { throwIfNoEntry: false })?.isDirectory() ?? false;
  const texts = new Map<string, string>();
  const names = readdirSync(directory).sort();
  for (const name of names) {
    if (LICENSE_NAME.test(name) && isFile(join(directory, name))) texts.set(name, join(directory, name));
  }
  if (licenseFile) {
    const path = join(directory, licenseFile);
    if (isFile(path)) texts.set(path.split(/[\\/]/).pop()!, path);
  }
  for (const folder of names) {
    if (!isDirectory(join(directory, folder))) continue;
    for (const name of readdirSync(join(directory, folder)).sort()) {
      if (!name.endsWith('.rs') && LICENSE_NAME.test(name) && isFile(join(directory, folder, name))) {
        texts.set(`${folder}-${name}`, join(directory, folder, name));
      }
    }
  }
  return texts;
}

/**
 * Writes the license texts of `packages` under `licenses`/rust/ and their
 * list (name, version, license, repository) as `licenses`/rust-packages.json.
 * Returns the packages that had no license file, which the list still names.
 */
export function writeRustLicenses(packages: CargoGraph['packages'], licenses: string): string[] {
  const missing: string[] = [];
  const inventory = packages.map(({ name, version, license, repository, manifest_path, license_file }) => {
    const texts = licenseTexts(dirname(manifest_path), license_file);
    if (texts.size === 0) missing.push(`${name} ${version}`);
    else {
      const destination = join(licenses, 'rust', `${name}-${version}`);
      mkdirSync(destination, { recursive: true });
      for (const [file, path] of texts) copyFileSync(path, join(destination, file));
    }
    return { name, version, license: license ?? null, repository: repository ?? null };
  });
  mkdirSync(licenses, { recursive: true });
  writeFileSync(join(licenses, 'rust-packages.json'), `${JSON.stringify(inventory, null, 2)}\n`);
  return missing;
}
