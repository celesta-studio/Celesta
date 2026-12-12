// Tests for `prepareNarration()` against a mock COEIROINK v2 engine, which
// answers with the recorded prosody and mora durations
// (test/fixtures/coeiroink-engine.json) and silent WAVs of the recorded
// lengths, and processes as the engine does when nothing is trimmed: the
// predicted WAV between `prePhonemeLength` and `postPhonemeLength` of silence.
// pnpm --dir externals/coeiroink/js test

import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { onTestFinished, test } from 'vitest';

import { COEIROINK_DEFAULT_URL, NarrationError, prepareNarration, timingFromCoeiroink } from '../src/index.js';
import type { CoeiroinkNarrationLine, CoeiroinkVoice } from '../src/index.js';
import { recordedCase, recording, silentWav } from './fixtures/engine.js';

interface EngineRequest {
  path: string;
  body: Record<string, unknown>;
}

/** Changes the mock's answer to one request. */
interface Answer {
  status?: number;
  body?: string | Buffer;
}

async function mockEngine(behave: (request: EngineRequest) => Answer | undefined = () => undefined) {
  const requests: EngineRequest[] = [];
  const server = createServer(async (req, res) => {
    const url = new URL(req.url!, 'http://localhost');
    const chunks: Buffer[] = [];
    for await (const chunk of req) chunks.push(chunk);
    const text = Buffer.concat(chunks).toString('utf8');
    if (url.pathname === '/v1/engine_info') {
      res.setHeader('content-type', 'application/json');
      res.end(JSON.stringify({ device: 'cpu', version: recording.engine }));
      return;
    }
    const request: EngineRequest = { path: url.pathname, body: text ? JSON.parse(text) : {} };
    requests.push(request);
    const custom = behave(request) ?? {};
    res.statusCode = custom.status ?? 200;
    if (custom.body !== undefined) {
      res.end(custom.body);
      return;
    }
    const recorded = recording.cases.find((candidate) => candidate.text === request.body.text) ?? recordedCase('plain');
    if (url.pathname === '/v1/estimate_prosody') {
      res.setHeader('content-type', 'application/json');
      res.end(JSON.stringify({ plain: [], detail: recorded.prosodyDetail }));
    } else if (url.pathname === '/v1/predict_with_duration') {
      res.setHeader('content-type', 'application/json');
      const wav = silentWav(recorded.predicted.frames, recorded.predicted.sampleRate);
      res.end(JSON.stringify({ wavBase64: wav.toString('base64'), moraDurations: recorded.moraDurations }));
    } else if (url.pathname === '/v1/process') {
      const body = request.body as { prePhonemeLength: number; postPhonemeLength: number; outputSamplingRate: number; wavBase64: string };
      const predicted = Buffer.from(body.wavBase64, 'base64');
      const seconds =
        body.prePhonemeLength + (predicted.length - 44) / 2 / predicted.readUInt32LE(24) + body.postPhonemeLength;
      res.setHeader('content-type', 'audio/wav');
      res.end(silentWav(Math.round(seconds * body.outputSamplingRate), body.outputSamplingRate));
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
  const dir = mkdtempSync(join(tmpdir(), 'celesta-coeiroink-'));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  return join(dir, 'voices');
}

const pause = recordedCase('pause');
const voice = (baseUrl: string, extra: Partial<CoeiroinkVoice> = {}): CoeiroinkVoice => ({
  baseUrl,
  speakerUuid: recording.speakerUuid,
  styleId: recording.styleId,
  ...extra,
});

test('the default engine is COEIROINK v2 on its default port', () => {
  assert.equal(COEIROINK_DEFAULT_URL, 'http://127.0.0.1:50032');
});

test('synthesizes a line through prosody, prediction and processing, and caches it', async () => {
  const engine = await mockEngine();
  onTestFinished(engine.close);
  const cacheDir = setup();
  const options = { speakers: { tsukuyomi: voice(engine.baseUrl) }, cacheDir };
  const line: CoeiroinkNarrationLine = { id: 'hello', speaker: 'tsukuyomi', text: pause.text, expression: 'happy' };

  const [narrated] = await prepareNarration([line], options);
  assert.deepEqual(
    engine.requests.map((request) => request.path),
    ['/v1/estimate_prosody', '/v1/predict_with_duration', '/v1/process'],
  );
  const [prosody, predict, processRequest] = engine.requests;
  assert.deepEqual(prosody.body, { text: pause.text });
  assert.deepEqual(predict.body, {
    speakerUuid: recording.speakerUuid,
    styleId: recording.styleId,
    text: pause.text,
    prosodyDetail: pause.prosodyDetail,
    speedScale: 1,
  });
  // Nothing trimmed, no pause length, the voice's own rate.
  assert.deepEqual(
    { ...processRequest.body, wavBase64: undefined, moraDurations: undefined },
    {
      volumeScale: 1,
      pitchScale: 0,
      intonationScale: 1,
      prePhonemeLength: 0,
      postPhonemeLength: 0,
      outputSamplingRate: 44100,
      startTrimBuffer: 3600,
      endTrimBuffer: 3600,
      pauseStartTrimBuffer: 3600,
      pauseEndTrimBuffer: 3600,
      wavBase64: undefined,
      moraDurations: undefined,
    },
  );
  // The predicted WAV, passed back as it came.
  assert.equal(
    Buffer.from(processRequest.body.wavBase64 as string, 'base64').length,
    silentWav(pause.predicted.frames, 44100).length,
  );
  assert.deepEqual(processRequest.body.moraDurations, pause.moraDurations);

  assert.equal(narrated.expression, 'happy');
  const asset = narrated.narration!;
  assert.equal(narrated.audio, asset.audio);
  assert.equal(asset.cached, false);
  assert.equal(asset.spokenText, pause.text);
  assert.equal(asset.duration, pause.predicted.frames / 44100);
  assert.deepEqual(asset.synthesis.moraDurations, pause.moraDurations);
  assert.equal(asset.synthesis.sampleRate, 44100);
  const timing = timingFromCoeiroink(asset.synthesis);
  assert.equal(narrated.lipSync!.durationInSeconds, timing.durationInSeconds);
  assert.equal(narrated.lipSync!.mouthAtSeconds((timing.moras[0].vowel.start + timing.moras[0].vowel.end) / 2), 'o');

  const entry = JSON.parse(readFileSync(asset.metadata, 'utf8'));
  assert.equal(entry.engine.version, recording.engine);
  assert.equal(entry.input.engine, 'coeiroink');
  assert.equal(entry.input.speakerUuid, recording.speakerUuid);
  assert.deepEqual(entry.synthesis, asset.synthesis);

  // Reopening reads the entry without the engine.
  await engine.close();
  const [again] = await prepareNarration([line], options);
  assert.equal(again.narration!.cached, true);
  assert.equal(again.narration!.key, asset.key);
  assert.deepEqual(again.narration!.synthesis, asset.synthesis);
  assert.equal(again.lipSync!.mouthAtSeconds(1), narrated.lipSync!.mouthAtSeconds(1));
});

test('speedScale goes to the prediction, the rest to processing, and the timing includes the silence', async () => {
  const engine = await mockEngine();
  onTestFinished(engine.close);
  const cacheDir = setup();
  const [narrated] = await prepareNarration(
    [{ id: 'line', speaker: 'tsukuyomi', text: pause.text, voice: { settings: { volumeScale: 1.2 } } }],
    {
      speakers: {
        tsukuyomi: voice(engine.baseUrl, {
          settings: {
            speedScale: 1.5,
            pitchScale: 0.1,
            prePhonemeLength: 0.3,
            postPhonemeLength: 0.2,
            outputSamplingRate: 24000,
            processingAlgorithm: 'world',
          },
        }),
      },
      cacheDir,
    },
  );
  const predict = engine.requests.find((request) => request.path === '/v1/predict_with_duration')!;
  const processRequest = engine.requests.find((request) => request.path === '/v1/process')!;
  assert.equal(predict.body.speedScale, 1.5);
  assert.equal(processRequest.body.speedScale, undefined);
  assert.deepEqual(
    [
      processRequest.body.pitchScale,
      processRequest.body.volumeScale,
      processRequest.body.prePhonemeLength,
      processRequest.body.postPhonemeLength,
      processRequest.body.outputSamplingRate,
      processRequest.body.processingAlgorithm,
    ],
    [0.1, 1.2, 0.3, 0.2, 24000, 'world'],
  );
  const { synthesis } = narrated.narration!;
  assert.equal(synthesis.prePhonemeLength, 0.3);
  assert.equal(synthesis.postPhonemeLength, 0.2);
  const timing = timingFromCoeiroink(synthesis);
  assert.ok(Math.abs(timing.durationInSeconds - narrated.narration!.duration) < 1 / 24000);
  assert.ok(timing.speech.start > 0.3);
});

test('the cache key covers the speaker, the style, the settings and the revisions, not the subtitle', async () => {
  const engine = await mockEngine();
  onTestFinished(engine.close);
  const cacheDir = setup();
  const speakers = {
    a: voice(engine.baseUrl),
    b: voice(engine.baseUrl, { speakerUuid: '00000000-0000-0000-0000-000000000000' }),
    c: voice(engine.baseUrl, { styleId: recording.styleId + 1 }),
    d: voice(engine.baseUrl, { settings: { speedScale: 1.1 } }),
    e: voice(engine.baseUrl, { revision: 'dictionary 2' }),
  };
  const lines = Object.keys(speakers).map((speaker) => ({ id: speaker, speaker, text: pause.text }));
  const narrated = await prepareNarration(lines, { speakers, cacheDir });
  assert.equal(new Set(narrated.map((line) => line.narration!.key)).size, 5);

  engine.requests.length = 0;
  const same = await prepareNarration(
    [{ id: 'again', speaker: 'a', text: 'another subtitle', spokenText: pause.text }],
    { speakers, cacheDir },
  );
  assert.equal(same[0].narration!.key, narrated[0].narration!.key);
  assert.equal(engine.requests.length, 0);
  assert.equal(readdirSync(cacheDir).length, 10);
});

test('settings that would move the voice are refused before any request', async () => {
  const engine = await mockEngine();
  onTestFinished(engine.close);
  const cacheDir = setup();
  const run = (settings: Record<string, unknown>) =>
    prepareNarration([{ id: 'line', speaker: 'v', text: 'あ' }], {
      speakers: { v: voice(engine.baseUrl, { settings }) },
      cacheDir,
    });
  await assert.rejects(run({ pauseLength: 0.3 }), (error: NarrationError) => {
    assert.ok(error instanceof NarrationError);
    assert.equal(error.stage, 'config');
    assert.match(error.message, /`pauseLength` is not supported: lengthen pauses with a line's `gap`/);
    return true;
  });
  await assert.rejects(run({ startTrimBuffer: 0 }), /`startTrimBuffer` is not supported/);
  await assert.rejects(run({ speed: 1 }), /unknown setting `speed` \(known: `speedScale`/);
  await assert.rejects(run({ speedScale: 0 }), /`speedScale` must be positive/);
  await assert.rejects(run({ outputSamplingRate: 22050.5 }), /`outputSamplingRate` must be a positive integer/);
  await assert.rejects(
    prepareNarration([{ id: 'line', speaker: 'v', text: 'あ' }], {
      speakers: { v: { styleId: 0 } as CoeiroinkVoice },
      cacheDir,
    }),
    /`speakerUuid` must be the speaker's uuid from the engine's GET \/v1\/speakers/,
  );
  assert.equal(engine.requests.length, 0);
});

test('an engine error names the request', async () => {
  const engine = await mockEngine((request) =>
    request.path === '/v1/predict_with_duration' ? { status: 500, body: 'Internal Server Error' } : undefined,
  );
  onTestFinished(engine.close);
  await assert.rejects(
    prepareNarration([{ id: 'line', speaker: 'v', text: pause.text }], {
      speakers: { v: voice(engine.baseUrl) },
      cacheDir: setup(),
    }),
    (error: NarrationError) => {
      assert.equal(error.stage, 'predict');
      assert.match(error.message, /\/v1\/predict_with_duration answered 500: Internal Server Error/);
      return true;
    },
  );
});

test('a processed WAV that is not the predicted one plus the silence is refused', async () => {
  // As the engine answers when it trims silence: shorter than the prediction.
  const engine = await mockEngine((request) =>
    request.path === '/v1/process' ? { body: silentWav(pause.predicted.frames - 4410, 44100) } : undefined,
  );
  onTestFinished(engine.close);
  const cacheDir = setup();
  await assert.rejects(
    prepareNarration([{ id: 'line', speaker: 'v', text: pause.text }], {
      speakers: { v: voice(engine.baseUrl) },
      cacheDir,
    }),
    (error: NarrationError) => {
      assert.equal(error.stage, 'process');
      assert.match(error.message, /its timing cannot be trusted/);
      return true;
    },
  );
  assert.equal(existsSync(cacheDir), false);
});

test('mora durations that do not fit the predicted WAV are refused', async () => {
  const engine = await mockEngine((request) =>
    request.path === '/v1/predict_with_duration'
      ? {
          body: JSON.stringify({
            wavBase64: silentWav(pause.predicted.frames + 512, 44100).toString('base64'),
            moraDurations: pause.moraDurations,
          }),
        }
      : undefined,
  );
  onTestFinished(engine.close);
  await assert.rejects(
    prepareNarration([{ id: 'line', speaker: 'v', text: pause.text }], {
      speakers: { v: voice(engine.baseUrl) },
      cacheDir: setup(),
    }),
    /failed at predict: the engine's mora durations do not fit its WAV/,
  );
});

test('a baseUrl that is not a URL fails at config, before any request', async () => {
  await assert.rejects(
    prepareNarration([{ id: 'intro', speaker: 'v', text: 'あ' }], {
      speakers: { v: voice('http://127.0.0.1:500320') },
      cacheDir: setup(),
    }),
    (error: NarrationError) => {
      assert.ok(error instanceof NarrationError);
      assert.equal(error.lineId, 'intro');
      assert.equal(error.stage, 'config');
      assert.match(error.message, /needs a `baseUrl` such as http:\/\/127\.0\.0\.1:50032, got "http:\/\/127\.0\.0\.1:500320"/);
      return true;
    },
  );
});

test('an engine that is not running is named with its default address', async () => {
  // Nothing listens on port 9 (discard) on test machines.
  await assert.rejects(
    prepareNarration([{ id: 'line', speaker: 'v', text: 'あ' }], {
      speakers: { v: voice('http://127.0.0.1:9') },
      cacheDir: setup(),
    }),
    (error: NarrationError) => {
      assert.equal(error.stage, 'prosody');
      assert.match(error.message, /could not reach the COEIROINK engine at http:\/\/127\.0\.0\.1:9 .*open the COEIROINK app/);
      return true;
    },
  );
});
