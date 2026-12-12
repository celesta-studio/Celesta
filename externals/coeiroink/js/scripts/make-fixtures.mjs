// Records test/fixtures/coeiroink-engine.json from a running COEIROINK v2
// engine: for each case, the prosody, the predicted mora durations and WAV
// length, and the length of the WAV `/v1/process` returns with the settings
// prepareNarration() sends. The voices themselves are not recorded.
//
//   node externals/coeiroink/js/scripts/make-fixtures.mjs [baseUrl] [speakerUuid] [styleId]
//
// Defaults to http://127.0.0.1:50032 and the first style of the first
// speaker the engine lists.

import { writeFileSync } from 'node:fs';

const baseUrl = process.argv[2] ?? 'http://127.0.0.1:50032';
const keepAll = 3600;

async function post(path, body) {
  const response = await fetch(`${baseUrl}${path}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`);
  return response;
}

function wavHeader(bytes) {
  const view = Buffer.from(bytes);
  let offset = 12;
  let sampleRate;
  let blockAlign;
  while (offset + 8 <= view.length) {
    const id = view.toString('ascii', offset, offset + 4);
    const size = view.readUInt32LE(offset + 4);
    if (id === 'fmt ') {
      sampleRate = view.readUInt32LE(offset + 12);
      blockAlign = view.readUInt16LE(offset + 20);
    } else if (id === 'data') {
      return { sampleRate, frames: size / blockAlign, data: view.subarray(offset + 8, offset + 8 + size) };
    }
    offset += 8 + size + (size % 2);
  }
  throw new Error('no data chunk');
}

const info = await (await fetch(`${baseUrl}/v1/engine_info`)).json();
const speakers = await (await fetch(`${baseUrl}/v1/speakers`)).json();
const speakerUuid = process.argv[3] ?? speakers[0].speakerUuid;
const styleId = Number(process.argv[4] ?? speakers.find((s) => s.speakerUuid === speakerUuid).styles[0].styleId);
const speakerName = speakers.find((s) => s.speakerUuid === speakerUuid).speakerName;

const cases = [
  { name: 'plain', text: 'こんにちは。' },
  { name: 'pause', text: 'こんにちは、今日はいい天気ですね。' },
  { name: 'pauses', text: 'わたしは、げんきです、ありがとう。' },
  { name: 'sokuon', text: 'ちょっと待って？本当ですか！' },
  { name: 'fast', text: 'こんにちは、今日はいい天気ですね。', settings: { speedScale: 1.5 } },
  { name: 'slow', text: 'こんにちは、今日はいい天気ですね。', settings: { speedScale: 0.7 } },
  { name: 'silence', text: 'こんにちは、今日はいい天気ですね。', settings: { prePhonemeLength: 0.3, postPhonemeLength: 0.2 } },
  {
    name: 'expressive',
    text: 'こんにちは、今日はいい天気ですね。',
    settings: { pitchScale: 0.1, intonationScale: 1.5, volumeScale: 1.3, processingAlgorithm: 'world' },
  },
  { name: '24k', text: 'こんにちは、今日はいい天気ですね。', settings: { outputSamplingRate: 24000 } },
];

const recorded = [];
for (const { name, text, settings = {} } of cases) {
  const prosody = await (await post('/v1/estimate_prosody', { text })).json();
  const predicted = await (
    await post('/v1/predict_with_duration', {
      speakerUuid,
      styleId,
      text,
      prosodyDetail: prosody.detail,
      speedScale: settings.speedScale ?? 1,
    })
  ).json();
  const before = wavHeader(Buffer.from(predicted.wavBase64, 'base64'));
  const processed = await (
    await post('/v1/process', {
      volumeScale: settings.volumeScale ?? 1,
      pitchScale: settings.pitchScale ?? 0,
      intonationScale: settings.intonationScale ?? 1,
      prePhonemeLength: settings.prePhonemeLength ?? 0,
      postPhonemeLength: settings.postPhonemeLength ?? 0,
      outputSamplingRate: settings.outputSamplingRate ?? before.sampleRate,
      ...(settings.processingAlgorithm ? { processingAlgorithm: settings.processingAlgorithm } : {}),
      startTrimBuffer: keepAll,
      endTrimBuffer: keepAll,
      pauseStartTrimBuffer: keepAll,
      pauseEndTrimBuffer: keepAll,
      wavBase64: predicted.wavBase64,
      moraDurations: predicted.moraDurations,
    })
  ).arrayBuffer();
  const after = wavHeader(processed);
  recorded.push({
    name,
    text,
    settings,
    prosodyDetail: prosody.detail,
    moraDurations: predicted.moraDurations,
    predicted: { sampleRate: before.sampleRate, frames: before.frames },
    processed: { sampleRate: after.sampleRate, frames: after.frames },
    // With nothing to change, /v1/process returns the predicted samples as they are.
    unchanged: Object.keys(settings).length === 0 ? before.data.equals(after.data) : undefined,
  });
  console.error(`${name}: ${before.frames} → ${after.frames} samples`);
}

const out = new URL('../test/fixtures/coeiroink-engine.json', import.meta.url);
writeFileSync(
  out,
  `${JSON.stringify({ engine: info.version, speakerUuid, speakerName, styleId, cases: recorded })}\n`,
);
console.error(`wrote ${out.pathname}`);
