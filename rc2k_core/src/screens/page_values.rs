//! What the front-end pages copy into their work values before they are drawn: the audio
//! settings, the stage options' texts and the picked player's controller setting.

#[cfg(test)]
use crate::audio::modes::AudioChoices;
use crate::audio::modes::AudioOptions;
use crate::menu::player::Player;

/// The advanced audio page's three work values (`MenuOptions.audio_quality`, `.dolby`,
/// `.channels`) from the options as last applied.
pub fn audio_page(options: &AudioOptions) -> [u32; 3] {
    let a = options.applied;
    [a.quality, a.dolby, a.channels]
}

/// The stage options page's items 1 and 2: their strings by the two switches (1:
/// the first string).
pub fn stage_options_items(first: u32, second: u32) -> (u32, u32) {
    (
        if first == 1 { 0x19C } else { 0x19B },
        if second == 1 { 0x19E } else { 0x19D },
    )
}

/// The stage options page's caption: string 0x4FC, or the next one with the caption choice on.
pub fn stage_options_caption(caption_choice: bool) -> u32 {
    0x4FC + u32::from(caption_choice)
}

/// The stage pages' line (`<label> <n>/6: <track>`) may fill at most this much of its
/// buffer, its NUL with it.
pub const STAGE_LINE_ROOM: usize = 0x100;

/// The setting the controller pages copy from the player picked: one dword and a run of 0x2C
/// bytes.
pub(crate) const PICKED_LEN: usize = 0x2C;

impl Player {
    /// `pick_player_n`'s copy.
    pub fn picked(&self) -> (u32, [u8; PICKED_LEN]) {
        (self.controller, self.bindings.to_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio() {
        let o = AudioOptions {
            applied: AudioChoices {
                quality: 1,
                channels: 2,
                dolby: 3,
            },
            ..AudioOptions::default()
        };
        assert_eq!(audio_page(&o), [1, 3, 2]);
    }

    #[test]
    fn items() {
        assert_eq!(stage_options_items(1, 0), (0x19C, 0x19D));
        assert_eq!(stage_options_items(2, 1), (0x19B, 0x19E));
        assert_eq!(stage_options_caption(false), 0x4FC);
        assert_eq!(stage_options_caption(true), 0x4FD);
    }

    #[test]
    fn picked() {
        let mut bytes = [0u8; std::mem::size_of::<Player>()];
        for (n, b) in bytes.iter_mut().enumerate() {
            *b = n as u8;
        }
        let p: Player = unsafe { std::mem::transmute(bytes) };
        let (value, copy) = p.picked();
        assert_eq!(value, u32::from_le_bytes([0x2C, 0x2D, 0x2E, 0x2F]));
        assert_eq!(copy[0], 0x50);
        assert_eq!(copy[PICKED_LEN - 1], 0x7B);
    }
}
