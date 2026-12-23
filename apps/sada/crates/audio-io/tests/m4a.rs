use sada_audio_io::{AudioBuffer, AudioError, BitDepth, EncodeOptions, FileFormat, decode, encode};

fn tone(channels: usize, rate: u32) -> AudioBuffer {
    let one: Vec<f32> = (0..rate).map(|i| 0.5 * (std::f32::consts::TAU * 440.0 * i as f32 / rate as f32).sin()).collect();
    AudioBuffer { sample_rate: rate, channels: vec![one; channels] }
}

#[test]
fn a_mix_reads_back_from_m4a() {
    let opts = EncodeOptions { format: FileFormat::Aac, bit_depth: BitDepth::Int16, dither: false, bwf: None };
    for (channels, rate) in [(1, 44_100), (2, 48_000)] {
        let bytes = encode(&tone(channels, rate), &opts).unwrap();
        assert_eq!(&bytes[4..8], b"ftyp");
        assert!(bytes.len() < 60_000, "{} bytes", bytes.len());
        let (info, back) = decode(&bytes, Some("m4a")).unwrap();
        assert_eq!((info.format, back.sample_rate, back.channels.len()), (FileFormat::Aac, rate, channels));
        let middle = &back.channels[0][rate as usize / 4..rate as usize / 2];
        let peak = middle.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!((0.45..0.56).contains(&peak), "peak {peak}");
        let crossings = middle.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((108..=112).contains(&crossings), "{crossings} in a quarter of a second");
    }
    assert!(matches!(encode(&tone(6, 48_000), &opts), Err(AudioError::Unsupported(_))));
}
