//! AV1's codec string, `av01.<profile>.<level><tier>.<bit depth>` as the
//! AV1 ISOBMFF binding and WebCodecs spell it, read from the sequence header
//! OBU libsvtav1 gives as extradata (or from an `av1C` record).

use celesta_media::MediaError;

/// The OBU type of a sequence header.
const OBU_SEQUENCE_HEADER: u8 = 1;

fn malformed(what: &str) -> MediaError {
    MediaError::Codec(format!("the AV1 encoder gave {what}"))
}

/// Reads bits most significant first, as the AV1 specification's `f(n)`.
struct Bits<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl Bits<'_> {
    fn read(&mut self, count: u32) -> Result<u32, MediaError> {
        let mut value = 0u32;
        for _ in 0..count {
            let byte = self
                .bytes
                .get(self.position / 8)
                .ok_or_else(|| malformed("a truncated sequence header"))?;
            let bit = (byte >> (7 - self.position % 8)) & 1;
            value = (value << 1) | u32::from(bit);
            self.position += 1;
        }
        Ok(value)
    }

    fn flag(&mut self) -> Result<bool, MediaError> {
        Ok(self.read(1)? == 1)
    }

    /// The specification's `uvlc()`; only skipped here.
    fn skip_uvlc(&mut self) -> Result<(), MediaError> {
        let mut leading_zeros = 0;
        while !self.flag()? {
            leading_zeros += 1;
        }
        if leading_zeros < 32 {
            self.read(leading_zeros)?;
        }
        Ok(())
    }
}

/// The codec string of the stream `extradata` configures, whose samples are
/// `bit_depth` bits: the profile, the level, and the tier of its first
/// operating point.
pub(crate) fn codec_string(extradata: &[u8], bit_depth: u8) -> Result<String, MediaError> {
    let (profile, level, high_tier) = match extradata {
        // An `av1C` record: its marker and version, then the fields.
        [0x81, first, second, ..] => (first >> 5, first & 0x1F, second >> 7 == 1),
        _ => sequence_header(extradata)?,
    };
    Ok(format!(
        "av01.{profile}.{level:02}{}.{bit_depth:02}",
        if high_tier { 'H' } else { 'M' }
    ))
}

/// The payload of the sequence header among `obus`, which may also hold
/// metadata OBUs, each with its size unless it is the last.
fn sequence_header_payload(mut obus: &[u8]) -> Result<&[u8], MediaError> {
    let truncated = || malformed("a truncated OBU");
    while let Some(&header) = obus.first() {
        let mut start = 1 + usize::from(header & 0x04 != 0);
        let size = if header & 0x02 != 0 {
            // LEB128, at most eight bytes.
            let mut size = 0u64;
            for index in 0..8 {
                let byte = *obus.get(start).ok_or_else(truncated)?;
                start += 1;
                size |= u64::from(byte & 0x7F) << (7 * index);
                if byte & 0x80 == 0 {
                    break;
                }
            }
            usize::try_from(size).map_err(|_| truncated())?
        } else {
            obus.len().saturating_sub(start)
        };
        let end = start.checked_add(size).ok_or_else(truncated)?;
        let payload = obus.get(start..end).ok_or_else(truncated)?;
        if (header >> 3) & 0x0F == OBU_SEQUENCE_HEADER {
            return Ok(payload);
        }
        obus = &obus[end..];
    }
    Err(malformed("no sequence header"))
}

/// The profile, the first operating point's level, and whether it is the
/// high tier, from the sequence header among `obus`.
fn sequence_header(obus: &[u8]) -> Result<(u8, u8, bool), MediaError> {
    let mut bits = Bits {
        bytes: sequence_header_payload(obus)?,
        position: 0,
    };
    let profile = bits.read(3)? as u8;
    let _still_picture = bits.flag()?;
    if bits.flag()? {
        // reduced_still_picture_header: one level, the main tier.
        return Ok((profile, bits.read(5)? as u8, false));
    }
    if bits.flag()? {
        // timing_info(): num_units_in_display_tick, time_scale, and
        // equal_picture_interval with its num_ticks_per_picture_minus_1.
        bits.read(32)?;
        bits.read(32)?;
        if bits.flag()? {
            bits.skip_uvlc()?;
        }
        if bits.flag()? {
            // decoder_model_info(): buffer_delay_length_minus_1,
            // num_units_in_decoding_tick, buffer_removal_time_length_minus_1,
            // and frame_presentation_time_length_minus_1.
            bits.read(5)?;
            bits.read(32)?;
            bits.read(10)?;
        }
    }
    // initial_display_delay_present_flag, operating_points_cnt_minus_1, and
    // the first operating point's idc; its level and tier come next, before
    // its decoder model.
    bits.read(1 + 5 + 12)?;
    let level = bits.read(5)? as u8;
    let high_tier = level > 7 && bits.flag()?;
    Ok((profile, level, high_tier))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sequence header OBU with a size field around `payload`.
    fn obu(payload: &[u8]) -> Vec<u8> {
        let mut obu = vec![0x0A, payload.len() as u8];
        obu.extend_from_slice(payload);
        obu
    }

    #[test]
    fn reads_the_first_operating_point() {
        // Profile 0, no timing info, one operating point (idc 0) at level 8
        // (4.0) and the main tier: 000 0 0 0 0 00000 000000000000 01000 0.
        let payload = [0, 0, 0, 0b0100_0000];
        assert_eq!(codec_string(&obu(&payload), 8).unwrap(), "av01.0.08M.08");
        // The same at level 9 (4.1) and the high tier: ... 01001 1.
        let payload = [0, 0, 0, 0b0100_1100];
        assert_eq!(codec_string(&obu(&payload), 8).unwrap(), "av01.0.09H.08");
    }

    #[test]
    fn skips_timing_info() {
        // Profile 1, timing info with an equal picture interval whose uvlc is
        // `1` (0), no decoder model, then level 31 at the main tier.
        let mut bits = String::from("001" /* profile */);
        bits += "0" /* still */;
        bits += "0" /* reduced */;
        bits += "1" /* timing_info_present */;
        bits += &"0".repeat(31);
        bits += "1" /* num_units_in_display_tick = 1 */;
        bits += &"0".repeat(31);
        bits += "1" /* time_scale = 1 */;
        bits += "1" /* equal_picture_interval */;
        bits += "1" /* uvlc 0 */;
        bits += "0" /* decoder_model_info_present */;
        bits += "0" /* initial_display_delay_present */;
        bits += "00000" /* operating_points_cnt_minus_1 */;
        bits += "000000000000" /* idc */;
        bits += "11111" /* level 31 */;
        bits += "0" /* tier */;
        while bits.len() % 8 != 0 {
            bits.push('0');
        }
        let payload: Vec<u8> = bits
            .as_bytes()
            .chunks(8)
            .map(|chunk| u8::from_str_radix(std::str::from_utf8(chunk).unwrap(), 2).unwrap())
            .collect();
        assert_eq!(codec_string(&obu(&payload), 10).unwrap(), "av01.1.31M.10");
    }

    #[test]
    fn reads_a_reduced_still_picture_header() {
        // Profile 0, still, reduced, level 5: 000 1 1 00101.
        let payload = [0b0001_1001, 0b0100_0000];
        assert_eq!(codec_string(&obu(&payload), 8).unwrap(), "av01.0.05M.08");
    }

    #[test]
    fn reads_an_av1c_record() {
        // Profile 0, level 13, high tier, then the sequence header.
        let record = [0x81, 13, 0x80, 0x00, 0x0A, 0x00];
        assert_eq!(codec_string(&record, 8).unwrap(), "av01.0.13H.08");
    }

    #[test]
    fn skips_obus_before_the_sequence_header() {
        // A metadata OBU (type 5) of two bytes first.
        let mut obus = vec![0x2A, 2, 0xAA, 0xBB];
        obus.extend(obu(&[0, 0, 0, 0b0100_0000]));
        assert_eq!(codec_string(&obus, 8).unwrap(), "av01.0.08M.08");
    }

    #[test]
    fn refuses_other_extradata() {
        assert!(codec_string(&[], 8).is_err());
        // A temporal delimiter OBU.
        assert!(codec_string(&[0x12, 0x00], 8).is_err());
        assert!(codec_string(&obu(&[0x00]), 8).is_err());
        // A size past the end.
        assert!(codec_string(&[0x0A, 9, 0], 8).is_err());
    }
}
