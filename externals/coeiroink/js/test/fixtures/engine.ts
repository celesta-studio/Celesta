// What scripts/make-fixtures.mjs recorded from COEIROINK v2's engine, and
// silent WAVs of the recorded lengths.

import { readFileSync } from 'node:fs';

import type { CoeiroinkMoraDuration, CoeiroinkProsodyDetail, CoeiroinkSettings } from '../../src/index.js';

export interface RecordedCase {
  name: string;
  text: string;
  settings: CoeiroinkSettings;
  prosodyDetail: CoeiroinkProsodyDetail;
  moraDurations: CoeiroinkMoraDuration[];
  /** `/v1/predict_with_duration`'s WAV. */
  predicted: { sampleRate: number; frames: number };
  /** `/v1/process`'s WAV with the case's settings and nothing trimmed. */
  processed: { sampleRate: number; frames: number };
  /** For the cases without settings: whether processing left the samples as they were. */
  unchanged?: boolean;
}

export interface Recording {
  engine: string;
  speakerUuid: string;
  speakerName: string;
  styleId: number;
  cases: RecordedCase[];
}

export const recording: Recording = JSON.parse(
  readFileSync(new URL('./coeiroink-engine.json', import.meta.url), 'utf8'),
);

export function recordedCase(name: string): RecordedCase {
  const found = recording.cases.find((candidate) => candidate.name === name);
  if (!found) throw new Error(`no recorded case ${name}`);
  return found;
}

/** A 16-bit mono PCM WAV of `frames` silent samples. */
export function silentWav(frames: number, sampleRate: number): Buffer {
  const buffer = Buffer.alloc(44 + frames * 2);
  buffer.write('RIFF', 0);
  buffer.writeUInt32LE(36 + frames * 2, 4);
  buffer.write('WAVE', 8);
  buffer.write('fmt ', 12);
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(1, 22);
  buffer.writeUInt32LE(sampleRate, 24);
  buffer.writeUInt32LE(sampleRate * 2, 28);
  buffer.writeUInt16LE(2, 32);
  buffer.writeUInt16LE(16, 34);
  buffer.write('data', 36);
  buffer.writeUInt32LE(frames * 2, 40);
  return buffer;
}
