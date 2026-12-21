// Synthesizes a script's voices with a local VOICEVOX Engine during an
// entry's `prepare()`, caching every line on disk.
//
// A line's cache key covers only what changes the sound: the spoken text
// (or the line's `kana` in its place), its `prosody`, the style, the query
// settings, the synthesis flags, and the revisions the author sets. Subtitle text, expression, order, gaps and scenes are not in
// it, so editing them reuses the voice. A cache hit reads files only, so the
// engine does not have to be running to reopen or export an unchanged
// script; the engine is asked for nothing until a line misses.
//
// Each entry is `<key>.wav` and `<key>.json`. The WAV is written first and
// the JSON, which records the WAV's size and hash, last; both go through a
// temporary file and a rename, so a crash or a failed request never leaves
// an entry that reads as valid. An entry whose files are missing, do not
// match, or do not decode is synthesized again.
//
// Nothing here writes to stdout, which carries the bridge protocol.

import { createHash } from 'node:crypto';
import { mkdir, readFile, rm } from 'node:fs/promises';
import * as path from 'node:path';

import { readWavHeader, writeFileAtomic } from '@celesta.studio/character';
import type { DialogueLine, LipSyncTrack } from '@celesta.studio/character';

import { lipSyncFromVoicevox } from './lipsync.js';
import { applyProsody, checkProsody, readingOf } from './prosody.js';
import type { NarrationProsody } from './prosody.js';
import type { VoicevoxAccentPhrase, VoicevoxAudioQuery } from './query.js';

/** Bumped when the key or the entry layout changes; old entries then miss. */
const CACHE_FORMAT = 1;
const DEFAULT_CACHE_DIR = './.celesta/voices';
const DEFAULT_CONCURRENCY = 2;
const DEFAULT_TIMEOUT_MS = 60_000;

/** The top-level AudioQuery fields a voice may set over the engine's values. */
export interface VoicevoxQuerySettings {
  speedScale?: number;
  pitchScale?: number;
  intonationScale?: number;
  volumeScale?: number;
  prePhonemeLength?: number;
  postPhonemeLength?: number;
  pauseLength?: number | null;
  pauseLengthScale?: number;
  outputSamplingRate?: number;
  outputStereo?: boolean;
}

/**
 * What a line is synthesized with. Every field is part of the cache key,
 * except `katakanaEnglish` on a line with `kana`, which it cannot affect.
 */
export interface VoicevoxVoiceSettings {
  /** The engine's style id (`/speakers` → `styles[].id`), e.g. 3 for Zundamon's normal style. */
  styleId: number;
  /** Set over the query `audio_query` returns before `/synthesis`. */
  query?: VoicevoxQuerySettings;
  /**
   * `/synthesis`'s `enable_interrogative_upspeak`; the lip sync uses the same
   * value. Defaults to true, like the engine.
   */
  interrogativeUpspeak?: boolean;
  /** `/audio_query`'s `enable_katakana_english`. Left to the engine when unset. */
  katakanaEnglish?: boolean;
  /**
   * Any string; changing it synthesizes this voice's lines again. Bump it
   * after editing the engine's user dictionary or updating the engine or
   * its voice models, which the cache cannot see.
   */
  revision?: string;
}

/** A speaker of `prepareNarration()`: where its engine is and how it sounds. */
export interface VoicevoxVoice extends VoicevoxVoiceSettings {
  /** The engine to synthesize with, e.g. `http://127.0.0.1:50021`. Not part of the cache key. */
  baseUrl: string;
}

/** One script line for `prepareNarration()`; every other field is passed through. */
export interface NarrationLine extends DialogueLine {
  /** Names the line in errors and in the plan. Must be unique. */
  id: string;
  /** Key into `options.speakers`. Optional when the line has its own `audio`. */
  speaker?: string;
  // `spokenText` (from `DialogueLine`) is what the engine reads, unless `kana`
  // is set; it defaults to `text`.
  /**
   * The line's reading in VOICEVOX's AquesTalk-like notation, e.g.
   * `"ゼッタイニ'/アケチャ'/ダ'メナノダ"`: `'` after the accented mora (every
   * accent phrase needs one; after the last mora for a flat phrase), `/` or
   * `、` between accent phrases (`、` adds a pause), `_` before an unvoiced
   * mora, `？` at the end of a question. When set, the engine reads it in
   * place of `spokenText ?? text`, which stays the text it is derived from:
   * keep that, to derive the notation again when the line changes.
   * `query.kana` of a synthesized line shows the engine's own notation.
   */
  kana?: string;
  /**
   * Relative pitch and length adjustments to parts of the reading, applied
   * to the accent phrases (the engine's, or made from `kana`) before
   * `/synthesis`; see `NarrationProsody`. A part that is not in the reading,
   * or occurs more than once without `nth`, fails at the `prosody` stage.
   */
  prosody?: readonly NarrationProsody[];
  /** Overrides the speaker's settings for this line; `query` is merged field by field. */
  voice?: Partial<VoicevoxVoiceSettings>;
}

/** What `prepareNarration()` made for a line, beside its `audio` and `lipSync`. */
export interface NarrationAsset {
  /** Absolute path of the WAV; the same as the line's `audio`. */
  audio: string;
  /** Absolute path of the entry's JSON, which holds `query`. */
  metadata: string;
  /** Seconds, measured from the WAV's samples. */
  duration: number;
  /**
   * The full query the WAV was synthesized from, including fields Celesta
   * does not read. `timingFromVoicevox(query, { interrogativeUpspeak })`
   * gives the mora times.
   */
  query: VoicevoxAudioQuery & Record<string, unknown>;
  /**
   * The text the line's reading comes from (`spokenText ?? text`), or the
   * notation when the line has `kana` and no string source. What the
   * engine read is `query.kana`.
   */
  spokenText: string;
  /** The synthesis flag the lip sync was built with. */
  interrogativeUpspeak: boolean;
  /** The cache key (the entry's file name). */
  key: string;
  /** True when the entry was already on disk. */
  cached: boolean;
}

/** A line as `prepareNarration()` returns it: ready for `planDialogue()`. */
export type NarratedLine<L extends NarrationLine = NarrationLine> = L & {
  audio: string;
  /** Absent on lines that brought their own `audio`, which keep their own `lipSync`. */
  narration?: NarrationAsset;
};

export interface PrepareNarrationOptions {
  /** Voices by the lines' `speaker`. */
  speakers: Readonly<Record<string, VoicevoxVoice>>;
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
  /**
   * Phoneme grid for the lip sync, as in `lipSyncFromVoicevox`. Defaults to
   * VOICEVOX's; it does not change the WAV, so it is not in the key.
   */
  frameRate?: number | null;
}

/**
 * A VOICEVOX-compatible engine for `prepareNarrationWith()`. The packages of
 * engines that serve VOICEVOX's API (`@celesta.studio/sharevox`) build their
 * `prepareNarration()` on it; compositions call those, not this.
 */
export interface NarrationEngine {
  /**
   * Part of every cache key, so two engines' voices with the same style id
   * and text never share an entry. `prepareNarration()` uses 'voicevox'.
   */
  readonly id: string;
  /** Names the engine in errors, e.g. 'VOICEVOX Engine'. */
  readonly name: string;
  /** The `baseUrl` of a speaker that gives none; without it, every speaker needs one. */
  readonly defaultBaseUrl?: string;
  /** Throws `fail(message)` for a setting the engine does not support. Runs before any request. */
  check?(settings: VoicevoxVoiceSettings, fail: (message: string) => Error): void;
  /**
   * The line's lip sync, from the query it was synthesized from and the WAV
   * the engine returned for it. `frameRate` is `PrepareNarrationOptions`'s.
   */
  lipSync(
    query: VoicevoxAudioQuery,
    wav: Uint8Array,
    options: { interrogativeUpspeak: boolean; frameRate?: number | null },
  ): LipSyncTrack;
}

/** A speaker of `prepareNarrationWith()`; `baseUrl` may fall back to the engine's default. */
export interface NarrationVoice extends VoicevoxVoiceSettings {
  baseUrl?: string;
}

/** `PrepareNarrationOptions` for `prepareNarrationWith()`. */
export interface EngineNarrationOptions extends Omit<PrepareNarrationOptions, 'speakers'> {
  speakers: Readonly<Record<string, NarrationVoice>>;
}

const VOICEVOX_ENGINE: NarrationEngine = {
  id: 'voicevox',
  name: 'VOICEVOX Engine',
  lipSync: (query, _wav, options) => lipSyncFromVoicevox(query, options),
};

/** Where a line failed. */
export type NarrationStage = 'config' | 'audio_query' | 'accent_phrases' | 'prosody' | 'synthesis' | 'write';

/** Thrown by `prepareNarration()`; names the line, its speaker, and the stage. */
export class NarrationError extends Error {
  readonly lineId: string;
  readonly speaker: string | undefined;
  readonly stage: NarrationStage;

  constructor(lineId: string, speaker: string | undefined, stage: NarrationStage, message: string, cause?: unknown) {
    const who = speaker === undefined ? `line "${lineId}"` : `line "${lineId}" (speaker "${speaker}")`;
    super(`prepareNarration(): ${who} failed at ${stage}: ${message}`, cause === undefined ? undefined : { cause });
    this.name = 'NarrationError';
    this.lineId = lineId;
    this.speaker = speaker;
    this.stage = stage;
  }
}

interface Job {
  key: string;
  /** What the engine reads: the notation when `kana` is set, else `spokenText ?? text`. */
  text: string;
  /** True when `text` is AquesTalk-like notation. */
  kana: boolean;
  /** The line's normalized `prosody`. */
  prosody: NarrationProsody[];
  /** `NarrationAsset.spokenText`. */
  source: string;
  baseUrl: string;
  settings: ResolvedSettings;
  refresh: boolean;
  /** The first line that asked for it; errors name it. */
  line: NarrationLine;
}

interface ResolvedSettings {
  styleId: number;
  query: VoicevoxQuerySettings;
  interrogativeUpspeak: boolean;
  katakanaEnglish: boolean | undefined;
  revision: string | undefined;
}

interface EntryFile {
  format: number;
  key: string;
  input: Record<string, unknown>;
  engine: { baseUrl: string; version: string | null };
  wav: { bytes: number; sha256: string };
  duration: number;
  query: VoicevoxAudioQuery & Record<string, unknown>;
}

/**
 * Synthesizes every line that has no `audio` with its speaker's VOICEVOX
 * voice and returns the lines with `audio`, `lipSync`, and `narration` set,
 * in the same order, for `planDialogue()`. Call it from `prepare()`; frame
 * rendering never touches the engine.
 *
 * ```ts
 * const lines = await prepareNarration([
 *   { id: 'intro', speaker: 'zunda', text: 'HPが1です。', spokenText: 'エイチピーがいちです。' },
 *   { id: 'reply', speaker: 'metan', text: '危ないわね。', expression: 'surprised' },
 * ], {
 *   speakers: {
 *     zunda: { baseUrl: 'http://127.0.0.1:50021', styleId: 3 },
 *     metan: { baseUrl: 'http://127.0.0.1:50021', styleId: 2 },
 *   },
 * });
 * plan = await planDialogue(lines, { fps: 30 });
 * ```
 *
 * A line with `audio` is passed through as it is, without synthesis. Lines
 * with the same key share one synthesis. When a line fails the call rejects
 * with a `NarrationError` once the lines in flight settle; lines that
 * succeeded stay cached, so running again redoes only the failed ones.
 */
export function prepareNarration<L extends NarrationLine>(
  lines: readonly L[],
  options: PrepareNarrationOptions,
): Promise<NarratedLine<L>[]> {
  return prepareNarrationWith(VOICEVOX_ENGINE, lines, options);
}

/**
 * `prepareNarration()` for another engine that serves VOICEVOX's API: the
 * same cache, requests, and errors, with the engine's key, default
 * `baseUrl`, setting checks, and lip sync.
 */
export async function prepareNarrationWith<L extends NarrationLine>(
  engine: NarrationEngine,
  lines: readonly L[],
  options: EngineNarrationOptions,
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
  // Each line's job key and its own source text: lines with the same `kana`
  // share a job but not their `spokenText`.
  const keys = lines.map((line): { key: string; source: string } | undefined => {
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
    const baseUrl = voice.baseUrl ?? engine.defaultBaseUrl;
    if (typeof baseUrl !== 'string' || !/^https?:\/\/./i.test(baseUrl)) {
      throw fail(`the speaker needs a \`baseUrl\` such as ${engine.defaultBaseUrl ?? 'http://127.0.0.1:50021'}`);
    }
    const spoken = line.spokenText ?? line.text;
    const { kana } = line;
    if (kana !== undefined && (typeof kana !== 'string' || kana.trim() === '')) {
      throw fail('`kana` must be a non-empty string in AquesTalk-like notation');
    }
    if (kana === undefined) {
      if (typeof spoken !== 'string') {
        throw fail('`text` is not a string; give the line a `spokenText`');
      }
      if (spoken.trim() === '') {
        throw fail('the spoken text is empty');
      }
    }
    const text = kana ?? (spoken as string);
    const source = typeof spoken === 'string' ? spoken : text;
    const settings = resolveSettings(voice, line.voice, fail);
    engine.check?.(
      {
        styleId: settings.styleId,
        query: settings.query,
        interrogativeUpspeak: settings.interrogativeUpspeak,
        ...(settings.katakanaEnglish === undefined ? {} : { katakanaEnglish: settings.katakanaEnglish }),
        ...(settings.revision === undefined ? {} : { revision: settings.revision }),
      },
      fail,
    );
    const reading: Reading = { text, kana: kana !== undefined, prosody: checkProsody(line.prosody, fail) };
    const key = cacheKey(engine.id, reading, settings, options.revision);
    const redo = refresh === true || (Array.isArray(refresh) && refresh.includes(line.id));
    const existing = jobs.get(key);
    if (existing) {
      existing.refresh ||= redo;
    } else {
      jobs.set(key, { key, ...reading, source, baseUrl: baseUrl.replace(/\/+$/, ''), settings, refresh: redo, line });
    }
    return { key, source };
  });

  const limit = semaphore(concurrency);
  const versions = new Map<string, Promise<string | null>>();
  const results = new Map<string, Promise<JobResult>>();
  const frameRate = options.frameRate;
  for (const job of jobs.values()) {
    results.set(
      job.key,
      runJob(job, { engine, frameRate, cacheDir, timeout, signal: options.signal, limit, versions }),
    );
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
    const entry = keys[index];
    if (entry === undefined) {
      return line as NarratedLine<L>;
    }
    const { asset, lipSync } = assets.get(entry.key)!;
    return {
      ...line,
      audio: asset.audio,
      lipSync: line.lipSync ?? lipSync(),
      narration: asset.spokenText === entry.source ? asset : { ...asset, spokenText: entry.source },
    };
  });
}

function resolveSettings(
  voice: NarrationVoice,
  override: Partial<VoicevoxVoiceSettings> | undefined,
  fail: (message: string) => Error,
): ResolvedSettings {
  const styleId = override?.styleId ?? voice.styleId;
  if (!Number.isInteger(styleId) || styleId < 0) {
    throw fail('`styleId` must be a non-negative integer');
  }
  const query: VoicevoxQuerySettings = { ...voice.query, ...override?.query };
  for (const [name, value] of Object.entries(query)) {
    if (value === undefined) {
      delete query[name as keyof VoicevoxQuerySettings];
    } else if (typeof value === 'number' ? !Number.isFinite(value) : value !== null && typeof value !== 'boolean') {
      throw fail(`query setting \`${name}\` must be a finite number, a boolean, or null`);
    }
  }
  const revisions = [voice.revision, override?.revision].filter((value) => value !== undefined);
  return {
    styleId,
    query,
    interrogativeUpspeak: override?.interrogativeUpspeak ?? voice.interrogativeUpspeak ?? true,
    katakanaEnglish: override?.katakanaEnglish ?? voice.katakanaEnglish,
    revision: revisions.length === 0 ? undefined : revisions.join('\u0000'),
  };
}

/** What a job asks the engine to read, and how its moras are adjusted. */
interface Reading {
  text: string;
  /** True when `text` is AquesTalk-like notation (the line's `kana`). */
  kana: boolean;
  /** The line's `prosody`, as `checkProsody()` normalized it. */
  prosody: NarrationProsody[];
}

// Fields are added only when a line uses them, so lines without them keep
// the keys their entries were written under.
function keyInput(
  engine: string,
  reading: Reading,
  settings: ResolvedSettings,
  revision: string | undefined,
): Record<string, unknown> {
  return {
    format: CACHE_FORMAT,
    engine,
    text: reading.text,
    styleId: settings.styleId,
    query: Object.fromEntries(Object.entries(settings.query).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))),
    interrogativeUpspeak: settings.interrogativeUpspeak,
    // The notation leaves nothing for `enable_katakana_english` to read.
    katakanaEnglish: reading.kana ? null : (settings.katakanaEnglish ?? null),
    revision: settings.revision ?? null,
    scriptRevision: revision ?? null,
    ...(reading.kana ? { kana: true } : {}),
    ...(reading.prosody.length > 0 ? { prosody: reading.prosody } : {}),
  };
}

function cacheKey(engine: string, reading: Reading, settings: ResolvedSettings, revision: string | undefined): string {
  return sha256(JSON.stringify(keyInput(engine, reading, settings, revision))).slice(0, 32);
}

/** A job's asset, and its lip sync, built once and only for lines without their own. */
interface JobResult {
  asset: NarrationAsset;
  lipSync: () => LipSyncTrack;
}

interface RunContext {
  engine: NarrationEngine;
  frameRate: number | null | undefined;
  cacheDir: string;
  timeout: number;
  signal: AbortSignal | undefined;
  limit: <T>(task: () => Promise<T>) => Promise<T>;
  versions: Map<string, Promise<string | null>>;
}

async function runJob(job: Job, context: RunContext): Promise<JobResult> {
  const result = (asset: NarrationAsset, wav: Uint8Array): JobResult => {
    let track: LipSyncTrack | undefined;
    return {
      asset,
      lipSync: () =>
        (track ??= context.engine.lipSync(asset.query, wav, {
          interrogativeUpspeak: asset.interrogativeUpspeak,
          ...(context.frameRate === undefined ? {} : { frameRate: context.frameRate }),
        })),
    };
  };
  const { line } = job;
  const wavPath = path.join(context.cacheDir, `${job.key}.wav`);
  const jsonPath = path.join(context.cacheDir, `${job.key}.json`);
  if (!job.refresh) {
    const hit = await readEntry(job.key, wavPath, jsonPath);
    if (hit) {
      const { wav, ...entry } = hit;
      return result(
        { ...entry, spokenText: job.source, interrogativeUpspeak: job.settings.interrogativeUpspeak, cached: true },
        wav,
      );
    }
  }
  return context.limit(async () => {
    const fail = (stage: NarrationStage, message: string, cause?: unknown) =>
      new NarrationError(line.id, line.speaker, stage, message, cause);
    if (context.signal?.aborted) {
      throw fail('audio_query', 'cancelled', context.signal.reason);
    }
    const { settings, baseUrl } = job;

    // With `kana`, the query of the bare reading only supplies the engine's
    // defaults for every field but `accent_phrases`.
    const queryUrl = new URL(`${baseUrl}/audio_query`);
    queryUrl.searchParams.set('text', job.kana ? readingOf(job.text) : job.text);
    queryUrl.searchParams.set('speaker', String(settings.styleId));
    if (!job.kana && settings.katakanaEnglish !== undefined) {
      queryUrl.searchParams.set('enable_katakana_english', String(settings.katakanaEnglish));
    }
    const queryBody = await request(queryUrl, undefined, context, (message, cause) => fail('audio_query', message, cause));
    let query: VoicevoxAudioQuery & Record<string, unknown>;
    try {
      query = JSON.parse(new TextDecoder().decode(queryBody));
    } catch (error) {
      throw fail('audio_query', 'the engine returned a query that is not JSON', error);
    }
    if (!query || typeof query !== 'object' || !Array.isArray(query.accent_phrases)) {
      throw fail('audio_query', 'the engine returned a query without `accent_phrases`');
    }
    if (job.kana) {
      const phrasesUrl = new URL(`${baseUrl}/accent_phrases`);
      phrasesUrl.searchParams.set('text', job.text);
      phrasesUrl.searchParams.set('speaker', String(settings.styleId));
      phrasesUrl.searchParams.set('is_kana', 'true');
      const phrasesBody = await request(phrasesUrl, undefined, context, (message, cause) =>
        fail('accent_phrases', message, cause),
      );
      let phrases: unknown;
      try {
        phrases = JSON.parse(new TextDecoder().decode(phrasesBody));
      } catch {
        phrases = undefined;
      }
      if (!Array.isArray(phrases)) {
        throw fail('accent_phrases', 'the engine returned accent phrases that are not a JSON array');
      }
      query.accent_phrases = phrases as VoicevoxAccentPhrase[];
      query.kana = job.text;
    }
    if (job.prosody.length > 0) {
      query.accent_phrases = applyProsody(query.accent_phrases, job.prosody, (message) => fail('prosody', message));
    }
    Object.assign(query, settings.query);

    const version = versionOf(baseUrl, context);
    const synthesisUrl = new URL(`${baseUrl}/synthesis`);
    synthesisUrl.searchParams.set('speaker', String(settings.styleId));
    synthesisUrl.searchParams.set('enable_interrogative_upspeak', String(settings.interrogativeUpspeak));
    const wav = await request(synthesisUrl, JSON.stringify(query), context, (message, cause) =>
      fail('synthesis', message, cause),
    );
    let duration: number;
    try {
      duration = wavDuration(wav);
    } catch (error) {
      throw fail('synthesis', `the engine returned audio that is not a readable WAV (${messageOf(error)})`, error);
    }
    // Do not commit an entry for work the caller gave up on.
    if (context.signal?.aborted) {
      throw fail('synthesis', 'cancelled', context.signal.reason);
    }

    const entry: EntryFile = {
      format: CACHE_FORMAT,
      key: job.key,
      input: keyInput(context.engine.id, job, settings, undefined),
      engine: { baseUrl, version: await version },
      wav: { bytes: wav.byteLength, sha256: sha256(wav) },
      duration,
      query,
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
    return result(
      {
        audio: wavPath,
        metadata: jsonPath,
        duration,
        query,
        spokenText: job.source,
        interrogativeUpspeak: settings.interrogativeUpspeak,
        key: job.key,
        cached: false,
      },
      wav,
    );
  });
}

/** A valid entry on disk, or undefined when it is missing or does not check out. */
async function readEntry(
  key: string,
  wavPath: string,
  jsonPath: string,
): Promise<(Omit<NarrationAsset, 'spokenText' | 'interrogativeUpspeak' | 'cached'> & { wav: Uint8Array }) | undefined> {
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
    !entry.query ||
    !Array.isArray(entry.query.accent_phrases) ||
    entry.wav?.bytes !== wav.byteLength ||
    entry.wav.sha256 !== sha256(wav)
  ) {
    return undefined;
  }
  let duration: number;
  try {
    duration = wavDuration(wav);
  } catch {
    return undefined;
  }
  return { audio: wavPath, metadata: jsonPath, duration, query: entry.query, key, wav };
}

async function request(
  url: URL,
  body: string | undefined,
  context: RunContext,
  fail: (message: string, cause?: unknown) => Error,
): Promise<Uint8Array> {
  const controller = new AbortController();
  let timedOut = false;
  const timer = setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, context.timeout);
  const cancel = () => controller.abort();
  context.signal?.addEventListener('abort', cancel, { once: true });
  const where = `${url.origin}${url.pathname}`;
  try {
    let response: Response;
    try {
      response = await fetch(url, {
        method: 'POST',
        headers: body === undefined ? undefined : { 'content-type': 'application/json' },
        body,
        signal: controller.signal,
      });
    } catch (error) {
      if (timedOut) throw fail(`${where} did not answer within ${context.timeout} ms`, error);
      if (context.signal?.aborted) throw fail('cancelled', context.signal.reason);
      throw fail(
        `could not reach the ${context.engine.name} at ${url.origin} (${messageOf(error)}); start the engine or fix the speaker's baseUrl`,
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
      const detail = errorDetail(bytes);
      throw fail(`${where} answered ${response.status}${detail ? `: ${detail}` : ''}`);
    }
    return bytes;
  } finally {
    clearTimeout(timer);
    context.signal?.removeEventListener('abort', cancel);
  }
}

/**
 * An error answer's explanation: `detail.text` when the engine sends one
 * (a notation it cannot parse), else the start of the body.
 */
function errorDetail(bytes: Uint8Array): string {
  const body = new TextDecoder().decode(bytes);
  try {
    const text: unknown = JSON.parse(body)?.detail?.text;
    if (typeof text === 'string') return text;
  } catch {
    // Not JSON: fall through to the raw body.
  }
  return body.slice(0, 500).trim();
}

/** The engine's `/version`, recorded in new entries; null when it cannot be read. */
function versionOf(baseUrl: string, context: RunContext): Promise<string | null> {
  let pending = context.versions.get(baseUrl);
  if (!pending) {
    pending = (async () => {
      try {
        const response = await fetch(`${baseUrl}/version`, { signal: AbortSignal.timeout(context.timeout) });
        if (!response.ok) return null;
        const version: unknown = await response.json();
        return typeof version === 'string' ? version : null;
      } catch {
        return null;
      }
    })();
    context.versions.set(baseUrl, pending);
  }
  return pending;
}

function wavDuration(bytes: Uint8Array): number {
  const { sampleRate, frameCount } = readWavHeader(bytes);
  if (!(sampleRate > 0) || frameCount === 0) {
    throw new Error('it has no samples');
  }
  return frameCount / sampleRate;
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

function sha256(data: Uint8Array | string): string {
  return createHash('sha256').update(data).digest('hex');
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
