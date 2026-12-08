// What publish-npm.mts needs to publish the packages in NPM_PACKAGES
// (version.mts): the checks a package must pass, the dist-tag a version
// goes to, whether the registry already has it, and the folder npm publishes,
// which adds the repository's license files to the package's own.
import { execFile, spawnSync } from 'node:child_process';
import { copyFileSync, cpSync } from 'node:fs';
import { basename, join } from 'node:path';
import { promisify } from 'node:util';

const REPOSITORY = 'celesta-studio/Celesta';

/** The license files at the repository root that every package carries. */
export const LICENSE_FILES = ['LICENSE-MIT', 'LICENSE-APACHE'];

/** The dist-tag a version goes to: `next` for a pre-release, so `latest` stays a release. */
export function distTag(version: string): 'latest' | 'next' {
  return version.includes('-') ? 'next' : 'latest';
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
 * repository naming this repository and the folder, which npm's provenance
 * checks the workflow against.
 */
export function checkPublishable(manifest: Manifest, folder: string, celestaVersion: string): void {
  const path = `${folder}/package.json`;
  if (manifest.private === true) throw new Error(`${path}: it is private`);
  if (typeof manifest.name !== 'string' || !manifest.name.startsWith('@celesta.studio/')) {
    throw new Error(`${path}: name must be in the @celesta.studio scope`);
  }
  if (manifest.version !== celestaVersion) {
    throw new Error(`${path}: version ${String(manifest.version)} is not Celesta's ${celestaVersion}; run node scripts/plugins/bump-version.mts`);
  }
  if (typeof manifest.license !== 'string' || manifest.license === '') throw new Error(`${path}: it has no license`);
  if (!Array.isArray(manifest.files) || manifest.files.length === 0) {
    throw new Error(`${path}: it has no files list, so npm would publish everything in the folder`);
  }
  const repository = manifest.repository as { url?: unknown; directory?: unknown } | undefined;
  const url = typeof repository?.url === 'string' ? repository.url : '';
  if (!url.replace(/\.git$/, '').endsWith(`github.com/${REPOSITORY}`) || repository?.directory !== folder) {
    throw new Error(`${path}: repository must be ${REPOSITORY} with directory ${folder}`);
  }
}

/** Reads `name@version`'s version from the registry: `npm view`'s output. */
export type View = (spec: string) => Promise<string>;

const runView: View = async (spec) => {
  const { stdout } = await promisify(execFile)('npm', ['view', spec, 'version'], { encoding: 'utf8' });
  return stdout;
};

/**
 * Whether the registry already has `name` at `version`, so a rerun of the
 * release publishes only what an earlier one left. A package or version the
 * registry does not have is false; any other failure is thrown, so a network
 * error never reads as "not published".
 */
export async function isPublished(name: string, version: string, view: View = runView): Promise<boolean> {
  try {
    return (await view(`${name}@${version}`)).trim() === version;
  } catch (error) {
    const stderr = String((error as { stderr?: unknown }).stderr ?? '');
    if (/\bE404\b/.test(stderr)) return false;
    throw error;
  }
}

/** Whether npm `version` can publish through trusted publishing (11.5.1 or later). */
export function npmSupportsTrustedPublishing(version: string): boolean {
  const [major = 0, minor = 0, patch = 0] = version.trim().split(/[.-]/).map(Number);
  return major > 11 || (major === 11 && (minor > 5 || (minor === 5 && patch >= 1)));
}

/**
 * Copies the package in `folder` (relative to `root`), without its
 * node_modules, into a folder of its own under `into`, with the repository's
 * license files beside its package.json, and returns that folder, which npm
 * publishes. The package's own files list then decides what goes in.
 */
export function stagePackage(root: string, folder: string, into: string): string {
  const source = join(root, folder);
  const stage = join(into, basename(folder));
  cpSync(source, stage, {
    recursive: true,
    filter: (path) => !path.slice(source.length).split(/[\\/]/).some((part) => part === 'node_modules' || part === '.turbo'),
  });
  for (const file of LICENSE_FILES) copyFileSync(join(root, file), join(stage, file));
  return stage;
}

/** The files `npm pack` would put in the package staged at `stage`, sorted. */
export function packedFiles(stage: string): string[] {
  const packed = spawnSync('npm', ['pack', '--dry-run', '--json'], { cwd: stage, encoding: 'utf8', shell: process.platform === 'win32' });
  if (packed.status !== 0) throw new Error(`npm pack failed in ${stage}: ${packed.stderr}`);
  const [result] = JSON.parse(packed.stdout) as { files: { path: string }[] }[];
  return (result?.files ?? []).map((file) => file.path).sort();
}
