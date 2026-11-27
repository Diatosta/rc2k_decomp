//! Copies a voice's sample data into its buffer: only for a voice with a buffer of its own (none
//! shared). The data is written over the buffer from its start; a buffer that cannot be written
//! is left as it is.

use crate::audio::own::AudioOwn;
use crate::audio::voices::*;
use crate::errors::{BadInput, Refused};

/// Fills the voice's buffer.
pub fn fill_buffer(state: &AudioOwn, v: &Voice) -> Result<(), Refused> {
    use crate::platform::sound as output;
    use rc2k_core::audio::buffers::fills;
    let Some(buffer) = v.buffer.filter(|_| fills(v)) else {
        return Ok(());
    };
    let Ok(ring) = output::ring(buffer, 0, v.length) else {
        return Ok(());
    };
    // The data's bytes for each part of the ring.
    let (first, second) = ring.data_ranges();
    let copies: Vec<Vec<u8>> = std::iter::once(first)
        .chain(second)
        .map(|range| {
            state.sample_data.with_data(v.data, |data| {
                data.get(range.start as usize..range.end as usize)
                    .map(<[u8]>::to_vec)
                    .ok_or(BadInput("a voice's sound past its memory"))
            })?
        })
        .collect::<Result<_, _>>()?;
    output::write(buffer, ring, |a, b| {
        a.copy_from_slice(&copies[0]);
        if let Some(c) = copies.get(1) {
            b.copy_from_slice(c);
        }
    })
    .map_err(|_| BadInput("a part that is not the buffer's"))?;
    Ok(())
}
