// Where every phoneme of a SHAREVOX AudioQuery falls in the WAV synthesized
// from it.
//
// SHAREVOX Engine synthesizes a query exactly as VOICEVOX Engine does: the
// same pre silence, moras, pause moras, post silence, and 0.15 s upspeak
// mora, each phoneme rounded half to even to a 93.75 Hz frame grid
// (sharevox_core's decoder: 48000 Hz / 512). `timingFromVoicevox` therefore
// gives SHAREVOX's lengths to the sample. It ignores two fields VOICEVOX has:
// `pauseLength` and `pauseLengthScale`, which SHAREVOX's query does not have
// and its synthesis drops.
//
// What differs is the voice inside those lengths. Some SHAREVOX models
// (らごぱすブラック and ホワイト in SHAREVOX 0.2.1) predict a long first
// phoneme after a pause, the first 0.2–0.4 s of which is silent, so a mouth
// built from the query opens that long before the voice. For the first mora
// after the leading silence or a pause, the voice's start is measured in the
// WAV and the silence before it is extended to there; every other boundary is
// the engine's.
import { decodeWav, speechVowelShape } from '@celesta.studio/character';
import { timingFromVoicevox } from '@celesta.studio/voicevox';
// Loudness windows: 10 ms long, every 5 ms.
const WINDOW_SECONDS = 0.01;
const STEP_SECONDS = 0.005;
// A window is voiced when its RMS is within this many dB of the line's
// loudest window. SHAREVOX's silence is 60 dB or more below its voice; the
// closure of a stop (k, t) is about 30 dB below, and counts as voiced.
const VOICED_BELOW_PEAK_DB = 45;
// Starts moved by less (a fricative fading in, about 30 ms) are left as the engine's.
const MIN_SHIFT_SECONDS = 0.05;
// More than this between the WAV's length and the query's means the WAV was
// not synthesized from the query.
const LENGTH_TOLERANCE_SECONDS = 0.02;
const SILENCE = new Set(['sil', 'pau']);
/**
 * Where each mora, phoneme, and pause of a SHAREVOX AudioQuery falls in the
 * WAV synthesized from it, in seconds from its first sample. Pass the query
 * and the WAV (its bytes, or `decodeWav`'s result) of the same synthesis,
 * with the same `interrogativeUpspeak`. Throws when the WAV's length is not
 * the query's.
 */
export function timingFromSharevox(query, wav, options = {}) {
    const { pauseLength: _pauseLength, pauseLengthScale: _pauseLengthScale, ...used } = query;
    const timing = timingFromVoicevox(used, options);
    const audio = wav instanceof Uint8Array ? decodeWav(wav) : wav;
    const wavSeconds = audio.samples.length / audio.sampleRate;
    if (options.frameRate !== null && Math.abs(wavSeconds - timing.durationInSeconds) > LENGTH_TOLERANCE_SECONDS) {
        throw new Error(`timingFromSharevox: the WAV lasts ${wavSeconds.toFixed(3)} s, but the query gives ` +
            `${timing.durationInSeconds.toFixed(3)} s; pass the query and options that synthesized it`);
    }
    const voiced = voicedFrom(audio);
    // The new start of each mora that follows a silence, by mora.
    const starts = new Map();
    const firstPhoneme = new Map(timing.moras.map((mora) => [mora.consonant ?? mora.vowel, mora]));
    timing.phonemes.forEach((phoneme, index) => {
        const mora = firstPhoneme.get(phoneme);
        if (index === 0 || mora === undefined || !SILENCE.has(timing.phonemes[index - 1].phoneme))
            return;
        // A mora shown closed (ん, っ) cannot open early.
        if (speechVowelShape(mora.vowel.phoneme) === 'closed')
            return;
        const onset = voiced(mora.start, mora.end);
        if (onset !== undefined && onset - mora.start >= MIN_SHIFT_SECONDS)
            starts.set(mora, onset);
    });
    if (starts.size === 0)
        return timing;
    return moveStarts(timing, starts);
}
/** The start of the first voiced window in [from, to), or undefined. */
function voicedFrom(audio) {
    const { samples, sampleRate } = audio;
    const window = Math.max(1, Math.round(WINDOW_SECONDS * sampleRate));
    const rms = (at) => {
        const begin = Math.max(0, Math.round(at * sampleRate));
        const end = Math.min(samples.length, begin + window);
        let sum = 0;
        for (let i = begin; i < end; i += 1)
            sum += samples[i] * samples[i];
        return end > begin ? Math.sqrt(sum / (end - begin)) : 0;
    };
    let peak = 0;
    for (let at = 0; at * sampleRate < samples.length; at += STEP_SECONDS)
        peak = Math.max(peak, rms(at));
    const threshold = peak * 10 ** (-VOICED_BELOW_PEAK_DB / 20);
    return (from, to) => {
        if (!(peak > 0))
            return undefined;
        // Steps from `from` rather than a global grid, so a voice at the mora's
        // start is found at once.
        for (let at = from; at < to; at += STEP_SECONDS) {
            if (rms(at) >= threshold)
                return at;
        }
        return undefined;
    };
}
/** The timing with each mora in `starts` starting there, and the silence before it extended to meet it. */
function moveStarts(timing, starts) {
    // Phoneme spans by the phoneme they replace.
    const spans = new Map();
    for (const [mora, start] of starts) {
        const first = mora.consonant ?? mora.vowel;
        const silence = timing.phonemes[timing.phonemes.indexOf(first) - 1];
        spans.set(silence, { start: silence.start, end: start });
        // A consonant the voice starts after is left empty at the voice's start.
        if (mora.consonant !== null) {
            spans.set(mora.consonant, { start, end: Math.max(start, mora.consonant.end) });
        }
        spans.set(mora.vowel, { start: Math.max(start, mora.vowel.start), end: mora.vowel.end });
    }
    const phonemeOf = new Map();
    const phonemes = timing.phonemes.map((phoneme) => {
        const span = spans.get(phoneme);
        const moved = span === undefined ? phoneme : { phoneme: phoneme.phoneme, start: span.start, end: span.end };
        phonemeOf.set(phoneme, moved);
        return moved;
    });
    const accentPhrases = timing.accentPhrases.map((phrase) => {
        const moras = phrase.moras.map((mora) => {
            const consonant = mora.consonant === null ? null : phonemeOf.get(mora.consonant);
            const vowel = phonemeOf.get(mora.vowel);
            if (consonant === mora.consonant && vowel === mora.vowel)
                return mora;
            return { ...mora, start: (consonant ?? vowel).start, consonant, vowel };
        });
        let pause = phrase.pause;
        if (pause !== null) {
            // The pause's 'pau' phoneme, which starts where the pause does, carries its new end.
            const { start } = pause;
            const source = timing.phonemes.find((phoneme) => phoneme.phoneme === 'pau' && phoneme.start === start);
            const moved = source === undefined ? undefined : phonemeOf.get(source);
            if (moved !== undefined && moved.end !== pause.end)
                pause = { ...pause, end: moved.end };
        }
        const start = moras.length > 0 ? moras[0].start : phrase.start;
        return { ...phrase, start, moras, pause };
    });
    const moras = accentPhrases.flatMap((phrase) => phrase.moras);
    const pauses = accentPhrases.flatMap((phrase) => (phrase.pause ? [phrase.pause] : []));
    const speech = moras.length > 0 ? { start: moras[0].start, end: moras[moras.length - 1].end } : timing.speech;
    return { ...timing, exact: false, speech, accentPhrases, moras, pauses, phonemes };
}
