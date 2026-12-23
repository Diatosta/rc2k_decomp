//! The graphics card the GPU renderer runs on: the cards the system lists, the player's choice
//! (kept in `rc2k.toml` as `gpu`), the row the graphics page shows, and making the choice real
//! (the device is made with the choice's selection, `rc2k_core::gfx::gpu_choice`).
//!
//! A choice made on the page is applied by the page's "test new mode": the renderer is made
//! again on a device that gets the card chosen. Where the system lists one card or none, the
//! row only names the card that runs.

use crate::program_log::log;
use rc2k_core::gfx::gpu_choice as rules;
use rc2k_core::gfx::gpu_choice::GpuInfo;
use std::sync::{Mutex, OnceLock, PoisonError};

/// The most characters of a card's name the page's row has room for.
const ROW_WIDTH: usize = 22;

/// The card chosen, by its identity (`GpuInfo::id`); `None` leaves the pick to the driver.
static CHOSEN: Mutex<Option<String>> = Mutex::new(None);

/// The choice the device now running was made with (the handheld has the one renderer).
#[cfg(not(handheld))]
static APPLIED: Mutex<Option<String>> = Mutex::new(None);

/// The name of the card the GPU renderer runs on, while it runs.
static RUNNING: Mutex<Option<String>> = Mutex::new(None);

/// The card chosen (the settings file's `gpu`).
pub fn chosen() -> Option<String> {
    CHOSEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// The card to run on, from the settings file; takes effect at the next device made.
pub fn set_chosen(id: Option<String>) {
    *CHOSEN.lock().unwrap_or_else(PoisonError::into_inner) = id;
}

/// The name of the card the GPU renderer runs on, while it runs.
pub fn running() -> Option<String> {
    RUNNING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// The cards the system lists, in its order, made once (an empty list where the system's driver
/// loader cannot be asked: the handheld, the browser, Apple's systems, a system without Vulkan).
pub fn cards() -> &'static [GpuInfo] {
    static CARDS: OnceLock<Vec<GpuInfo>> = OnceLock::new();
    CARDS.get_or_init(|| {
        #[cfg(not(any(handheld, web, apple)))]
        let cards = rules::offered(crate::platform::ffi::gpu_list::list());
        #[cfg(any(handheld, web, apple))]
        let cards: Vec<GpuInfo> = Vec::new();
        for (n, card) in cards.iter().enumerate() {
            log(&format!(
                "render: graphics card {n}: {} ({:?}, {}, {} MB)",
                card.name,
                card.kind,
                card.id(),
                card.memory_mb
            ));
        }
        if cards.is_empty() {
            log("render: the system lists no graphics cards");
        }
        cards
    })
}

/// Called before a GPU device is made: the device is to get the card chosen. A card the system
/// no longer has is logged and the driver's own pick is left alone.
#[cfg(not(handheld))]
pub fn prepare() {
    use crate::platform::ffi::sdl_gpu;
    let mut selection = rules::Selection::default();
    if let Some(id) = chosen() {
        let cards = cards();
        match rules::find(cards, &id).and_then(|wanted| rules::selection_for(cards, wanted)) {
            Some(found) => {
                selection = found;
                log(&format!(
                    "render: the graphics card {id} is chosen ({selection:?})"
                ));
            }
            None => log(&format!(
                "render: the graphics card {id} is not among the system's: the driver's pick"
            )),
        }
    }
    sdl_gpu::set_selection(selection);
    *APPLIED.lock().unwrap_or_else(PoisonError::into_inner) = chosen();
}

/// The device the GPU renderer runs on is made: what it is is logged, and kept for the page.
#[cfg(not(handheld))]
pub fn note_started(device: crate::platform::ffi::sdl_gpu::Device) {
    let facts = device.facts();
    log(&format!(
        "render: the GPU device is {} (driver {} {}, {})",
        facts.name, facts.driver_name, facts.driver_version, facts.driver_info
    ));
    // The system's cards are listed in the log with the one that runs.
    let cards = cards();
    if let Some(id) = chosen()
        && let Some(wanted) = rules::find(cards, &id)
        && cards[wanted].name != facts.name
    {
        log(&format!(
            "render: the graphics card chosen ({}) is not the one taken: {} runs",
            cards[wanted].name, facts.name
        ));
    }
    *RUNNING.lock().unwrap_or_else(PoisonError::into_inner) = Some(facts.name);
}

/// The GPU renderer is stopped.
#[cfg(not(handheld))]
pub fn note_stopped() {
    *RUNNING.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// The place in `cards` of the card the page shows (see `rc2k_core::gfx::gpu_choice::shown`).
fn shown_place() -> Option<usize> {
    rules::shown(cards(), chosen().as_deref(), running().as_deref())
}

/// The page's video card row.
pub struct Row {
    /// What the row says (no NUL; the font's characters only).
    pub text: Vec<u8>,
    /// Whether the cards can be stepped through.
    pub enabled: bool,
}

/// The card's name as a row's text: what the font has (ASCII), shortened to the row's room.
fn row_text(name: &str) -> Vec<u8> {
    rules::short_name(name, ROW_WIDTH)
        .chars()
        .map(|c| {
            if c.is_ascii() && !c.is_control() {
                c as u8
            } else {
                b'?'
            }
        })
        .collect()
}

/// The row the page shows now: the card's name, and whether there is a choice; without a GPU
/// renderer the reason in its place.
pub fn row(own: &dyn Fn(u32) -> Vec<u8>) -> Row {
    use rc2k_core::strings::own::id;
    match crate::render::running_wish() {
        crate::render::choice::Wish::Software => {
            return Row {
                text: own(id::GPU_SOFTWARE),
                enabled: false,
            };
        }
        crate::render::choice::Wish::Gl => {
            return Row {
                text: own(id::GPU_AUTOMATIC),
                enabled: false,
            };
        }
        crate::render::choice::Wish::GpuFirst => {}
    }
    let cards = cards();
    let name = shown_place()
        .map(|place| cards[place].name.clone())
        .or_else(running);
    Row {
        text: name.map_or_else(|| own(id::GPU_AUTOMATIC), |name| row_text(&name)),
        enabled: cards.len() > 1,
    }
}

/// One card on (`up`) or back: chosen, to be taken up by the next test of the mode.
pub fn step(up: bool) {
    let cards = cards();
    let Some(from) = shown_place() else {
        return;
    };
    let to = rules::step(cards.len(), from, up);
    set_chosen(Some(cards[to].id()));
}

/// Whether the card chosen is another than the choice the device that runs was made with, and
/// is not the card that runs.
#[cfg(not(handheld))]
fn pending() -> bool {
    let applied = APPLIED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let chosen = chosen();
    if chosen == applied {
        return false;
    }
    let (Some(place), Some(running)) = (chosen.and_then(|id| rules::find(cards(), &id)), running())
    else {
        return false;
    };
    cards()[place].name != running
}

/// The graphics page's "test new mode": where another card was chosen, the renderer is made
/// again on it by `remake`. A card that does not run leaves the old choice back in place.
#[cfg(not(handheld))]
pub fn apply(remake: &dyn Fn() -> Result<(), String>) {
    if !pending() {
        return;
    }
    let before = APPLIED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    log("render: the graphics card chosen is not the one that runs: the renderer is made again");
    if let Err(why) = remake() {
        log(&format!("render: the graphics card was not changed: {why}"));
        set_chosen(before);
        if let Err(why) = remake() {
            log(&format!("render: the old graphics card is not back: {why}"));
        }
    }
}
