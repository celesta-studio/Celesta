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
//
// scripts/plugins/affected.mts shares the command line (readChangeRequest).
// CI runs this before `pnpm install`, so it imports only Node's own modules.
import { spawnSync } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { basename, dirname, resolve } from 'node:path';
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

/** Prints `message` as an error of `script`, a repository path, and exits with 1. */
export function fail(script: string, message: string): never {
  console.error(`${basename(script)}: ${message}`);
  process.exit(1);
}

/** What the command line of changes.mts or affected.mts asks for. */
export interface ChangeRequest {
  /**
   * The repository-relative paths changed between --base and --head, in
   * `git diff` order, or `null` without --base.
   */
  changed: string[] | null;
  /** The step output file to append to, or `null` without --github-output. */
  output: string | null;
}

/**
 * Reads the command line changes.mts and affected.mts share, and the changed
 * paths it names. Exits with 2 on a usage error, and with 1 when git or
 * $GITHUB_OUTPUT fails it.
 *
 * @param script The running script's repository path, for its messages.
 */
export function readChangeRequest(script: string): ChangeRequest {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
  const usage = `usage: node ${script} [--base <rev>] [--head <rev>] [--github-output]`;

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
    console.error(`${basename(script)}: ${error instanceof Error ? error.message : String(error)}`);
    console.error(usage);
    process.exit(2);
  }
  if (values.head !== undefined && values.base === undefined) {
    console.error(`${basename(script)}: --head needs --base`);
    console.error(usage);
    process.exit(2);
  }

  let output: string | null = null;
  if (values['github-output']) {
    output = process.env.GITHUB_OUTPUT || fail(script, 'GITHUB_OUTPUT is not set');
  }

  let changed: string[] | null = null;
  if (values.base !== undefined) {
    const args = ['-C', root, 'diff', '--name-only', '--no-renames', '-z', values.base, values.head ?? 'HEAD', '--'];
    const result = spawnSync('git', args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
    if (result.error) fail(script, `git diff failed: ${result.error.message}`);
    if (result.status !== 0) fail(script, `git diff failed: ${result.stderr.trim()}`);
    changed = result.stdout.split('\0').filter((path) => path !== '');
  }
  return { changed, output };
}

function main() {
  const { changed, output } = readChangeRequest('scripts/changes.mts');
  const because = notDocumentation(changed);
  console.log(JSON.stringify({ documentationOnly: because === null, because }));
  if (output !== null) appendFileSync(output, `docs-only=${because === null}\n`);
}

// Run as a script, not when the plugin scripts import from it.
if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
