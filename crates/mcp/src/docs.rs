//! The Celesta skills' Markdown, embedded so the docs an agent reads
//! match the server it runs.

use std::path::{Component, Path};

use celesta_plugin_host::PluginSkill;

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

/// Whether `name` is a topic that comes with Celesta.
pub fn is_core_topic(name: &str) -> bool {
    TOPICS.iter().any(|topic| topic.name == name)
}

/// The topic's Markdown, or the table of contents without one. `plugins`
/// are the skills the project's lock brings.
#[cfg(test)]
pub fn read(topic: Option<&str>, plugins: &[PluginSkill]) -> Result<String, String> {
    read_with(topic, plugins, None)
}

/// [`read`], where `unreadable` is why the project's plugin skills could
/// not be read, said in the index in place of the list.
pub fn read_with(
    topic: Option<&str>,
    plugins: &[PluginSkill],
    unreadable: Option<&str>,
) -> Result<String, String> {
    let Some(name) = topic else {
        let mut index =
            String::from("# Celesta documentation\n\nCall read_docs with one of these topics:\n\n");
        for topic in TOPICS {
            index.push_str(&format!("- `{}` — {}\n", topic.name, topic.description));
        }
        if let Some(error) = unreadable {
            index.push_str(&format!(
                "\n## Plugin skills\n\nPlugin skills could not be read: {error}\n"
            ));
        } else if !plugins.is_empty() {
            index.push_str("\n## Plugin skills\n\n");
            for skill in plugins {
                index.push_str(&format!(
                    "- `{}` — {}\n",
                    topic_name(skill),
                    skill.info.description
                ));
            }
        }
        return Ok(index);
    };
    if let Some(topic) = TOPICS.iter().find(|topic| topic.name == name) {
        return Ok(
            if matches!(topic.name, "overview" | "celesta-from-remotion") {
                strip_front_matter(topic.markdown).to_owned()
            } else {
                topic.markdown.to_owned()
            },
        );
    }
    plugin_topic(name, plugins).ok_or_else(|| {
        let names = TOPICS
            .iter()
            .map(|topic| topic.name.to_owned())
            .chain(plugins.iter().map(topic_name))
            .collect::<Vec<_>>()
            .join(", ");
        format!("unknown topic {name:?}; topics are {names}")
    })
}

/// A skill's topic: its name, or `plugin:<name>` when a core topic has it.
fn topic_name(skill: &PluginSkill) -> String {
    let name = &skill.info.name;
    if is_core_topic(name) {
        format!("plugin:{name}")
    } else {
        name.clone()
    }
}

/// A plugin skill's `SKILL.md` (`<name>`) or one of its Markdown files
/// (`<name>/<path>`). `None` for anything else, including a path that leaves
/// the skill's folder.
fn plugin_topic(name: &str, plugins: &[PluginSkill]) -> Option<String> {
    let (skill_name, path) = match name.split_once('/') {
        Some((skill, path)) => (skill, Some(path)),
        None => (name, None),
    };
    let skill = plugins
        .iter()
        .find(|skill| topic_name(skill) == skill_name)?;
    let Some(path) = path else {
        let text = read_inside(&skill.dir, Path::new("SKILL.md"))?;
        return Some(strip_front_matter(&text).to_owned());
    };
    let relative = Path::new(path);
    if relative
        .extension()
        .is_none_or(|extension| extension != "md")
        || !relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    {
        return None;
    }
    read_inside(&skill.dir, relative)
}

/// The text of `relative` in `dir`, when the file it resolves to (links
/// followed) is inside `dir`.
fn read_inside(dir: &Path, relative: &Path) -> Option<String> {
    let dir = dir.canonicalize().ok()?;
    let file = dir.join(relative).canonicalize().ok()?;
    if !file.starts_with(&dir) {
        return None;
    }
    std::fs::read_to_string(file).ok()
}

/// `text` without a leading `---` … `---` block.
fn strip_front_matter(text: &str) -> &str {
    text.strip_prefix("---")
        .and_then(|rest| rest.split_once("\n---"))
        .map_or(text, |(_, body)| body.trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;
    use celesta_plugin_host::SkillInfo;

    #[test]
    fn every_reference_is_a_topic() {
        let dir = concat!(env!("CELESTA_SKILL_DIR"), "/references");
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|extension| extension == "md") {
                let stem = path.file_stem().unwrap().to_str().unwrap();
                // The VRM plugin lives in its own repository and ships its
                // own skill, which read_docs serves once it is installed.
                if stem == "vrm" {
                    continue;
                }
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
        let overview = read(Some("overview"), &[]).unwrap();
        assert!(!overview.starts_with("---"), "{}", &overview[..40]);
        assert!(overview.starts_with("# Celesta"));
    }

    #[test]
    fn unknown_topics_name_the_valid_ones() {
        let error = read(Some("nope"), &[]).unwrap_err();
        assert!(error.contains("animation"), "{error}");
    }

    fn plugin_skill(root: &Path, name: &str, description: &str, body: &str) -> PluginSkill {
        let dir = root.join(name);
        std::fs::create_dir_all(dir.join("references")).unwrap();
        std::fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: {description}\n---\n{body}"),
        )
        .unwrap();
        std::fs::write(dir.join("references/api.md"), "# API\n").unwrap();
        PluginSkill {
            plugin: "voicevox".to_owned(),
            version: "1.0.0".parse().unwrap(),
            info: SkillInfo {
                name: name.to_owned(),
                description: description.to_owned(),
            },
            dir,
        }
    }

    #[test]
    fn index_lists_plugin_skills() {
        let t = tempfile::tempdir().unwrap();
        let skill = plugin_skill(t.path(), "celesta-voicevox", "Speak with VOICEVOX", "# V\n");
        let index = read(None, &[skill]).unwrap();
        assert!(index.contains("- `animation` — "), "{index}");
        let (core, plugins) = index.split_once("## Plugin skills").unwrap();
        assert!(core.contains("`overview`"));
        assert!(
            plugins.contains("- `celesta-voicevox` — Speak with VOICEVOX"),
            "{plugins}"
        );
        assert!(!read(None, &[]).unwrap().contains("## Plugin skills"));
    }

    #[test]
    fn reads_a_plugin_skill_without_front_matter() {
        let t = tempfile::tempdir().unwrap();
        let skill = plugin_skill(t.path(), "celesta-voicevox", "d", "# VOICEVOX\n\nText.\n");
        let text = read(Some("celesta-voicevox"), &[skill]).unwrap();
        assert!(text.starts_with("# VOICEVOX"), "{text}");
        assert!(!text.contains("description:"));
    }

    #[test]
    fn reads_a_file_inside_a_skill() {
        let t = tempfile::tempdir().unwrap();
        let skill = plugin_skill(t.path(), "celesta-voicevox", "d", "# V\n");
        let text = read(Some("celesta-voicevox/references/api.md"), &[skill]).unwrap();
        assert_eq!(text, "# API\n");
    }

    #[test]
    fn a_path_leaving_the_skill_is_unknown() {
        let t = tempfile::tempdir().unwrap();
        let skill = plugin_skill(t.path(), "celesta-voicevox", "d", "# V\n");
        std::fs::write(t.path().join("secret.md"), "secret").unwrap();
        std::fs::write(t.path().join("celesta-voicevox/notes.txt"), "x").unwrap();
        let outside = t.path().join("secret.md");
        let mut topics = vec![
            "celesta-voicevox/../secret.md".to_owned(),
            "celesta-voicevox//etc/passwd.md".to_owned(),
            format!("celesta-voicevox/{}", outside.display()),
            "celesta-voicevox/notes.txt".to_owned(),
            "celesta-voicevox/missing.md".to_owned(),
        ];
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, t.path().join("celesta-voicevox/link.md"))
                .unwrap();
            topics.push("celesta-voicevox/link.md".to_owned());
        }
        let reference = read(Some("no-such-topic"), std::slice::from_ref(&skill)).unwrap_err();
        for topic in topics {
            let error = read(Some(&topic), std::slice::from_ref(&skill)).unwrap_err();
            assert!(error.starts_with("unknown topic"), "{topic}: {error}");
            assert_eq!(
                error.replace(&format!("{topic:?}"), "X"),
                reference.replace("\"no-such-topic\"", "X"),
                "{topic}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_skill_md_leaving_the_skill_is_unknown() {
        let t = tempfile::tempdir().unwrap();
        let skill = plugin_skill(t.path(), "celesta-voicevox", "d", "# V\n");
        let outside = t.path().join("secret.md");
        std::fs::write(&outside, "---\nname: x\ndescription: d\n---\nsecret").unwrap();
        std::fs::remove_file(skill.dir.join("SKILL.md")).unwrap();
        std::os::unix::fs::symlink(&outside, skill.dir.join("SKILL.md")).unwrap();
        let skills = std::slice::from_ref(&skill);
        let error = read(Some("celesta-voicevox"), skills).unwrap_err();
        let reference = read(Some("no-such-topic"), skills).unwrap_err();
        assert_eq!(
            error.replace("\"celesta-voicevox\"", "X"),
            reference.replace("\"no-such-topic\"", "X")
        );
        assert!(!error.contains("secret"), "{error}");

        // A link that stays inside the skill still reads.
        std::fs::write(skill.dir.join("real.md"), "# Real\n").unwrap();
        std::fs::remove_file(skill.dir.join("SKILL.md")).unwrap();
        std::os::unix::fs::symlink("real.md", skill.dir.join("SKILL.md")).unwrap();
        assert_eq!(read(Some("celesta-voicevox"), skills).unwrap(), "# Real\n");
    }

    #[test]
    fn a_skill_named_like_a_core_topic_is_prefixed() {
        let t = tempfile::tempdir().unwrap();
        let skill = plugin_skill(t.path(), "animation", "Plugin animation", "# Plugin\n");
        let plugins = [skill];
        let index = read(None, &plugins).unwrap();
        assert!(
            index.contains("- `plugin:animation` — Plugin animation"),
            "{index}"
        );
        assert!(!index.contains("- `animation` — Plugin"));
        assert_eq!(
            read(Some("plugin:animation"), &plugins).unwrap(),
            "# Plugin\n"
        );
        assert_eq!(
            read(Some("plugin:animation/references/api.md"), &plugins).unwrap(),
            "# API\n"
        );
        assert_eq!(
            read(Some("animation"), &plugins).unwrap(),
            read(Some("animation"), &[]).unwrap()
        );
    }

    #[test]
    fn an_unreadable_lock_is_said_in_the_index() {
        let index = read_with(None, &[], Some("celesta.lock is not a Celesta lock")).unwrap();
        assert!(
            index.contains("Plugin skills could not be read: celesta.lock is not a Celesta lock"),
            "{index}"
        );
    }
}
