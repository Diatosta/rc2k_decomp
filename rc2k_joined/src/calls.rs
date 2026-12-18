//! The co-driver's calls where the stages are joined. A stage's pace notes end with a call at its
//! finish line (the code `FINISH_CALL`, at the checkpoint the course flags as the timed finish),
//! which says the stage is ending; in a connected rally only the last stage's finish is the
//! drive's end, so the other stages' finish calls are taken out. Everything else the notes hold
//! (the corners and hazards up to the finish line) is kept, and no stage's start has a call.

use super::course::{CourseImage, FaceBytes};

/// The face bytes of a checkpoint's eight pace-note slots, in the order the notes read them.
const SLOT_BYTES: [usize; 8] = [0x28, 0x29, 0x2A, 0x2B, 0x19, 0x1A, 0x1B, 0x20];
/// The face byte that is a checkpoint's timed kind (2: a start line, a split or the finish).
const TIMED_KIND: usize = 0x26;
/// The pace-note code of the finish call: a compound note (the join word, then "finish") that
/// every stage of the game's rallies has in the slots of its finish checkpoint.
pub const FINISH_CALL: u8 = 0x2F;

/// Takes the finish call out of the stage's last timed checkpoint along `chain`; how many
/// calls were taken out (0 when the stage has none there).
pub fn drop_finish_call(image: &mut CourseImage, chain: &[usize]) -> usize {
    let Some(&finish) = chain
        .iter()
        .rev()
        .find(|&&face| image.faces[face][TIMED_KIND] == 2)
    else {
        return 0;
    };
    let face: &mut FaceBytes = &mut image.faces[finish];
    let mut dropped = 0;
    for at in SLOT_BYTES {
        if face[at] == FINISH_CALL {
            face[at] = 0;
            dropped += 1;
        }
    }
    dropped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::FACE;

    fn image(faces: Vec<FaceBytes>) -> CourseImage {
        CourseImage {
            header: [0; crate::course::HEADER],
            points: Vec::new(),
            faces,
            origin: Vec::new(),
            pictures: Default::default(),
        }
    }

    fn checkpoint(kind: u8, slots: &[(usize, u8)]) -> FaceBytes {
        let mut face = [0u8; FACE];
        face[TIMED_KIND] = kind;
        for &(at, code) in slots {
            face[at] = code;
        }
        face
    }

    #[test]
    fn only_the_last_timed_checkpoints_finish_call_goes() {
        let mut stage = image(vec![
            checkpoint(2, &[(0x28, FINISH_CALL)]), // a split with the same code: kept
            checkpoint(0, &[(0x28, 0x64)]),
            checkpoint(2, &[(0x28, FINISH_CALL), (0x29, 0x64)]),
            checkpoint(0, &[]),
        ]);
        let chain = [0, 1, 2, 3];
        assert_eq!(drop_finish_call(&mut stage, &chain), 1);
        assert_eq!(stage.faces[0][0x28], FINISH_CALL);
        assert_eq!(stage.faces[1][0x28], 0x64);
        // The note's end stays, a lone end being skipped by the walk.
        assert_eq!((stage.faces[2][0x28], stage.faces[2][0x29]), (0, 0x64));
    }

    #[test]
    fn a_stage_without_the_call_is_left_alone() {
        let mut stage = image(vec![checkpoint(2, &[(0x28, 0x64)])]);
        assert_eq!(drop_finish_call(&mut stage, &[0]), 0);
        assert_eq!(stage.faces[0][0x28], 0x64);
    }
}
