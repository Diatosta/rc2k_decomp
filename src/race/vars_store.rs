//! The race's variables before the draw state: the race's settings as the race code reads them
//! (stage, direction, car kinds, tyres, run kind, split, settings words; `race::settings_copy`
//! fills them), the checkpoints and the best line's work, and the mud texture's state. Cells
//! read and written on the game's thread; the drawing parts read them through the lent store.

use crate::memory::session::ConstFloat;
use std::cell::RefCell;

/// A factor of the view's scale (`scene::set_view_window`); nothing writes it.
pub const SCALE_FACTOR: ConstFloat = ConstFloat::new(6.1035157e-06);

/// The fade texture coordinates (`scene::draw_polygon`, `race::skidmarks`); nothing writes them.
pub const FADE_UV: [u32; 2] = [0x3F78_0000, 0x3D00_0000];

/// The race variables the drawing parts read, copied when a drawing scope opens.
#[derive(Clone, Copy)]
pub struct DrawnVars {
    settings_words: [u32; 5],
    run_kind: u32,
    mud_thrown_count: u32,
    checkpoint_count: u32,
    split: u32,
    scene_switch: bool,
    stage_number: u32,
}

/// The race variables as one reader finds them: the game's thread's own (read through the store
/// when used), or a drawing part's copy.
#[derive(Clone, Copy)]
pub enum DrawnVarsRef<'a> {
    Store(&'a RefCell<RaceVars>),
    Copy(&'a DrawnVars),
}

impl DrawnVarsRef<'_> {
    /// The graphics option `n` (`RaceVars::settings_words`).
    pub fn settings_word(self, n: usize) -> u32 {
        match self {
            Self::Store(v) => v.borrow().settings_words[n],
            Self::Copy(v) => v.settings_words[n],
        }
    }

    /// The race's run kind (`RaceVars::run_kind`).
    pub fn run_kind(self) -> u32 {
        match self {
            Self::Store(v) => v.borrow().run_kind,
            Self::Copy(v) => v.run_kind,
        }
    }

    /// The first texture's thrown-mud count (`RaceVars::mud_thrown_counts`).
    pub fn mud_thrown_count(self) -> u32 {
        match self {
            Self::Store(v) => v.borrow().mud_thrown_counts[0],
            Self::Copy(v) => v.mud_thrown_count,
        }
    }

    /// The checkpoint count (`RaceVars::checkpoint_count`).
    pub fn checkpoint_count(self) -> u32 {
        match self {
            Self::Store(v) => v.borrow().checkpoint_count,
            Self::Copy(v) => v.checkpoint_count,
        }
    }
    /// The screen split / players (`RaceVars::split`).
    pub fn split(self) -> u32 {
        match self {
            Self::Store(v) => v.borrow().split,
            Self::Copy(v) => v.split,
        }
    }

    /// The scene switch (`RaceVars::scene_switch`).
    pub fn scene_switch(self) -> bool {
        match self {
            Self::Store(v) => v.borrow().scene_switch,
            Self::Copy(v) => v.scene_switch,
        }
    }

    /// The stage number (`RaceVars::stage_number`).
    pub fn stage_number(self) -> u32 {
        match self {
            Self::Store(v) => v.borrow().stage_number,
            Self::Copy(v) => v.stage_number,
        }
    }
}

#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct RaceVars {
    /// A scene switch (`race::show_replay_still`; read by `physics::car_lighting`,
    /// `race::skid_laying`).
    pub scene_switch: bool,
    /// `drive::pause_until_key`'s wait (0x1E, counted down).
    pub pause_wait: u32,
    /// A scale put back at the race's end (`race::race_end`).
    pub kept_scale: f32,
    /// The race's tick count (`drive::race_tick`).
    pub race_ticks: u32,
    /// Each car's tyres (the players' `settings.cars[n].tyre`); the car's gravel
    /// texture switch (`scene::load_texture_picture` reads eight).
    pub car_tyres: [u32; 8],
    /// The best line's face total (`race::best_line`).
    pub line_face_total: u32,
    /// The checkpoint count.
    pub checkpoint_count: u32,
    /// The last checkpoint's number.
    pub last_checkpoint: u32,
    /// The best line's face kind.
    pub line_face_kind: u32,
    /// The replay's camera counts, 1 and 2.
    pub replay_camera_counts: [u32; 2],
    /// The surface shares, as the whole numbers `race::surface_shares` leaves (it adds them
    /// as floats on its own).
    pub surface_shares: [u32; 16],
    /// The map's anchor count.
    pub map_anchor_count: u32,
    /// The stage number (`settings.stage`).
    pub stage_number: u32,
    /// The stage's direction (`settings.direction`).
    pub direction: u32,
    /// Each car's kind: [0] the current (`settings.car_kind_current`), [1] the first
    /// (`car_kind_first`), then the others.
    pub race_car_kinds: [u32; 8],
    /// Each car's colours word (`net::set_up_race`; the stored blocks' gearbox kind; the
    /// players' `settings.cars[n].gearing`).
    pub car_colours: [u32; 8],
    /// The textures' mip setting (`scene::set_filters`, `scene::try_allocate_textures`).
    pub mip_setting: u32,
    /// The race's run kind (`settings.run_kind`; 2: the cars by place; splits, views,
    /// hidden kinds).
    pub run_kind: u32,
    /// `settings.kept`: the screen split / players (`race::frame`, `hud::overlay_pass`, the
    /// gear choice).
    pub split: u32,
    /// The graphics options (`settings.lens_flare`, `reflections`, `car_shadows`,
    /// `car_detail`, `headlights`; the ini keys `[shaunlensflare]`, `[shaunreflections]`,
    /// `[shauncarshadow]`, `[shauncardetail]`, `[shaunheadlights]`): [0] the lens flare (through
    /// `listener_figures[0]`, which gates and fades `effects::draw_lens_flare`), [1] the faces'
    /// shine, [2] car shadows, [3] see-through windows 0 / 1 / 2 (none, the viewed car, all cars),
    /// [4] all cars' lamps light objects.
    pub settings_words: [u32; 5],
    /// The standings summary's block id (`settings.rivals`).
    pub rivals: u32,
    /// Whether no replay is kept (`settings.no_replay`).
    pub no_replay: u32,
    /// The race's level (`results.race_level`).
    pub race_level: u32,
    /// The race's stage, less 1 (`results.race_stage`).
    pub race_stage: u32,
    /// The cars' start numbers (`net::set_up_race`).
    pub start_numbers: [u32; 8],
    /// The mud file's path, "files\b\mudfile.0xx" (`race::mud`; the digits start at byte 0x11).
    #[plain(bytes)]
    pub mud_path: [u8; 20],
    /// [0] turned into [1] (`race::mud_texture_turn`).
    pub mud_turn_a: [u32; 2],
    /// The same.
    pub mud_turn_b: [u32; 2],
    /// The texture's thrown mud units (`race::update_mud_texture`).
    pub mud_throws: u32,
    /// The texture's splash units (`race::update_mud_texture`).
    pub mud_splashes: u32,
    /// The mud's splash colours.
    pub mud_colours: [u32; 256],
    /// The extra throws' running sum (`race::throw_mud_texel`).
    pub mud_extra_sum: u32,
    /// The packed mud state (`race::mud_texture_turn`).
    pub mud_packed: u32,
    /// The splash's column count (`race::splash_mud`).
    pub mud_column: u32,
    /// The splash's row count (`race::splash_mud`).
    pub mud_row: u32,
    /// The texture locked (`race::update_mud_texture`).
    pub mud_locked: u32,
    /// The first of the mud state's 18 dwords.
    pub mud_frames: u32,
    /// The mud texture worked on.
    pub mud_texture: u32,
    /// Each texture's thrown mud.
    pub mud_thrown_in: [f32; 4],
    /// Each texture's splashes.
    pub mud_splashes_in: [f32; 4],
    /// Each texture's thrown count.
    pub mud_thrown_counts: [u32; 4],
    /// Each texture's splash count.
    pub mud_splash_counts: [u32; 4],
    /// [0] the drive's, [1] the slip's (`physics::accumulate_mud`).
    pub mud_scale_a: [f32; 2],
    /// The same, the second.
    pub mud_scale_b: [f32; 2],
}

impl RaceVars {
    /// The graphics options the race is drawn with (`settings_words`, in their order).
    pub fn set_graphics_options(&mut self, options: &crate::race::state_store::VisualOptions) {
        let words = [
            options.lens_flare,
            options.reflections,
            options.car_shadows,
            options.car_detail,
            options.headlights,
        ];
        self.settings_words = words;
    }

    /// What the drawing parts read, as it stands.
    pub fn drawn(&self) -> DrawnVars {
        DrawnVars {
            settings_words: self.settings_words,
            run_kind: self.run_kind,
            mud_thrown_count: self.mud_thrown_counts[0],
            checkpoint_count: self.checkpoint_count,
            split: self.split,
            scene_switch: self.scene_switch,
            stage_number: self.stage_number,
        }
    }

    pub const fn new() -> Self {
        Self {
            scene_switch: false,
            pause_wait: 0,
            kept_scale: 384.0,
            race_ticks: 0,
            car_tyres: [0; 8],
            line_face_total: 0,
            checkpoint_count: 0,
            last_checkpoint: 0,
            line_face_kind: 0,
            replay_camera_counts: [0; 2],
            surface_shares: [0; 16],
            map_anchor_count: 0,
            stage_number: 0,
            direction: 0,
            race_car_kinds: [1; 8],
            car_colours: [0; 8],
            mip_setting: 0,
            run_kind: 0,
            split: 0,
            settings_words: [1, 1, 1, 0, 0],
            rivals: 0,
            no_replay: 0,
            race_level: 0,
            race_stage: 0,
            start_numbers: [1; 8],
            mud_path: [
                0x66, 0x69, 0x6C, 0x65, 0x73, 0x5C, 0x62, 0x5C, 0x6D, 0x75, 0x64, 0x66, 0x69, 0x6C,
                0x65, 0x2E, 0x30, 0x78, 0x78, 0,
            ],
            mud_turn_a: [0; 2],
            mud_turn_b: [0; 2],
            mud_throws: 0,
            mud_splashes: 0,
            mud_colours: [0; 256],
            mud_extra_sum: 0,
            mud_packed: 0,
            mud_column: 0,
            mud_row: 0,
            mud_locked: 0,
            mud_frames: 0,
            mud_texture: 0,
            mud_thrown_in: [0.0; 4],
            mud_splashes_in: [0.0; 4],
            mud_thrown_counts: [0; 4],
            mud_splash_counts: [0; 4],
            mud_scale_a: [0.0; 2],
            mud_scale_b: [0.075, 0.008],
        }
    }
}
