//! A mod's speech (a series' or a screen's words, played as the game streams its co-driver's):
//! which WAVE files the game plays as one.

use crate::race::car_media::wave_facts;

/// The rates a speech may have, in samples a second.
const RATES: std::ops::RangeInclusive<u32> = 8_000..=48_000;

/// Why a sound whose first bytes are `head` and whose size is `bytes` cannot be a speech of at
/// most `most` bytes; none when it can be one: a PCM WAVE, mono, 16 bits, 8000 to 48000 samples
/// a second, with samples.
pub fn check_speech(head: &[u8], bytes: u64, most: u64) -> Result<(), String> {
    if bytes > most {
        return Err(format!("it is {bytes} bytes; a speech is at most {most}"));
    }
    let (frames, rate, channels, bits) = wave_facts(head)?;
    if channels != 1 || bits != 16 {
        return Err(format!(
            "it has {channels} channel(s) of {bits} bits; a speech is mono, 16 bits"
        ));
    }
    if !RATES.contains(&rate) {
        return Err(format!(
            "its rate is {rate} Hz; a speech is {} to {} Hz",
            RATES.start(),
            RATES.end()
        ));
    }
    if frames == 0 {
        return Err("it holds no samples".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAVE head: `channels` of `bits` at `rate`, with `frames` frames of data.
    fn head(channels: u16, rate: u32, bits: u16, frames: u32) -> Vec<u8> {
        let frame = u32::from(channels) * u32::from(bits / 8);
        let mut h = Vec::new();
        h.extend_from_slice(b"RIFF");
        h.extend_from_slice(&(36 + frames * frame).to_le_bytes());
        h.extend_from_slice(b"WAVEfmt ");
        h.extend_from_slice(&16u32.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&channels.to_le_bytes());
        h.extend_from_slice(&rate.to_le_bytes());
        h.extend_from_slice(&(rate * frame).to_le_bytes());
        h.extend_from_slice(&(frame as u16).to_le_bytes());
        h.extend_from_slice(&bits.to_le_bytes());
        h.extend_from_slice(b"data");
        h.extend_from_slice(&(frames * frame).to_le_bytes());
        h
    }

    #[test]
    fn a_speech_is_a_mono_16_bit_wave_of_a_rate_the_game_plays_within_its_size() {
        assert_eq!(check_speech(&head(1, 22_050, 16, 100), 300, 1000), Ok(()));
        assert!(check_speech(&head(2, 22_050, 16, 100), 500, 1000).is_err());
        assert!(check_speech(&head(1, 22_050, 8, 100), 200, 1000).is_err());
        assert!(check_speech(&head(1, 4_000, 16, 100), 300, 1000).is_err());
        assert!(check_speech(&head(1, 22_050, 16, 0), 44, 1000).is_err());
        assert!(check_speech(&head(1, 22_050, 16, 100), 1001, 1000).is_err());
        assert!(check_speech(b"RIFF....AVI ", 12, 1000).is_err());
    }
}
