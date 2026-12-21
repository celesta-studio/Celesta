import type { DialoguePlan, DialogueRange } from './dialogue-series';
import type { SpeechTiming } from './speech-timing';
import { resolveSubtitlePages } from './subtitle-pages';
import type { SubtitlePageTiming } from './subtitle-pages';

/** A point on the line's voice clock, counting from the start of its audio. */
export type SpeechAnchor =
  | { frame: number }
  | { fraction: number }
  | { mora: number; edge?: 'start' | 'end'; fallbackFraction?: number }
  | { accentPhrase: number; edge?: 'start' | 'end'; fallbackFraction?: number }
  | { pause: number; edge?: 'start' | 'end'; fallbackFraction?: number };

export interface SpeechCueLine {
  lineId: string;
  /** Timing for this recording, if known. Indices in anchors are zero-based. */
  timing?: SpeechTiming;
  /** In text order. Together the pages must reproduce the line's text. */
  pages?: readonly { text: string; at: SpeechAnchor }[];
  /** Names unique across the plan, independent of page order or text. */
  cues?: Readonly<Record<string, SpeechAnchor>>;
}

export interface SpeechCueOptions {
  /** Show pages this many frames early, but never before their line starts. */
  subtitleLeadInFrames?: number;
  /** Keep the last page this many extra frames, capped by the line's gap. */
  subtitleHoldInFrames?: number;
}

export interface ResolvedSpeechCue {
  lineId: string;
  /** Frame on the dialogue plan's timeline, before any subtitle lead or hold. */
  frame: number;
  timing: SubtitlePageTiming;
}

export interface ResolvedSpeechPage extends DialogueRange {
  lineId: string;
  text: string;
  speaker?: string;
  timing: SubtitlePageTiming;
}

export interface SpeechCuePlan {
  /** Pages on the dialogue plan's timeline, ready to use as caption cues. */
  pages: ResolvedSpeechPage[];
  cue(id: string): ResolvedSpeechCue;
}

function wholeFrames(value: number, what: string): number {
  if (!Number.isSafeInteger(value) || value < 0) {
    throw new Error(`${what} must be a non-negative whole number`);
  }
  return value;
}

function fractionFrame(value: number, duration: number, what: string): number {
  if (!Number.isFinite(value) || value < 0 || value > 1) {
    throw new Error(`${what} must be a fraction from 0 to 1`);
  }
  return Math.round(value * duration);
}

function resolveAnchor(
  anchor: SpeechAnchor,
  speech: SpeechTiming | undefined,
  fps: number,
  fractionDurationInFrames: number,
  what: string,
): { frame: number; timing: SubtitlePageTiming } {
  if ('frame' in anchor) {
    return { frame: wholeFrames(anchor.frame, what), timing: 'manual' };
  }
  if ('fraction' in anchor) {
    return { frame: fractionFrame(anchor.fraction, fractionDurationInFrames, what), timing: 'approximate' };
  }
  const [kind, index, spans] = 'mora' in anchor
    ? ['mora', anchor.mora, speech?.moras] as const
    : 'accentPhrase' in anchor
      ? ['accent phrase', anchor.accentPhrase, speech?.accentPhrases] as const
      : ['pause', anchor.pause, speech?.pauses] as const;
  wholeFrames(index, `${what}: ${kind} index`);
  const span = spans?.[index];
  if (!span) {
    if (anchor.fallbackFraction !== undefined) {
      return { frame: fractionFrame(anchor.fallbackFraction, fractionDurationInFrames, what), timing: 'approximate' };
    }
    throw new Error(`${what}: no speech timing for ${kind} ${index}`);
  }
  return {
    frame: wholeFrames(Math.round(span[anchor.edge ?? 'start'] * fps), what),
    timing: speech?.exact ? 'aligned' : 'approximate',
  };
}

/**
 * Resolve authored pages and named cues without changing the dialogue plan.
 * Physical anchors use the voice length, not the gap that follows it.
 */
export function resolveSpeechCues(
  plan: DialoguePlan,
  lines: readonly SpeechCueLine[],
  options: SpeechCueOptions = {},
): SpeechCuePlan {
  const lead = wholeFrames(options.subtitleLeadInFrames ?? 0, 'subtitleLeadInFrames');
  const hold = wholeFrames(options.subtitleHoldInFrames ?? 0, 'subtitleHoldInFrames');
  const cues = new Map<string, ResolvedSpeechCue>();
  const pages: ResolvedSpeechPage[] = [];
  const seen = new Set<string>();
  for (const { lineId, timing, pages: authored, cues: named } of lines) {
    const what = `resolveSpeechCues(): line "${lineId}"`;
    if (seen.has(lineId)) throw new Error(`${what} is specified more than once`);
    seen.add(lineId);
    const { line, from, durationInFrames: duration, durationInSeconds, gapInFrames } = plan.line(lineId);
    const fractionDurationInFrames = durationInSeconds === undefined ? duration : durationInSeconds * plan.fps;
    const resolve = (anchor: SpeechAnchor, label: string) => {
      const resolved = resolveAnchor(anchor, timing, plan.fps, fractionDurationInFrames, label);
      if (resolved.frame > duration) {
        throw new Error(`${label}: frame ${resolved.frame} is outside the ${duration}-frame voice`);
      }
      return resolved;
    };
    for (const [id, anchor] of Object.entries(named ?? {})) {
      const label = `${what}: cue "${id}"`;
      if (id === '' || cues.has(id)) throw new Error(`${label}: cue names must be non-empty and unique`);
      const resolved = resolve(anchor, label);
      cues.set(id, { lineId, frame: from + resolved.frame, timing: resolved.timing });
    }
    if (authored === undefined) continue;
    const subtitlePages = authored.map(({ text, at }, index) => {
      const label = `${what}: page ${index}`;
      const start = resolve(at, label);
      const from = Math.max(0, start.frame - lead);
      if (from >= duration) {
        throw new Error(`${label}: frame ${from} is outside the ${duration}-frame voice`);
      }
      return { text, from, timing: start.timing };
    });
    for (const page of resolveSubtitlePages(line.text, subtitlePages, duration + Math.min(hold, gapInFrames), what)) {
      pages.push({
        lineId,
        from: from + page.from,
        durationInFrames: page.end - page.from,
        text: page.text,
        speaker: line.speaker,
        timing: page.timing,
      });
    }
  }
  pages.sort((a, b) => a.from - b.from);
  return {
    pages,
    cue(id) {
      const cue = cues.get(id);
      if (cue === undefined) throw new Error(`resolveSpeechCues(): unknown cue "${id}"`);
      return cue;
    },
  };
}
