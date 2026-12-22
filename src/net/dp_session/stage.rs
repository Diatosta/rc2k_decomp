//! The session's carrying of what the host races on: the stage of a mod, and the order of a course a
//! mod's program builds. The host tells them to each machine that joins and again whenever its
//! choice changes; a joined machine keeps the last word. What they mean is the program's
//! (`net::mods_online`, `net::course`).

use super::*;

/// What the host told of the stage (`Session::stage`, `Session::course`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Told {
    /// The content id of a stage of a mod, or empty for one of the game's.
    stage: String,
    /// The order of a course a program builds (`rc2k_core::net::course::Order`), or empty.
    course: Vec<u8>,
}

impl Told {
    /// Whether the host may tell this, and a joined machine takes it.
    fn fits(stage: &str, course: &[u8]) -> bool {
        stage.len() <= STAGE_TEXT_MOST && course.len() <= COURSE_ORDER_MOST
    }
}

impl Session {
    /// The host's choice of stage: the content id of a stage of a mod (empty for one of the
    /// game's), and the order of a course a program builds (empty for none). It is told to the
    /// machines already joined; the ones that join later are told when they join. Too long a
    /// choice is not taken.
    pub fn set_stage(&self, stage: &str, course: &[u8]) {
        if !self.is_host() || !Told::fits(stage, course) {
            return;
        }
        // The links' lock is held while the choice is kept, so that a machine that joins at the
        // same moment is told either the old choice with the new one after it, or the new one.
        let links = self
            .links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *self.told() = Told {
            stage: stage.to_owned(),
            course: course.to_vec(),
        };
        let frame = self.stage_frame();
        for link in links.values() {
            link.send(&frame);
        }
    }

    fn told(&self) -> std::sync::MutexGuard<'_, Told> {
        self.stage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The stage of a mod the session races on (empty: one of the game's): the host's own choice,
    /// or what the host told this machine last.
    pub fn stage(&self) -> String {
        self.told().stage.clone()
    }

    /// The order of the course a program builds that the session races on (empty: none), as the
    /// host chose it or told it last.
    pub fn course(&self) -> Vec<u8> {
        self.told().course.clone()
    }

    /// The frame that tells a joining machine the choice now.
    pub(super) fn stage_frame(&self) -> Vec<u8> {
        let told = self.told();
        W::default()
            .u8(STAGE)
            .str(&told.stage)
            .bytes(&told.course)
            .0
    }

    /// A joined machine takes the host's `STAGE` frame (too long a choice is not taken).
    pub(super) fn take_stage(&self, stage: String, course: Vec<u8>) {
        if Told::fits(&stage, &course) {
            *self.told() = Told { stage, course };
        }
    }
}
