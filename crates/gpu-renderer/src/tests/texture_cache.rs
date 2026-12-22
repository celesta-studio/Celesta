//! What `GpuRenderer::textures` keeps between frames (`texture_cache`):
//! content that comes back is not uploaded again, within a budget, and every
//! frame's pixels stay the ones a fresh renderer draws.

use super::*;
use crate::texture_cache::{Amount, TextureLimits, texture_bytes};

/// The bytes of a `seeded_image`'s texture: 2x2 texels, and the 1x1 level.
const SEEDED_BYTES: u64 = (4 + 1) * 4;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/assets")
        .join(name)
}

fn layer(id: &str, content: LayerContent) -> Layer {
    Layer {
        id: id.to_owned(),
        transform: EvaluatedTransform {
            position: Point { x: 120.0, y: 160.0 },
            ..EvaluatedTransform::default()
        },
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        effects: Default::default(),
        content,
    }
}

fn asset(id: &str, path: &Path) -> ResolvedAsset {
    ResolvedAsset {
        id: id.to_owned(),
        location: AssetLocation::File {
            path: path.to_string_lossy().into_owned(),
        },
    }
}

/// The lip-sync PSD at `path` with one mouth shown.
fn talking(path: &Path, mouth: &str) -> Scene {
    let mut scene = empty_scene(240, 320);
    scene.layers.push(layer(
        "portrait",
        LayerContent::Psd {
            asset: asset("portrait", path),
            visible_layers: ["body/base", "face/eyes/open"].map(str::to_owned).to_vec(),
            enabled_layers: vec![format!("face/mouth/{mouth}")],
            disabled_layers: Vec::new(),
        },
    ));
    scene
}

fn image(path: &Path) -> Scene {
    let mut scene = empty_scene(240, 320);
    scene.layers.push(layer(
        "logo",
        LayerContent::Image {
            asset: asset("logo", path),
            width: None,
            height: None,
            fit: None,
            animation: None,
        },
    ));
    scene
}

/// A scene of `seeded_image`s, one per id.
fn images(renderer: &mut GpuRenderer, ids: &[&str]) -> Scene {
    let mut scene = empty_scene(4, 2);
    scene.layers = ids
        .iter()
        .map(|id| seeded_image(renderer, id, 1.0, [255, 0, 0, 255]))
        .collect();
    scene
}

fn label(text: &str) -> Layer {
    text_saying("label", text, Point { x: 4.0, y: 4.0 }, None)
}

/// The ids of the seeded images that are cached, sorted.
fn cached_images(renderer: &GpuRenderer) -> Vec<String> {
    let mut ids: Vec<String> = renderer
        .textures
        .keys()
        .filter_map(|key| key.strip_prefix("image\0"))
        .map(|key| key.split('\0').next().unwrap().to_owned())
        .collect();
    ids.sort();
    ids
}

const UNLIMITED: Amount = Amount {
    bytes: u64::MAX,
    entries: usize::MAX,
};

#[test]
fn a_talking_psd_uploads_each_mouth_once() {
    let path = fixture("lipsync-fixture.psd");
    let mouths = ["closed", "a", "closed", "i", "o", "a"];
    // One renderer at a time: a test holds the GPU lock while it has one.
    let fresh: Vec<GpuFrame> = {
        let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
            return;
        };
        mouths
            .iter()
            .map(|mouth| {
                renderer.textures.clear();
                renderer.render(&talking(&path, mouth)).unwrap()
            })
            .collect()
    };
    assert_ne!(fresh[0], fresh[1], "the mouths look different");
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    for cycle in 0..3 {
        for (mouth, fresh) in mouths.iter().zip(&fresh) {
            let frame = renderer.render(&talking(&path, mouth)).unwrap();
            assert!(frame == *fresh, "mouth {mouth} in cycle {cycle}");
        }
    }
    assert_eq!(renderer.texture_uploads.entries, 4);
}

#[test]
fn blinking_text_is_rasterized_once() {
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    let mut shown = empty_scene(120, 40);
    shown.layers.push(label("REC"));
    let first = renderer.render(&shown).unwrap();
    for _ in 0..3 {
        renderer.render(&empty_scene(120, 40)).unwrap();
        assert_eq!(renderer.render(&shown).unwrap(), first);
    }
    assert_eq!(renderer.texture_uploads.entries, 1);
}

/// Text on a plane is measured from its texture once it has one: a plane
/// that comes back must be laid out as on its first frame.
#[test]
fn text_coming_back_on_a_plane_draws_as_it_first_did() {
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    let mut text = label("Turning\ntext");
    text.transform.perspective = Some(400.0);
    text.transform.rotation_y = 35.0;
    let mut shown = empty_scene(240, 120);
    shown.layers.push(text);
    let first = renderer.render(&shown).unwrap();
    renderer.render(&empty_scene(240, 120)).unwrap();
    assert_eq!(renderer.render(&shown).unwrap(), first);
}

#[test]
fn a_texture_s_bytes_count_every_mip_level() {
    let Some(renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    let image = DecodedImage::new(5, 3, vec![255; 5 * 3 * 4]).unwrap();
    let bytes = |mipmaps| texture_bytes(&renderer.upload_texture(&image, mipmaps)._texture);
    assert_eq!(bytes(false), 5 * 3 * 4);
    // 5x3, 2x1, 1x1.
    assert_eq!(bytes(true), (15 + 2 + 1) * 4);
}

#[test]
fn the_least_recently_used_textures_go_first_past_the_budget() {
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    for all in [
        Amount {
            bytes: 3 * SEEDED_BYTES,
            entries: usize::MAX,
        },
        Amount {
            bytes: u64::MAX,
            entries: 3,
        },
    ] {
        renderer.textures.clear();
        renderer.texture_limits = TextureLimits {
            all,
            one_off: UNLIMITED,
        };
        for ids in [["a"], ["b"], ["c"], ["a"], ["d"]] {
            let scene = images(&mut renderer, &ids);
            renderer.render(&scene).unwrap();
            assert!(renderer.textures.len() <= 3);
        }
        // `b` was used longest ago; `a` was used again since.
        assert_eq!(cached_images(&renderer), ["a", "c", "d"]);
    }
}

#[test]
fn a_frame_over_the_budget_keeps_its_own_textures_and_no_others() {
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    renderer.texture_limits.all.bytes = 2 * SEEDED_BYTES;
    let other = images(&mut renderer, &["other"]);
    renderer.render(&other).unwrap();
    let scene = images(&mut renderer, &["a", "b", "c"]);
    let first = renderer.render(&scene).unwrap();
    assert_eq!(cached_images(&renderer), ["a", "b", "c"]);
    let uploads = renderer.texture_uploads.entries;
    assert_eq!(renderer.render(&scene).unwrap(), first);
    assert_eq!(renderer.texture_uploads.entries, uploads);
}

#[test]
fn one_off_text_does_not_push_out_a_texture_that_comes_back() {
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    // Room for the image and a few labels, by the count of all of them:
    // the labels alone would fill it several times between two uses.
    renderer.texture_limits = TextureLimits {
        all: Amount {
            bytes: u64::MAX,
            entries: 8,
        },
        one_off: Amount {
            bytes: u64::MAX,
            entries: 3,
        },
    };
    let mouth = images(&mut renderer, &["mouth"]);
    renderer.render(&mouth).unwrap();
    renderer.render(&mouth).unwrap();
    for frame in 0..60 {
        let mut scene = if frame % 20 == 19 {
            mouth.clone()
        } else {
            empty_scene(4, 2)
        };
        scene.layers.push(label(&format!("{frame:03}")));
        renderer.render(&scene).unwrap();
        // The image, the frame's own label, and the one-off ones before it.
        assert!(renderer.textures.len() <= 1 + 1 + 3);
    }
    // The image once, and each label once.
    assert_eq!(renderer.texture_uploads.entries, 1 + 60);
}

#[test]
fn an_image_s_old_texture_goes_when_its_file_changes() {
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("logo.png");
    let drawn =
        |renderer: &mut GpuRenderer| pixel_at(&renderer.render(&image(&path)).unwrap(), 120, 160);
    write_solid_png(&path, [255, 0, 0, 255], 0);
    assert_eq!(drawn(&mut renderer), [255, 0, 0, 255]);
    renderer.render(&empty_scene(240, 320)).unwrap();
    assert_eq!(cached_images(&renderer), ["logo"]);

    write_solid_png(&path, [0, 255, 0, 255], 10);
    assert_eq!(drawn(&mut renderer), [0, 255, 0, 255]);
    assert_eq!(cached_images(&renderer), ["logo"]);
}

#[test]
fn a_psd_read_again_does_not_draw_its_old_texture() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("portrait.psd");
    let old = std::fs::read(fixture("lipsync-fixture.psd")).unwrap();
    std::fs::write(&path, &old).unwrap();
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    let before = renderer.render(&talking(&path, "a")).unwrap();

    // `PsdSources` reads the file again only once it has dropped it for its
    // own budget. The new file has the same layers and size, other pixels.
    renderer.render(&empty_scene(240, 320)).unwrap();
    // Every layer at half its opacity, which follows its blend mode.
    let mut new = old;
    for at in 0..new.len() - 8 {
        if new[at..].starts_with(b"8BIMnorm") {
            new[at + 8] /= 2;
        }
    }
    std::fs::write(&path, &new).unwrap();
    renderer.psd_sources = Default::default();
    let after = renderer.render(&talking(&path, "a")).unwrap();
    assert_eq!(renderer.textures.len(), 1);

    renderer.textures.clear();
    assert_eq!(renderer.render(&talking(&path, "a")).unwrap(), after);
    assert_eq!(renderer.texture_uploads.entries, 3);
    assert!(before != after, "both files draw alike: this tests nothing");
}

#[test]
fn text_layouts_are_bounded_by_count() {
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    let limit = crate::text::MAX_TEXT_SIZES;
    let scene = |range: std::ops::Range<usize>| {
        let mut scene = empty_scene(8, 8);
        scene.layers = range.map(|index| label(&index.to_string())).collect();
        scene
    };
    renderer.render(&scene(0..limit - 1)).unwrap();
    renderer.render(&scene(limit..limit + 1)).unwrap();
    assert_eq!(renderer.text_sizes.len(), limit);
    renderer.render(&scene(limit + 1..limit + 3)).unwrap();
    assert_eq!(renderer.text_sizes.len(), 2);
}
