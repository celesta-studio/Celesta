//! What `GpuRenderer::textures` keeps after a frame has been prepared.
//!
//! Content that leaves for a few frames and comes back (a PSD character's
//! mouth and blink states, a looping slideshow, blinking text) is drawn from
//! the texture it left, rather than uploaded and mipmapped again.
use crate::texture::CachedTexture;
use std::collections::HashMap;

/// How many bytes of texels, and how many textures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Amount {
    pub(crate) bytes: u64,
    pub(crate) entries: usize,
}

impl Amount {
    fn fits(self, limit: Self) -> bool {
        self.bytes <= limit.bytes && self.entries <= limit.entries
    }

    fn add(&mut self, texture: &CachedTexture) {
        self.bytes += texture.bytes;
        self.entries += 1;
    }

    fn remove(&mut self, texture: &CachedTexture) {
        self.bytes -= texture.bytes;
        self.entries -= 1;
    }
}

/// The most a renderer's cached textures hold, the ones the current frame
/// uses included: the cache then takes the larger of this and what the frame
/// needs, and a frame that needs more keeps nothing else.
///
/// The figures are provisional: chosen, not measured on a small GPU. 256 MiB
/// is some seventeen 1200x2400 portraits with their mipmaps. The entry limit
/// is for small textures, which cost a driver more than their texels, and
/// bounds what `evict` looks through each frame. Each `GpuRenderer` has a
/// cache of its own.
pub(crate) const TEXTURE_BUDGET: Amount = Amount {
    bytes: 256 << 20,
    entries: 1024,
};

/// The most of [`TEXTURE_BUDGET`] kept for textures that only one frame has
/// drawn. Animated text and an SVG that scales bring a new one every frame
/// and never return to it: without a limit of their own they would push out
/// the ones that do come back. Provisional too.
pub(crate) const ONE_OFF_BUDGET: Amount = Amount {
    bytes: 64 << 20,
    entries: 256,
};

/// The two limits, as a field so that tests can lower them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextureLimits {
    pub(crate) all: Amount,
    pub(crate) one_off: Amount,
}

impl Default for TextureLimits {
    fn default() -> Self {
        Self {
            all: TEXTURE_BUDGET,
            one_off: ONE_OFF_BUDGET,
        }
    }
}

/// The bytes `texture`'s texels take, every mip level included. What the
/// driver adds to align or pad it is not known.
pub(crate) fn texture_bytes(texture: &wgpu::Texture) -> u64 {
    let texel = texture
        .format()
        .block_copy_size(None)
        .expect("layer textures have a color format");
    (0..texture.mip_level_count())
        .map(|level| {
            let width = (texture.width() >> level).max(1);
            let height = (texture.height() >> level).max(1);
            u64::from(width) * u64::from(height) * u64::from(texel)
        })
        .sum()
}

/// Drops the least recently used of `textures` until they fit `limits`:
/// first of those only one frame drew, then of all. The ones `generation`,
/// the frame being prepared, uses always stay.
pub(crate) fn evict(
    textures: &mut HashMap<String, CachedTexture>,
    limits: TextureLimits,
    generation: u64,
) {
    let (mut all, mut one_off) = (Amount::default(), Amount::default());
    for texture in textures.values() {
        all.add(texture);
        if !texture.reused && texture.last_used != generation {
            one_off.add(texture);
        }
    }
    if all.fits(limits.all) && one_off.fits(limits.one_off) {
        return;
    }
    let mut idle: Vec<(&String, &CachedTexture)> = textures
        .iter()
        .filter(|(_, texture)| texture.last_used != generation)
        .collect();
    idle.sort_unstable_by_key(|(_, texture)| texture.last_used);
    let mut dropped: Vec<String> = Vec::new();
    idle.retain(|(key, texture)| {
        if texture.reused || one_off.fits(limits.one_off) {
            return true;
        }
        one_off.remove(texture);
        all.remove(texture);
        dropped.push((*key).clone());
        false
    });
    for (key, texture) in idle {
        if all.fits(limits.all) {
            break;
        }
        all.remove(texture);
        dropped.push(key.clone());
    }
    for key in dropped {
        textures.remove(&key);
    }
}
