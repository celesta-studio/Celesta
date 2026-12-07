//! The Celesta skills' Markdown, embedded so the docs an agent reads
//! match the server it runs.

pub struct Topic {
    pub name: &'static str,
    pub description: &'static str,
    pub markdown: &'static str,
}

macro_rules! reference {
    ($name:literal, $description:literal) => {
        Topic {
            name: $name,
            description: $description,
            markdown: include_str!(concat!(
                env!("CELESTA_SKILL_DIR"),
                "/references/",
                $name,
                ".md"
            )),
        }
    };
}

const SKILL: &str = include_str!(concat!(env!("CELESTA_SKILL_DIR"), "/SKILL.md"));
const REMOTION_SKILL: &str = include_str!(concat!(
    env!("CELESTA_SKILL_DIR"),
    "/../celesta-from-remotion/SKILL.md"
));

pub static TOPICS: &[Topic] = &[
    Topic {
        name: "overview",
        description: "Formats, runtime rules, verification workflow, packages, plugins, and reference index",
        markdown: SKILL,
    },
    Topic {
        name: "celesta-from-remotion",
        description: "Port a Remotion composition: API mappings, HTML/CSS replacements, and verification",
        markdown: REMOTION_SKILL,
    },
    reference!(
        "setup",
        "Locate CLI/exporter/MCP tools, start projects (celesta init & templates), npm packages, TypeScript checking"
    ),
    reference!(
        "react-core",
        "Entry files, prepare(), common layer/3D/filter props, Composition, Rect, Group/Mask, Theme/palettes, Static, Instances, layout, safe areas"
    ),
    reference!(
        "media",
        "Image, Video, Audio, fades and ducking, Font/Assets, preloadMedia, loadAudioSpectrum, frameKeyframes"
    ),
    reference!(
        "shapes",
        "Path, Line, Polyline, Circle, Ellipse, Arrow, Triangle, Polygon, Star, Pie, Heart, path geometry/SVG helpers, Lottie"
    ),
    reference!(
        "components",
        "Ready-made UI and data components: Panel, Badge, PatternBackground, FrameChrome, TitleCard, LowerThird, Motion, Counter, StatCard, BarChart, Ranking, Callout, MediaFrame, TypewriterText"
    ),
    reference!(
        "animation",
        "Frame hooks, determinism rules, interpolate, interpolateColor, Easings, spring, progress, keyframes, Sequence, Loop, FreezeFrame, MotionBlur, Trail, Stagger, beats, cues, Camera"
    ),
    reference!(
        "scenes",
        "Multi-scene structure, rough cuts, defineScenes/Scenes/useScene, chapters, SceneBoundary, Series, TransitionSeries, Transition, custom transitions"
    ),
    reference!(
        "text",
        "Text, TextStyle, Span, OpenType features, Japanese lineBreak: 'phrase', font stacks and lang, TextReveal, useTypewriter, useCountUp, measuring and fitting text"
    ),
    reference!(
        "subtitles",
        "SRT/WebVTT subtitle files: parseSubtitles, CaptionTrack (word highlights and paging), Subtitles, writing subtitle files on export"
    ),
    reference!(
        "dialogue",
        "Characters, PNG and PSD portraits, CharacterView/Dialogue, planDialogue/DialogueSeries, custom subtitle bands, subtitle pagination, WAV lip sync, blinking"
    ),
    reference!(
        "speech-plugins",
        "VOICEVOX, SHAREVOX, COEIROINK, and AivisSpeech synthesis/timing, SpeechTiming, importVoiceFolder, matchVoiceLevels, duckingVolume"
    ),
    reference!(
        "code",
        "Syntax-highlighted and typed code (@celesta-plugin/code)"
    ),
    reference!(
        "score",
        "Procedural sound effects, drums, and music as data (@celesta-plugin/score)"
    ),
    reference!(
        "shader",
        "Custom WGSL fragment filters and ordered built-in filter arrays (@celesta.studio/shader)"
    ),
    reference!("loops", "Seamless loops for Shorts, TikTok, and Reels"),
    reference!(
        "helpers",
        "Quick lookup before writing a custom helper: clamp, progress, random, timecodes, text metrics, UI cards"
    ),
    reference!(
        "math",
        "Seeded random, Perlin/value/looping noise, waves, angles, vectors, hex colors (@celesta.studio/math)"
    ),
    reference!(
        "project-data",
        "Project properties (defineProjectProperties, props.json), ProjectTimeline, registerComponent"
    ),
    reference!("project-json", "The .celesta.json project timeline format"),
    reference!(
        "plugins",
        "Plugin discovery, approval, celesta plugin CLI, celesta.config.json/celesta.lock, media plugins, authoring plugins"
    ),
    reference!(
        "vrm",
        "3D VRM 1.0 avatars, cameras, lights, .vrma motions, humanoid bone tracks (@celesta-plugin/vrm)"
    ),
    reference!(
        "verify",
        "Headless verification: celesta doctor, inspect.mjs, PNG frames, contact sheets, safe areas, check_quality"
    ),
    reference!(
        "export",
        "Video, audio-only, GIF, and still export options, encoders, presets, loudness, JSON results and error codes, headless CPU Vulkan"
    ),
    reference!(
        "performance",
        "GPU rendering cost model, Static, Instances, group effects, finding slow spans"
    ),
    reference!(
        "review",
        "Review comments in celesta-comments/: list_comments, anchors, replying and resolving"
    ),
    reference!("errors", "Error messages and warnings, and how to fix them"),
];

/// The topic's Markdown, or the table of contents without one.
pub fn read(topic: Option<&str>) -> Result<String, String> {
    let Some(name) = topic else {
        let mut index =
            String::from("# Celesta documentation\n\nCall read_docs with one of these topics:\n\n");
        for topic in TOPICS {
            index.push_str(&format!("- `{}` — {}\n", topic.name, topic.description));
        }
        return Ok(index);
    };
    match TOPICS.iter().find(|topic| topic.name == name) {
        Some(topic) if matches!(topic.name, "overview" | "celesta-from-remotion") => {
            Ok(without_front_matter(topic.markdown).to_owned())
        }
        Some(topic) => Ok(topic.markdown.to_owned()),
        None => Err(format!(
            "unknown topic {name:?}; topics are {}",
            TOPICS
                .iter()
                .map(|topic| topic.name)
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn without_front_matter(markdown: &str) -> &str {
    markdown
        .strip_prefix("---")
        .and_then(|rest| rest.split_once("\n---"))
        .map_or(markdown, |(_, body)| body.trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reference_is_a_topic() {
        let dir = concat!(env!("CELESTA_SKILL_DIR"), "/references");
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|extension| extension == "md") {
                let stem = path.file_stem().unwrap().to_str().unwrap();
                assert!(
                    TOPICS.iter().any(|topic| topic.name == stem),
                    "{stem}.md is not embedded in read_docs"
                );
            }
        }
        assert!(TOPICS.iter().any(|topic| topic.name == "overview"));
        assert!(
            TOPICS
                .iter()
                .any(|topic| topic.name == "celesta-from-remotion")
        );
    }

    #[test]
    fn overview_has_no_front_matter() {
        let overview = read(Some("overview")).unwrap();
        assert!(!overview.starts_with("---"), "{}", &overview[..40]);
        assert!(overview.starts_with("# Celesta"));
    }

    #[test]
    fn unknown_topics_name_the_valid_ones() {
        let error = read(Some("nope")).unwrap_err();
        assert!(error.contains("animation"), "{error}");
    }
}
