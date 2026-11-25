//! The effects' state in one struct, held by the race (`Race::effects`) and handed down by
//! reference to the code that draws the effects.

use crate::effects::mask_store::Masks;
use crate::effects::owner_groups_store::{Blocks, Clipping, FrameState, Kinds, Setup};
use crate::effects::particles_store::Particles;
use crate::effects::paths_store::Paths;
use crate::effects::pong_store::Pong;
use crate::effects::rain_store::Weather;
use crate::effects::ring_store::Ring;
use crate::effects::windscreen_drop_vars_store::WindscreenDrops;
use crate::effects::windscreen_flakes_store::WindscreenFlakes;
use crate::errors::BadInput;

/// The effects' state.
pub struct Effects {
    pub windscreen_flakes: WindscreenFlakes,
    pub pong: Pong,
    pub weather: Weather,
    pub particles: Particles,
    pub ring: Ring,
    pub windscreen_drops: WindscreenDrops,
    pub paths: Paths,
    pub masks: Masks,
    pub clipping: Clipping,
    pub blocks: Blocks,
    pub frame: FrameState,
    pub kinds: Kinds,
    pub setup: Setup,
}

impl Effects {
    /// The marks' settings the race handed `effects::init_marks`, as the cell that holds them;
    /// refused while there are none.
    fn settings_cell(
        &self,
    ) -> Result<
        &'static std::cell::RefCell<crate::race::effects_settings_store::EffectsSettings>,
        BadInput,
    > {
        match self.setup.marks.get() {
            Some(marks) if self.setup.settings.is_set.get() != 0 => Ok(marks),
            _ => Err(BadInput("no marks settings")),
        }
    }

    /// The marks' settings, to read; refused while there are none.
    pub fn settings(
        &self,
    ) -> Result<
        std::cell::Ref<'static, crate::race::effects_settings_store::EffectsSettings>,
        BadInput,
    > {
        self.settings_cell().map(std::cell::RefCell::borrow)
    }

    /// The marks' settings, to write: no other borrow of them may be held; refused while there
    /// are none.
    pub fn settings_mut(
        &self,
    ) -> Result<
        std::cell::RefMut<'static, crate::race::effects_settings_store::EffectsSettings>,
        BadInput,
    > {
        self.settings_cell().map(std::cell::RefCell::borrow_mut)
    }

    /// Car `n`'s memory list for its block's points (`CarEffects::points_list`); a car past
    /// the eight is refused, so is a missing settings record.
    pub fn car_points_list(
        &self,
        n: usize,
    ) -> Result<crate::race::effects_settings_store::CarPointsList<'static>, BadInput> {
        if n >= crate::race::effects_settings_store::CARS {
            return Err(BadInput("a car's points list past the eight"));
        }
        Ok(crate::race::effects_settings_store::CarPointsList::new(
            self.settings_cell()?,
            n,
        ))
    }

    /// The car blocks the race handed `init_marks` with its settings record; refused before
    /// the first (no car record names a block then).
    pub fn car_blocks(
        &self,
    ) -> Result<std::cell::Ref<'static, crate::race::blocks_store::CarBlocks>, BadInput> {
        self.setup
            .car_blocks
            .get()
            .map(crate::memory::session::DrawArc::borrow)
            .ok_or(BadInput("a car record without its block"))
    }

    /// The cars' drawing state the race handed `init_marks`; refused before the first.
    pub fn car_parts(
        &self,
    ) -> Result<std::cell::Ref<'static, crate::race::car_parts_store::CarParts>, BadInput> {
        self.setup
            .car_parts
            .get()
            .map(crate::memory::session::DrawArc::borrow)
            .ok_or(BadInput("a car record without its block"))
    }

    /// The race's stage tables `init_marks` was handed; refused before the first.
    pub fn stage(&self) -> Result<&'static crate::race::stage_data_store::StageData, BadInput> {
        self.setup
            .stage
            .get()
            .ok_or(BadInput("no stage tables handed to the marks"))
    }

    /// The car record a handle names (`effects_settings_store::car_handle`), none for 0; a
    /// value that names no record ends the program. None before the race's record is handed
    /// over (no handle is set then).
    pub fn car_record(
        &self,
        handle: u32,
    ) -> Option<std::cell::Ref<'static, crate::race::effects_settings_store::CarEffects>> {
        let cell = self.setup.marks.get()?;
        (handle != 0).then(|| std::cell::Ref::map(cell.borrow(), |m| m.car(handle)))
    }

    /// The car record a handle names, to write (see `car_record`): no other borrow of the
    /// settings may be held.
    pub fn car_record_mut(
        &self,
        handle: u32,
    ) -> Option<std::cell::RefMut<'static, crate::race::effects_settings_store::CarEffects>> {
        let cell = self.setup.marks.get()?;
        (handle != 0).then(|| std::cell::RefMut::map(cell.borrow_mut(), |m| m.car_mut(handle)))
    }

    /// Whether `car`'s whole matrix's block is set.
    pub fn has_whole(&self, car: &crate::race::effects_settings_store::CarEffects) -> bool {
        self.car_blocks().is_ok_and(|b| car.has_whole(&b))
    }

    /// Whether `car`'s part matrices' block is set.
    pub fn has_parts(&self, car: &crate::race::effects_settings_store::CarEffects) -> bool {
        self.car_blocks().is_ok_and(|b| car.has_parts(&b))
    }
}

impl Effects {
    /// The state at start-up: every store in its first state.
    pub const fn new() -> Self {
        Self {
            windscreen_flakes: WindscreenFlakes::new(),
            pong: Pong::new(),
            weather: Weather::new(),
            particles: Particles::new(),
            ring: Ring::new(),
            windscreen_drops: WindscreenDrops::new(),
            paths: Paths::new(),
            masks: Masks::new(),
            clipping: Clipping::new(),
            blocks: Blocks::new(),
            frame: FrameState::new(),
            kinds: Kinds::new(),
            setup: Setup::new(),
        }
    }
}
