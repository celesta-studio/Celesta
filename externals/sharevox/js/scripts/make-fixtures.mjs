// Records test/fixtures/sharevox-engine.json from a running SHAREVOX Engine:
// for each case, the query SHAREVOX returned (with the case's settings), the
// synthesized WAV's sample rate and length, and, for the voice cases, its
// loudness every 5 ms. The voices themselves are not kept: the tests rebuild
// a WAV of the same loudness from the envelope.
//
//   (start SHAREVOX; its engine listens on http://127.0.0.1:50025)
//   pnpm --filter "@celesta.studio/sharevox..." run build
//   node externals/sharevox/js/scripts/make-fixtures.mjs
//
// SHAREVOX_URL overrides http://127.0.0.1:50025. Recorded with SHAREVOX 0.2.1.

import { writeFileSync } from 'node:fs';

import { decodeWav } from '@celesta.studio/character';

const ENGINE = (process.env.SHAREVOX_URL ?? 'http://127.0.0.1:50025').replace(/\/$/, '');
const STEP_SECONDS = 0.005;
const LINE = 'はい、そうです。でも、本当にそれでいいんですか？';
const PAUSES = '今日は、いい天気ですね。明日も、晴れるといいな。';

// らごぱすブラック (21) leaves silence at the start of moras after a pause;
// 小春音アミ ノーマルv3 (14) does not.
const VOICES = [
  { name: 'black', styleId: 21, text: LINE },
  { name: 'ami', styleId: 14, text: LINE },
];
const LENGTHS = [
  { name: 'plain', styleId: 21, text: 'こんにちは。' },
  { name: 'question', styleId: 21, text: 'これはテストですか？' },
  { name: 'question without upspeak', styleId: 21, text: 'これはテストですか？', upspeak: false },
  { name: 'pauses', styleId: 14, text: PAUSES },
  { name: 'speed 1.5', styleId: 14, text: PAUSES, query: { speedScale: 1.5 } },
  { name: 'speed 0.7', styleId: 18, text: PAUSES, query: { speedScale: 0.7 } },
  { name: 'pre and post silence', styleId: 19, text: 'エイチピーがいちです。', query: { prePhonemeLength: 0.3, postPhonemeLength: 0.45 } },
  { name: '24000 Hz', styleId: 23, text: PAUSES, query: { outputSamplingRate: 24000 } },
  // SHAREVOX ignores these; the WAV is as long as without them.
  { name: 'pauseLengthScale', styleId: 21, text: PAUSES, query: { pauseLengthScale: 2 } },
  { name: 'pauseLength', styleId: 21, text: PAUSES, query: { pauseLength: 1 } },
];

async function post(path, params, body) {
  const url = new URL(`${ENGINE}${path}`);
  for (const [name, value] of Object.entries(params)) url.searchParams.set(name, String(value));
  const response = await fetch(url, {
    method: 'POST',
    headers: body === undefined ? undefined : { 'content-type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) throw new Error(`${url} answered ${response.status}: ${await response.text()}`);
  return response;
}

async function synthesize({ styleId, text, query: settings = {}, upspeak = true }) {
  const query = { ...(await (await post('/audio_query', { text, speaker: styleId })).json()), ...settings };
  const wav = new Uint8Array(
    await (await post('/synthesis', { speaker: styleId, enable_interrogative_upspeak: upspeak }, query)).arrayBuffer(),
  );
  return { query, audio: decodeWav(wav) };
}

/** RMS in dB of every 5 ms of the WAV, to 0.1 dB, at least -120. */
function envelope({ samples, sampleRate }) {
  const step = Math.round(STEP_SECONDS * sampleRate);
  const levels = [];
  for (let begin = 0; begin < samples.length; begin += step) {
    const end = Math.min(samples.length, begin + step);
    let sum = 0;
    for (let i = begin; i < end; i += 1) sum += samples[i] * samples[i];
    levels.push(Math.max(-120, Math.round(200 * Math.log10(Math.sqrt(sum / (end - begin)) + 1e-12)) / 10));
  }
  return levels;
}

const version = await (await fetch(`${ENGINE}/version`)).json();
const voices = [];
for (const voice of VOICES) {
  const { query, audio } = await synthesize(voice);
  voices.push({ ...voice, query, sampleRate: audio.sampleRate, frames: audio.samples.length, envelope: envelope(audio) });
}
const lengths = [];
for (const line of LENGTHS) {
  const { query, audio } = await synthesize(line);
  lengths.push({ ...line, query, sampleRate: audio.sampleRate, frames: audio.samples.length });
}
const out = new URL('../test/fixtures/sharevox-engine.json', import.meta.url);
writeFileSync(out, `${JSON.stringify({ engine: `SHAREVOX ${version}`, stepSeconds: STEP_SECONDS, voices, lengths })}\n`);
console.log(`wrote ${out.pathname}`);
