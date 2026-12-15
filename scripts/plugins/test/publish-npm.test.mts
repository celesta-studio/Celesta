// publish-npm.mts against a stand-in `npm` (which reads the registry and
// packs) and `pnpm` (which publishes) on PATH that record how they were
// called. The packages are the repository's, as
// `pnpm $(node scripts/plugins/npm-packages.mts --filters) run build`
// (repository root) built them. The stand-ins are shell scripts, so these
// run outside Windows only.
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { distTag } from '../npm.mts';
import { npmPackages } from '../version.mts';

const script = resolve(dirname(fileURLToPath(import.meta.url)), '..', 'publish-npm.mts');
const repository = resolve(dirname(script), '..', '..');
const npmFolders = npmPackages(repository);
const manifests: { name: string; version: string }[] = npmFolders.map((folder) =>
  JSON.parse(readFileSync(join(repository, folder, 'package.json'), 'utf8')),
);
const specs = manifests.map(({ name, version }) => `${name}@${version}`);
// The dist-tag a package goes to when the registry's `latest` is the stub's
// 0.0.0: `latest`, or `next` while Celesta is at a pre-release.
const tag = distTag(manifests[0]!.version, '0.0.0');

let bin: string;
let calls: string;

function stand(name: string, lines: string[]) {
  writeFileSync(join(bin, name), ['#!/bin/sh', `printf '%s\\n' "${name} $*" >> ${JSON.stringify(calls)}`, ...lines, ''].join('\n'));
  chmodSync(join(bin, name), 0o755);
}

/**
 * Stand-ins: npm's `view` has each package's `0.0.0` placeholder as its
 * `latest`, but not those in `unregistered`, and has the versions in
 * `published` (`<name>@<version>`); any other is a 404. Each package in
 * `moved` reads `0.0.0` as its `latest` the first time and `99.0.0` after,
 * as if another release published it in between. npm's `pack` runs
 * the real npm, so the file list is what it would publish. pnpm's
 * `--version` prints `pnpmVersion`, and `publish` keeps the staged
 * package.json in `manifests/<folder name>.json` and exits with `publish`.
 */
function tools({
  pnpmVersion = '12.24.0',
  published = [],
  unregistered = [],
  moved = [],
  publish = 0,
}: { pnpmVersion?: string; published?: string[]; unregistered?: string[]; moved?: string[]; publish?: number } = {}) {
  const realNpm = spawnSync('sh', ['-c', 'command -v npm'], { encoding: 'utf8' }).stdout.trim();
  const notFound = "echo 'npm error code E404' >&2; exit 1 ;;";
  stand('npm', [
    'case "$1" in',
    '  view)',
    '    case "$2 $3" in',
    ...published.map((spec) => `      ${JSON.stringify(`${spec} version`)}) echo ${spec.slice(spec.lastIndexOf('@') + 1)} ;;`),
    ...unregistered.map((name) => `      ${JSON.stringify(`${name} dist-tags.latest`)}) ${notFound}`),
    ...moved.map((name, index) => {
      const seen = JSON.stringify(join(bin, `moved-${index}`));
      return `      ${JSON.stringify(`${name} dist-tags.latest`)}) if [ -e ${seen} ]; then echo 99.0.0; else : > ${seen}; echo 0.0.0; fi ;;`;
    }),
    "      *' dist-tags.latest') echo 0.0.0 ;;",
    `      *) ${notFound}`,
    '    esac ;;',
    `  pack) exec ${JSON.stringify(realNpm)} "$@" ;;`,
    'esac',
  ]);
  const kept = JSON.stringify(join(bin, 'manifests'));
  stand('pnpm', [
    'case "$1" in',
    `  --version) echo ${pnpmVersion} ;;`,
    `  publish) mkdir -p ${kept}; cp "$2/package.json" ${kept}/"$(basename "$2")".json; exit ${publish} ;;`,
    'esac',
  ]);
}

/** The package.json pnpm was given for the package staged in the folder named `name`. */
const stagedManifest = (name: string) => JSON.parse(readFileSync(join(bin, 'manifests', `${name}.json`), 'utf8'));

function run(args: string[] = []) {
  return spawnSync(process.execPath, [script, ...args], {
    encoding: 'utf8',
    env: { ...process.env, PATH: `${bin}${delimiter}${process.env.PATH}` },
  });
}

const published = () =>
  readFileSync(calls, 'utf8')
    .split('\n')
    .filter((line) => line.startsWith('pnpm publish '));

beforeEach(() => {
  bin = mkdtempSync(join(tmpdir(), 'celesta-fake-npm-'));
  calls = join(bin, 'calls');
  writeFileSync(calls, '');
});

afterEach(() => {
  rmSync(bin, { recursive: true, force: true });
});

describe.skipIf(process.platform === 'win32')('publish-npm.mts', () => {
  it('dry-runs the publish with pnpm to latest without provenance, each package after those it depends on', () => {
    tools();
    const result = run(['--dry-run']);
    expect(result.status, result.stderr).toBe(0);
    const calls = published();
    expect(calls).toHaveLength(npmFolders.length);
    // stagePackage names a staged package's folder after the package.
    calls.forEach((call, index) => {
      const name = manifests[index]!.name.replaceAll('.', '\\.');
      expect(call).toMatch(new RegExp(`^pnpm publish \\S+/${name} --tag ${tag} --access public --no-git-checks --ignore-scripts --dry-run$`));
    });
  }, 120_000);

  it('publishes with provenance, which fails rather than leaving it out', () => {
    tools();
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(published()[0]).toMatch(new RegExp(` --tag ${tag} --access public --no-git-checks --ignore-scripts --provenance$`));
  }, 120_000);

  it('skips a version the registry already has', () => {
    tools({ published: specs });
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain(`${specs.find((spec) => spec.startsWith('@celesta.studio/plugin-kit@'))}: already published`);
    expect(published()).toEqual([]);
  }, 60_000);

  it('on a rerun after a partial publish, gives the packages left the version the registry has', () => {
    const math = specs.find((spec) => spec.startsWith('@celesta.studio/math@'))!;
    const version = math.slice(math.lastIndexOf('@') + 1);
    tools({ published: [math] });
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain(`${math}: already published`);
    const calls = published();
    expect(calls).toHaveLength(npmFolders.length - 1);
    expect(calls.some((call) => / \S+\/@celesta\.studio\/math /.test(call))).toBe(false);
    expect(stagedManifest('layout').dependencies['@celesta.studio/math']).toBe(version);
  }, 120_000);

  // A pre-release goes to `next` whatever `latest` is, so this only shows
  // anything while Celesta is at a release.
  it.skipIf(tag === 'next')('chooses the dist-tag from latest as it is when the package is published, not when it was checked', () => {
    const name = '@celesta.studio/layout';
    const version = manifests.find((manifest) => manifest.name === name)!.version;
    const [major, minor] = version.split('.');
    tools({ moved: [name] });
    const result = run(['--dry-run']);
    expect(result.status, result.stderr).toBe(0);
    const calls = published();
    expect(calls.find((call) => call.includes(`/${name} `))).toContain(` --tag release-${major}.${minor} `);
    expect(calls.find((call) => call.includes('/@celesta.studio/math '))).toContain(' --tag latest ');
  }, 120_000);

  it('refuses, before publishing any, a package the registry has no placeholder of, even for a dry run', () => {
    tools({ unregistered: ['@celesta.studio/shapes', '@celesta-plugin/score'] });
    const result = run(['--dry-run']);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('the registry does not have @celesta.studio/shapes, @celesta-plugin/score');
    expect(result.stderr).toContain('0.0.0 placeholder');
    expect(published()).toEqual([]);
  }, 60_000);

  it('refuses a pnpm too old for trusted publishing, even for a dry run', () => {
    tools({ pnpmVersion: '10.20.0' });
    const result = run(['--dry-run']);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('pnpm 10.20.0 cannot publish through trusted publishing; it needs 12.12.1 or later');
  });

  it('says what to check when the publish fails', () => {
    tools({ publish: 1 });
    const result = run();
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/pnpm publish @celesta\.studio\/math@\S+ failed.*trusted publisher.*package\.yml.*--loglevel=debug.*docs\/handoff\/2026-12-09-plugin-kit-npm\.md/s);
  }, 60_000);
});
