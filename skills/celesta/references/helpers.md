# Built-in helpers: use before writing custom utilities

Check this table before hand-rolling math, timing, text measurement, or UI primitives.

| Instead of hand-writing… | Use | Package |
| --- | --- | --- |
| `Math.min(1, Math.max(0, x))` | `clamp01(x)`, `clamp(x, min, max)` | `@celesta.studio/math` |
| `a + (b - a) * t` or range scaling | `lerp(a, b, t)`, `remap(v, in0, in1, out0, out1)`, `remapClamped(…)` | `@celesta.studio/math` |
| `easing(clamp((f - start) / len))` | `progress(f, start, len, easing?)` | `@celesta.studio/react` |
| Custom bezier, staircase, or custom overshoot | `Easings.cubicBezier(…)`, `Easings.steps(n)`, `Easings.back(k).easeOut`, `Easings.elastic(…)` | `@celesta.studio/react` |
| Steep sigmoid for fast camera whip pans | `Easings.whip` (`'whip'`) | `@celesta.studio/react` |
| Chained ternary `interpolate()` stops, holds, cuts, or camera creep | `keyframes(f, [{ frame, value, easing?, drift? }], { fps })` | `@celesta.studio/react` |
| Manual hex RGB channel blending | `interpolateColor(f, [a, b], ['#…', '#…'])` | `@celesta.studio/react` |
| Palette color mixing / alpha variants / WCAG ratio | `definePalettes`, `mix(a, b, t)`, `alpha(c, t)`, `contrastRatio(fg, bg)` | `@celesta.studio/react` |
| `Math.sin(i * 12.9898) * 43758.5453` hash | `random(seed)`, `randomRange(seed, min, max)`, `randomInt(seed, min, max)`, `randomPick(seed, arr)` | `@celesta.studio/math` |
| Summed sines for organic wobble / loopable drift | `noise(seed, t)`, `fbm(seed, t)`, `loopNoise(seed, t, period)` | `@celesta.studio/math` |
| Manual `HH:MM:SS:FF` string padding or parsing | `frameToTimecode(f, fps, { hours? })`, `timecodeToFrame('01:02.5', fps)` | `@celesta.studio/react` |
| Hand-built SRT/WebVTT text | `parseSubtitles(src, { fps })`, `formatSubtitles(cues, { fps, format })` | `@celesta.studio/react` |
| `text.length * fontSize * 0.6` width guesses | `useTextMetrics(text, style).width`, `textCaret(metrics, offset)`, `measureText(…)` | `@celesta.studio/react` |
| Shrinking font sizes manually for dynamic copy | `<TextBox minFontSize maxFontSize …>`, `useFitText`, `fitText` | `@celesta.studio/text` |
| `[...cues].reverse().find(c => f >= c.at)` | `useCue(cues)`, `cueAt(cues, f)` | `@celesta.studio/react` |
| Summing scene start frames by hand | `defineScenes` + `<Scenes>`, `<Series>` + `computeSeries`, or `<TransitionSeries>` + `computeTransitionSeries` | `@celesta.studio/react` / `transitions` |
| `from={i * 6}` loops | `<Stagger each={6}>` | `@celesta.studio/react` |
| BPM frame math | `useBeat({ bpm })`, `beatAt(frame, fps, { bpm })` | `@celesta.studio/react` |
| Nested `<Transition>` for enter + hold + exit | `<Motion enter="fade-up" exit="fade">` | `@celesta.studio/components` |
| `<Group clip>` + `<Rect>` + manual `x={PAD}` card | `<Panel width height padding fill stroke cornerRadius shadow clip>` | `@celesta.studio/components` |
| Measured `<Rect>` pill behind `<Text>` | `<Badge cornerRadius="pill" …>` | `@celesta.studio/components` |
| Loops of `<Rect>` dots, grids, or stripes | `<PatternBackground pattern="dots" \| "grid" \| "stripes" …>` | `@celesta.studio/components` |
| Corner brackets + timecode + chapter progress bar | `<FrameChrome corners timecode chapters progress scenes={SCENES} />` | `@celesta.studio/components` |
| Staggered chapter/kicker/title/subtitle screen | `<TitleCard chapter kicker title subtitle … />` | `@celesta.studio/components` |
| Speaker/topic corner band | `<LowerThird title subtitle placement="bottom-left" />` | `@celesta.studio/components` |
| `useCountUp` + `toLocaleString` + card | `<Counter>`, `<StatCard>`, `<BarChart>`, `<Ranking>`, `formatNumber` | `@celesta.studio/components` |
| Note box + pointer line/arrow to `(x, y)` | `<Callout target={{ x, y }} x y width title text />` | `@celesta.studio/components` |
| Framed `contain`/`cover` `<Video>` + caption | `<MediaFrame kind="video" sourceWidth sourceHeight width height fit caption />` | `@celesta.studio/components` |
| `useTypewriter` + manual blinking cursor `<Rect>` | `<TypewriterText caretShape="block">…</TypewriterText>`, `typewriterFrames(…)` | `@celesta.studio/components` / `text` |
| Timed SRT/karaoke caption band | `<CaptionTrack cues highlight paging />` | `@celesta.studio/components` |
| Manual audio volume ducking keyframes under voice | `<Audio duck={{ under: 'voice' }} />`, or `duckingVolume(plan, …)` | `@celesta.studio/react` / `character` |
