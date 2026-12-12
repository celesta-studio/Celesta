// The voices of sharevox-engine.json (scripts/make-fixtures.mjs) as WAVs: a
// 220 Hz tone whose loudness follows the recorded envelope every 5 ms, so
// silence and voice fall where SHAREVOX put them, without the voice itself.

import { readFileSync } from 'node:fs';

import type { WavAudio } from '@celesta.studio/character';

import type { SharevoxAudioQuery } from '../../src/index.js';

export interface RecordedQuery extends SharevoxAudioQuery {
  speedScale: number;
  prePhonemeLength: number;
  postPhonemeLength: number;
  outputSamplingRate: number;
}

export interface RecordedLength {
  name: string;
  styleId: number;
  text: string;
  upspeak?: boolean;
  query: RecordedQuery & Record<string, unknown>;
  sampleRate: number;
  frames: number;
}

export interface RecordedVoice extends RecordedLength {
  /** RMS in dB of every `stepSeconds` of the WAV. */
  envelope: number[];
}

export interface Recording {
  engine: string;
  stepSeconds: number;
  voices: RecordedVoice[];
  lengths: RecordedLength[];
}

export const recording: Recording = JSON.parse(
  readFileSync(new URL('./sharevox-engine.json', import.meta.url), 'utf8'),
);

export function recordedVoice(name: string): RecordedVoice {
  const voice = recording.voices.find((candidate) => candidate.name === name);
  if (!voice) throw new Error(`no recorded voice ${name}`);
  return voice;
}

/** The voice rebuilt from its envelope, or silence of its length without one. */
export function audioOf(recorded: RecordedLength | RecordedVoice): WavAudio {
  const { sampleRate, frames } = recorded;
  const samples = new Float32Array(frames);
  if ('envelope' in recorded) {
    const step = Math.round(recording.stepSeconds * sampleRate);
    for (let i = 0; i < frames; i += 1) {
      const level = recorded.envelope[Math.floor(i / step)];
      const amplitude = level <= -120 ? 0 : Math.SQRT2 * 10 ** (level / 20);
      samples[i] = amplitude * Math.sin((2 * Math.PI * 220 * i) / sampleRate);
    }
  }
  return { sampleRate, samples };
}

/** `audioOf` as a 16-bit mono PCM WAV file. */
export function wavOf(recorded: RecordedLength | RecordedVoice): Uint8Array {
  const { samples, sampleRate } = audioOf(recorded);
  const buffer = Buffer.alloc(44 + samples.length * 2);
  buffer.write('RIFF', 0);
  buffer.writeUInt32LE(36 + samples.length * 2, 4);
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
  buffer.writeUInt32LE(samples.length * 2, 40);
  samples.forEach((sample, i) => buffer.writeInt16LE(Math.round(Math.max(-1, Math.min(1, sample)) * 32767), 44 + i * 2));
  return new Uint8Array(buffer.buffer, buffer.byteOffset, buffer.byteLength);
}
