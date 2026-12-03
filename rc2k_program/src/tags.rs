//! The records of each kind's input and output blocks, by tag.
//!
//! Tags are `0xKKNN`: the kind's code in the high byte, the record's number in the low. Inputs
//! have numbers below 0x80, outputs 0x80 and up. A record's contents are fields (`block::Fields`)
//! in the order given here. This is the first version of the course builder's records: a later
//! version of the kind adds records, it does not change these.

/// The records every program has, whatever its handlers.
pub mod general {
    /// Output of `rc2k_init`, once per handler the program registers: `u32` the handler's number
    /// (a `Kind`'s code: the handler of that job).
    pub const OUT_HANDLER: u16 = 0x0081;
}

/// The course builder's records (`Kind::CourseBuilder`).
pub mod course_builder {
    /// Input, once: `u32` the build revision the game asks for (a program that was written for an
    /// older one may refuse).
    pub const IN_REVISION: u16 = 0x0101;
    /// Input, once per stage of the rally in its order: `u32` place (the game's course number or
    /// the mod stage's number), `u8` direction (0 forwards, 1 backwards).
    pub const IN_STAGE: u16 = 0x0102;
    /// Input, once per setting the program asked for: `u8` name length, the name (text), `u8`
    /// kind (see `SETTING_*`), `i64` value (a bool is 0 or 1, a choice its number).
    pub const IN_SETTING: u16 = 0x0103;

    /// An `IN_SETTING`'s kinds.
    pub const SETTING_BOOL: u8 = 0;
    pub const SETTING_INT: u8 = 1;
    pub const SETTING_CHOICE: u8 = 2;

    /// Output, once: the course (a course file, plain or extended).
    pub const OUT_COURSE: u16 = 0x0181;
    /// Output, once per bank, in the bank's number: `u32` sky slot, then the stage preferences
    /// (their exact size).
    pub const OUT_BANK: u16 = 0x0182;
    /// Output, once: the sections, `u32` count then per section three `u32`: first checkpoint,
    /// last checkpoint, bank.
    pub const OUT_SECTIONS: u16 = 0x0183;
    /// Output, once: the timed places, `u32` count then per place `u8` role (see `ROLE_*`) and `u32`
    /// checkpoint.
    pub const OUT_PLACES: u16 = 0x0184;
    /// Output, once: the report's text (UTF-8, lines ended by a newline).
    pub const OUT_REPORT: u16 = 0x0185;

    /// An `OUT_PLACES` role: the start line.
    pub const ROLE_START: u8 = 0;
    /// A split.
    pub const ROLE_SPLIT: u8 = 1;
    /// The finish.
    pub const ROLE_FINISH: u8 = 2;
}

#[cfg(test)]
mod tests {
    use super::course_builder::*;
    use crate::kind::Kind;

    #[test]
    fn tags_carry_the_kind_and_split_inputs_from_outputs() {
        let kind = Kind::CourseBuilder.code() as u16;
        for tag in [IN_REVISION, IN_STAGE, IN_SETTING] {
            assert_eq!(tag >> 8, kind);
            assert!(tag & 0xFF < 0x80);
        }
        let outputs = [OUT_COURSE, OUT_BANK, OUT_SECTIONS, OUT_PLACES, OUT_REPORT];
        for (n, tag) in outputs.into_iter().enumerate() {
            assert_eq!(tag >> 8, kind);
            assert!(tag & 0xFF >= 0x80);
            assert!(!outputs[..n].contains(&tag));
        }
    }
}
