//! The textures between the game's memory and the GPU backends: which textures the game has
//! changed (`TextureChanges`), a noted texture's pixels read and converted to bytes of
//! 0xAARRGGBB, and `TextureStore`, the one rule for what a backend holds of them and what it is
//! to bring up for a flush.

use super::{TextureId, TextureMap, TextureNote};
use rc2k_core::draw_calls::pixel::usual_alpha_fill;
use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The textures changed since a GPU last asked, by their ids.
#[derive(Default)]
struct TextureChanges {
    /// Written: what a GPU holds of them is to be brought up again.
    written: HashSet<TextureId>,
    /// Gone (their memory given back): what a GPU holds of them is to be let go.
    gone: HashSet<TextureId>,
}

impl TextureChanges {
    fn note(&mut self, pixels: TextureId, gone: bool) {
        if gone {
            self.written.remove(&pixels);
            self.gone.insert(pixels);
        } else if !self.gone.contains(&pixels) {
            self.written.insert(pixels);
        }
    }
}

static CHANGED_TEXTURES: Mutex<Option<TextureChanges>> = Mutex::new(None);

/// Whether the software renderer keeps smaller levels of textures (`software`): only then are
/// the textures' changes kept for it (they tell it which levels are stale).
static LEVELS_KEPT: AtomicBool = AtomicBool::new(false);

static LEVEL_CHANGES: Mutex<Vec<TextureId>> = Mutex::new(Vec::new());

/// From now on the textures' changes are kept for the software renderer's smaller levels.
pub(crate) fn keep_level_changes() {
    LEVELS_KEPT.store(true, Relaxed);
}

/// The textures written or gone since the last call (when `keep_level_changes` was called).
pub(crate) fn take_level_changes() -> Vec<TextureId> {
    std::mem::take(&mut *LEVEL_CHANGES.lock().unwrap())
}

fn note_texture_change(pixels: TextureId, gone: bool) {
    if LEVELS_KEPT.load(Relaxed) {
        LEVEL_CHANGES.lock().unwrap().push(pixels);
    }
    if super::gpu_running() {
        CHANGED_TEXTURES
            .lock()
            .unwrap()
            .get_or_insert_default()
            .note(pixels, gone);
    }
}

/// The texture `pixels` is being written.
pub fn texture_written(pixels: TextureId) {
    note_texture_change(pixels, false);
}

/// The texture `pixels` is gone: its memory has been given back.
pub fn texture_gone(pixels: TextureId) {
    note_texture_change(pixels, true);
}

/// The changes kept are dropped (no GPU backend is left to ask for them).
#[cfg_attr(
    handheld,
    allow(dead_code, reason = "the handheld's GPU is never given up")
)]
pub(super) fn forget_changes() {
    *CHANGED_TEXTURES.lock().unwrap() = None;
}

fn take_changed_textures() -> TextureChanges {
    CHANGED_TEXTURES.lock().unwrap().take().unwrap_or_default()
}

/// A texture a backend holds: its size, whether the game has written it since it was brought
/// up, and the backend's own handle on it.
pub(super) struct Held<T> {
    pub size: (usize, usize),
    /// The game's memory for it has changed: what is held is to be brought up again.
    pub stale: bool,
    #[cfg_attr(
        handheld,
        allow(
            dead_code,
            reason = "only the Vulkan backend keeps a handle of its own"
        )
    )]
    pub gpu: T,
}

impl<T> Held<T> {
    /// A texture just brought up, of `size`.
    pub fn fresh(size: (usize, usize), gpu: T) -> Self {
        Held {
            size,
            stale: false,
            gpu,
        }
    }
}

/// What one backend holds of the game's textures, by id, and the rule for what a flush is to
/// bring up: a texture not held, written since, or held at another size. `T` is what the
/// backend keeps for each (its GPU texture; nothing for the GL's game side, whose cache
/// lives on the GL's thread).
pub(super) struct TextureStore<T> {
    held: TextureMap<Held<T>>,
}

impl<T> Default for TextureStore<T> {
    fn default() -> Self {
        TextureStore {
            held: TextureMap::default(),
        }
    }
}

impl<T> TextureStore<T> {
    /// What the game changed since the last call taken in: written textures are marked stale,
    /// and those whose memory is gone are removed and handed back, to be let go.
    pub fn take_changes(&mut self) -> Vec<(TextureId, Held<T>)> {
        let changes = take_changed_textures();
        for pixels in changes.written {
            if let Some(held) = self.held.get_mut(&pixels) {
                held.stale = true;
            }
        }
        changes
            .gone
            .into_iter()
            .filter_map(|pixels| self.held.remove(&pixels).map(|held| (pixels, held)))
            .collect()
    }

    /// Whether the texture `note` names is to be brought up: it is not held, is stale, or is
    /// held at another size.
    pub fn needs_bring_up(&self, note: &TextureNote) -> bool {
        !self
            .held
            .get(&note.pixels)
            .is_some_and(|held| !held.stale && held.size == (note.width, note.height))
    }

    /// The notes among `notes` that are to be brought up, each with its whole picture
    /// (`texture_as_bgra`), in order.
    pub fn bring_up_list<'a>(
        &self,
        notes: impl IntoIterator<Item = &'a TextureNote>,
    ) -> Vec<(TextureNote, Vec<u8>)> {
        notes
            .into_iter()
            .filter(|note| self.needs_bring_up(note))
            .map(|note| (*note, texture_as_bgra(note)))
            .collect()
    }

    /// Whether a texture of `size` is held under `pixels` (stale or not).
    #[cfg_attr(
        handheld,
        allow(dead_code, reason = "only the Vulkan backend reads its textures back")
    )]
    pub fn holds_size(&self, pixels: TextureId, size: (usize, usize)) -> bool {
        self.held.get(&pixels).is_some_and(|held| held.size == size)
    }

    #[cfg_attr(
        handheld,
        allow(dead_code, reason = "only the Vulkan backend reads its textures back")
    )]
    pub fn get(&self, pixels: &TextureId) -> Option<&Held<T>> {
        self.held.get(pixels)
    }

    #[cfg_attr(
        handheld,
        allow(dead_code, reason = "only the Vulkan backend reads its textures back")
    )]
    pub fn get_mut(&mut self, pixels: &TextureId) -> Option<&mut Held<T>> {
        self.held.get_mut(pixels)
    }

    /// `held` taken in under `pixels`; what it replaces is handed back.
    pub fn insert(&mut self, pixels: TextureId, held: Held<T>) -> Option<Held<T>> {
        self.held.insert(pixels, held)
    }

    /// Every texture held, handed out and forgotten.
    #[cfg_attr(
        handheld,
        allow(dead_code, reason = "only the Vulkan backend reads its textures back")
    )]
    pub fn drain(&mut self) -> impl Iterator<Item = Held<T>> {
        self.held.drain().map(|(_, held)| held)
    }
}

/// A noted texture's bytes (`note.len` of them). A level that is gone while a fan still names it
/// ends the program.
pub(crate) fn noted_bytes<'a>(note: &TextureNote) -> &'a [u8] {
    // SAFETY: `level_bytes`' promise. The noted fans are drawn (the rasteriser's tiles, the
    // GPU's uploads, the dumps) only inside `draw_calls::fans::noted::flush`'s drawing, on the game's thread
    // with its drawing threads joined before it returns, and the slices are dropped with that
    // drawing (`'a` does not bind them: the callers' discipline). Every write to a level's
    // pixels and every letting go of one flushes the noted drawing that reads it first
    // (`lock_surface`, `hold_texture`, `copy_screen_to_system_texture`, `allocate_textures_now`
    // before `make_texture` replaces a level, `release_all_textures`), so neither meets a
    // slice that is still drawn from.
    unsafe { crate::draw_calls::texture_store::levels::level_bytes(note.pixels) }.unwrap_or_else(
        || {
            crate::fatal::raise::end(
                "a texture's pixels",
                crate::errors::BadInput("a noted texture's level is gone"),
            )
        },
    )
}

/// A texture's pixels as bytes of 0xAARRGGBB, its rows without gaps.
pub(crate) fn texture_as_bgra(note: &TextureNote) -> Vec<u8> {
    pixels_as_bgra(noted_bytes(note), note)
}

/// `pixels`, laid out as `note` says, as bytes of 0xAARRGGBB, its rows without gaps. A pixel
/// past the end of `pixels` counts as zero bits.
fn pixels_as_bgra(pixels: &[u8], note: &TextureNote) -> Vec<u8> {
    let mut out = Vec::with_capacity(note.width * note.height * 4);
    // How a pixel's raw bits become 0xAARRGGBB (`rasteriser::to_argb`), worked out once.
    enum Convert {
        /// A 16-bit format: its table.
        Table(std::sync::Arc<Vec<u32>>),
        /// 32 bits already laid out as 0xAARRGGBB (or with no alpha, which is made full).
        Same {
            alpha: u32,
        },
        Masks,
    }
    let m = note.masks;
    let convert = if note.bytes == 2 {
        Convert::Table(crate::render::rasteriser::table_for(&m))
    } else if let Some(alpha) = usual_alpha_fill(note.bytes, &m) {
        Convert::Same { alpha }
    } else {
        Convert::Masks
    };
    for y in 0..note.height {
        let start = y * note.pitch;
        // A whole row inside the pixels, in one of the two usual layouts: converted as a run.
        let row = pixels.get(start..start + note.width * note.bytes);
        match (row, &convert) {
            (Some(row), Convert::Table(table)) => {
                for pixel in row.as_chunks::<2>().0 {
                    let argb = table[u16::from_le_bytes(*pixel) as usize & 0xFFFF];
                    out.extend_from_slice(&argb.to_le_bytes());
                }
            }
            (Some(row), Convert::Same { alpha }) => {
                for pixel in row.as_chunks::<4>().0 {
                    let argb = u32::from_le_bytes(*pixel) | alpha;
                    out.extend_from_slice(&argb.to_le_bytes());
                }
            }
            // Any other layout, or a row that runs past the pixels: pixel by pixel.
            _ => {
                for x in 0..note.width {
                    let at = start + x * note.bytes;
                    let mut raw = [0u8; 4];
                    if let Some(from) = pixels.get(at..at + note.bytes) {
                        raw[..note.bytes].copy_from_slice(from);
                    }
                    let pixel = u32::from_le_bytes(raw);
                    let argb = match &convert {
                        Convert::Table(table) => table[pixel as usize & 0xFFFF],
                        Convert::Same { alpha } => pixel | alpha,
                        Convert::Masks => crate::render::rasteriser::to_argb(pixel, &m),
                    };
                    out.extend_from_slice(&argb.to_le_bytes());
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The upload's conversion gives what `rasteriser::to_argb` gives for every pixel, in
    /// each layout the fast paths take and one they do not.
    #[test]
    fn texture_conversion_matches_the_masks() {
        let layouts: [(usize, [u32; 4]); 5] = [
            (2, [0x001F, 0x07E0, 0xF800, 0]),
            (2, [0x000F, 0x00F0, 0x0F00, 0xF000]),
            (4, [0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000]),
            (4, [0xFF, 0xFF00, 0xFF_0000, 0]),
            (4, [0xFF, 0xFF00, 0xFF_0000, 0x8000_0000]),
        ];
        for (bytes, masks) in layouts {
            let (width, height) = (16usize, 16usize);
            let mut state = 0x1234_5678u32;
            let raw: Vec<u8> = (0..width * height * bytes)
                .map(|_| {
                    state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (state >> 24) as u8
                })
                .collect();
            let id = crate::draw_calls::texture_store::levels::test_level(raw.clone());
            let note = super::TextureNote {
                pixels: id,
                len: raw.len(),
                width,
                height,
                pitch: width * bytes,
                bytes,
                masks,
            };
            let got = super::texture_as_bgra(&note);
            for (n, chunk) in raw.chunks_exact(bytes).enumerate() {
                let mut word = [0u8; 4];
                word[..bytes].copy_from_slice(chunk);
                let want = crate::render::rasteriser::to_argb(u32::from_le_bytes(word), &masks);
                assert_eq!(
                    got[n * 4..n * 4 + 4],
                    want.to_le_bytes(),
                    "{bytes} {masks:x?} {n}"
                );
            }
        }
    }

    /// Rows with a gap after them are read at the pitch, and pixels past the end of the bytes
    /// (a last row cut short) count as zero bits, in every layout.
    #[test]
    fn texture_conversion_follows_the_pitch_and_a_short_end() {
        let layouts: [(usize, [u32; 4]); 4] = [
            (2, [0x001F, 0x07E0, 0xF800, 0]),
            (4, [0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000]),
            (4, [0xFF, 0xFF00, 0xFF_0000, 0]),
            (4, [0xFF, 0xFF00, 0xFF_0000, 0x8000_0000]),
        ];
        for (bytes, masks) in layouts {
            let (width, height) = (5usize, 4usize);
            let pitch = width * bytes + 6;
            let mut state = 0x9E37_79B9u32;
            // The last row lacks its last pixel and a byte of the one before.
            let raw: Vec<u8> = (0..pitch * (height - 1) + (width - 1) * bytes - 1)
                .map(|_| {
                    state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (state >> 24) as u8
                })
                .collect();
            let note = super::TextureNote {
                pixels: TextureId {
                    surface: 0,
                    serial: 0,
                },
                len: raw.len(),
                width,
                height,
                pitch,
                bytes,
                masks,
            };
            let got = super::pixels_as_bgra(&raw, &note);
            assert_eq!(got.len(), width * height * 4);
            for y in 0..height {
                for x in 0..width {
                    let at = y * pitch + x * bytes;
                    let mut word = [0u8; 4];
                    if let Some(from) = raw.get(at..at + bytes) {
                        word[..bytes].copy_from_slice(from);
                    }
                    let want = crate::render::rasteriser::to_argb(u32::from_le_bytes(word), &masks);
                    let n = y * width + x;
                    assert_eq!(
                        got[n * 4..n * 4 + 4],
                        want.to_le_bytes(),
                        "{bytes} {masks:x?} {x} {y}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_texture_gone_is_not_also_written() {
        let p = |surface: u32| TextureId { surface, serial: 0 };
        let mut changes = TextureChanges::default();
        changes.note(p(1), false);
        changes.note(p(1), false);
        changes.note(p(2), false);
        changes.note(p(2), true);
        // Gone, then written again under the same id: still to be let go.
        changes.note(p(3), true);
        changes.note(p(3), false);
        let mut written: Vec<_> = changes.written.iter().map(|t| t.surface).collect();
        let mut gone: Vec<_> = changes.gone.iter().map(|t| t.surface).collect();
        written.sort();
        gone.sort();
        assert_eq!(written, [1]);
        assert_eq!(gone, [2, 3]);
    }

    #[test]
    fn a_level_made_again_under_a_surface_is_another_id() {
        let first = crate::draw_calls::texture_store::levels::test_level(vec![1; 4]);
        let second = TextureId {
            serial: first.serial.wrapping_add(1_000_000),
            ..first
        };
        // SAFETY: nothing writes the test level.
        unsafe {
            assert_eq!(
                crate::draw_calls::texture_store::levels::level_bytes(first),
                Some(&[1u8; 4][..])
            );
            assert_eq!(
                crate::draw_calls::texture_store::levels::level_bytes(second),
                None
            );
        }
    }

    /// A note of a texture `width` by `height` under the id `surface`, whose bytes are not read.
    fn note(surface: u32, width: usize, height: usize) -> TextureNote {
        TextureNote {
            pixels: TextureId { surface, serial: 0 },
            len: 0,
            width,
            height,
            pitch: width * 4,
            bytes: 4,
            masks: [0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000],
        }
    }

    #[test]
    fn a_store_brings_up_a_texture_it_lacks_or_holds_stale_or_at_another_size() {
        let mut store = TextureStore::<u8>::default();
        let held = note(1, 8, 4);
        assert!(store.needs_bring_up(&held), "not held yet");
        store.insert(held.pixels, Held::fresh((8, 4), 7));
        assert!(!store.needs_bring_up(&held));
        assert!(store.needs_bring_up(&note(1, 8, 8)), "another size");
        assert!(store.holds_size(held.pixels, (8, 4)));
        store.get_mut(&held.pixels).unwrap().stale = true;
        assert!(store.needs_bring_up(&held), "written since");
        assert!(
            store.holds_size(held.pixels, (8, 4)),
            "stale, still the size"
        );
    }

    #[test]
    fn a_stores_changes_mark_written_textures_stale_and_hand_back_gone_ones() {
        let _lock = crate::test_support::test_lock();
        let mut store = TextureStore::<u8>::default();
        let (written, gone) = (note(1, 4, 4), note(2, 4, 4));
        for n in [&written, &gone] {
            store.insert(n.pixels, Held::fresh((4, 4), n.pixels.surface as u8));
        }
        let mut changes = TextureChanges::default();
        changes.note(written.pixels, false);
        changes.note(gone.pixels, true);
        *CHANGED_TEXTURES.lock().unwrap() = Some(changes);
        let handed_back = store.take_changes();
        assert_eq!(handed_back.len(), 1);
        assert_eq!((handed_back[0].0, handed_back[0].1.gpu), (gone.pixels, 2));
        assert!(store.get(&gone.pixels).is_none());
        assert!(store.needs_bring_up(&written));
        // Taken once: a second call finds nothing new.
        assert!(store.take_changes().is_empty());
    }
}
