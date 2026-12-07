//! The session's carrying of the stage of a mod the host races on: the host tells it to each
//! machine that joins and again whenever its choice changes; a joined machine keeps the last word.
//! What the text means is the program's (`net::mods_online`).

use super::*;

impl Session {
    /// The host's choice of stage: the content id of a stage of a mod, or empty for one of the
    /// game's. It is told to the machines already joined; the ones that join later are told when
    /// they join.
    pub fn set_stage(&self, stage: &str) {
        if !self.is_host() || stage.len() > STAGE_TEXT_MOST {
            return;
        }
        // The links' lock is held while the choice is kept, so that a machine that joins at the
        // same moment is told either the old choice with the new one after it, or the new one.
        let links = self
            .links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        stage.clone_into(
            &mut self
                .stage
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        let frame = W::default().u8(STAGE).str(stage).0;
        for link in links.values() {
            link.send(&frame);
        }
    }

    /// The stage of a mod the session races on (empty: one of the game's): the host's own choice,
    /// or what the host told this machine last.
    pub fn stage(&self) -> String {
        self.stage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The frame that tells a joining machine the stage now.
    pub(super) fn stage_frame(&self) -> Vec<u8> {
        W::default().u8(STAGE).str(&self.stage()).0
    }

    /// A joined machine takes the host's `STAGE` frame (too long a text is not taken).
    pub(super) fn take_stage(&self, stage: String) {
        if stage.len() <= STAGE_TEXT_MOST {
            *self
                .stage
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = stage;
        }
    }
}
