//! The mods' sections of the debug window (debug builds): while the Teleport tab is shown, each mod
//! in force with an interface program that registered `debug.section` and a say on the race's
//! course (`programs::hud::applies_here`: its own course or that of a mod that needs it) is asked
//! for its buttons and marks, with the course's timed places. The answer is kept for the race and
//! asked again when the mods change.

use super::interface::{CallResult, EventCall};
use crate::owners::Owners;
use rc2k_core::programs::interface::debug::fit_to_race;
use rc2k_core::programs::interface::draw::DrawContext;
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext};
use rc2k_program::block::BlockWriter;
use rc2k_program::debug::DebugSection;
use rc2k_program::event::Event;
use rc2k_program::registration::Param;
use std::sync::{Arc, Mutex, PoisonError};

/// A mod's section.
pub(crate) struct Section {
    pub mod_name: String,
    pub section: DebugSection,
}

/// What the sections were made for: the mods and programs as they were, the race's places, and
/// how many checkpoints the marks and buttons were cut to (a list of places made again where
/// an earlier one was is not the same course).
type Key = (u64, usize, u32);

static KEPT: Mutex<Option<(Key, Arc<Vec<Section>>)>> = Mutex::new(None);

fn log(text: &str) {
    crate::program_log::log(&format!("mods: debug: {text}"));
}

/// The sections of the mods for this race, `checkpoints` the number of checkpoints it has (a button
/// or mark at one it has not is dropped, and said once in the log).
pub(crate) fn sections(o: Owners<'static>, checkpoints: u32) -> Arc<Vec<Section>> {
    let places = crate::race::course_splits::places();
    let key: Key = (
        super::session::generation(),
        places.as_ref().map_or(0, |p| Arc::as_ptr(p) as usize),
        checkpoints,
    );
    if let Some((kept, sections)) = KEPT.lock().unwrap_or_else(PoisonError::into_inner).as_ref()
        && *kept == key
    {
        return sections.clone();
    }
    let made = Arc::new(make(o, checkpoints));
    *KEPT.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, made.clone()));
    made
}

fn make(o: Owners<'static>, checkpoints: u32) -> Vec<Section> {
    let Some(builder) = crate::race::program_course::chosen_mod() else {
        return Vec::new();
    };
    let mut input = BlockWriter::new();
    if super::hud::course_of(&[]).write(&mut input, 0).is_err() {
        return Vec::new();
    }
    let input = input.finish();
    let mut out = Vec::new();
    for record in crate::mods::records() {
        let id = record.id.to_string();
        if !crate::mods::course_of_mod_or_dependant(&builder, &id)
            || !super::session::has_interface(&id)
        {
            continue;
        }
        let result = super::session::call(
            o,
            &id,
            &EventCall {
                event: Event::DebugSection,
                param: Param::None,
                input: &input,
                context: ReplyContext {
                    draw: DrawContext {
                        fonts: 0,
                        inputs: rc2k_program::hud::HudInputs::ALL,
                    },
                },
                menu_state: None,
            },
        );
        if let CallResult::Reply(Decoded::Debug(mut section)) = result {
            let dropped = fit_to_race(&mut section, checkpoints);
            if dropped > 0 {
                log(&format!(
                    "{id}: {dropped} buttons or marks at a checkpoint the race does not have are left out"
                ));
            }
            let mod_name = super::session::mod_name(&id).unwrap_or(id);
            out.push(Section { mod_name, section });
        }
    }
    out
}
