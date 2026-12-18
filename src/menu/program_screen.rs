//! A game screen a mod's program shows (`ShowScreen`): the game's own screen runs with the
//! program's words or picture in place of the game's. The question is the "leave?" question's
//! screen (`menu::leave_question_loop`); the picture is the welcome screen (`menu::welcome_loop`),
//! with no speech and no question on Escape. While one is open the screen's own title is blank,
//! and `DrawProgramScreen` draws the program's title, the mod's line ("mod: <name>") and the
//! question's words. With none open the screens are as they always were.
//!
//! The program's half (checking the spec, reading the picture, telling the program the answer) is
//! `programs::screens`.

use crate::errors::Refused;
use crate::menu::menus_store::LabelList;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_screen};
use crate::owners::Owners;
use rc2k_core::gfx::big_picture::BigPicture;
use std::sync::{Arc, Mutex, MutexGuard};

/// What the screen shows, the program's texts in the player's language.
#[derive(Clone)]
pub enum Shown {
    /// The question's screen: its words, in the middle.
    Question { text: String },
    /// The welcome screen: the picture, over the whole screen.
    Picture(Arc<BigPicture>),
}

/// The screen that is open.
#[derive(Clone)]
struct Open {
    /// The mod's name, for the line that says whose the screen is.
    mod_name: String,
    /// The title for the title bar; empty for none.
    title: String,
    shown: Shown,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open_screen() -> MutexGuard<'static, Option<Open>> {
    OPEN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What the screen's title, its words and the mod's line are, while one is open.
pub struct View {
    pub mod_name: String,
    pub title: String,
    /// The question's words; none on a picture.
    pub question: Option<String>,
}

pub fn view() -> Option<View> {
    open_screen().as_ref().map(|open| View {
        mod_name: open.mod_name.clone(),
        title: open.title.clone(),
        question: match &open.shown {
            Shown::Question { text } => Some(text.clone()),
            Shown::Picture(_) => None,
        },
    })
}

/// Whether a program's screen is open: its screen then has no speech, and Escape leaves it with
/// no question.
pub fn is_open() -> bool {
    open_screen().is_some()
}

/// The program's picture, when a picture screen is open.
pub fn picture() -> Option<Arc<BigPicture>> {
    match &open_screen().as_ref()?.shown {
        Shown::Picture(picture) => Some(picture.clone()),
        Shown::Question { .. } => None,
    }
}

/// The screen's own title (a label of the menus' tables) blank while the program's screen is open,
/// and the screen closed, however it ended.
struct Closing {
    label: &'static LabelList,
    string: u32,
}

impl Drop for Closing {
    fn drop(&mut self) {
        self.label.set(crate::menu::menus_store::LabelData {
            string: self.string,
            ..self.label.get()
        });
        *open_screen() = None;
    }
}

/// How the player left the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Left {
    /// With Escape.
    pub by_escape: bool,
    /// With the answer yes chosen (a question).
    pub said_yes: bool,
}

/// Runs the screen that shows `shown` with `title` (empty: none) for the mod `mod_name`; how the
/// player left it. The question, the leaving switches and the Escape flag of the screen it is shown
/// from are put back as they were, so that the screen under it goes on as if nothing had run.
pub fn show(
    o: Owners<'static>,
    mod_name: &str,
    title: &str,
    shown: Shown,
) -> Result<Left, Refused> {
    let menus = o.menus;
    let labels = &menus.tables.menus.labels;
    let (id, label) = match shown {
        Shown::Question { .. } => (ScreenId::LeaveQuestion, &labels.leave_question_labels),
        Shown::Picture(_) => (ScreenId::Welcome, &labels.welcome_labels),
    };
    let label: &'static LabelList = label;
    *open_screen() = Some(Open {
        mod_name: mod_name.to_owned(),
        title: title.to_owned(),
        shown,
    });
    let _closing = Closing {
        label,
        string: label.get().string,
    };
    label.set(crate::menu::menus_store::LabelData {
        string: rc2k_core::strings::own::id::BLANK,
        ..label.get()
    });
    // A page the screen was asked from is still open under it: the screen has the keys.
    let _handed_over = crate::menu::advanced_items::HandedOver::begin();
    let before = crate::menu::leaving::Kept::take(menus);
    crate::menu::leaving::begin_question(menus);
    let ran = run_screen(id, &Entry::new(o));
    let left = Left {
        by_escape: menus.tables.captions.read().left_by_key,
        said_yes: menus.tables.pages.read().said_yes,
    };
    before.put_back(menus);
    ran?;
    Ok(left)
}

/// The whole screen the menus draw on, 800 by 600: a picture screen's picture fills it.
const WHOLE_SCREEN: (u32, u32, u32, u32) = (0, 0, 800, 600);

/// The background of a mod's picture screen: the game's own menus' background, the program's
/// picture over the whole of it, and the title bar over that, as the welcome screen lays its
/// rally's picture. A background the game cannot load is the welcome's fatal error.
pub fn load_picture(o: Owners<'static>) -> Result<(), Refused> {
    let menus = o.menus;
    let Some(picture) = picture() else {
        return Ok(());
    };
    let lay = |gfx: &crate::gfx::owner::Gfx| {
        crate::menu::page_pictures::lay_box(gfx, &picture, WHOLE_SCREEN)
    };
    if crate::gfx::load_picture_with_overlay::load_picture_under_overlay_in(
        &menus.texts.leave_question_picture,
        &menus.texts.titlebar_png,
        &lay,
        o.gfx,
        o.system,
        o.strings,
    )? {
        return Err(crate::errors::FatalError {
            code: 0x8071_2345,
            message: "",
        }
        .into());
    }
    crate::gfx::convert_picture::convert_picture_now_in(o.gfx)?;
    Ok(())
}
