//! M4A (AAC-LC in MP4), what phones and messaging apps play: the encoder and the MP4 writer are
//! Monteer's.

use std::io::Cursor;

use monteer_aac::{Encoder, EncoderConfig};
use monteer_isobmff::{Brand, Mp4Writer, SampleEntry, TrackConfig, WriteSample, WriterOptions};

use crate::{AudioBuffer, AudioError, Result};

/// Samples in an AAC frame.
const FRAME: u32 = 1024;
/// Bits a second for each channel: 256 kb/s in stereo.
const CHANNEL_RATE: u32 = 128_000;

pub(crate) fn encode(buf: &AudioBuffer) -> Result<Vec<u8>> {
    let channels = buf.channels.len();
    if buf.frames() == 0 || channels == 0 {
        return Err(AudioError::Encode("nothing to encode".into()));
    }
    if channels > 2 {
        return Err(AudioError::Unsupported("M4A is written in mono or stereo: fold the mix down to stereo".into()));
    }
    let fail = |e: String| AudioError::Encode(e);
    let mut enc = Encoder::new(EncoderConfig::cbr(buf.sample_rate, channels, CHANNEL_RATE * channels as u32)).map_err(|e| fail(e.to_string()))?;
    let clamped: Vec<Vec<f32>> = buf.channels.iter().map(|c| c.iter().map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 }).collect()).collect();
    let planes: Vec<&[f32]> = clamped.iter().map(Vec::as_slice).collect();
    let mut units = enc.encode(&planes);
    units.extend(enc.flush());

    let mut mux = Mp4Writer::new(Cursor::new(Vec::new()), WriterOptions::new(Brand::Mp4)).map_err(|e| fail(e.to_string()))?;
    let mut track = TrackConfig::new(SampleEntry::aac(enc.audio_specific_config(), channels as u32, buf.sample_rate), buf.sample_rate);
    // The encoder's first samples are its run-up, not the sound.
    track.media_start = Some(i64::from(enc.priming_samples()));
    let track = mux.add_track(track).map_err(|e| fail(e.to_string()))?;
    for unit in &units {
        mux.write_sample(track, WriteSample { data: unit, duration: FRAME, composition_offset: 0, is_sync: true }).map_err(|e| fail(e.to_string()))?;
    }
    Ok(mux.finish_faststart().map_err(|e| fail(e.to_string()))?.into_inner())
}
