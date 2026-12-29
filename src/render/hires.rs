//! Big pictures (bigger than their texture) for the textures the game draws, kept beside the
//! game's own copies at the texture's size.
//!
//! The game keeps its texture as it always was (the 256 copy: what the software renderer, the
//! painters and the logic read). A big picture is noted here against the texture's
//! first level, and only the GPU renderers (`taken`: the SDL GPU API's and the GL's) draw it. It is kept as the
//! file's place on the disk (or, for a picture made in memory, its bytes), not the picture's
//! pixels, and read and decoded when the GPU brings it up, so a stage of many large pictures
//! costs memory on the GPU alone, and only for what the memory budget allows.
//!
//! The picture is decoded on worker threads (`Replacement::decoded`): the game's thread, which
//! draws, asks and draws the game's copy until the answer is ready, so a large picture never
//! holds a frame up. Nothing the game reads depends on it.
//!
//! An entry follows the level it was noted against: it is dropped when the level is gone or is given
//! another picture, and `hold_texture` carries a system texture's entry to the video texture that
//! holds it. A replaced texture is never drawn below its own size, so a texture the game writes
//! into (mud on a car body, a page of the map) keeps its big picture, and what the game paints is
//! drawn over it as a layer (`rc2k_core::gfx::paint_layer`): the entry holds the clean copy the
//! game's own was made as (`baseline`, taken before the first write) to tell what was painted.

use super::TextureId;
use rc2k_core::gfx::big_picture::{AlphaMask, BigPicture, decode_masked};
use rc2k_core::gfx::pixels::Grade;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// The memory the GPU may spend on replacement pictures, in megabytes, when the options say
/// nothing.
pub const DEFAULT_BUDGET_MB: u32 = 2048;

/// How much decoded picture may wait for the GPU (decoding, or decoded and not yet sent), in bytes.
const AHEAD_BYTES: u64 = 192 << 20;

/// The decoded bytes of pictures decoding or waiting for the GPU.
static AHEAD: AtomicU64 = AtomicU64::new(0);

/// Where a replacement's decoding stands.
enum Decoding {
    /// Not asked for.
    Idle,
    /// Asked for: on the queue or being decoded.
    Pending,
    /// Decoded: the picture's pixels as bytes of 0xAARRGGBB, little-endian.
    Ready(Arc<Vec<u8>>),
    /// Cannot be decoded, and why.
    Failed(String),
}

/// What asking for a replacement's decoded picture gets.
pub enum Decoded {
    /// Not ready (or no room to start it yet): ask again in a later frame.
    NotYet,
    Ready(Arc<Vec<u8>>),
    Failed(String),
}

/// Where a replacement's picture file is.
enum Source {
    /// A file on the disk, read when the picture is decoded.
    Path(std::path::PathBuf),
    /// The file's bytes in memory (a file out of a mod's archive; what the tests make pictures of).
    Bytes(Arc<[u8]>),
}

/// A replacement picture: its file, and what its head says it is.
pub struct Replacement {
    /// The size it is drawn at: the file's, or (a picture smaller than its texture) the page the
    /// file sits in the corner of.
    pub width: u32,
    pub height: u32,
    /// The file sits in the corner of a bigger page (a picture smaller than its texture).
    in_corner: bool,
    /// The size of the file's picture as it was read when the page was worked out.
    file_size: (u32, u32),
    file: Source,
    /// The alpha a texture whose transparency is a second picture takes, for a file with no alpha
    /// of its own.
    mask: Option<Arc<AlphaMask>>,
    /// The grading its texture is read with, when it has one: the picture is drawn in the colours of
    /// the game's copy.
    grading: Option<Grade>,
    /// Told apart from every other replacement, so that a cached upload of one is never taken
    /// for another's.
    pub serial: u64,
    /// The raw bytes of the game's copy as it was before the game first wrote into it.
    baseline: std::sync::OnceLock<Arc<Vec<u8>>>,
    /// Whether what the game paints is a tint (mud) to be drawn as specks.
    speckled: AtomicBool,
    decoding: Mutex<Decoding>,
    /// Which mod's picture it is and which picture (`picture_loss::label`), when a mod's: what a
    /// notice names when the picture cannot be held.
    label: Option<String>,
}

impl Drop for Replacement {
    fn drop(&mut self) {
        let state = std::mem::replace(self.decoding.get_mut().unwrap(), Decoding::Idle);
        if matches!(state, Decoding::Pending | Decoding::Ready(_)) {
            AHEAD.fetch_sub(self.decoded_bytes(), Relaxed);
        }
    }
}

impl Replacement {
    /// A replacement from a file's bytes, for a texture of `texture` size whose own picture is
    /// `picture` big (the texture's, unless the picture is smaller and sits in its corner);
    /// refused when the file is not a picture the readers take.
    #[cfg(test)]
    pub fn new(
        file: Vec<u8>,
        picture: (u32, u32),
        texture: (u32, u32),
    ) -> Result<Self, rc2k_core::Invalid> {
        let size = rc2k_core::gfx::big_picture::size_of(&file)?;
        Self::with_source(Source::Bytes(file.into()), size, picture, texture, None)
    }

    /// A replacement from the file at `path`, whose picture is `size` big (as the cache or the
    /// file's head tells), for a texture as `new`'s; refused when its page would be more than a
    /// picture may be.
    pub fn on_disk(
        path: std::path::PathBuf,
        size: (u32, u32),
        picture: (u32, u32),
        texture: (u32, u32),
        mask: Option<Arc<AlphaMask>>,
    ) -> Result<Self, rc2k_core::Invalid> {
        Self::with_source(Source::Path(path), size, picture, texture, mask)
    }

    /// A replacement from a file's bytes already read (out of a mod's archive), `size` big as
    /// the cache or the file's head tells, for a texture as `new`'s; refused as `on_disk`.
    pub fn in_memory(
        bytes: Arc<[u8]>,
        size: (u32, u32),
        picture: (u32, u32),
        texture: (u32, u32),
        mask: Option<Arc<AlphaMask>>,
    ) -> Result<Self, rc2k_core::Invalid> {
        Self::with_source(Source::Bytes(bytes), size, picture, texture, mask)
    }

    fn with_source(
        file: Source,
        size: (u32, u32),
        picture: (u32, u32),
        texture: (u32, u32),
        mask: Option<Arc<AlphaMask>>,
    ) -> Result<Self, rc2k_core::Invalid> {
        static SERIAL: AtomicU64 = AtomicU64::new(1);
        let (width, height) = rc2k_core::gfx::big_picture::page_size(size, picture, texture)?;
        Ok(Self {
            width,
            height,
            file_size: size,
            in_corner: picture != texture,
            file,
            mask,
            grading: None,
            serial: SERIAL.fetch_add(1, Relaxed),
            baseline: std::sync::OnceLock::new(),
            speckled: AtomicBool::new(false),
            decoding: Mutex::new(Decoding::Idle),
            label: None,
        })
    }

    /// The replacement of the picture `label` names (a mod's).
    pub fn named(mut self, label: Option<String>) -> Self {
        self.label = label;
        self
    }

    /// The replacement drawn with the grading `grading`.
    pub fn graded(mut self, grading: Option<Grade>) -> Self {
        self.grading = grading;
        self
    }

    /// Tells the player that the picture cannot be held, naming its mod (once for a picture); a
    /// picture of the game's own folders is only logged by the caller.
    pub fn report_lost(&self, reason: &str) {
        let Some(label) = &self.label else { return };
        crate::notices::notice_picture_lost(label, reason);
    }

    /// The file's picture as it is (its alpha, or the mask's where it has none).
    pub fn decode_file(&self) -> Result<BigPicture, rc2k_core::Invalid> {
        match &self.file {
            Source::Bytes(bytes) => decode_masked(bytes, self.mask.as_deref()),
            Source::Path(path) => {
                let bytes = crate::gfx::hires_cache::read_picture(path)?;
                decode_masked(&bytes, self.mask.as_deref())
            }
        }
    }

    /// The picture's pixels as it is drawn: graded as its texture is, and on its page, when it sits
    /// in the corner of one.
    /// Refused when the file no longer holds a picture of the size the page was worked out
    /// from (the file was changed since, or what was remembered of it is stale): the pixels
    /// would not be the count the renderer was told.
    pub fn decode(&self) -> Result<BigPicture, rc2k_core::Invalid> {
        let mut picture = self.decode_file()?;
        if (picture.width, picture.height) != self.file_size {
            return Err(rc2k_core::Invalid(FILE_CHANGED));
        }
        if let Some(grading) = self.grading {
            grading.apply(&mut picture.pixels);
        }
        if self.in_corner {
            rc2k_core::gfx::big_picture::on_page(picture, (self.width, self.height))
        } else {
            Ok(picture)
        }
    }

    /// The bytes of the picture as drawn.
    fn decoded_bytes(&self) -> u64 {
        u64::from(self.width)
            .saturating_mul(u64::from(self.height))
            .saturating_mul(4)
    }

    /// The picture decoded on a worker thread: asked for on the first call (when not too many
    /// pictures wait for the GPU already), and handed over as soon as it is ready; it stays held
    /// until `release_decoded`.
    pub fn decoded(self: &Arc<Self>) -> Decoded {
        let mut state = self.decoding.lock().unwrap();
        match &*state {
            Decoding::Ready(bytes) => Decoded::Ready(bytes.clone()),
            Decoding::Failed(why) => Decoded::Failed(why.clone()),
            Decoding::Pending => Decoded::NotYet,
            Decoding::Idle => {
                let cost = self.decoded_bytes();
                // The first is always taken, so that a picture bigger than the allowance is too.
                let ahead = AHEAD.load(Relaxed);
                if ahead != 0 && ahead.saturating_add(cost) > AHEAD_BYTES {
                    return Decoded::NotYet;
                }
                *state = match workers().send(self.clone()) {
                    Ok(()) => {
                        AHEAD.fetch_add(cost, Relaxed);
                        Decoding::Pending
                    }
                    Err(why) => Decoding::Failed(why),
                };
                Decoded::NotYet
            }
        }
    }

    /// The decoded picture is no longer wanted (it is on the GPU, or never will be): its memory
    /// is let go.
    pub fn release_decoded(&self) {
        let mut state = self.decoding.lock().unwrap();
        if matches!(*state, Decoding::Ready(_)) {
            AHEAD.fetch_sub(self.decoded_bytes(), Relaxed);
            *state = Decoding::Idle;
        }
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
        let base = self.decoded_bytes();
        base.saturating_add(base / 3)
    }
}

/// The queue to the decoding threads, started with the first picture asked for.
struct Workers {
    queue: std::sync::mpsc::Sender<Arc<Replacement>>,
    /// How many decoding threads were started.
    threads: usize,
}

/// Why a picture is not decoded when no decoding thread could be started.
const NO_DECODING_THREAD: &str = "no decoding thread could be started";

/// Why a picture whose file is not of the size its page was worked out from is not drawn.
const FILE_CHANGED: &str = "a picture file changed since its size was read";

impl Workers {
    fn send(&self, big: Arc<Replacement>) -> Result<(), String> {
        // With no thread the picture would wait for good.
        if self.threads == 0 {
            return Err(NO_DECODING_THREAD.to_string());
        }
        self.queue
            .send(big)
            .map_err(|_| "the decoding threads have ended".to_string())
    }
}

/// The most threads that decode: the game's own and the renderer's keep their cores.
const MOST_DECODING_THREADS: usize = 6;

/// How many threads decode: a third of the processors, at least two.
fn decoding_threads() -> usize {
    std::thread::available_parallelism()
        .map_or(2, |n| n.get() / 3)
        .clamp(2, MOST_DECODING_THREADS)
}

/// What `work` gives, or the reason it gave none, a panic in it included: a picture file is a
/// mod's, so a fault in decoding it must end that picture and not the thread that decodes.
fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err("a picture the decoder could not take".to_owned()))
}

fn workers() -> &'static Workers {
    static WORKERS: std::sync::OnceLock<Workers> = std::sync::OnceLock::new();
    WORKERS.get_or_init(|| {
        let (queue, jobs) = std::sync::mpsc::channel::<Arc<Replacement>>();
        let jobs = Arc::new(Mutex::new(jobs));
        let mut threads = 0;
        for n in 0..decoding_threads() {
            let jobs = jobs.clone();
            let started = std::thread::Builder::new()
                .name(format!("rc2k-hires-{n}"))
                .spawn(move || {
                    loop {
                        // The lock is held while waiting only: the other thread waits its turn
                        // for it, and decodes while this one does.
                        let next = jobs
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .recv();
                        let Ok(big) = next else { break };
                        let done = match guarded(|| big.decode().map_err(|why| why.0.to_string())) {
                            Ok(picture) => Decoding::Ready(Arc::new(
                                picture
                                    .pixels
                                    .iter()
                                    .flat_map(|p| p.to_le_bytes())
                                    .collect(),
                            )),
                            Err(why) => Decoding::Failed(why),
                        };
                        let failed = matches!(done, Decoding::Failed(_));
                        let mut state = big.decoding.lock().unwrap();
                        *state = done;
                        if failed {
                            AHEAD.fetch_sub(big.decoded_bytes(), Relaxed);
                        }
                    }
                });
            match started {
                Ok(_) => threads += 1,
                Err(why) => crate::program_log::log(&format!(
                    "render: a decoding thread did not start: {why}"
                )),
            }
        }
        Workers { queue, threads }
    })
}

static ENABLED: AtomicBool = AtomicBool::new(on_by_default());
static BUDGET_MB: AtomicU32 = AtomicU32::new(DEFAULT_BUDGET_MB);
/// Whether the renderer running draws replacement pictures (a GPU backend).
static TAKEN: AtomicBool = AtomicBool::new(false);
/// How many entries there are (so that a write to a texture, which is common, costs nothing
/// while there are none).
static ENTRIES: AtomicUsize = AtomicUsize::new(0);

static BY_LEVEL: Mutex<Option<HashMap<TextureId, Arc<Replacement>>>> = Mutex::new(None);

/// Whether replacement pictures are looked for (the options' switch).
pub fn enabled() -> bool {
    ENABLED.load(Relaxed)
}

/// Whether big pictures are on when the options say nothing: not on the handheld, whose memory
/// the game's own pictures take much of.
pub const fn on_by_default() -> bool {
    !cfg!(handheld)
}

/// The options' choice (`None`: the program's own).
pub fn set_enabled(choice: Option<bool>) {
    ENABLED.store(choice.unwrap_or(on_by_default()), Relaxed);
}

/// What the options are to say: the choice, when it is not the program's own.
pub fn chosen() -> Option<bool> {
    Some(enabled()).filter(|&on| on != on_by_default())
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

/// A GPU backend (the SDL GPU API's or the GL's) started or stopped: the renderers that draw
/// replacements.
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
        && let Some(bytes) = crate::draw_calls::texture_store::levels::level_copy(id)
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
    #[test]
    fn a_panic_in_decoding_is_a_failed_picture() {
        assert_eq!(super::guarded(|| Ok::<_, String>(3)), Ok(3));
        assert_eq!(super::guarded::<u8>(|| Err("no".into())), Err("no".into()));
        let failed = super::guarded::<u8>(|| panic!("a slip"));
        assert!(failed.is_err());
    }

    use super::*;

    fn level(surface: u32) -> TextureId {
        TextureId {
            surface,
            serial: 900_000 + surface,
        }
    }

    fn replacement(width: u32, height: u32) -> Arc<Replacement> {
        let rgb = vec![0x40u8; (width * height * 3) as usize];
        let file = rc2k_core::gfx::png_write::encode_rgb(width, height, &rgb).unwrap();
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
        let file = rc2k_core::gfx::png_write::encode_rgb(8, 8, &rgb).unwrap();
        let big = Replacement::new(file, (4, 4), (8, 8)).unwrap();
        assert_eq!((big.width, big.height), (16, 16));
        let page = big.decode().unwrap();
        assert_eq!((page.width, page.height), (16, 16));
        assert_ne!(page.pixels[0], 0);
        assert_eq!(page.pixels[15], 0);
        assert_eq!(page.pixels[15 * 16], 0);
        assert_eq!(big.gpu_bytes(), 16 * 16 * 4 * 4 / 3);
    }

    /// The decoding threads hand a picture over, and what is let go is counted out again.
    #[test]
    fn a_picture_is_decoded_on_a_worker_and_let_go() {
        let big = replacement(16, 16);
        let started = std::time::Instant::now();
        let bytes = loop {
            match big.decoded() {
                Decoded::Ready(bytes) => break bytes,
                Decoded::NotYet => {
                    assert!(started.elapsed().as_secs() < 20, "decoding took too long");
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                Decoded::Failed(why) => panic!("{why}"),
            }
        };
        assert_eq!(bytes.len(), 16 * 16 * 4);
        big.release_decoded();
        assert!(matches!(big.decoded(), Decoded::NotYet | Decoded::Ready(_)));
    }

    #[test]
    fn a_replacement_is_decoded_from_its_file_and_costs_its_levels() {
        let big = replacement(16, 16);
        let picture = big.decode().unwrap();
        assert_eq!(picture.pixels.len(), 256);
        assert_eq!(big.gpu_bytes(), 16 * 16 * 4 * 4 / 3);
        assert!(Replacement::new(b"not a picture at all".to_vec(), (1, 1), (1, 1)).is_err());
    }

    /// A small file of a large declared size over a picture in the corner of its texture is
    /// refused before any page is made for it.
    #[test]
    fn a_replacement_whose_page_is_past_the_pixel_limit_is_refused() {
        let refused = Replacement::in_memory(
            Arc::from(Vec::new()),
            (8192, 8192),
            (64, 64),
            (256, 256),
            None,
        );
        assert_eq!(
            refused.err(),
            Some(rc2k_core::Invalid(
                rc2k_core::gfx::big_picture::PAGE_TOO_LARGE
            ))
        );
    }

    /// A file that holds a picture of another size than was remembered of it is not decoded
    /// into pixels of a count the renderer does not expect.
    #[test]
    fn a_file_of_another_size_than_planned_is_refused() {
        let rgb = vec![0x40u8; 8 * 8 * 3];
        let file = rc2k_core::gfx::png_write::encode_rgb(8, 8, &rgb).unwrap();
        let big =
            Replacement::in_memory(Arc::from(file), (16, 16), (16, 16), (16, 16), None).unwrap();
        assert_eq!(big.decode().err(), Some(rc2k_core::Invalid(FILE_CHANGED)));
    }

    /// With no decoding thread a picture fails with the reason instead of waiting for good.
    #[test]
    fn a_queue_with_no_thread_refuses_a_picture() {
        let (queue, _jobs) = std::sync::mpsc::channel();
        let idle = Workers { queue, threads: 0 };
        assert_eq!(
            idle.send(replacement(2, 2)),
            Err(NO_DECODING_THREAD.to_string())
        );
    }
}
