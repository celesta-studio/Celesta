// Synthesizes a script's voices with a local COEIROINK v2 engine during an
// entry's `prepare()`, caching every line on disk.
//
// COEIROINK v2 has its own API, so this is not `@celesta.studio/voicevox`'s
// `prepareNarration()`, but it keeps that one's shape: the same lines,
// options, cache layout and errors. A line takes three requests:
// `/v1/estimate_prosody` (the reading and accents of the text),
// `/v1/predict_with_duration` (the voice and where each mora falls in it),
// and `/v1/process` (pitch, intonation, volume, the silence around the voice,
// and the output rate).
//
// `/v1/process` would also cut silence by loudness: before and after the
// voice down to `startTrimBuffer` / `endTrimBuffer` seconds and inside each
// pause down to `pauseStartTrimBuffer` / `pauseEndTrimBuffer`, then add
// `pauseLength` to each pause. Where it cuts depends on the samples, so the
// predicted mora durations would no longer say where the voice is. Every
// line is processed with trim buffers longer than any voice, which keeps the
// predicted WAV whole (checked against engine 2.14.0: the samples come back
// unchanged when nothing else is set), and without `pauseLength`. The WAV is
// then `prePhonemeLength` of silence, the predicted WAV, and
// `postPhonemeLength` of silence, and every line's length is checked against
// that.
//
// A line's cache key covers only what changes the sound: the spoken text,
// the speaker and style, the settings, and the revisions the author sets.
// The engine's prediction is not deterministic across engine versions or
// voice model updates, which the cache cannot see; a voice's `revision`
// covers that. A cache hit reads files only, so the engine does not have to
// be running to reopen or export an unchanged script.
//
// Each entry is `<key>.wav` and `<key>.json`. The WAV is written first and
// the JSON, which records the WAV's size and hash, last; both go through a
// temporary file and a rename, so a crash or a failed request never leaves
// an entry that reads as valid.
//
// Nothing here writes to stdout, which carries the bridge protocol.

import { createHash } from 'node:crypto';
import { mkdir, readFile, rm } from 'node:fs/promises';
import * as path from 'node:path';

import { readWavHeader, writeFileAtomic } from '@celesta.studio/character';
import type { DialogueLine, LipSyncTrack } from '@celesta.studio/character';

import type { CoeiroinkMoraDuration, CoeiroinkProsodyDetail, CoeiroinkSynthesis } from './engine.js';
import { lipSyncFromCoeiroink } from './lipsync.js';
import { timingFromCoeiroink } from './timing.js';

/** Where COEIROINK v2's engine listens while the app is open. */
export const COEIROINK_DEFAULT_URL = 'http://127.0.0.1:50032';

/** Bumped when the key or the entry layout changes; old entries then miss. */
const CACHE_FORMAT = 1;
const ENGINE_ID = 'coeiroink';
const ENGINE_NAME = 'COEIROINK engine';
const DEFAULT_CACHE_DIR = './.celesta/voices';
const DEFAULT_CONCURRENCY = 2;
const DEFAULT_TIMEOUT_MS = 60_000;
/** Seconds of silence `/v1/process` may keep at each cut: longer than any line, so it cuts nothing. */
const KEEP_ALL_SILENCE = 3600;
/**
 * How far the processed WAV's length may be from the predicted one's plus the
 * added silence, in seconds. Resampling rounds the length up by a sample, and
 * 'world' with a pitch or intonation change pads the end to its frame (up to
 * 0.7 ms was seen); neither moves the voice.
 */
const LENGTH_TOLERANCE_SECONDS = 0.01;

/** How a voice sounds; set over COEIROINK's defaults. Every field is part of the cache key. */
export interface CoeiroinkSettings {
  /** `/v1/predict_with_duration`'s `speedScale`. Defaults to 1. */
  speedScale?: number;
  /** Defaults to 0 (semitone-like steps up or down in the COEIROINK app). */
  pitchScale?: number;
  /** Defaults to 1. */
  intonationScale?: number;
  /** Defaults to 1. */
  volumeScale?: number;
  /**
   * Seconds of silence added before the voice. Defaults to 0: the predicted
   * voice already starts with the engine's own short silence, which is kept.
   */
  prePhonemeLength?: number;
  /** Seconds of silence added after the voice. Defaults to 0, as `prePhonemeLength`. */
  postPhonemeLength?: number;
  /** The WAV's sample rate. Defaults to 44100, the voices' own. */
  outputSamplingRate?: number;
  /** How pitch and intonation are applied: 'td-psola', 'world' or 'resampling'. Left to the engine when unset. */
  processingAlgorithm?: string;
}

const NUMBER_SETTINGS = [
  'speedScale',
  'pitchScale',
  'intonationScale',
  'volumeScale',
  'prePhonemeLength',
  'postPhonemeLength',
  'outputSamplingRate',
] as const;

/** Settings the engine has that would move the voice away from its predicted mora durations. */
const UNSUPPORTED_SETTINGS: Readonly<Record<string, string>> = {
  pauseLength: 'lengthen pauses with a line\'s `gap`, or slow the line with `speedScale`',
  startTrimBuffer: 'the silence around the voice is never trimmed, so its timing stays exact',
  endTrimBuffer: 'the silence around the voice is never trimmed, so its timing stays exact',
  pauseStartTrimBuffer: 'pauses are never trimmed, so their timing stays exact',
  pauseEndTrimBuffer: 'pauses are never trimmed, so their timing stays exact',
};

/** What a line is synthesized with. Every field is part of the cache key. */
export interface CoeiroinkVoiceSettings {
  /** The speaker's `speakerUuid` from the engine's `GET /v1/speakers`. */
  speakerUuid: string;
  /** The style's `styleId` from the same speaker's `styles`. */
  styleId: number;
  /** Set over COEIROINK's defaults. */
  settings?: CoeiroinkSettings;
  /**
   * Any string; changing it synthesizes this voice's lines again. Bump it
   * after editing the engine's dictionary or updating the engine or its
   * voice models, which the cache cannot see.
   */
  revision?: string;
}

/** A speaker of `prepareNarration()`: where its engine is and how it sounds. */
export interface CoeiroinkVoice extends CoeiroinkVoiceSettings {
  /** The engine to synthesize with. Defaults to `http://127.0.0.1:50032`. Not part of the cache key. */
  baseUrl?: string;
}

/** One script line for `prepareNarration()`; every other field is passed through. */
export interface CoeiroinkNarrationLine extends DialogueLine {
  /** Names the line in errors and in the plan. Must be unique. */
  id: string;
  /** Key into `options.speakers`. Optional when the line has its own `audio`. */
  speaker?: string;
  // `spokenText` (from `DialogueLine`) is what the engine reads; it defaults to `text`.
  /** Overrides the speaker's settings for this line; `settings` is merged field by field. */
  voice?: Partial<CoeiroinkVoiceSettings>;
}

/** What `prepareNarration()` made for a line, beside its `audio` and `lipSync`. */
export interface NarrationAsset {
  /** Absolute path of the WAV; the same as the line's `audio`. */
  audio: string;
  /** Absolute path of the entry's JSON, which holds `synthesis`. */
  metadata: string;
  /** Seconds, measured from the WAV's samples. */
  duration: number;
  /** What the WAV was synthesized from. `timingFromCoeiroink(synthesis)` gives the mora times. */
  synthesis: CoeiroinkSynthesis;
  /** The text the engine read. */
  spokenText: string;
  /** The cache key (the entry's file name). */
  key: string;
  /** True when the entry was already on disk. */
  cached: boolean;
}

/** A line as `prepareNarration()` returns it: ready for `planDialogue()`. */
export type NarratedLine<L extends CoeiroinkNarrationLine = CoeiroinkNarrationLine> = L & {
  audio: string;
  /** Absent on lines that brought their own `audio`, which keep their own `lipSync`. */
  narration?: NarrationAsset;
};

export interface PrepareCoeiroinkNarrationOptions {
  /** Voices by the lines' `speaker`. */
  speakers: Readonly<Record<string, CoeiroinkVoice>>;
  /**
   * Where entries are kept, resolved from the entry file. Defaults to
   * `./.celesta/voices`. Keep it between runs: it is what lets a reload or
   * an export skip synthesis.
   */
  cacheDir?: string;
  /** Lines synthesized at once. Defaults to 2. */
  concurrency?: number;
  /** Milliseconds each engine request may take. Defaults to 60000. */
  timeout?: number;
  /** Cancels synthesis; the call then rejects and keeps no partial entry. */
  signal?: AbortSignal;
  /** Part of every line's key, like a voice's `revision`. */
  revision?: string;
  /**
   * Synthesizes again even when an entry exists: `true` for every line, or
   * the ids of the lines to redo.
   */
  refresh?: boolean | readonly string[];
}

/** Where a line failed: its settings, or one of the engine's three requests, or the cache. */
export type NarrationStage = 'config' | 'prosody' | 'predict' | 'process' | 'write';

/** Thrown by `prepareNarration()`; names the line, its speaker, and the stage. */
export class NarrationError extends Error {
  readonly lineId: string;
  readonly speaker: string | undefined;
  readonly stage: NarrationStage;

  constructor(
    lineId: string,
    speaker: string | undefined,
    stage: NarrationStage,
    message: string,
    cause?: unknown,
  ) {
    const who = speaker === undefined ? `line "${lineId}"` : `line "${lineId}" (speaker "${speaker}")`;
    super(`prepareNarration(): ${who} failed at ${stage}: ${message}`, cause === undefined ? undefined : { cause });
    this.name = 'NarrationError';
    this.lineId = lineId;
    this.speaker = speaker;
    this.stage = stage;
  }
}

interface ResolvedSettings {
  speakerUuid: string;
  styleId: number;
  settings: CoeiroinkSettings;
  revision: string | undefined;
}

interface Job {
  key: string;
  text: string;
  baseUrl: string;
  settings: ResolvedSettings;
  refresh: boolean;
  /** The first line that asked for it; errors name it. */
  line: CoeiroinkNarrationLine;
}

interface EntryFile {
  format: number;
  key: string;
  input: Record<string, unknown>;
  engine: { baseUrl: string; version: string | null };
  wav: { bytes: number; sha256: string };
  duration: number;
  synthesis: CoeiroinkSynthesis;
}

/**
 * Synthesizes every line that has no `audio` with its speaker's COEIROINK
 * voice and returns the lines with `audio`, `lipSync`, and `narration` set,
 * in the same order, for `planDialogue()`. Call it from `prepare()`; frame
 * rendering never touches the engine.
 *
 * ```ts
 * const lines = await prepareNarration([
 *   { id: 'intro', speaker: 'tsukuyomi', text: 'こんにちは。' },
 *   { id: 'reply', speaker: 'tsukuyomi', text: 'よろしくね。', expression: 'happy' },
 * ], {
 *   speakers: {
 *     tsukuyomi: { speakerUuid: '3c37646f-3881-5374-2a83-149267990abc', styleId: 0 },
 *   },
 * });
 * plan = await planDialogue(lines, { fps: 30 });
 * ```
 *
 * A line with `audio` is passed through as it is, without synthesis. Lines
 * with the same key share one synthesis. When a line fails the call rejects
 * with a `NarrationError` once the lines in flight settle; lines
 * that succeeded stay cached, so running again redoes only the failed ones.
 */
export async function prepareNarration<L extends CoeiroinkNarrationLine>(
  lines: readonly L[],
  options: PrepareCoeiroinkNarrationOptions,
): Promise<NarratedLine<L>[]> {
  const concurrency = options.concurrency ?? DEFAULT_CONCURRENCY;
  if (!Number.isInteger(concurrency) || concurrency < 1) {
    throw new Error('prepareNarration(): `concurrency` must be a positive integer');
  }
  const timeout = options.timeout ?? DEFAULT_TIMEOUT_MS;
  if (!(timeout > 0)) {
    throw new Error('prepareNarration(): `timeout` must be a positive number of milliseconds');
  }
  const cacheDir = entryRelativePath(options.cacheDir ?? DEFAULT_CACHE_DIR);
  const refresh = options.refresh ?? false;

  // Validate the whole script before any request, so a typo fails at once.
  const ids = new Set<string>();
  const jobs = new Map<string, Job>();
  const keys = lines.map((line): string | undefined => {
    if (typeof line.id !== 'string' || line.id === '') {
      throw new Error('prepareNarration(): every line needs a non-empty string `id`');
    }
    if (ids.has(line.id)) {
      throw new NarrationError(line.id, line.speaker, 'config', 'the id is used more than once');
    }
    ids.add(line.id);
    if (line.audio !== undefined) {
      return undefined;
    }
    const fail = (message: string) => new NarrationError(line.id, line.speaker, 'config', message);
    if (line.speaker === undefined) {
      throw fail('a line without `audio` needs a `speaker`');
    }
    const voice = Object.prototype.hasOwnProperty.call(options.speakers, line.speaker)
      ? options.speakers[line.speaker]
      : undefined;
    if (!voice) {
      const known = Object.keys(options.speakers).map((name) => `"${name}"`).join(', ') || 'none';
      throw fail(`the speaker is not in \`speakers\` (known: ${known})`);
    }
    const baseUrl = voice.baseUrl ?? COEIROINK_DEFAULT_URL;
    if (typeof baseUrl !== 'string' || !/^https?:\/\/./i.test(baseUrl) || !parsesAsUrl(baseUrl)) {
      throw fail(`the speaker needs a \`baseUrl\` such as ${COEIROINK_DEFAULT_URL}, got ${JSON.stringify(baseUrl)}`);
    }
    const text = line.spokenText ?? line.text;
    if (typeof text !== 'string') {
      throw fail('`text` is not a string; give the line a `spokenText`');
    }
    if (text.trim() === '') {
      throw fail('the spoken text is empty');
    }
    const settings = resolveSettings(voice, line.voice, fail);
    const key = cacheKey(text, settings, options.revision);
    const redo = refresh === true || (Array.isArray(refresh) && refresh.includes(line.id));
    const existing = jobs.get(key);
    if (existing) {
      existing.refresh ||= redo;
    } else {
      jobs.set(key, { key, text, baseUrl: baseUrl.replace(/\/+$/, ''), settings, refresh: redo, line });
    }
    return key;
  });

  const limit = semaphore(concurrency);
  const versions = new Map<string, Promise<string | null>>();
  const results = new Map<string, Promise<JobResult>>();
  for (const job of jobs.values()) {
    results.set(job.key, runJob(job, { cacheDir, timeout, signal: options.signal, limit, versions }));
  }
  const settled = await Promise.allSettled(results.values());
  const failed = settled.find((result): result is PromiseRejectedResult => result.status === 'rejected');
  if (failed) {
    throw failed.reason;
  }

  const assets = new Map<string, JobResult>();
  [...results.keys()].forEach((key, index) => {
    assets.set(key, (settled[index] as PromiseFulfilledResult<JobResult>).value);
  });
  return lines.map((line, index): NarratedLine<L> => {
    const key = keys[index];
    if (key === undefined) {
      return line as NarratedLine<L>;
    }
    const { asset, lipSync } = assets.get(key)!;
    return {
      ...line,
      audio: asset.audio,
      lipSync: line.lipSync ?? lipSync(),
      narration: asset,
    };
  });
}

function resolveSettings(
  voice: CoeiroinkVoice,
  override: Partial<CoeiroinkVoiceSettings> | undefined,
  fail: (message: string) => Error,
): ResolvedSettings {
  const speakerUuid = override?.speakerUuid ?? voice.speakerUuid;
  if (typeof speakerUuid !== 'string' || speakerUuid.trim() === '') {
    throw fail('`speakerUuid` must be the speaker\'s uuid from the engine\'s GET /v1/speakers');
  }
  const styleId = override?.styleId ?? voice.styleId;
  if (!Number.isInteger(styleId) || styleId < 0) {
    throw fail('`styleId` must be a non-negative integer from the speaker\'s `styles` in GET /v1/speakers');
  }
  const settings: Record<string, unknown> = { ...voice.settings, ...override?.settings };
  for (const [name, value] of Object.entries(settings)) {
    if (value === undefined) {
      delete settings[name];
    } else if (Object.prototype.hasOwnProperty.call(UNSUPPORTED_SETTINGS, name)) {
      throw fail(`\`${name}\` is not supported: ${UNSUPPORTED_SETTINGS[name]}`);
    } else if (name === 'processingAlgorithm') {
      if (typeof value !== 'string' || value === '') throw fail('setting `processingAlgorithm` must be a string');
    } else if (!(NUMBER_SETTINGS as readonly string[]).includes(name)) {
      const known = [...NUMBER_SETTINGS, 'processingAlgorithm'].map((known) => `\`${known}\``).join(', ');
      throw fail(`unknown setting \`${name}\` (known: ${known})`);
    } else if (typeof value !== 'number' || !Number.isFinite(value)) {
      throw fail(`setting \`${name}\` must be a finite number`);
    }
  }
  const { speedScale, prePhonemeLength, postPhonemeLength, outputSamplingRate } = settings as CoeiroinkSettings;
  if (speedScale !== undefined && !(speedScale > 0)) throw fail('setting `speedScale` must be positive');
  for (const [name, value] of [['prePhonemeLength', prePhonemeLength], ['postPhonemeLength', postPhonemeLength]] as const) {
    if (value !== undefined && value < 0) throw fail(`setting \`${name}\` must not be negative`);
  }
  if (outputSamplingRate !== undefined && !(Number.isInteger(outputSamplingRate) && outputSamplingRate > 0)) {
    throw fail('setting `outputSamplingRate` must be a positive integer');
  }
  const revisions = [voice.revision, override?.revision].filter((value) => value !== undefined);
  return {
    speakerUuid,
    styleId,
    settings: settings as CoeiroinkSettings,
    revision: revisions.length === 0 ? undefined : revisions.join('\u0000'),
  };
}

function keyInput(text: string, settings: ResolvedSettings, revision: string | undefined): Record<string, unknown> {
  return {
    format: CACHE_FORMAT,
    engine: ENGINE_ID,
    text,
    speakerUuid: settings.speakerUuid,
    styleId: settings.styleId,
    settings: Object.fromEntries(
      Object.entries(settings.settings).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)),
    ),
    revision: settings.revision ?? null,
    scriptRevision: revision ?? null,
  };
}

function cacheKey(text: string, settings: ResolvedSettings, revision: string | undefined): string {
  return sha256(JSON.stringify(keyInput(text, settings, revision))).slice(0, 32);
}

/** A job's asset, and its lip sync, built once and only for lines without their own. */
interface JobResult {
  asset: NarrationAsset;
  lipSync: () => LipSyncTrack;
}

interface RunContext {
  cacheDir: string;
  timeout: number;
  signal: AbortSignal | undefined;
  limit: <T>(task: () => Promise<T>) => Promise<T>;
  versions: Map<string, Promise<string | null>>;
}

async function runJob(job: Job, context: RunContext): Promise<JobResult> {
  const result = (asset: NarrationAsset): JobResult => {
    let track: LipSyncTrack | undefined;
    return { asset, lipSync: () => (track ??= lipSyncFromCoeiroink(asset.synthesis)) };
  };
  const { line } = job;
  const wavPath = path.join(context.cacheDir, `${job.key}.wav`);
  const jsonPath = path.join(context.cacheDir, `${job.key}.json`);
  if (!job.refresh) {
    const hit = await readEntry(job.key, wavPath, jsonPath);
    if (hit) {
      return result({ ...hit, spokenText: job.text, cached: true });
    }
  }
  return context.limit(async () => {
    const fail = (stage: NarrationStage, message: string, cause?: unknown) =>
      new NarrationError(line.id, line.speaker, stage, message, cause);
    if (context.signal?.aborted) {
      throw fail('prosody', 'cancelled', context.signal.reason);
    }
    const { baseUrl } = job;
    const { speakerUuid, styleId, settings } = job.settings;
    const version = versionOf(baseUrl, context);

    // The reading and accents. Passed to the prediction as they are, so the
    // durations can be matched to its accent phrases.
    const prosody = await requestJson(`${baseUrl}/v1/estimate_prosody`, { text: job.text }, context, (message, cause) =>
      fail('prosody', message, cause),
    );
    const prosodyDetail = (prosody as { detail?: unknown } | null)?.detail;
    if (!Array.isArray(prosodyDetail) || !prosodyDetail.every(Array.isArray)) {
      throw fail('prosody', 'the engine returned a prosody without `detail`');
    }

    const predicted = await requestJson(
      `${baseUrl}/v1/predict_with_duration`,
      { speakerUuid, styleId, text: job.text, prosodyDetail, speedScale: settings.speedScale ?? 1 },
      context,
      (message, cause) => fail('predict', message, cause),
    );
    const { wavBase64, moraDurations } = (predicted ?? {}) as { wavBase64?: unknown; moraDurations?: unknown };
    if (typeof wavBase64 !== 'string' || !Array.isArray(moraDurations)) {
      throw fail('predict', 'the engine returned no `wavBase64` and `moraDurations`');
    }
    let predictedWav: { sampleRate: number; frameCount: number };
    try {
      predictedWav = readWavHeader(Buffer.from(wavBase64, 'base64'));
    } catch (error) {
      throw fail('predict', `the engine returned audio that is not a readable WAV (${messageOf(error)})`, error);
    }
    const synthesis: CoeiroinkSynthesis = {
      prosodyDetail: prosodyDetail as CoeiroinkProsodyDetail,
      moraDurations: moraDurations as CoeiroinkMoraDuration[],
      sampleRate: predictedWav.sampleRate,
      prePhonemeLength: settings.prePhonemeLength ?? 0,
      postPhonemeLength: settings.postPhonemeLength ?? 0,
    };
    let expectedSeconds: number;
    try {
      const timing = timingFromCoeiroink(synthesis);
      const covered = moraDurations.length === 0 ? 0 : (moraDurations.at(-1) as CoeiroinkMoraDuration).wavRange.end;
      if (covered !== predictedWav.frameCount) {
        throw new Error(`the mora durations cover ${covered} samples of a ${predictedWav.frameCount}-sample WAV`);
      }
      expectedSeconds = timing.durationInSeconds;
    } catch (error) {
      throw fail('predict', `the engine's mora durations do not fit its WAV: ${messageOf(error)}`, error);
    }

    const outputSamplingRate = settings.outputSamplingRate ?? predictedWav.sampleRate;
    const wav = await request(
      `${baseUrl}/v1/process`,
      JSON.stringify({
        volumeScale: settings.volumeScale ?? 1,
        pitchScale: settings.pitchScale ?? 0,
        intonationScale: settings.intonationScale ?? 1,
        prePhonemeLength: synthesis.prePhonemeLength,
        postPhonemeLength: synthesis.postPhonemeLength,
        outputSamplingRate,
        ...(settings.processingAlgorithm === undefined ? {} : { processingAlgorithm: settings.processingAlgorithm }),
        startTrimBuffer: KEEP_ALL_SILENCE,
        endTrimBuffer: KEEP_ALL_SILENCE,
        pauseStartTrimBuffer: KEEP_ALL_SILENCE,
        pauseEndTrimBuffer: KEEP_ALL_SILENCE,
        wavBase64,
        moraDurations,
      }),
      context,
      (message, cause) => fail('process', message, cause),
    );
    let duration: number;
    try {
      ({ duration } = wavDuration(wav));
    } catch (error) {
      throw fail('process', `the engine returned audio that is not a readable WAV (${messageOf(error)})`, error);
    }
    if (Math.abs(duration - expectedSeconds) > LENGTH_TOLERANCE_SECONDS) {
      throw fail(
        'process',
        `the engine returned ${duration.toFixed(4)} s of audio where the prediction and the added silence make ` +
          `${expectedSeconds.toFixed(4)} s; this engine version processes the voice differently, so its timing cannot be trusted`,
      );
    }
    // Do not commit an entry for work the caller gave up on.
    if (context.signal?.aborted) {
      throw fail('process', 'cancelled', context.signal.reason);
    }

    const entry: EntryFile = {
      format: CACHE_FORMAT,
      key: job.key,
      input: keyInput(job.text, job.settings, undefined),
      engine: { baseUrl, version: await version },
      wav: { bytes: wav.byteLength, sha256: sha256(wav) },
      duration,
      synthesis,
    };
    try {
      await mkdir(context.cacheDir, { recursive: true });
      // The JSON is the commit marker: written last, and only after the WAV it describes.
      await rm(jsonPath, { force: true });
      await writeFileAtomic(wavPath, wav);
      await writeFileAtomic(jsonPath, `${JSON.stringify(entry, null, 2)}\n`);
    } catch (error) {
      throw fail('write', `could not write the cache entry in ${context.cacheDir}: ${messageOf(error)}`, error);
    }
    return result({
      audio: wavPath,
      metadata: jsonPath,
      duration,
      synthesis,
      spokenText: job.text,
      key: job.key,
      cached: false,
    });
  });
}

/** A valid entry on disk, or undefined when it is missing or does not check out. */
async function readEntry(
  key: string,
  wavPath: string,
  jsonPath: string,
): Promise<Omit<NarrationAsset, 'spokenText' | 'cached'> | undefined> {
  let entry: EntryFile;
  let wav: Uint8Array;
  try {
    entry = JSON.parse(await readFile(jsonPath, 'utf8'));
    wav = await readFile(wavPath);
  } catch {
    return undefined;
  }
  if (
    entry?.format !== CACHE_FORMAT ||
    entry.key !== key ||
    !entry.synthesis ||
    !Array.isArray(entry.synthesis.moraDurations) ||
    entry.wav?.bytes !== wav.byteLength ||
    entry.wav.sha256 !== sha256(wav)
  ) {
    return undefined;
  }
  let duration: number;
  try {
    ({ duration } = wavDuration(wav));
  } catch {
    return undefined;
  }
  return { audio: wavPath, metadata: jsonPath, duration, synthesis: entry.synthesis, key };
}

async function requestJson(
  url: string,
  body: unknown,
  context: RunContext,
  fail: (message: string, cause?: unknown) => Error,
): Promise<unknown> {
  const bytes = await request(url, JSON.stringify(body), context, fail);
  try {
    return JSON.parse(new TextDecoder().decode(bytes));
  } catch (error) {
    throw fail(`${new URL(url).pathname} returned something that is not JSON`, error);
  }
}

async function request(
  url: string,
  body: string,
  context: RunContext,
  fail: (message: string, cause?: unknown) => Error,
): Promise<Uint8Array> {
  // Parsed before the timer and the abort listener, which only the finally below removes.
  let parsed: URL;
  try {
    parsed = new URL(url);
  } catch (error) {
    throw fail(`${url} is not a valid URL; fix the speaker's baseUrl`, error);
  }
  const where = `${parsed.origin}${parsed.pathname}`;
  const controller = new AbortController();
  let timedOut = false;
  const timer = setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, context.timeout);
  const cancel = () => controller.abort();
  context.signal?.addEventListener('abort', cancel, { once: true });
  try {
    let response: Response;
    try {
      response = await fetch(url, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body,
        signal: controller.signal,
      });
    } catch (error) {
      if (timedOut) throw fail(`${where} did not answer within ${context.timeout} ms`, error);
      if (context.signal?.aborted) throw fail('cancelled', context.signal.reason);
      throw fail(
        `could not reach the ${ENGINE_NAME} at ${parsed.origin} (${messageOf(error)}); open the COEIROINK app or fix the speaker's baseUrl`,
        error,
      );
    }
    let bytes: Uint8Array;
    try {
      bytes = new Uint8Array(await response.arrayBuffer());
    } catch (error) {
      if (timedOut) throw fail(`${where} did not finish within ${context.timeout} ms`, error);
      if (context.signal?.aborted) throw fail('cancelled', context.signal.reason);
      throw fail(`reading the response of ${where} failed (${messageOf(error)})`, error);
    }
    if (!response.ok) {
      const detail = new TextDecoder().decode(bytes.subarray(0, 500)).trim();
      throw fail(`${where} answered ${response.status}${detail ? `: ${detail}` : ''}`);
    }
    return bytes;
  } finally {
    clearTimeout(timer);
    context.signal?.removeEventListener('abort', cancel);
  }
}

/** The engine's `/v1/engine_info` version, recorded in new entries; null when it cannot be read. */
function versionOf(baseUrl: string, context: RunContext): Promise<string | null> {
  let pending = context.versions.get(baseUrl);
  if (!pending) {
    pending = (async () => {
      try {
        const response = await fetch(`${baseUrl}/v1/engine_info`, { signal: AbortSignal.timeout(context.timeout) });
        if (!response.ok) return null;
        const info: unknown = await response.json();
        const version = (info as { version?: unknown } | null)?.version;
        return typeof version === 'string' ? version : null;
      } catch {
        return null;
      }
    })();
    context.versions.set(baseUrl, pending);
  }
  return pending;
}

function wavDuration(bytes: Uint8Array): { duration: number } {
  const { sampleRate, frameCount } = readWavHeader(bytes);
  if (!(sampleRate > 0) || frameCount === 0) {
    throw new Error('it has no samples');
  }
  return { duration: frameCount / sampleRate };
}

function semaphore(size: number): <T>(task: () => Promise<T>) => Promise<T> {
  let active = 0;
  const waiting: (() => void)[] = [];
  return async (task) => {
    if (active < size) {
      active += 1;
    } else {
      // The finishing task hands its slot over without releasing it.
      await new Promise<void>((resolve) => waiting.push(resolve));
    }
    try {
      return await task();
    } finally {
      const next = waiting.shift();
      if (next) next();
      else active -= 1;
    }
  };
}

// `@celesta.studio/react/internal`'s `entryRelativePath`: the CLI sets
// CELESTA_REACT_ENTRY_DIR before `prepare()`, so a relative `cacheDir` sits
// beside the composition like a relative `<Audio src>`.
function entryRelativePath(src: string): string {
  return path.isAbsolute(src) ? src : path.resolve(process.env.CELESTA_REACT_ENTRY_DIR ?? process.cwd(), src);
}

function parsesAsUrl(text: string): boolean {
  try {
    new URL(text);
    return true;
  } catch {
    return false;
  }
}

function sha256(data: Uint8Array | string): string {
  return createHash('sha256').update(data).digest('hex');
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
