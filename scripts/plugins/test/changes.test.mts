import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { isDocumentation, notDocumentation } from '../../changes.mts';

// changes.mts in the real checkout. Only HEAD is compared, which a depth-1
// checkout (the root Test job's) has.
const script = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', 'changes.mts');
const root = resolve(dirname(script), '..');

describe('isDocumentation', () => {
  it('takes anything under docs/ and the website', () => {
    expect(isDocumentation('docs/handoff/2026-12-07-ci.md')).toBe(true);
    expect(isDocumentation('docs/performance/chart.png')).toBe(true);
    expect(isDocumentation('packages/website/content/en/docs/01-(getting-started)/06-remotion-migration.md')).toBe(true);
    expect(isDocumentation('packages/website/content/ja/docs/01-(getting-started)/06-remotion-migration.meta.ts')).toBe(true);
    expect(isDocumentation('packages/website/examples/remotion-migration.tsx')).toBe(true);
    expect(isDocumentation('packages/website/tests/content.test.ts')).toBe(true);
  });

  it('takes Markdown elsewhere', () => {
    expect(isDocumentation('README.md')).toBe(true);
    expect(isDocumentation('HANDOFF.md')).toBe(true);
    expect(isDocumentation('plugins/code/js/README.md')).toBe(true);
    expect(isDocumentation('plugins/vrm/README.md')).toBe(true);
    expect(isDocumentation('crates/registry-format/README.md')).toBe(true);
    expect(isDocumentation('packaging/FFMPEG-SOURCE.md')).toBe(true);
    expect(isDocumentation('.agents/skills/rust-review/SKILL.md')).toBe(true);
  });

  it('refuses Markdown that a build or test reads', () => {
    expect(isDocumentation('skills/celesta/SKILL.md')).toBe(false);
    expect(isDocumentation('skills/celesta/references/export.md')).toBe(false);
    expect(isDocumentation('crates/mcp/src/instructions.md')).toBe(false);
    expect(isDocumentation('templates/dialogue/README.md')).toBe(false);
  });

  it('refuses everything else, and names merely starting like a folder', () => {
    expect(isDocumentation('packages/web/src/index.ts')).toBe(false);
    expect(isDocumentation('packages/website-extra/a.ts')).toBe(false);
    expect(isDocumentation('pnpm-lock.yaml')).toBe(false);
    expect(isDocumentation('docs')).toBe(false);
    expect(isDocumentation('docs-tool/a.ts')).toBe(false);
    expect(isDocumentation('README.mdx')).toBe(false);
    expect(isDocumentation('skills-extra/a.md')).toBe(true);
    expect(isDocumentation('crates/mcp-extra/README.md')).toBe(true);
  });
});

describe('notDocumentation', () => {
  it('gives null when every path is documentation', () => {
    expect(notDocumentation(['docs/a.md', 'README.md'])).toBeNull();
  });

  it('gives the first path that is not', () => {
    expect(notDocumentation(['docs/a.md', 'crates/x/src/lib.rs', 'Cargo.toml'])).toBe('crates/x/src/lib.rs');
  });

  it('is not documentation only without changes or a base revision', () => {
    expect(notDocumentation([])).toBe('no changes');
    expect(notDocumentation(null)).toBe('no base revision');
  });
});

describe('changes.mts', () => {
  let folder: string;

  beforeEach(() => {
    folder = mkdtempSync(join(tmpdir(), 'celesta-changes-'));
  });

  afterEach(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  function changes(args: string[], extra: Record<string, string> = {}) {
    const env: NodeJS.ProcessEnv = { ...process.env, ...extra };
    if (!('GITHUB_OUTPUT' in extra)) delete env.GITHUB_OUTPUT;
    return spawnSync(process.execPath, [script, ...args], { cwd: root, encoding: 'utf8', env });
  }

  it('is not documentation only without --base', () => {
    const result = changes([]);
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toBe('{"documentationOnly":false,"because":"no base revision"}\n');
  });

  it('appends docs-only to $GITHUB_OUTPUT, with \\n line ends', () => {
    const output = join(folder, 'github-output');
    writeFileSync(output, '');
    const result = changes(['--base', 'HEAD', '--github-output'], { GITHUB_OUTPUT: output });
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toBe('{"documentationOnly":false,"because":"no changes"}\n');
    expect(readFileSync(output, 'utf8')).toBe('docs-only=false\n');
  });

  it('refuses --head without --base, with a usage error', () => {
    const result = changes(['--head', 'HEAD']);
    expect(result.status).toBe(2);
    expect(result.stderr).toContain('changes.mts: --head needs --base');
  });

  it('fails on a revision git does not know', () => {
    const result = changes(['--base', 'no-such-revision']);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('changes.mts: git diff failed');
  });

  it('fails on --github-output without $GITHUB_OUTPUT', () => {
    const result = changes(['--github-output']);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('changes.mts: GITHUB_OUTPUT is not set');
  });
});
