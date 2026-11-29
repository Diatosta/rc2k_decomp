//! Where the rear-view mirror's picture is while a card holds it: the stages the picture goes
//! through between the frame it is taken from and the texture the mirror is drawn with.
//!
//! The game takes the picture from the frame into a texture of its own (the capture), copies that
//! texture into the texture the mirror's slot names at the start of the next frame (the copy), and
//! loads the copy into the video texture the mirror is drawn from (the load). A card that keeps the
//! picture holds it in two textures, so that a capture never reaches the copy a load still reads.

use super::pixels::PixelFormat;

/// The masks of the colours (blue, green, red) of the 32-bit texture format the mirror's
/// textures are made in.
const PLAIN_COLOUR_MASKS: [u32; 3] = [0x0000_00FF, 0x0000_FF00, 0x00FF_0000];

/// The alpha's mask of a 32-bit texture format with an alpha.
const PLAIN_ALPHA_MASK: u32 = 0xFF00_0000;

/// Whether the game's way of taking the mirror's picture from a frame pixel (into the capture's
/// texture, `source`, then taken apart in the screen's format and put together in the copy's
/// texture's, `destination`) leaves each colour as it was and makes the alpha full: all three
/// formats lay their colours out as bytes (blue, green, red) of a 32-bit pixel, the copy's texture
/// with an alpha byte (the capture's texture may have none: the alpha is made full on the way).
/// Only then is the picture the same as the frame's pixels with their alpha made
/// full, which a card can make without the game's work.
pub fn is_plain_copy(
    screen: &PixelFormat,
    source: (&PixelFormat, u32),
    destination: (&PixelFormat, u32),
) -> bool {
    let colours_plain = |format: &PixelFormat| {
        format.rotations().is_some() && format.masks[..3] == PLAIN_COLOUR_MASKS
    };
    let (source, source_bytes) = source;
    let (destination, destination_bytes) = destination;
    colours_plain(screen)
        && colours_plain(source)
        && source_bytes == 4
        && colours_plain(destination)
        && destination.masks[3] == PLAIN_ALPHA_MASK
        && destination_bytes == 4
}

/// The two textures of a card's mirror picture, and what each holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MirrorStages<T: Copy> {
    /// The texture the last capture drew into.
    captured: T,
    /// The texture the last copy took.
    copied: T,
    /// Whether a capture has been made since the last copy.
    waiting: bool,
    /// Whether any copy has been made.
    has_copy: bool,
}

impl<T: Copy> MirrorStages<T> {
    /// Stages over two textures, neither holding a picture yet.
    pub fn new(first: T, second: T) -> Self {
        Self {
            captured: first,
            copied: second,
            waiting: false,
            has_copy: false,
        }
    }

    /// A capture: the texture to draw the frame's picture into.
    pub fn capture(&mut self) -> T {
        self.waiting = true;
        self.captured
    }

    /// The copy: what the last capture drew becomes the copy, unless it already is (a copy with
    /// no capture since leaves the copy as it was).
    pub fn copy(&mut self) {
        if self.waiting {
            std::mem::swap(&mut self.captured, &mut self.copied);
            self.waiting = false;
            self.has_copy = true;
        }
    }

    /// The texture a load reads, once a copy has been made.
    pub fn loaded(&self) -> Option<T> {
        self.has_copy.then_some(self.copied)
    }

    /// The two textures, to let go of.
    pub fn textures(&self) -> [T; 2] {
        [self.captured, self.copied]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 32-bit texture format with an alpha, and the 16-bit one.
    fn format(masks: [u32; 4]) -> PixelFormat {
        let (layout, _) = super::super::pixels::describe(masks, &[]);
        PixelFormat { layout, masks }
    }

    #[test]
    fn a_plain_copy_is_the_32_bit_format_all_through() {
        let texture = format([0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000]);
        let screen = format([0xFF, 0xFF00, 0xFF_0000, 0]);
        assert!(is_plain_copy(&screen, (&texture, 4), (&texture, 4)));
        // The capture's texture without an alpha.
        assert!(is_plain_copy(&screen, (&screen, 4), (&texture, 4)));
    }

    #[test]
    fn another_layout_or_size_is_not_a_plain_copy() {
        let texture = format([0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000]);
        let screen = format([0xFF, 0xFF00, 0xFF_0000, 0]);
        let swapped = format([0xFF_0000, 0xFF00, 0xFF, 0xFF00_0000]);
        let short = format([0x001F, 0x03E0, 0x7C00, 0x8000]);
        let gap = format([0xF0, 0xFF00, 0xFF_0000, 0xFF00_0000]);
        assert!(!is_plain_copy(&screen, (&swapped, 4), (&texture, 4)));
        assert!(!is_plain_copy(&screen, (&texture, 4), (&swapped, 4)));
        assert!(!is_plain_copy(&swapped, (&texture, 4), (&texture, 4)));
        assert!(!is_plain_copy(&screen, (&short, 2), (&texture, 4)));
        assert!(!is_plain_copy(&screen, (&texture, 4), (&short, 2)));
        assert!(!is_plain_copy(&screen, (&gap, 4), (&texture, 4)));
        assert!(!is_plain_copy(&screen, (&texture, 2), (&texture, 4)));
        // The copy's texture without an alpha keeps it zero.
        assert!(!is_plain_copy(&screen, (&texture, 4), (&screen, 4)));
    }

    #[test]
    fn nothing_is_loaded_before_a_copy() {
        let mut stages = MirrorStages::new('a', 'b');
        assert_eq!(stages.loaded(), None);
        stages.capture();
        assert_eq!(stages.loaded(), None);
    }

    #[test]
    fn a_copy_takes_the_capture_and_the_next_capture_leaves_it() {
        let mut stages = MirrorStages::new('a', 'b');
        let first = stages.capture();
        stages.copy();
        assert_eq!(stages.loaded(), Some(first));
        let second = stages.capture();
        assert_ne!(first, second);
        assert_eq!(stages.loaded(), Some(first));
        stages.copy();
        assert_eq!(stages.loaded(), Some(second));
    }

    #[test]
    fn a_copy_without_a_capture_keeps_the_copy() {
        let mut stages = MirrorStages::new('a', 'b');
        let first = stages.capture();
        stages.copy();
        stages.copy();
        assert_eq!(stages.loaded(), Some(first));
    }
}
