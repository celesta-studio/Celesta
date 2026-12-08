//! Audio sample-rate conversion, for the rare mix whose rate an audio
//! encoder refuses (Opus takes 48 kHz only).

use crate::error::MediaError;
use crate::types::AudioBuffer;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{
    Async, FixedAsync, Indexing, Resampler, SincInterpolationParameters, SincInterpolationType,
    WindowFunction,
};

/// Input frames the resampler takes at a time.
const CHUNK_FRAMES: usize = 1024;

/// Taps in the sinc interpolation filter.
const SINC_LEN: usize = 256;

/// `audio` at `sample_rate`: the same channels, `round(frames × to / from)`
/// frames, lined up with the input. The same rate returns a clone.
pub fn resample_audio(audio: &AudioBuffer, sample_rate: u32) -> Result<AudioBuffer, MediaError> {
    let channels = usize::from(audio.channels);
    if audio.sample_rate == 0 || sample_rate == 0 || channels == 0 {
        return Err(MediaError::InvalidAudioFormat {
            sample_rate: if audio.sample_rate == 0 {
                audio.sample_rate
            } else {
                sample_rate
            },
            channels: audio.channels,
        });
    }
    if audio.sample_rate == sample_rate {
        return Ok(audio.clone());
    }
    if !audio.samples.len().is_multiple_of(channels) {
        return Err(MediaError::InvalidAudioSampleCount {
            samples: audio.samples.len(),
            channels: audio.channels,
        });
    }
    let frames = audio.frame_count();
    if frames == 0 {
        return Ok(AudioBuffer {
            sample_rate,
            channels: audio.channels,
            samples: Vec::new(),
        });
    }
    let wanted =
        (frames as f64 * f64::from(sample_rate) / f64::from(audio.sample_rate)).round() as usize;
    let failed = |error: &dyn std::fmt::Display| {
        MediaError::Codec(format!("cannot resample the audio: {error}"))
    };
    let parameters = SincInterpolationParameters {
        sinc_len: SINC_LEN,
        f_cutoff: Some(0.95),
        oversampling_factor: 256,
        interpolation: SincInterpolationType::Linear,
        window: WindowFunction::BlackmanHarris2,
    };
    let ratio = f64::from(sample_rate) / f64::from(audio.sample_rate);
    let mut resampler = Async::<f32>::new_sinc(
        ratio,
        1.0,
        &parameters,
        CHUNK_FRAMES,
        channels,
        FixedAsync::Input,
    )
    .map_err(|error| failed(&error))?;

    // rubato's sinc resampler delays its output by `sinc_len / 2 × to / from
    // − 1` output frames. `output_delay` and `process_all` round that half
    // a sinc down instead and land up to a frame early, so the delay is cut
    // here, to the nearest frame, which leaves an impulse at input frame `n`
    // peaking at output frame `n × to / from`.
    let delay = (SINC_LEN as f64 / 2.0 * ratio - 1.0).round().max(0.0) as usize;
    let input =
        InterleavedSlice::new(&audio.samples, channels, frames).map_err(|error| failed(&error))?;
    let mut output: Vec<f32> = Vec::with_capacity((delay + wanted) * channels);
    let mut start = 0;
    // The whole chunks, the zero-padded tail, then silence until `wanted`
    // frames are past the delay.
    while output.len() < (delay + wanted) * channels {
        let next = resampler.input_frames_next();
        let indexing = Indexing {
            input_offset: start,
            output_offset: 0,
            partial_len: (frames - start < next).then_some(frames - start),
            active_channels_mask: None,
        };
        output.extend(
            resampler
                .process(&input, Some(&indexing))
                .map_err(|error| failed(&error))?
                .take_data(),
        );
        start += next.min(frames - start);
    }
    output.truncate((delay + wanted) * channels);
    output.drain(..delay * channels);
    Ok(AudioBuffer {
        sample_rate,
        channels: audio.channels,
        samples: output,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(sample_rate: u32, hertz: f32) -> AudioBuffer {
        let samples = (0..sample_rate)
            .flat_map(|frame| {
                let value =
                    (std::f32::consts::TAU * hertz * frame as f32 / sample_rate as f32).sin() * 0.5;
                [value, value]
            })
            .collect();
        AudioBuffer {
            sample_rate,
            channels: 2,
            samples,
        }
    }

    #[test]
    fn resampling_keeps_length_and_tone() {
        let resampled = resample_audio(&sine(44_100, 440.0), 48_000).unwrap();
        assert_eq!(resampled.sample_rate, 48_000);
        assert_eq!(resampled.channels, 2);
        assert_eq!(resampled.frame_count(), 48_000);
        assert!(
            resampled
                .samples
                .as_chunks::<2>()
                .0
                .iter()
                .all(|frame| frame[0] == frame[1])
        );
        let left: Vec<f32> = resampled.samples.iter().step_by(2).copied().collect();
        let crossings = left
            .windows(2)
            .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
            .count();
        assert!(crossings.abs_diff(880) <= 2, "{crossings} zero crossings");
    }

    #[test]
    fn no_frames_resample_to_no_frames() {
        let empty = AudioBuffer {
            sample_rate: 44_100,
            channels: 2,
            samples: Vec::new(),
        };
        let resampled = resample_audio(&empty, 48_000).unwrap();
        assert_eq!(resampled.sample_rate, 48_000);
        assert_eq!(resampled.channels, 2);
        assert!(resampled.samples.is_empty());
    }

    /// Ruling R8: the output is lined up with the input, once rubato's
    /// delay is cut from the front. An impulse at input frame `n` peaks
    /// within a frame of `n × to / from`: an output frame between 44.1 and
    /// 48 kHz and when downsampling, an input frame when upsampling by more,
    /// which trails by just under one (5 output frames from 8 to 48 kHz,
    /// 0.1 ms).
    #[test]
    fn an_impulse_stays_where_it_was() {
        let rates = [
            (44_100, 48_000),
            (48_000, 44_100),
            (96_000, 48_000),
            (48_000, 8_000),
            (16_000, 48_000),
            (8_000, 48_000),
        ];
        for (from, to) in rates {
            for n in [3_000usize, 5_001] {
                let mut samples = vec![0.0; from as usize];
                samples[n] = 1.0;
                let audio = AudioBuffer {
                    sample_rate: from,
                    channels: 1,
                    samples,
                };
                let resampled = resample_audio(&audio, to).unwrap();
                let peak = resampled
                    .samples
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .map(|(frame, _)| frame)
                    .unwrap();
                let ratio = f64::from(to) / f64::from(from);
                let expected = n as f64 * ratio;
                assert!(
                    (peak as f64 - expected).abs() <= ratio.max(1.0),
                    "{from} -> {to}: impulse at {n} peaks at {peak}, expected {expected}"
                );
            }
        }
    }

    #[test]
    fn the_same_rate_is_returned_as_is() {
        let audio = sine(48_000, 440.0);
        assert_eq!(resample_audio(&audio, 48_000).unwrap(), audio);
    }
}
