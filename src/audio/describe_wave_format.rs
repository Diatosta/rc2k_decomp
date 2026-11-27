//! The wave format of a sample's buffer from the format word and the frequency: samples a second
//! the frequency shifted right by the format's four low bits, channels and bits from tables by the
//! format's bits 8 .. 11 and 4 .. 7 (none: fatal error), block align and bytes a second from
//! those.

use crate::audio::own::AudioOwn;
use crate::errors::{FatalError, Refused};
use rc2k_core::audio::samples::WaveFormat;

/// The wave format of `format` at `frequency`.
pub fn wave_format(state: &AudioOwn, format: u32, frequency: u32) -> Result<WaveFormat, Refused> {
    use crate::audio::samples::flags;
    use rc2k_core::audio::samples::FormatError;
    let bits = flags(&state.vars().sample_bits_flags);
    let channels = flags(&state.vars().sample_channel_flags);
    rc2k_core::audio::samples::wave_format(format, frequency, &bits, &channels).map_err(|e| {
        let code = match e {
            FormatError::Channels => 0x80A2_8541,
            FormatError::Bits => 0x80A2_8542,
        };
        FatalError { code, message: "" }.into()
    })
}

/// The format as the sound output's.
pub(super) fn sound_format(w: &WaveFormat) -> crate::platform::sound::Format {
    crate::platform::sound::Format {
        channels: u32::from(w.channels),
        bits: u32::from(w.bits),
        rate: w.samples_per_second,
    }
}
