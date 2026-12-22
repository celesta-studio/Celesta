// Integration test of the build: spawns packages/cli/dist/cli.js (and the
// staged runtime), which load @celesta.studio/voicevox's dist/, so it needs
// `pnpm run build:runtime` first.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'vitest';

// What the CLI prints: the composition's metadata, then one scene per time sent.
interface Metadata {
  config: { durationInFrames: number };
}
interface Frame {
  scene: { layers: { id: string; content: { width: number } }[] };
}

// Each child normally takes 1-3 s, but staging copies thousands of files and
// once passed 30 s on a busy Windows runner. This only has to stop a hang.
const CHILD_TIMEOUT = 120_000;

// Runs Node.js to a successful exit and returns its stdout. A child stopped by
// the timeout has a null status and often no output, so a failure also gives
// the signal and the error.
function runNode(args: string[], input?: string): string {
  const { status, signal, error, stdout, stderr } = spawnSync(process.execPath, args, {
    input, encoding: 'utf8', timeout: CHILD_TIMEOUT,
  });
  assert.equal(status, 0, `node ${args.join(' ')}: status ${status}, signal ${signal}, error ${error}\n${stdout}${stderr}`);
  return stdout;
}

test.for([
  { name: 'source', packaged: false },
  { name: 'packaged', packaged: true },
// Room for all three children, so that a slow one fails with its own message.
])('$name CLI resolves VOICEVOX outside the workspace and shares the lip-sync clock', { timeout: 4 * CHILD_TIMEOUT }, ({ packaged }) => {
  const root = mkdtempSync(join(tmpdir(), 'celesta-voicevox-'));
  // Milliseconds per phase, printed so a slow CI run shows where its time went.
  const timings: Record<string, number> = {};
  let mark = performance.now();
  const lap = (phase: string) => {
    const now = performance.now();
    timings[phase] = Math.round(now - mark);
    mark = now;
  };
  try {
    let cli = fileURLToPath(new URL('../../../../packages/cli/dist/cli.js', import.meta.url));
    if (packaged) {
      const runtime = join(root, 'runtime');
      const stage = fileURLToPath(new URL('../../../../scripts/stage-react-runtime.mjs', import.meta.url));
      runNode([stage, runtime]);
      lap('stage');
      cli = join(runtime, 'dist/cli.js');
      const types = join(runtime, 'dist/project-types');
      assert.match(readFileSync(join(types, 'node_modules/@celesta.studio/voicevox/dist/index.d.ts'), 'utf8'), /VoicevoxAudioQuery/);
      assert.equal(JSON.parse(readFileSync(join(runtime, 'runtime-packages.json'), 'utf8'))['@celesta.studio/voicevox'],
        JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8')).version);
      const adapter = join(runtime, 'node_modules/@celesta.studio/voicevox');
      for (const name of ['src', 'test', 'tsconfig.json']) {
        assert.ok(!existsSync(join(adapter, name)), `Runtime must not ship ${name}`);
      }
      assert.ok(existsSync(join(adapter, 'dist/index.js')));
      assert.ok(existsSync(join(adapter, 'README.md')));
      writeFileSync(join(root, 'tsconfig.json'), JSON.stringify({
        extends: './runtime/dist/project-types/tsconfig.json',
        include: ['film.tsx'],
      }));
    }
    const entry = join(root, 'film.tsx');
    writeFileSync(entry, `
      import { Composition, Rect } from '@celesta.studio/react';
      import { useLipSync, type LipSyncTrack, type SpeechTiming } from '@celesta.studio/character';
      import { lipSyncFromVoicevox, timingFromVoicevox, type VoicevoxAudioQuery, type VoicevoxTiming } from '@celesta.studio/voicevox';
      const query: VoicevoxAudioQuery = {
        accent_phrases: [{ moras: [
          { vowel: 'a', vowel_length: 0.2 },
          { vowel: 'i', vowel_length: 0.2 },
        ] }],
      };
      const timing: VoicevoxTiming = timingFromVoicevox(query, { frameRate: null });
      const track: LipSyncTrack = lipSyncFromVoicevox(timing);
      // Every public call shape type-checks against the shipped declarations.
      const fromQuery: LipSyncTrack = lipSyncFromVoicevox(query, { frameRate: null });
      const fromEither = (input: VoicevoxAudioQuery | VoicevoxTiming): LipSyncTrack => lipSyncFromVoicevox(input);
      const shared: SpeechTiming = timing;
      void fromQuery;
      void fromEither;
      void shared;
      function Mouth() {
        const mouth = useLipSync(track);
        return <Rect id={mouth} width={mouth === 'a' ? 20 : 10} height={10} />;
      }
      export default function Film() {
        return <Composition width={64} height={64} fps={10} durationInFrames={4}><Mouth /></Composition>;
      }
    `);
    if (packaged) {
      const tsc = fileURLToPath(new URL('../../../../packages/cli/node_modules/typescript/bin/tsc', import.meta.url));
      runNode([tsc, '-p', join(root, 'tsconfig.json')]);
      lap('tsc');
    }
    const stdout = runNode([cli, entry], '{"time":{"value":0,"timescale":10}}\n{"time":{"value":3,"timescale":10}}\n');
    lap('cli');
    if (packaged) console.log(`packaged VOICEVOX phases (ms): ${JSON.stringify(timings)}`);
    const [metadata, first, second] = stdout.trim().split(/\r?\n/).map((line) => JSON.parse(line)) as [Metadata, Frame, Frame];
    assert.equal(metadata.config.durationInFrames, 4);
    assert.equal(first.scene.layers[0].id, 'a');
    assert.equal(first.scene.layers[0].content.width, 20);
    assert.equal(second.scene.layers[0].id, 'i');
    assert.equal(second.scene.layers[0].content.width, 10);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
