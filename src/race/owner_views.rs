//! The race's stores that sit inside its groups, as views from the owner.

use crate::errors::BadInput;
use crate::math::engine_tables::EngineTablesRef;
use crate::physics::gear_store::GearFigures;
use crate::race::blocks_store::CarBlocks;
use crate::race::checkpoints_store::CheckpointsRef;
use crate::race::effects_settings_store::{CarEffects, EffectsSettings};
use crate::race::kind_store::KindTables;
use crate::race::light_records_store::LightRecordsRef;
use crate::race::owner::Race;
use crate::race::replay_work_store::ReplayWork;
use crate::race::viewer_buffers_store::ViewerBuffers;
use crate::race::viewer_screen_store::ViewerPanel;
use crate::scene::faces_store::FacesRef;
use crate::scene::polygon_store::PolygonTablesRef;
use std::cell::{Ref, RefMut};

#[allow(dead_code, reason = "the call sites move to it in the M6 rounds")]
impl Race {
    /// The ten cars' blocks.
    pub fn car_blocks(&self) -> std::cell::Ref<'_, CarBlocks> {
        self.shared.car_blocks()
    }

    /// The ten cars' blocks, to write: no other borrow of them may be held.
    pub fn car_blocks_mut(&self) -> std::cell::RefMut<'_, CarBlocks> {
        self.shared.car_blocks_mut()
    }

    /// The cars' drawing state.
    pub fn car_parts(&self) -> std::cell::Ref<'_, crate::race::car_parts_store::CarParts> {
        self.shared.car_parts()
    }

    /// The cars' drawing state, to write.
    pub fn car_parts_mut(&self) -> std::cell::RefMut<'_, crate::race::car_parts_store::CarParts> {
        self.shared.car_parts_mut()
    }

    /// The place of car record `n` among the settings' eight (`car_records[n]`, the name of one
    /// of the effects' car records). Refused past the eight and for a name that is not a
    /// record's start.
    pub fn car_record_index(&self, n: usize) -> Result<usize, BadInput> {
        self.shared.work().car_record_number(n)
    }

    /// Car record `n`, to read (see `car_record_index`).
    pub fn car_record(&self, n: usize) -> Result<Ref<'_, CarEffects>, BadInput> {
        let at = self.car_record_index(n)?;
        Ok(Ref::map(self.effects_settings(), |s| &s.cars[at]))
    }

    /// Car record `n`, to write: no other borrow of the settings may be held.
    pub fn car_record_mut(&self, n: usize) -> Result<RefMut<'_, CarEffects>, BadInput> {
        let at = self.car_record_index(n)?;
        Ok(RefMut::map(self.effects_settings_mut(), |s| {
            &mut s.cars[at]
        }))
    }

    /// The places of the eight car records among the settings' (`car_record_index` for each).
    pub fn car_record_indices(&self) -> Result<[usize; 8], BadInput> {
        let mut out = [0; 8];
        for (n, at) in out.iter_mut().enumerate() {
            *at = self.car_record_index(n)?;
        }
        Ok(out)
    }

    /// The viewer's panel.
    pub fn viewer_panel(&self) -> std::cell::Ref<'_, ViewerPanel> {
        self.replay.viewer_and_kinds.viewer_panel.get().borrow()
    }

    /// The viewer's panel, to write: no other borrow may be held.
    pub fn viewer_panel_mut(&self) -> std::cell::RefMut<'_, ViewerPanel> {
        self.replay.viewer_and_kinds.viewer_panel.get().borrow_mut()
    }

    /// The viewer's buffers.
    pub fn viewer_buffers(&self) -> std::cell::Ref<'_, ViewerBuffers> {
        self.shared.viewer_buffers()
    }

    /// The viewer's buffers, to write: no other borrow may be held.
    pub fn viewer_buffers_mut(&self) -> std::cell::RefMut<'_, ViewerBuffers> {
        self.shared.viewer_buffers_mut()
    }

    /// The gear figures.
    pub fn gear(&self) -> std::cell::Ref<'_, GearFigures> {
        self.physics.gear()
    }

    /// The gear figures, to write: no other borrow may be held.
    pub fn gear_mut(&self) -> std::cell::RefMut<'_, GearFigures> {
        self.physics.gear_mut()
    }

    /// The replay's work area.
    pub fn replay_work(&self) -> std::cell::Ref<'_, ReplayWork> {
        self.replay.replay_work()
    }

    /// The replay's work area, to write: no other borrow may be held.
    pub fn replay_work_mut(&self) -> std::cell::RefMut<'_, ReplayWork> {
        self.replay.replay_work_mut()
    }

    /// The effects' settings.
    pub fn effects_settings(&self) -> Ref<'_, EffectsSettings> {
        self.replay.viewer_and_kinds.marks_settings.get().borrow()
    }

    /// The effects' settings, to write: no other borrow may be held.
    pub fn effects_settings_mut(&self) -> RefMut<'_, EffectsSettings> {
        self.replay
            .viewer_and_kinds
            .marks_settings
            .get()
            .borrow_mut()
    }

    /// The effects' settings as the cell that holds them, for the effects to keep
    /// (`effects::init_marks`).
    pub fn effects_settings_cell(&self) -> &std::cell::RefCell<EffectsSettings> {
        self.replay.viewer_and_kinds.marks_settings.get()
    }

    /// The scene's faces.
    pub fn faces(&self) -> FacesRef<'_> {
        self.shared.buffers.faces()
    }

    /// The surface kinds' tables.
    pub fn kind_tables(&self) -> &'static KindTables {
        &crate::race::kind_store::KIND_TABLES
    }

    /// The checkpoints.
    pub fn checkpoints(&self) -> CheckpointsRef<'_> {
        self.shared.checkpoints()
    }

    /// The light records.
    pub fn light_records(&self) -> LightRecordsRef<'_> {
        LightRecordsRef::Store(&self.frame.light_records)
    }

    /// The engine tables.
    pub fn engine_tables(&self) -> EngineTablesRef<'_> {
        self.shared.buffers.engine_tables()
    }

    /// The polygon tables.
    pub fn polygon_tables(&self) -> PolygonTablesRef<'_> {
        self.shared.buffers.polygon_tables()
    }
}
