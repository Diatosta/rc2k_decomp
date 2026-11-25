//! The replay frame `replay_block`'s two marks
//! (`block_cameras`[frame]`, 8 bytes) into `block` ...

use crate::errors::BadInput;
use crate::race::owner::Race;
use crate::race::viewer_buffers_store::ViewerBuffers;

/// The two marks at byte `at` of the cameras. The original does not hold the frame to the
/// table's 0x708: past it the marks are the fields that follow the cameras in the viewer's
/// buffers, in order, to the record's end.
fn marks_at(buffers: &ViewerBuffers, at: usize) -> Result<[u32; 2], BadInput> {
    let runs: [&[u32]; 12] = [
        &buffers.block_cameras,
        std::slice::from_ref(&buffers.undo_blocks),
        &buffers.undo_places,
        &buffers.undo_cameras,
        std::slice::from_ref(&buffers.mark_in),
        std::slice::from_ref(&buffers.mark_out),
        std::slice::from_ref(&buffers.camera_edit),
        std::slice::from_ref(&buffers.clip_blocks),
        &buffers.clip_places,
        &buffers.clip_cameras,
        std::slice::from_ref(&buffers.from_file),
        std::slice::from_ref(&buffers.to_file),
    ];
    let mut bytes = [0; 8];
    for (k, out) in bytes.iter_mut().enumerate() {
        let byte = at
            .checked_add(k)
            .ok_or(BadInput("a byte past the fields of its record"))?;
        *out = word_at(&runs, byte / 4)?.to_le_bytes()[byte % 4];
    }
    Ok([
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
    ])
}

/// Dword `n` of `runs` laid end to end; past the last is refused, and logged.
fn word_at(runs: &[&[u32]], n: usize) -> Result<u32, BadInput> {
    let mut rest = n;
    for run in runs {
        if let Some(&word) = run.get(rest) {
            return Ok(word);
        }
        rest -= run.len();
    }
    crate::memory::host_hooks::log(&format!(
        "pointers: a replay frame's marks: dword {n}, past the {} dwords listed",
        n - rest
    ));
    Err(BadInput("a dword past the fields of its record"))
}

pub fn replay_frame_marks(race: &Race) -> Result<(), BadInput> {
    let replay = &race.replay;
    let at = rc2k_core::drive::replay_frames::marks_offset(replay.replay_view().replay_block.get());
    let marks = marks_at(&race.viewer_buffers(), at as usize)?;
    race.viewer_buffers_mut().block[..2].copy_from_slice(&marks);
    Ok(())
}
