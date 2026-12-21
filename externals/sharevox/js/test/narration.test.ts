// Tests for `prepareNarration()` against a mock SHAREVOX Engine, which
// answers `/audio_query` with the recorded らごぱすブラック query and
// `/synthesis` with a WAV of its recorded loudness:
// pnpm --dir externals/sharevox/js test

import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { onTestFinished, test } from 'vitest';

import { prepareNarration as prepareVoicevoxNarration } from '@celesta.studio/voicevox';

import { NarrationError, SHAREVOX_DEFAULT_URL, lipSyncFromSharevox, prepareNarration } from '../src/index.js';
import type { NarrationProsody, SharevoxNarrationLine, SharevoxVoice } from '../src/index.js';
import { recordedVoice, wavOf } from './fixtures/engine.js';

const black = recordedVoice('black');

interface EngineRequest {
  path: string;
  params: Record<string, string>;
  query: Record<string, unknown> | undefined;
}

async function mockEngine() {
  const requests: EngineRequest[] = [];
  const server = createServer(async (req, res) => {
    const url = new URL(req.url!, 'http://localhost');
    const chunks: Buffer[] = [];
    for await (const chunk of req) chunks.push(chunk);
    const body = Buffer.concat(chunks).toString('utf8');
    if (url.pathname === '/version') {
      res.setHeader('content-type', 'application/json');
      res.end('"0.2.1"');
      return;
    }
    requests.push({ path: url.pathname, params: Object.fromEntries(url.searchParams), query: body ? JSON.parse(body) : undefined });
    if (url.pathname === '/audio_query') {
      res.setHeader('content-type', 'application/json');
      res.end(JSON.stringify(black.query));
    } else if (url.pathname === '/accent_phrases') {
      res.setHeader('content-type', 'application/json');
      res.end(JSON.stringify(black.query.accent_phrases));
    } else if (url.pathname === '/synthesis') {
      res.setHeader('content-type', 'audio/wav');
      res.end(wavOf(black));
    } else {
      res.statusCode = 404;
      res.end();
    }
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', () => resolve()));
  return {
    // Listening on a TCP port, so the address is an AddressInfo, not a pipe name.
    baseUrl: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    requests,
    close: () =>
      new Promise<void>((resolve) => {
        server.closeAllConnections();
        server.close(() => resolve());
      }),
  };
}

function setup() {
  const dir = mkdtempSync(join(tmpdir(), 'celesta-sharevox-'));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  return join(dir, 'voices');
}

const line: SharevoxNarrationLine = { id: 'line', speaker: 'black', text: black.text };

test('the default engine is SHAREVOX on its default port', () => {
  assert.equal(SHAREVOX_DEFAULT_URL, 'http://127.0.0.1:50025');
});

test('synthesizes a line, with the lip sync timed from the WAV, and caches it', async () => {
  const engine = await mockEngine();
  onTestFinished(engine.close);
  const cacheDir = setup();
  const speakers = { black: { baseUrl: engine.baseUrl, styleId: 21, query: { speedScale: 1 } } };

  const [narrated] = await prepareNarration([line], { speakers, cacheDir });

  assert.deepEqual(engine.requests.map((request) => [request.path, request.params]), [
    ['/audio_query', { text: black.text, speaker: '21' }],
    ['/synthesis', { speaker: '21', enable_interrogative_upspeak: 'true' }],
  ]);
  assert.equal(narrated.narration!.cached, false);
  assert.equal(narrated.narration!.duration, black.frames / black.sampleRate);
  const entry = JSON.parse(readFileSync(narrated.narration!.metadata, 'utf8'));
  assert.equal(entry.input.engine, 'sharevox');
  assert.deepEqual(entry.engine, { baseUrl: engine.baseUrl, version: '0.2.1' });

  // The mouth is the WAV-timed one: closed while the voice has not started.
  const expected = lipSyncFromSharevox(black.query, wavOf(black));
  for (let seconds = 0; seconds < narrated.narration!.duration; seconds += 0.01) {
    assert.equal(narrated.lipSync!.mouthAtSeconds(seconds), expected.mouthAtSeconds(seconds), `at ${seconds}`);
  }

  // A cache hit reads the WAV again for the same mouth, without the engine.
  await engine.close();
  const [again] = await prepareNarration([line], { speakers, cacheDir });
  assert.equal(again.narration!.cached, true);
  for (let seconds = 0; seconds < narrated.narration!.duration; seconds += 0.01) {
    assert.equal(again.lipSync!.mouthAtSeconds(seconds), expected.mouthAtSeconds(seconds), `at ${seconds}`);
  }
});

test('kana and prosody reach SHAREVOX Engine', async () => {
  const engine = await mockEngine();
  onTestFinished(engine.close);
  const cacheDir = setup();
  const kana = black.query.kana as string;
  const first = black.query.accent_phrases[0].moras[0];

  // Pitch only: the lip sync times the moras from the WAV, which lengthened moras would not match.
  // Typed with this package's own export, as a SHAREVOX-only project would.
  const prosody: NarrationProsody[] = [{ match: first.text!, nth: 1, pitch: 0.1 }];
  await prepareNarration([{ ...line, kana, prosody }], {
    speakers: { black: { baseUrl: engine.baseUrl, styleId: 21 } },
    cacheDir,
  });

  assert.deepEqual(engine.requests.map((request) => [request.path, request.params]), [
    ['/audio_query', { text: kana.replace(/['/、_？]/g, ''), speaker: '21' }],
    ['/accent_phrases', { text: kana, speaker: '21', is_kana: 'true' }],
    ['/synthesis', { speaker: '21', enable_interrogative_upspeak: 'true' }],
  ]);
  const synthesized = engine.requests[2].query as typeof black.query;
  assert.ok(Math.abs(synthesized.accent_phrases[0].moras[0].pitch! - (first.pitch! + 0.1)) < 1e-9);
});

test('a SHAREVOX voice never reuses a VOICEVOX entry for the same style and text', async () => {
  const engine = await mockEngine();
  onTestFinished(engine.close);
  const cacheDir = setup();

  const [sharevox] = await prepareNarration([line], { speakers: { black: { baseUrl: engine.baseUrl, styleId: 21 } }, cacheDir });
  const [voicevox] = await prepareVoicevoxNarration([line], {
    speakers: { black: { baseUrl: engine.baseUrl, styleId: 21 } },
    cacheDir,
  });
  assert.notEqual(sharevox.narration!.key, voicevox.narration!.key);
  assert.equal(voicevox.narration!.cached, false);
  assert.equal(readdirSync(cacheDir).filter((name) => name.endsWith('.json')).length, 2);
});

test('settings SHAREVOX does not have fail before any request', async () => {
  const engine = await mockEngine();
  onTestFinished(engine.close);
  const cacheDir = setup();
  const cases: [string, SharevoxVoice, SharevoxNarrationLine, RegExp][] = [
    // @ts-expect-error SHAREVOX has no pauseLength
    ['pauseLength', { styleId: 21, query: { pauseLength: 0.5 } }, line, /has no `pauseLength`/],
    // @ts-expect-error SHAREVOX has no pauseLengthScale
    ['pauseLengthScale', { styleId: 21, query: { pauseLengthScale: 2 } }, line, /has no `pauseLengthScale`/],
    // @ts-expect-error SHAREVOX has no katakanaEnglish
    ['katakanaEnglish', { styleId: 21, katakanaEnglish: true }, line, /has no `katakanaEnglish`/],
    // @ts-expect-error SHAREVOX has no pauseLength
    ['a line pauseLength', { styleId: 21 }, { ...line, voice: { query: { pauseLength: 0.5 } } }, /has no `pauseLength`/],
  ];
  for (const [name, voice, scriptLine, message] of cases) {
    await assert.rejects(
      prepareNarration([scriptLine], { speakers: { black: { baseUrl: engine.baseUrl, ...voice } }, cacheDir }),
      (error: unknown) => {
        assert.ok(error instanceof NarrationError, name);
        assert.equal(error.stage, 'config', name);
        assert.match(error.message, message, name);
        return true;
      },
    );
  }
  assert.deepEqual(engine.requests, []);
});

test('an engine that cannot be reached is named SHAREVOX Engine', async () => {
  const engine = await mockEngine();
  const { baseUrl } = engine;
  await engine.close();
  await assert.rejects(
    prepareNarration([line], { speakers: { black: { baseUrl, styleId: 21 } }, cacheDir: setup() }),
    /could not reach the SHAREVOX Engine at http:\/\/127\.0\.0\.1:\d+/,
  );
});
