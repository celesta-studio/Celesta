// Whether a change touches documentation only, for CI to skip the builds and
// tests no documentation feeds (see isDocumentation). The website counts as
// documentation: nothing depends on it, and CI checks it with its own tests
// alone, which the Test job still runs on Linux. Without --base the change is
// not documentation only, as on pushes to main.
//
//   node scripts/changes.mts [--base <rev>] [--head <rev>] [--github-output]
//
// The changed paths are `git diff --name-only --no-renames <base> <head>`
// (<head> is HEAD by default; a moved file's old path counts too). It prints
// one JSON line, {"documentationOnly": ..., "because": ...}, `because` naming
// the first changed path that is not documentation, or null. --github-output
// also appends the step output docs-only (true or false) to $GITHUB_OUTPUT.
// Locally, after committing:
//
//   node scripts/changes.mts --base "$(git merge-base origin/main HEAD)"
import { spawnSync } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

/** Whether the folder `folder` holds the path `path`. */
function under(folder: string, path: string): boolean {
  return path.startsWith(`${folder}/`);
}

/**
 * Folders whose Markdown a build or test reads: celesta-mcp embeds
 * skills/celesta (crates/mcp/build.rs) and its own instructions.md, and its
 * tests check them; the CLI copies templates/ into new projects. A plugin's
 * license files (packaging/FFMPEG-SOURCE.md) need only exist, which the
 * plugin job checks for every plugin on every run.
 */
const READ_MARKDOWN = ['skills', 'templates', 'crates/mcp'];

/**
 * Whether the repository path `path` is documentation: anything under docs/
 * or packages/website/, or Markdown outside the folders in READ_MARKDOWN.
 */
export function isDocumentation(path: string): boolean {
  if (under('docs', path) || under('packages/website', path)) return true;
  if (!path.endsWith('.md')) return false;
  return !READ_MARKDOWN.some((folder) => under(folder, path));
}

/**
 * The first of `changed` that is not documentation, or `null` when every
 * path is. No changes, or `null` (no base revision), is not documentation
 * only, so CI runs everything.
 *
 * @param changed Repository-relative paths, in `git diff` order.
 */
export function notDocumentation(changed: string[] | null): string | null {
  if (changed === null) return 'no base revision';
  if (changed.length === 0) return 'no changes';
  return changed.find((path) => !isDocumentation(path)) ?? null;
}

function main() {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
  const usage = 'usage: node scripts/changes.mts [--base <rev>] [--head <rev>] [--github-output]';

  let values: { base?: string; head?: string; 'github-output'?: boolean };
  try {
    ({ values } = parseArgs({
      strict: true,
      allowPositionals: false,
      options: {
        base: { type: 'string' },
        head: { type: 'string' },
        'github-output': { type: 'boolean', default: false },
      },
    }));
  } catch (error) {
    console.error(`changes.mts: ${error instanceof Error ? error.message : String(error)}`);
    console.error(usage);
    process.exit(2);
  }
  if (values.head !== undefined && values.base === undefined) {
    console.error('changes.mts: --head needs --base');
    console.error(usage);
    process.exit(2);
  }

  const fail = (message: string): never => {
    console.error(`changes.mts: ${message}`);
    process.exit(1);
  };

  const output = process.env.GITHUB_OUTPUT;
  if (values['github-output'] && !output) fail('GITHUB_OUTPUT is not set');

  let changed: string[] | null = null;
  if (values.base !== undefined) {
    const args = ['-C', root, 'diff', '--name-only', '--no-renames', '-z', values.base, values.head ?? 'HEAD', '--'];
    const result = spawnSync('git', args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
    if (result.error) fail(`git diff failed: ${result.error.message}`);
    if (result.status !== 0) fail(`git diff failed: ${result.stderr.trim()}`);
    changed = result.stdout.split('\0').filter((path) => path !== '');
  }

  const because = notDocumentation(changed);
  console.log(JSON.stringify({ documentationOnly: because === null, because }));
  if (values['github-output'] && output) appendFileSync(output, `docs-only=${because === null}\n`);
}

// Run as a script, not when the plugin scripts import isDocumentation.
if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
