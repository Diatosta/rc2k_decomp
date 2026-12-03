//! The answers to a program's `query` calls: what the game has now (the registry), the mod's own
//! settings, the menus' place and the progress the game keeps, behind the topic table of
//! `rc2k_core::programs::answers`.
//!
//! The sources are taken once, when the game first asks (and again when the mods change: a program
//! is started again then), so every query of a call is answered from the same snapshot.

use crate::owners::Owners;
use rc2k_core::content::registry::Registry;
use rc2k_core::programs::answers::{AnswerError, Budget, Content, Progress, answer};
use rc2k_core::programs::interface::query::Query;
use rc2k_program::query::{MenuState, SettingRecord};

/// What queries are answered from.
pub(crate) struct Sources {
    registry: Registry,
    settings: Vec<SettingRecord>,
    menu_state: Option<MenuState>,
    progress: Progress,
}

impl Sources {
    /// The sources for the program of the mod `mod_id`. The menus' place is given by the caller
    /// (none outside the menus). The game keeps no progress a program may read yet: those topics
    /// are refused (`AnswerError::NotKept`) until it does.
    pub(crate) fn take(
        o: Owners<'static>,
        mod_id: &str,
        menu_state: Option<MenuState>,
    ) -> Result<Sources, String> {
        Ok(Sources {
            registry: crate::programs::content::registry(o)?,
            settings: crate::mods::setting_records(mod_id)?,
            menu_state,
            progress: Progress::default(),
        })
    }

    pub(crate) fn registry(&self) -> &Registry {
        &self.registry
    }

    /// The answer to `query` (a block), charged to `budget`.
    pub(crate) fn answer(
        &self,
        query: &Query,
        budget: &mut Budget,
    ) -> Result<Vec<u8>, AnswerError> {
        let content = Content {
            registry: &self.registry,
            settings: &self.settings,
            menu_state: self.menu_state.as_ref(),
            progress: &self.progress,
        };
        answer(query, &content, budget)
    }
}
