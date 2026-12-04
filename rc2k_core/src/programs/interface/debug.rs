//! The reply of `debug.section`: a title, buttons and marks, checked against their limits and
//! texts. The checkpoints are checked by the host that knows the race (`DebugSection::fit`).

use super::open_block;
use crate::programs::Refusal;
use rc2k_program::debug::DebugSection;
use rc2k_program::limits::MAX_INTERFACE_OUTPUT_BYTES;
use rc2k_program::tags::interface as tag;

/// Checks a program's section. Refused: more bytes than the limit, a record that is not one of a
/// section's, and what `DebugSection::read` refuses.
pub fn decode_debug_section(bytes: &[u8]) -> Result<DebugSection, Refusal> {
    let block = open_block(bytes, MAX_INTERFACE_OUTPUT_BYTES, tag::DEBUG_TAGS)?;
    DebugSection::read(&block).map_err(Refusal::new)
}

/// Drops from `section` the buttons and marks at a checkpoint the race does not have (`checkpoints`
/// of them, from 0), and says how many were dropped.
pub fn fit_to_race(section: &mut DebugSection, checkpoints: u32) -> usize {
    let before = section.buttons.len() + section.marks.len();
    section.buttons.retain(|b| b.checkpoint < checkpoints);
    section.marks.retain(|m| m.checkpoint < checkpoints);
    before - section.buttons.len() - section.marks.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::debug::{DebugButton, DebugMark};

    #[test]
    fn a_section_is_read_and_cut_to_the_race() {
        let section = DebugSection {
            title: "Joins".into(),
            buttons: vec![
                DebugButton {
                    label: "a".into(),
                    checkpoint: 3,
                },
                DebugButton {
                    label: "b".into(),
                    checkpoint: 30,
                },
            ],
            marks: vec![DebugMark {
                label: "m".into(),
                checkpoint: 4,
                color: [1, 2, 3, 4],
            }],
        };
        let mut read = decode_debug_section(&section.block().unwrap()).unwrap();
        assert_eq!(read, section);
        assert_eq!(fit_to_race(&mut read, 10), 1);
        assert_eq!(read.buttons.len(), 1);
        assert!(decode_debug_section(&[1, 2]).is_err());
        let other = rc2k_program::block::BlockWriter::new();
        let mut other = other;
        other.record(tag::OUT_DRAW_RECT, &[]).unwrap();
        assert!(decode_debug_section(&other.finish()).is_err());
    }
}
