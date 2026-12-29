//! The drawing noted since the last flush. The fans and the depth buffer's clears are noted as
//! the game makes them and drawn when something is to see or change what they draw into
//! (`flush`): the frame shown, the screen locked for 2D drawing, a texture locked, made, loaded
//! or released, the scene ended, the screen mode changed. Then the screen is cut into tiles that
//! the processor's threads draw at once, each tile its fans and clears in the game's order: each
//! pixel sees the same operations in the same order as one by one. A texture is noted by where
//! its memory is (that does not change before the flush) and drawn from as it is then.

use crate::draw_calls::handles::presented;
use crate::draw_calls::texture_store::levels::LevelFacts;
use crate::render::{CommandList, Target, TextureId};
use crate::scene::scratch_store::{DrawingScratch, PartScratch};

/// One part's noted drawing.
pub(super) struct Pending {
    pub(super) into: Option<Target>,
    /// With the textures its fans read (`CommandList::textures`).
    pub(super) noted: CommandList,
    /// The states as the last fan had them, until one changes (`forget_states`).
    pub(super) states: Option<crate::draw_calls::states::shared_states::States>,
    /// The sets of states the last fans carried, to share again when a state goes back.
    pub(super) shared_states: crate::draw_calls::states::shared_states::SharedStates,
    /// The last fan's texture level, the lock of the levels spared while it holds.
    pub(super) level: Option<NotedLevel>,
    /// Whether the screen has pixels, as the last fan found (`note`).
    pub(super) screen_pixels: crate::gfx::locked_pixels::Remembered,
}

/// A surface's level as a fan read it.
#[derive(Clone, Copy)]
pub(super) struct NotedLevel {
    pub(super) surface: usize,
    /// the levels' change count when it was read.
    pub(super) changes: u64,
    /// `None` for no level.
    pub(super) level: Option<LevelFacts>,
}

/// Part `part`'s noted drawing's way to the backend: nothing noted is left behind.
pub(super) fn draw_noted(part: &PartScratch, pending: &mut Pending) {
    // A list drawn before, or one with room for as many as there has been: growing to them
    // shows in a profile.
    let spare = crate::render::spare_list(&pending.noted);
    let commands = std::mem::replace(&mut pending.noted, spare);
    let (Some(target), false) = (pending.into.take(), commands.is_empty()) else {
        crate::render::give_back(commands);
        return;
    };
    if !game_part().is_some_and(|first| std::ptr::eq(part, first)) {
        // The parts' drawing is put together on the game's thread, after the first part's:
        // drawn here, this part's would go ahead of the earlier parts'.
        crate::program_log::log("platform: a drawing part's noted drawing drawn (out of order)");
    }
    crate::render::dev::dump::dump_if_asked(&commands, &target);
    let racing = crate::scene::workers::in_race(part);
    crate::render::dev::dump::hash_if_asked(&commands, racing);
    let (width, height, _) = screen_figures(part);
    let screen = (width as usize, height as usize);
    crate::render::draw(screen, racing, &target, commands);
}

/// A drawing part's drawing noted since the last flush (`scene::scratch_store::PartScratch`): the
/// first part's is the game's thread's, what is flushed (fans, mode changes, the frame
/// shown); each other part's holds what it notes in a run until the run's end puts it
/// after the first's (`take_noted`, `put_noted`). Only its part's thread reaches it (a part's
/// scratch is claimed by one thread at a time, `part_cell`), so it needs no lock: a plain
/// `RefCell`, which a fan costs no atomic operation on.
pub struct Noted(std::cell::RefCell<Pending>);

impl Noted {
    pub const fn new() -> Self {
        Self(std::cell::RefCell::new(Pending {
            into: None,
            noted: CommandList::new(),
            states: None,
            shared_states: crate::draw_calls::states::shared_states::SharedStates::new(),
            level: None,
            screen_pixels: crate::gfx::locked_pixels::Remembered::new(),
        }))
    }

    /// The noted drawing, borrowed (a borrow held across another `lock` is a bug: it panics).
    fn lock(&self) -> std::cell::RefMut<'_, Pending> {
        self.0.borrow_mut()
    }
}

thread_local! {
    /// The drawing scratch of the thread's owners, where the platform finds the first part's
    /// noted drawing (the game's thread's): the platform's calls (a surface locked, the frame
    /// shown) carry no owner to reach it by. Set once on the game's thread
    /// (`register_game_scratch`); a thread with none has nothing noted.
    #[cfg_attr(
        target_os = "android",
        allow(
            clippy::missing_const_for_thread_local,
            reason = "clippy reports an initializer that is already const when building for Android"
        )
    )]
    static GAME_SCRATCH: std::cell::Cell<Option<&'static DrawingScratch>> =
        const { std::cell::Cell::new(None) };
}

/// The game's thread's owners' drawing scratch is where the platform's flush finds the noted
/// drawing: called once on the game's thread, as the owners are made.
pub fn register_game_scratch(scratch: &'static DrawingScratch) {
    GAME_SCRATCH.set(Some(scratch));
}

/// The drawing scratch registered on this thread, if any.
pub fn game_scratch() -> Option<&'static DrawingScratch> {
    GAME_SCRATCH.get()
}

/// The game's thread's noted drawing's part: the first one's, none when no scratch is
/// registered on this thread.
fn game_part() -> Option<&'static PartScratch> {
    GAME_SCRATCH.get().map(DrawingScratch::game_scratch)
}

/// Whether a noted fan reads the texture `pixels`.
pub(crate) fn reads_texture(pixels: TextureId) -> bool {
    game_part().is_some_and(|part| part.noted.lock().noted.reads_texture(pixels))
}

/// The screen's width, height and bits per pixel as part `part`'s drawing reads them: its own copy
/// (`scene::workers::set_game_part_screen` for the game's part, `scene::workers::draw_parts` for
/// every part when a scope opens).
fn screen_figures(part: &PartScratch) -> (u32, u32, u32) {
    let [width, height, bits] = part.screen_size.get();
    (width, height, bits)
}

/// `screen`'s width, height and bits per pixel.
fn figures_of(screen: &crate::memory::session::Screen) -> (u32, u32, u32) {
    (screen.width, screen.height, screen.bits)
}

/// The screen as the game has it now, with the figures of `screen` (the game's thread, outside
/// a drawing scope).
pub fn screen(screen: &crate::memory::session::Screen) -> Option<Target> {
    let pixels = presented().pixels();
    crate::gfx::locked_pixels::bytes_of(pixels)?;
    Some(screen_of(pixels, figures_of(screen)))
}

/// The screen whose pixels are `pixels`, a handle that names bytes.
fn screen_of(pixels: u32, (width, height, bits): (u32, u32, u32)) -> Target {
    // The renderers draw on the bytes where they lie.
    Target {
        pixels,
        pitch: presented().pitch() as usize,
        width: width as usize,
        height: height as usize,
        bits,
    }
}

/// Notes in part `part`'s drawing for the screen as it is now (the noted so far drawn first
/// when that is another): `what` adds to `pending.noted`.
pub(super) fn note(part: &PartScratch, what: impl FnOnce(&mut Pending)) {
    {
        let pending = &mut *part.noted.lock();
        // A fan asks every time: the pixels' bytes are looked up only when they may differ.
        let pixels = presented().pixels();
        if !pending.screen_pixels.has_bytes(pixels) {
            return;
        }
        let into = screen_of(pixels, screen_figures(part));
        if pending.into.is_some_and(|i| i != into) {
            draw_noted(part, pending);
        }
        pending.into = Some(into);
        what(pending);
    }
}

/// The commands part `part` has noted since the last flush or take (`draw_calls::states::run_states`).
pub(crate) fn noted_len(part: &PartScratch) -> usize {
    part.noted.lock().noted.len()
}

/// What part `part` has noted from command `from` on drawn see-through
/// (`CommandList::see_through`).
pub(crate) fn see_through(part: &PartScratch, from: usize, strength: u8, solid: bool) {
    part.noted.lock().noted.see_through(from, strength, solid);
}

/// The commands part `part` has noted, taken out with its textures, the screen, the states and the
/// level as the last fan had them forgotten (`workers`: each part notes as from nothing).
pub fn take_noted(part: &PartScratch) -> CommandList {
    let p = &mut *part.noted.lock();
    p.into = None;
    p.states = None;
    p.level = None;
    let spare = crate::render::spare_list(&p.noted);
    std::mem::replace(&mut p.noted, spare)
}

/// `commands` noted after those the game's thread has so far (`workers`), their textures
/// with them; the emptied list kept for the next.
pub fn put_noted(first: &PartScratch, mut commands: CommandList) {
    {
        let p = &mut *first.noted.lock();
        p.states = None;
        p.level = None;
        p.noted.append(&mut commands);
    }
    crate::render::give_back(commands);
}

/// Draws everything the game's thread has noted, the screen in tiles over the threads.
pub fn flush() {
    if let Some(part) = game_part() {
        draw_noted(part, &mut part.noted.lock());
    }
}

/// A render state of part `part` has changed: its next fan's are read again.
pub fn forget_states(part: &PartScratch) {
    part.noted.lock().states = None;
}

/// A clear of the depth buffer over `rectangle` (left, top, right, bottom) noted in part
/// `part`'s drawing.
pub fn note_clear(part: &PartScratch, rectangle: [usize; 4]) {
    note(part, |pending| pending.noted.push_clear(rectangle));
}
