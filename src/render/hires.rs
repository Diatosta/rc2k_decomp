//! Big pictures (bigger than their texture) for the textures the game draws, kept beside the
//! game's own copies at the texture's size.
//!
//! The game keeps its texture as it always was (the 256 copy: what the software renderer, the
//! painters and the logic read). A big picture is noted here against the texture's
//! first level, and only the GPU renderer on SDL's GPU API (`taken`) draws it. It is kept as the
//! file's bytes (a few kilobytes of PNG, not the picture's pixels) and decoded when the GPU
//! brings it up, so a stage of many large pictures costs memory on the GPU alone, and only for
//! what the memory budget allows.
//!
//! An entry follows the level it was noted against: it is dropped when the level is gone or is given
//! another picture, and `hold_texture` carries a system texture's entry to the video texture that
//! holds it. A replaced texture is never drawn below its own size, so a texture the game writes
//! into (mud on a car body, a page of the map) keeps its big picture, and what the game paints is
//! drawn over it as a layer (`rc2k_core::gfx::paint_layer`): the entry holds the clean copy the
//! game's own was made as (`baseline`, taken before the first write) to tell what was painted.

use super::TextureId;
use rc2k_core::gfx::big_picture::{BigPicture, decode};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// The memory the GPU may spend on replacement pictures, in megabytes, when the options say
/// nothing.
pub const DEFAULT_BUDGET_MB: u32 = 2048;

/// A replacement picture: the file as it is, and what its head says it is.
pub struct Replacement {
    /// The size it is drawn at: the file's, or (a picture smaller than its texture) the page the
    /// file sits in the corner of.
    pub width: u32,
    pub height: u32,
    /// The file sits in the corner of a bigger page (a picture smaller than its texture).
    in_corner: bool,
    file: Vec<u8>,
    /// Told apart from every other replacement, so that a cached upload of one is never taken
    /// for another's.
    pub serial: u64,
    /// The raw bytes of the game's copy as it was before the game first wrote into it.
    baseline: std::sync::OnceLock<Arc<Vec<u8>>>,
    /// Whether what the game paints is a tint (mud) to be drawn as specks.
    speckled: AtomicBool,
}

impl Replacement {
    /// A replacement from a file's bytes, for a texture of `texture` size whose own picture is
    /// `picture` big (the texture's, unless the picture is smaller and sits in its corner);
    /// refused when the file is not a picture the readers take.
    pub fn new(
        file: Vec<u8>,
        picture: (u32, u32),
        texture: (u32, u32),
    ) -> Result<Self, rc2k_core::Invalid> {
        static SERIAL: AtomicU64 = AtomicU64::new(1);
        let size = rc2k_core::gfx::big_picture::size_of(&file)?;
        let (width, height) = rc2k_core::gfx::big_picture::page_size(size, picture, texture);
        Ok(Self {
            width,
            height,
            in_corner: picture != texture,
            file,
            serial: SERIAL.fetch_add(1, Relaxed),
            baseline: std::sync::OnceLock::new(),
            speckled: AtomicBool::new(false),
        })
    }

    /// The file's picture as it is.
    pub fn decode_file(&self) -> Result<BigPicture, rc2k_core::Invalid> {
        decode(&self.file)
    }

    /// The picture's pixels as it is drawn: on its page, when it sits in the corner of one.
    pub fn decode(&self) -> Result<BigPicture, rc2k_core::Invalid> {
        let picture = self.decode_file()?;
        Ok(if self.in_corner {
            rc2k_core::gfx::big_picture::on_page(picture, (self.width, self.height))
        } else {
            picture
        })
    }

    /// The game's copy as it was loaded, once the game has written into it.
    pub fn baseline(&self) -> Option<Arc<Vec<u8>>> {
        self.baseline.get().cloned()
    }

    /// How what the game paints is drawn over the picture.
    pub fn paint_kind(&self) -> rc2k_core::gfx::paint_layer::PaintKind {
        use rc2k_core::gfx::paint_layer::PaintKind;
        if self.speckled.load(Relaxed) {
            PaintKind::Speckled
        } else {
            PaintKind::Exact
        }
    }

    /// What the picture takes on the GPU with its smaller levels, in bytes.
    pub fn gpu_bytes(&self) -> u64 {
        let base = u64::from(self.width) * u64::from(self.height) * 4;
        base + base / 3
    }
}

static ENABLED: AtomicBool = AtomicBool::new(true);
static BUDGET_MB: AtomicU32 = AtomicU32::new(DEFAULT_BUDGET_MB);
/// Whether the renderer running draws replacement pictures (the SDL GPU backend).
static TAKEN: AtomicBool = AtomicBool::new(false);
/// How many entries there are (so that a write to a texture, which is common, costs nothing
/// while there are none).
static ENTRIES: AtomicUsize = AtomicUsize::new(0);

static BY_LEVEL: Mutex<Option<HashMap<TextureId, Arc<Replacement>>>> = Mutex::new(None);

/// Whether replacement pictures are looked for (the options' switch).
pub fn enabled() -> bool {
    ENABLED.load(Relaxed)
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Relaxed);
}

/// The memory budget in bytes.
pub fn budget_bytes() -> u64 {
    u64::from(BUDGET_MB.load(Relaxed)) << 20
}

pub fn set_budget_mb(megabytes: Option<u32>) {
    BUDGET_MB.store(megabytes.unwrap_or(DEFAULT_BUDGET_MB), Relaxed);
}

pub fn budget_mb() -> Option<u32> {
    Some(BUDGET_MB.load(Relaxed)).filter(|&mb| mb != DEFAULT_BUDGET_MB)
}

/// Whether the renderer running draws replacement pictures, and they are wanted.
pub fn wanted() -> bool {
    enabled() && TAKEN.load(Relaxed)
}

/// The SDL GPU backend started (or stopped): the one renderer that draws replacements.
#[cfg_attr(
    handheld,
    allow(dead_code, reason = "the handheld's GL ES renderer takes none")
)]
pub fn set_taken(taken: bool) {
    TAKEN.store(taken, Relaxed);
}

fn with_map<R>(f: impl FnOnce(&mut HashMap<TextureId, Arc<Replacement>>) -> R) -> R {
    let mut held = BY_LEVEL.lock().unwrap();
    let map = held.get_or_insert_default();
    let result = f(map);
    ENTRIES.store(map.len(), Relaxed);
    result
}

/// The replacement noted against level `id`.
pub fn of(id: TextureId) -> Option<Arc<Replacement>> {
    if ENTRIES.load(Relaxed) == 0 {
        return None;
    }
    with_map(|map| map.get(&id).cloned())
}

/// Level `id` is gone, or is to be made again with another picture: its entry is dropped.
pub fn forget(id: TextureId) {
    if ENTRIES.load(Relaxed) != 0 {
        with_map(|map| map.remove(&id));
    }
}

/// The game writes into level `id`. A texture with a big picture keeps it (a replaced texture is
/// never drawn below its own size), and what the game paints is drawn over it: the copy as it is
/// before the first write is kept to tell the painted texels from the clean ones.
pub fn painted(id: TextureId) {
    if ENTRIES.load(Relaxed) == 0 {
        return;
    }
    if let Some(found) = with_map(|map| map.get(&id).cloned())
        && found.baseline.get().is_none()
        && let Some(bytes) = crate::d3d::device::level_copy(id)
    {
        let _ = found.baseline.set(Arc::new(bytes));
    }
}

/// What is painted into level `id` is a tint, which the big picture shows as specks (the mud on a
/// car body).
pub fn paints_a_tint(id: TextureId) {
    if let Some(found) = of(id) {
        found.speckled.store(true, Relaxed);
    }
}

/// Replacement `replacement` noted against level `id` (it holds the picture's 256 copy).
pub fn note(id: TextureId, replacement: Arc<Replacement>) {
    with_map(|map| map.insert(id, replacement));
}

/// A video level made from a system level: it draws what the system level's entry says, or
/// nothing special when it has none.
pub fn carry(system: TextureId, video: TextureId) {
    if ENTRIES.load(Relaxed) == 0 {
        return;
    }
    with_map(|map| match map.get(&system).cloned() {
        Some(found) => {
            map.insert(video, found);
        }
        None => {
            map.remove(&video);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(surface: u32) -> TextureId {
        TextureId {
            surface,
            serial: 900_000 + surface,
        }
    }

    fn replacement(width: u32, height: u32) -> Arc<Replacement> {
        let rgb = vec![0x40u8; (width * height * 3) as usize];
        let file = rc2k_core::gfx::png_write::encode_rgb(width, height, &rgb);
        Arc::new(Replacement::new(file, (width, height), (width, height)).unwrap())
    }

    /// An entry follows its system level to the video level that holds it, is dropped by a
    /// write, and a video level made from a system level with none has none.
    #[test]
    fn an_entry_is_carried_and_dropped_with_its_level() {
        let (system, video, other) = (level(9_001), level(9_002), level(9_003));
        let big = replacement(8, 4);
        assert_eq!((big.width, big.height), (8, 4));
        note(system, big.clone());
        carry(system, video);
        assert_eq!(of(video).map(|r| r.serial), Some(big.serial));
        painted(video);
        paints_a_tint(video);
        assert!(of(video).is_some());
        forget(video);
        assert!(of(video).is_none());
        assert!(of(system).is_some());
        note(other, replacement(2, 2));
        carry(system, other);
        assert_eq!(of(other).map(|r| r.serial), Some(big.serial));
        forget(system);
        carry(system, other);
        assert!(of(other).is_none());
    }

    /// A picture smaller than its texture is drawn on a page scaled to the texture, in its corner.
    #[test]
    fn a_picture_in_a_corner_is_decoded_onto_its_page() {
        let rgb = vec![0x40u8; 8 * 8 * 3];
        let file = rc2k_core::gfx::png_write::encode_rgb(8, 8, &rgb);
        let big = Replacement::new(file, (4, 4), (8, 8)).unwrap();
        assert_eq!((big.width, big.height), (16, 16));
        let page = big.decode().unwrap();
        assert_eq!((page.width, page.height), (16, 16));
        assert_ne!(page.pixels[0], 0);
        assert_eq!(page.pixels[15], 0);
        assert_eq!(page.pixels[15 * 16], 0);
        assert_eq!(big.gpu_bytes(), 16 * 16 * 4 * 4 / 3);
    }

    #[test]
    fn a_replacement_is_decoded_from_its_file_and_costs_its_levels() {
        let big = replacement(16, 16);
        let picture = big.decode().unwrap();
        assert_eq!(picture.pixels.len(), 256);
        assert_eq!(big.gpu_bytes(), 16 * 16 * 4 * 4 / 3);
        assert!(Replacement::new(b"not a picture at all".to_vec(), (1, 1), (1, 1)).is_err());
    }
}
