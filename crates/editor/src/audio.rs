use crate::audio_cache::{AudioCacheId, CachedAudio, DiskAudioCache};
use crate::meter::MasterLevels;
use crate::preview::AudioPreview;
use crate::problems::error_chain;
use crate::waveform::{clip_level_envelope, map_clip_waveform, waveform_peaks};
use crate::worker::LatestWorker;
use anyhow::Context as _;
use celesta_composition::{AudioClip, AudioGraph, Time};
use celesta_media::{
    AudioBuffer, AudioDecoder, MediaBackend, MediaError, mix_audio_graph_with_ducks_cancellable,
};
use celesta_remote::resolve_asset_path;
use gpui_kit::Pixels;
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, Player};
use std::collections::HashMap;
use std::num::{NonZeroU16, NonZeroU32};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) struct AudioMixRequest {
    pub(crate) graph: AudioGraph,
    pub(crate) asset_root: PathBuf,
    pub(crate) duration: Time,
}

pub(crate) type AudioMixResult = Result<AudioMixOutput, String>;

pub(crate) struct AudioMixOutput {
    pub(crate) clip_waveforms: HashMap<String, Vec<f32>>,
    pub(crate) clip_levels: HashMap<String, Vec<f32>>,
    pub(crate) master_levels: MasterLevels,
    pub(crate) buffer: AudioBuffer,
}

pub(crate) struct MasterVolumeDrag {
    pub(crate) pointer_x: Pixels,
    pub(crate) start_volume: f64,
    /// The slider's width in pixels, which spans 0–200 %.
    pub(crate) slider_width: f64,
}

#[derive(PartialEq, Eq, Hash)]
struct AudioCacheKey {
    path: PathBuf,
    sample_rate: u32,
    channels: u16,
}

struct SessionAudio {
    id: Option<AudioCacheId>,
    audio: CachedAudio,
}

pub(crate) struct AudioCache {
    entries: HashMap<AudioCacheKey, SessionAudio>,
    disk: DiskAudioCache,
}

impl AudioCache {
    pub(crate) fn new(disk: DiskAudioCache) -> Self {
        Self {
            entries: HashMap::new(),
            disk,
        }
    }

    fn clip_waveform(
        &self,
        path: &Path,
        sample_rate: u32,
        channels: u16,
        clip: &AudioClip,
    ) -> Option<Vec<f32>> {
        let key = AudioCacheKey {
            path: path.to_owned(),
            sample_rate,
            channels,
        };
        let entry = self.entries.get(&key)?;
        // The mixer skips muted clips, so their entries may be from an older mix.
        if clip.muted {
            let current = AudioCacheId::read(path, sample_rate, channels).ok()?;
            if entry.id != Some(current) {
                return None;
            }
        }
        let peaks = &entry.audio.waveform;
        let source_frames = entry.audio.buffer.frame_count();
        Some(map_clip_waveform(
            peaks,
            source_frames,
            sample_rate,
            clip,
            peaks.len(),
        ))
    }
}

struct CachedAudioDecoder<'a> {
    cache: &'a mut AudioCache,
    backend: MediaBackend,
}

impl AudioDecoder for CachedAudioDecoder<'_> {
    fn decode_audio(
        &mut self,
        path: &Path,
        sample_rate: u32,
        channels: u16,
    ) -> Result<AudioBuffer, MediaError> {
        let key = AudioCacheKey {
            path: path.to_owned(),
            sample_rate,
            channels,
        };
        let id = AudioCacheId::read(path, sample_rate, channels).ok();
        if let Some(id) = id
            && let Some(entry) = self.cache.entries.get(&key)
            && entry.id == Some(id)
        {
            return Ok(entry.audio.buffer.clone());
        }
        self.cache.entries.remove(&key);
        let cached = id.and_then(|id| self.cache.disk.load(id).ok().flatten());
        let audio = match cached {
            Some(audio) => audio,
            None => {
                let buffer = self.backend.decode_audio(path, sample_rate, channels)?;
                let waveform = waveform_peaks(&buffer, 512);
                let audio = CachedAudio { buffer, waveform };
                if let Some(id) = id {
                    let _ = self.cache.disk.store(id, &audio);
                }
                audio
            }
        };
        let buffer = audio.buffer.clone();
        self.cache.entries.insert(key, SessionAudio { id, audio });
        Ok(buffer)
    }
}

pub(crate) type AudioMixWorker = LatestWorker<AudioMixRequest, AudioMixResult>;

/// Mixes the graph and maps each clip's waveform and level onto it. A newer
/// request stops a running mix.
pub(crate) fn spawn_audio_mix() -> anyhow::Result<AudioMixWorker> {
    let mut cache = AudioCache::new(DiskAudioCache::standard());
    LatestWorker::spawn("audio mix", move |request: AudioMixRequest, job| {
        // Backends and plugins cache probes (including duration) by path.
        // Keep only the source-validated PCM and peaks across mixes.
        cache.mix(&request, MediaBackend::new(), || job.superseded())
    })
}

impl AudioCache {
    pub(crate) fn mix(
        &mut self,
        request: &AudioMixRequest,
        backend: MediaBackend,
        is_cancelled: impl FnMut() -> bool,
    ) -> AudioMixResult {
        mix_audio_graph_with_ducks_cancellable(
            &request.graph,
            &request.asset_root,
            request.duration,
            &mut CachedAudioDecoder {
                cache: self,
                backend,
            },
            is_cancelled,
        )
        .map(|(buffer, ducks)| {
            let mut clip_waveforms = HashMap::new();
            let mut clip_levels = HashMap::new();
            for (index, clip) in request.graph.clips.iter().enumerate() {
                let Some((clip_id, waveform)) = (|| {
                    // The mix above already downloaded any URL.
                    let path =
                        resolve_asset_path(&request.asset_root, &clip.asset.location).ok()?;
                    let waveform = self.clip_waveform(&path, request.graph.sample_rate, 2, clip)?;
                    let clip_id = clip
                        .id
                        .strip_suffix(":voice")
                        .unwrap_or(&clip.id)
                        .to_owned();
                    Some((clip_id, waveform))
                })() else {
                    continue;
                };
                if !clip.muted {
                    let duck = ducks[index].as_ref();
                    clip_levels.insert(clip_id.clone(), clip_level_envelope(&waveform, clip, duck));
                }
                clip_waveforms.insert(clip_id, waveform);
            }
            AudioMixOutput {
                clip_waveforms,
                clip_levels,
                master_levels: MasterLevels::from_buffer(&buffer),
                buffer,
            }
        })
        .map_err(|error| error_chain(&error))
    }
}

impl AudioPreview {
    pub(crate) fn from_buffer(buffer: AudioBuffer, volume: f64) -> anyhow::Result<Self> {
        let channels = NonZeroU16::new(buffer.channels).context("audio has zero channels")?;
        let sample_rate =
            NonZeroU32::new(buffer.sample_rate).context("audio has a zero sample rate")?;
        let source = SamplesBuffer::new(channels, sample_rate, buffer.samples);
        let device_sink = DeviceSinkBuilder::open_default_sink()?;
        let player = Player::connect_new(device_sink.mixer());
        let volume = volume as f32;
        player.set_volume(volume);
        player.append(source.clone());
        player.pause();
        Ok(Self {
            _device_sink: device_sink,
            player,
            source,
            volume,
        })
    }

    pub(crate) fn set_volume(&mut self, volume: f64) {
        self.volume = volume as f32;
        self.player.set_volume(self.volume);
    }

    pub(crate) fn seek(&mut self, time: Time, playing: bool) -> anyhow::Result<()> {
        self.player.stop();
        self.player = Player::connect_new(self._device_sink.mixer());
        self.player.set_volume(self.volume);
        self.player.append(self.source.clone());
        self.player.pause();
        let seconds = time.as_seconds()?.max(0.0);
        self.player.try_seek(Duration::from_secs_f64(seconds))?;
        if playing {
            self.player.play();
        }
        Ok(())
    }

    pub(crate) fn pause(&self) {
        self.player.pause();
    }
}
