//! The race's settings and results as the front end keeps them: the mode, the stage, the
//! direction, the players' settings (`RaceCar`) and the cars' results (`RaceResult`), held by the
//! game's thread (`RaceData`), and beside them the players' controls (`PlayerControls`), atomic
//! cells the input thread reads and writes too.

use crate::memory::session::{Bytes, GameThread};
use rc2k_core::menu::player::Player;
use rc2k_core::menu::stage_screens::SimulationSwitch;
use rc2k_core::race::outcome::RaceOutcome;
use std::cell::{Ref, RefCell, RefMut};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// A gap's first bytes: `runs` are (offset, bytes) of the non-zero ones.
const fn sparse<const N: usize>(runs: &[(usize, &[u8])]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut r = 0;
    while r < runs.len() {
        let (at, bytes) = runs[r];
        let mut i = 0;
        while i < bytes.len() {
            out[at + i] = bytes[i];
            i += 1;
        }
        r += 1;
    }
    out
}

/// The binding of `RaceCar::bindings` no word of the player's record goes to: the ninth device
/// binding's (key byte 0x5C), left as the store's start value (0) and read as it is.
pub const UNSET_BINDING: usize = 9;

/// One player's settings as the race variables keep them, less the controls
/// (`PlayerControls`): copies of fields of the player's record (`Player`), in the record's order
/// less the words the race does not take. Field docs name the record's field.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct RaceCar {
    /// `Player.tyre`.
    pub tyre: u32,
    /// `Player.brake_balance`.
    pub brake_balance: u32,
    /// `Player.ride_height`.
    pub ride_height: u32,
    /// `Player.suspension_stiffness`.
    pub suspension_stiffness: u32,
    /// `Player.steering_sensitivity`.
    pub steering_sensitivity: u32,
    /// `Player.gear_ratio`.
    pub gear_ratio: u32,
    /// `Player.damage`'s words but one (the one between them goes into `wear[9]`, which
    /// follows it).
    pub damage: [u32; 13],
    /// `Player.parts_wear` and `tyre_wear`, one word each.
    pub wear: [u32; 36],
    /// `Player.map_area`.
    pub map_area: u32,
    /// `Player.rear_mirror`.
    pub rear_mirror: u32,
    /// `Player.rev_counter`.
    pub rev_counter: u32,
    /// `Player.metric_units`.
    pub metric_units: u32,
    /// `Player.message_display`.
    pub message_display: u32,
    /// `Player.car_info`.
    pub car_info: u32,
    /// `Player.progress_bar`.
    pub progress_bar: u32,
    /// `Player.driver_info`.
    pub driver_info: u32,
    /// `Player.pace_notes`.
    pub pace_notes: u32,
    /// `Player.race_number`.
    pub race_number: u32,
    /// `Player.codriver_sex`.
    pub codriver_sex: u32,
    /// `Player.view`.
    pub view: u32,
}

/// The controls of one player's settings (the record from `Player.controller` on), atomic cells
/// beside the game thread's part.
///
/// Threads: the game's thread writes every word (the front end's pages, the replay viewer, a record
/// taken in: `take_settings`); the input thread reads them all to set a device up and writes
/// `controller` alone, when it makes a later player's controller none because it is an earlier
/// player's (`input::device_command`).
#[cfg_attr(test, repr(C))]
#[cfg_attr(test, derive(rc2k_derive::Cells))]
pub struct PlayerControls {
    /// `Player.controller`.
    pub controller: AtomicU32,
    /// `Player.gearing`; the network lobby keeps the car's colours here.
    pub gearing: AtomicU32,
    /// `Player.sensitivity_level`.
    pub sensitivity_level: AtomicU32,
    /// `Player.axis_codes`, the four bytes as one word.
    pub axis_codes: AtomicU32,
    /// `Player.controller_mode`.
    pub controller_mode: AtomicU32,
    /// `Player.end_zone_pct`: the end zone, percent.
    pub end_zone_pct: AtomicU32,
    /// `Player.centre_dead_zone_pct`: the centre dead zone, percent.
    pub centre_dead_zone_pct: AtomicU32,
    /// `Player.strength`.
    pub strength: AtomicU32,
    /// The record's word after `strength`: not taken (the saved record keeps its place).
    pub padding_after_strength: AtomicU32,
    /// The twelve bindings' controller words (`input::set_up_device`, by
    /// `rc2k_core::input::devices::DEVICE_BINDINGS`): `Player.bindings`' eleven words go to all but
    /// `UNSET_BINDING` (`race::single_rally`, `net::take_player_settings`).
    pub bindings: [AtomicU32; 12],
    /// `Player.keys`: the 12 bytes of the controls.
    pub keys: Bytes<12>,
}

impl PlayerControls {
    /// The controller chosen (0 none, else the pad's number + 1).
    pub fn controller(&self) -> u32 {
        self.controller.load(Relaxed)
    }

    pub fn set_controller(&self, controller: u32) {
        self.controller.store(controller, Relaxed);
    }

    /// The car's colours (the network lobby keeps them in the gearing word).
    pub fn gearing(&self) -> u32 {
        self.gearing.load(Relaxed)
    }

    pub fn set_gearing(&self, gearing: u32) {
        self.gearing.store(gearing, Relaxed);
    }

    /// The controller settings of a player's record: the controller, gearing, sensitivity, axes,
    /// mode, dead zones and strength, and the record's eleven bindings.
    pub fn take_settings(&self, p: &Player) {
        self.controller.store(p.controller, Relaxed);
        self.gearing.store(p.gearing, Relaxed);
        self.sensitivity_level.store(p.sensitivity_level, Relaxed);
        self.axis_codes
            .store(u32::from_le_bytes(p.axis_codes), Relaxed);
        self.controller_mode.store(p.controller_mode, Relaxed);
        self.end_zone_pct.store(p.end_zone_pct, Relaxed);
        self.centre_dead_zone_pct
            .store(p.centre_dead_zone_pct, Relaxed);
        self.strength.store(p.strength, Relaxed);
        for (cell, word) in self.recorded_bindings().zip(p.bindings.words()) {
            cell.store(word, Relaxed);
        }
    }

    /// The binding words the player's record's eleven go to, in order: all but `UNSET_BINDING`.
    pub fn recorded_bindings(&self) -> impl Iterator<Item = &AtomicU32> {
        let (head, tail) = self.bindings.split_at(UNSET_BINDING);
        head.iter().chain(&tail[1..])
    }
}

/// A car's result as the race leaves it.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct RaceResult {
    /// The car's time.
    pub time: u32,
    /// One more word.
    pub word: u32,
    /// The seconds, a float.
    pub secs: f32,
    /// The result: none, left, or the race's word for the car's finish.
    #[plain(word)]
    pub result: RaceOutcome,
    /// The 0x40 bytes of data (the best line's text), as sixteen little-endian words: the car's
    /// times at the splits too.
    pub data: [u32; 16],
    /// The car's eight impact marks, from and back to `Player::impact_marks`.
    pub impact_marks: [u32; 8],
}

impl RaceResult {
    /// The data's 0x40 bytes.
    pub fn data_bytes(&self) -> [u8; 64] {
        let mut bytes = [0u8; 64];
        for (chunk, word) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&self.data) {
            *chunk = word.to_le_bytes();
        }
        bytes
    }

    /// The data's 0x40 bytes put in.
    pub fn set_data_bytes(&mut self, bytes: &[u8; 64]) {
        for (word, chunk) in self.data.iter_mut().zip(bytes.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*chunk);
        }
    }

    /// How many split times the record's own data holds (the sixteen the game keeps).
    pub fn split_times_in_data(&self) -> usize {
        self.data.len()
    }

    /// The car's time at split `split` kept in the record from its data on: sixteen words in
    /// `data`, then on into the impact marks; a split whose word is past the record is refused
    /// and nothing is written.
    pub fn set_split_time(
        &mut self,
        split: usize,
        time: u32,
    ) -> Result<(), crate::errors::BadInput> {
        let data_words = self.data.len();
        if split < data_words {
            self.data[split] = time;
            return Ok(());
        }
        *self
            .impact_marks
            .get_mut(split - data_words)
            .ok_or(crate::errors::BadInput(
                "a split's time past the result's record",
            ))? = time;
        Ok(())
    }
}

/// The race's settings as the front end keeps them (the variables `race::copy_settings_in`
/// copies to the race's own): the mode, the stage, the direction,
/// the options and the first two players' settings.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct RaceSettings {
    /// Whether the A8 game's new simulation is unlocked (`menu::apply_cheats`).
    #[plain(word)]
    pub a8_game: SimulationSwitch,
    /// A copy of the standings summary (`ChampView.summary`): 1 while the summary
    /// (`BestTables::summary`) is taken, or 0.
    pub rivals: u32,
    /// The stage chosen.
    pub stage: u32,
    /// The run's kind argument.
    pub run_kind: u32,
    /// 1 when the race is not an event's and has more than one player (any other number than
    /// 1 counts as not set: `no_replay_set`).
    pub no_replay: u32,
    /// 1, or 2 in the events' one-car modes.
    pub race_mode: u32,
    /// A copy of `ScreenFlow.kept`, put back after the race.
    pub kept: u32,
    /// The current player's car kind (the race's `race_car_kinds`): the record's car kind word.
    pub car_kind_current: u32,
    /// Player 1's record's car kind word.
    pub car_kind_first: u32,
    /// The stage's direction (the selected group's copy).
    pub direction: u32,
    /// Never used; 0 at start.
    pub unused_after_direction: u32,
    /// The track entry's first extra word.
    pub track_1c: u32,
    /// The track entry's second extra word.
    pub track_20: u32,
    /// The lens flare option, copied from `MenuOptions.lens_flare`.
    pub lens_flare: u32,
    /// Unused; 100 (0x64) at start.
    pub unused_percent_a: u32,
    /// Unused; 100 (0x64) at start.
    pub unused_percent_b: u32,
    /// The reflections option (graphics page), copied from
    /// `MenuOptions.reflections`.
    pub reflections: u32,
    /// The car shadows option, copied from
    /// `MenuOptions.car_shadows`.
    pub car_shadows: u32,
    /// The car detail option, copied from `MenuOptions.car_detail`.
    pub car_detail: u32,
    /// The headlights option (all cars' lamps), copied from
    /// `MenuOptions.headlights`.
    pub headlights: u32,
    /// The players' settings: [0] the current player's (the "second set"), [1] player 1's (the
    /// "first set").
    pub cars: [RaceCar; 2],
}

/// The visual options the player chose on the options pages (the words as the options file keeps
/// them: any value but the usual 0 / 1 / 2 behaves as the readers' comparisons say).
#[derive(Clone, Copy, Debug, PartialEq, Eq, rc2k_derive::PlainRecord)]
pub struct VisualOptions {
    pub lens_flare: u32,
    pub reflections: u32,
    pub car_shadows: u32,
    pub car_detail: u32,
    pub headlights: u32,
}

impl RaceSettings {
    /// Whether the race keeps no replay (`no_replay` is 1).
    pub fn no_replay_set(&self) -> bool {
        self.no_replay == 1
    }
}

impl VisualOptions {
    /// The options as the course hash lists them: lens flare, faces' shine, car shadows, see-through
    /// windows, lamps.
    pub fn words(&self) -> [u32; 5] {
        [
            self.lens_flare,
            self.reflections,
            self.car_shadows,
            self.car_detail,
            self.headlights,
        ]
    }

    /// Whether the faces shine (any value but 0).
    pub fn faces_shine(&self) -> bool {
        self.reflections != 0
    }

    /// Whether all cars' lamps light objects (exactly 1).
    pub fn all_cars_lamps_light(&self) -> bool {
        self.headlights == 1
    }
}

impl RaceSettings {
    /// Takes the visual options the player chose on the options pages.
    pub fn set_visual_options(&mut self, options: &VisualOptions) {
        self.lens_flare = options.lens_flare;
        self.reflections = options.reflections;
        self.car_shadows = options.car_shadows;
        self.car_detail = options.car_detail;
        self.headlights = options.headlights;
    }

    /// The visual options the race is set up with.
    pub fn visual_options(&self) -> VisualOptions {
        VisualOptions {
            lens_flare: self.lens_flare,
            reflections: self.reflections,
            car_shadows: self.car_shadows,
            car_detail: self.car_detail,
            headlights: self.headlights,
        }
    }
}

/// The race's results.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct RaceResults {
    /// The arcade race's stage (the race's `RaceVars.race_stage`).
    pub race_stage: u32,
    /// The arcade race's level (the race's `RaceVars.race_level`).
    pub race_level: u32,
    /// A figure of the race (the record's start-place side;
    /// `race::race_shell`).
    pub figure_ffc: u32,
    /// A figure of the race (the race's `RaceTables.start_place`).
    pub figure_000: u32,
    /// The current player's record's service time.
    pub service_spent_current: u32,
    /// Player 1's record's service time.
    pub service_spent_first: u32,
    /// The current player's record's HUD bits;
    /// goes back to it.
    pub hud_bits_current: u32,
    /// Player 1's record's HUD bits.
    pub hud_bits_first: u32,
    /// The current player's record's flags.
    pub flags_current: u32,
    /// Player 1's record's flags.
    pub flags_first: u32,
    /// The two cars' results: [0] the current car's, [1] the first car's.
    pub results: [RaceResult; 2],
    /// The arcade race's index into the stage table
    /// (`drive::finish_race`).
    pub stage_index: u32,
    /// The finishing player (the car block's finishing player field).
    pub finish_player: u32,
    /// The cars' kind (into `race_car_kinds`).
    pub finish_kind: u32,
    /// 1 at the championship's finish / the arcade final.
    pub finished: u32,
}

/// The third and fourth players' of a split screen of more than two: their settings, car kinds,
/// results and the words the first two players' sides keep in `RaceResults`. Kept apart from the
/// first two players' so that theirs stay as the game laid them out.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct RaceMore {
    /// Players 3 and 4's settings, beside the first two's.
    pub cars: [RaceCar; 2],
    pub car_kinds: [u32; 2],
    pub results: [RaceResult; 2],
    pub service_spent: [u32; 2],
    pub hud_bits: [u32; 2],
    pub flags: [u32; 2],
}

/// What the game's thread keeps of the race's settings and results.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct RaceData {
    /// The race's settings as the front end keeps them.
    pub settings: RaceSettings,
    /// The race's results.
    pub results: RaceResults,
    /// Players 3 and 4's.
    pub more: RaceMore,
}

/// The race's settings and results: the game thread's data and the players' controls.
pub struct RaceState {
    /// The players' controls, the current player's first, then player 1's, then 3 and 4's: the
    /// input thread reads and writes them (`input::device_command`).
    pub controls: [PlayerControls; 4],
    /// The rest, which only the game's thread reaches. Borrowed for one statement or one loop
    /// step at a time, never across a call that borrows it again.
    data: GameThread<RefCell<RaceData>>,
}

impl RaceState {
    /// The settings and results, to read: no write borrow may be held.
    pub fn data(&self) -> Ref<'_, RaceData> {
        self.data.get().borrow()
    }

    /// The settings and results, to write: no other borrow may be held.
    pub fn data_mut(&self) -> RefMut<'_, RaceData> {
        self.data.get().borrow_mut()
    }

    /// The data's cell, for the test registry.
    #[cfg(test)]
    pub fn data_cell(&self) -> &RefCell<RaceData> {
        self.data.get()
    }

    /// The word of the data that `word` picks.
    pub fn word(&self, word: Word) -> u32 {
        (word.get)(&self.data())
    }

    /// The word of the data that `word` picks set to `value`.
    pub fn set_word(&self, word: Word, value: u32) {
        (word.set)(&mut self.data_mut(), value);
    }
}

/// A word of the race's data picked by its field, for the tables that name a word to read or
/// write (`state_word!(settings.stage)`).
#[derive(Clone, Copy)]
pub struct Word {
    pub get: fn(&RaceData) -> u32,
    pub set: fn(&mut RaceData, u32),
}

/// `state_word!(path)`: the `Word` of the field `path` of `RaceData`, as
/// `state_word!(settings.cars[0].tyre)`.
macro_rules! state_word {
    ($($path:tt)+) => {
        $crate::race::state_store::Word {
            get: |data| data.$($path)+,
            set: |data, value| data.$($path)+ = value,
        }
    };
}
pub(crate) use state_word;

impl RaceData {
    /// Player `k`'s settings: 0 the current player's, 1 player 1's, then 3 and 4's (`k` below 4).
    pub fn car(&self, k: usize) -> &RaceCar {
        match k {
            0 | 1 => &self.settings.cars[k],
            _ => &self.more.cars[k - 2],
        }
    }

    /// Player `k`'s settings, to write.
    pub fn car_mut(&mut self, k: usize) -> &mut RaceCar {
        match k {
            0 | 1 => &mut self.settings.cars[k],
            _ => &mut self.more.cars[k - 2],
        }
    }

    /// Player `k`'s record's car kind word (the same order).
    pub fn car_kind(&self, k: usize) -> u32 {
        match k {
            0 => self.settings.car_kind_current,
            1 => self.settings.car_kind_first,
            _ => self.more.car_kinds[k - 2],
        }
    }

    /// Player `k`'s record's car kind word, to write.
    pub fn car_kind_mut(&mut self, k: usize) -> &mut u32 {
        match k {
            0 => &mut self.settings.car_kind_current,
            1 => &mut self.settings.car_kind_first,
            _ => &mut self.more.car_kinds[k - 2],
        }
    }

    /// Player `k`'s car's result.
    pub fn result(&self, k: usize) -> &RaceResult {
        match k {
            0 | 1 => &self.results.results[k],
            _ => &self.more.results[k - 2],
        }
    }

    /// What the race left for player `k`'s car.
    pub fn outcome(&self, k: usize) -> RaceOutcome {
        self.result(k).result
    }

    /// Player `k`'s car given an outcome.
    pub fn set_outcome(&mut self, k: usize, outcome: RaceOutcome) {
        self.result_mut(k).result = outcome;
    }

    /// Player `k`'s car's result, to write.
    pub fn result_mut(&mut self, k: usize) -> &mut RaceResult {
        match k {
            0 | 1 => &mut self.results.results[k],
            _ => &mut self.more.results[k - 2],
        }
    }

    /// Player `k`'s record's service time.
    pub fn service_spent(&self, k: usize) -> u32 {
        match k {
            0 => self.results.service_spent_current,
            1 => self.results.service_spent_first,
            _ => self.more.service_spent[k - 2],
        }
    }

    /// Player `k`'s record's service time, to write.
    pub fn service_spent_mut(&mut self, k: usize) -> &mut u32 {
        match k {
            0 => &mut self.results.service_spent_current,
            1 => &mut self.results.service_spent_first,
            _ => &mut self.more.service_spent[k - 2],
        }
    }

    /// Player `k`'s HUD bits word.
    pub fn hud_bits(&self, k: usize) -> u32 {
        match k {
            0 => self.results.hud_bits_current,
            1 => self.results.hud_bits_first,
            _ => self.more.hud_bits[k - 2],
        }
    }

    /// Player `k`'s HUD bits word, to write.
    pub fn hud_bits_mut(&mut self, k: usize) -> &mut u32 {
        match k {
            0 => &mut self.results.hud_bits_current,
            1 => &mut self.results.hud_bits_first,
            _ => &mut self.more.hud_bits[k - 2],
        }
    }

    /// Player `k`'s parts-present word.
    pub fn flags(&self, k: usize) -> u32 {
        match k {
            0 => self.results.flags_current,
            1 => self.results.flags_first,
            _ => self.more.flags[k - 2],
        }
    }

    /// Player `k`'s parts-present word, to write.
    pub fn flags_mut(&mut self, k: usize) -> &mut u32 {
        match k {
            0 => &mut self.results.flags_current,
            1 => &mut self.results.flags_first,
            _ => &mut self.more.flags[k - 2],
        }
    }
}

/// The keys of the first player and of the others as the game starts them.
const FIRST_KEYS: [u8; 12] = [
    0x2c, 0x2d, 0x66, 0x6b, 0x39, 0x69, 0x68, 0x26, 0x27, 0x2e, 0x19, 0x28,
];
const SECOND_KEYS: [u8; 12] = [
    0x4f, 0x50, 0x4d, 0x51, 0x52, 0x4e, 0x53, 0x4a, 0x48, 0x49, 0x4c, 0x4b,
];

/// A race car's settings as the game starts them: the player's race number.
pub(crate) const fn starting_car(race_number: u32) -> RaceCar {
    RaceCar {
        tyre: 0,
        brake_balance: 0x32,
        ride_height: 0x32,
        suspension_stiffness: 0x32,
        steering_sensitivity: 0x32,
        gear_ratio: 2,
        damage: [0; 13],
        wear: [0; 36],
        map_area: 0,
        rear_mirror: 0,
        rev_counter: 0,
        metric_units: 0,
        message_display: 0,
        car_info: 1,
        progress_bar: 1,
        driver_info: 1,
        pace_notes: 1,
        race_number,
        codriver_sex: 0,
        view: 1,
    }
}

/// A player's controls as the game starts them: the keys.
const fn starting_controls(keys: &[u8; 12]) -> PlayerControls {
    PlayerControls {
        controller: AtomicU32::new(0),
        gearing: AtomicU32::new(0),
        sensitivity_level: AtomicU32::new(0),
        axis_codes: AtomicU32::new(0x2011000),
        controller_mode: AtomicU32::new(0),
        end_zone_pct: AtomicU32::new(0),
        centre_dead_zone_pct: AtomicU32::new(0xa),
        strength: AtomicU32::new(0),
        padding_after_strength: AtomicU32::new(0),
        bindings: [
            AtomicU32::new(0x200),
            AtomicU32::new(0x100),
            AtomicU32::new(0x400),
            AtomicU32::new(0x800),
            AtomicU32::new(0x201),
            AtomicU32::new(0x101),
            AtomicU32::new(2),
            AtomicU32::new(0),
            AtomicU32::new(0),
            AtomicU32::new(0),
            AtomicU32::new(0),
            AtomicU32::new(0),
        ],
        keys: Bytes::new(sparse::<12>(&[(0x0, keys)])),
    }
}

/// A car's result as the game starts it.
const fn starting_result() -> RaceResult {
    RaceResult {
        time: 0,
        word: 0,
        secs: 0.0,
        result: RaceOutcome::RACING,
        data: [0xffff_ffff; 16],
        impact_marks: [0; 8],
    }
}

impl RaceState {
    /// The starting values.
    pub const fn new() -> Self {
        RaceState {
            controls: [
                starting_controls(&FIRST_KEYS),
                starting_controls(&SECOND_KEYS),
                starting_controls(&SECOND_KEYS),
                starting_controls(&SECOND_KEYS),
            ],
            data: GameThread::new(RefCell::new(RaceData {
                settings: RaceSettings {
                    a8_game: SimulationSwitch::Locked,
                    rivals: 0,
                    stage: 0,
                    run_kind: 0,
                    no_replay: 0,
                    race_mode: 1,
                    kept: 0,
                    car_kind_current: 0,
                    car_kind_first: 0,
                    direction: 0,
                    unused_after_direction: 0,
                    track_1c: 0x2d,
                    track_20: 0x19,
                    lens_flare: 0,
                    unused_percent_a: 0x64,
                    unused_percent_b: 0x64,
                    reflections: 0,
                    car_shadows: 0,
                    car_detail: 0,
                    headlights: 0,
                    cars: [starting_car(0x61), starting_car(0x60)],
                },
                results: RaceResults {
                    race_stage: 0,
                    race_level: 0,
                    figure_ffc: 0,
                    figure_000: 0,
                    service_spent_current: 0,
                    service_spent_first: 0,
                    hud_bits_current: 0xffffffff,
                    hud_bits_first: 0xffffffff,
                    flags_current: 0,
                    flags_first: 0,
                    results: [const { starting_result() }; 2],
                    stage_index: 0,
                    finish_player: 1,
                    finish_kind: 0,
                    finished: 0,
                },
                more: RaceMore {
                    cars: [starting_car(0x5F), starting_car(0x5E)],
                    car_kinds: [0; 2],
                    results: [const { starting_result() }; 2],
                    service_spent: [0; 2],
                    hud_bits: [0xffffffff; 2],
                    flags: [0; 2],
                },
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Players 0 and 1 are the game's own two sides; 2 and 3 are the ones kept apart, each with a
    /// side of its own.
    #[test]
    fn four_players_have_four_sides() {
        let state = RaceState::new();
        let data = state.data();
        assert!(std::ptr::eq(
            data.car(0),
            std::ptr::from_ref(&data.settings.cars[0])
        ));
        assert!(std::ptr::eq(
            data.car(1),
            std::ptr::from_ref(&data.settings.cars[1])
        ));
        assert!(std::ptr::eq(
            data.result(1),
            std::ptr::from_ref(&data.results.results[1])
        ));
        let sides: Vec<*const RaceCar> = (0..4).map(|k| std::ptr::from_ref(data.car(k))).collect();
        for (a, first) in sides.iter().enumerate() {
            for second in &sides[a + 1..] {
                assert!(!std::ptr::eq(*first, *second));
            }
        }
        // The third and fourth start with their own race numbers.
        assert_eq!(data.car(2).race_number, 0x5F);
        assert_eq!(data.car(3).race_number, 0x5E);
        assert_eq!(data.hud_bits(3), 0xFFFF_FFFF);
    }

    /// The word a table names is read and written through the record.
    #[test]
    fn a_named_word_is_read_and_written() {
        let state = RaceState::new();
        let tyre = state_word!(settings.cars[1].tyre);
        state.set_word(tyre, 7);
        assert_eq!(state.word(tyre), 7);
        assert_eq!(state.data().settings.cars[1].tyre, 7);
        assert_eq!(state.data().settings.cars[0].tyre, 0);
    }
}
