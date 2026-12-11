//! The start and tables work: the stage time factors, the arcade mode's tables by rally and stage
//! (cars, places, car types and numbers), the cars data text read in place, the noise seed, the
//! start and pace cars' values, the car kind order, and the camera's share and ground-turn
//! variables, as plain values of one record the race's shared group holds.

#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct RaceTables {
    /// The factor by section for the last three record times (`menu::scale_stage_times`).
    pub stage_time_factors_last: [f32; 6],
    /// The factor by section for the first record time (`menu::scale_stage_times`).
    pub stage_time_factors_first: [f32; 6],
    /// The arcade cars count by rally (`race::set_up_mode_2_cars`).
    pub arcade_cars_by_rally: [u32; 6],
    /// The best place wanted by arcade stage (six stages); `race::set_up_mode_2_cars` copies
    /// the stage's entry to `best_place`.
    pub arcade_best_place_by_stage: [u32; 6],
    /// The share a car gets on the last start place by arcade rally (six rallies);
    /// `race::set_up_mode_2_cars` copies the rally's entry to `start_share_last`.
    pub start_share_last_by_rally: [u32; 6],
    /// The share on the first start place by arcade rally; copied to `start_share_first` by
    /// `race::set_up_mode_2_cars`.
    pub start_share_first_by_rally: [u32; 6],
    /// The time percentage by difficulty level (`race::race_cars` prints it); 36 entries.
    pub time_percentages: [u32; 36],
    /// 0x17 floats by car kind (`race::race_cars`).
    pub kind_time_factors: [f32; 23],
    /// `car_data_text` and the two bytes after it: the cars data text, 0x708 bytes, read
    /// in place (`race::read_stage_car_numbers`, `race::race_cars`).
    pub car_data_text: [u32; 450],
    /// The step of the start blend (`drive::start_blend`).
    pub start_blend_step: f32,
    /// Scale of the push apart of the pace cars (`drive::start_cars_behind`).
    pub pace_push_scale: f32,
    /// The float 30.0, never written: the speed
    /// `drive::drive_computer_car` eases the computer's wanted speed toward (`int_toward_to_int`).
    /// It is also slot 0 of the cars-by-place table that runs on into `arcade_car_kinds`
    /// (`race::panel_neighbours` reads `[place]` and `[place + 1]`): only a place of 0 would read
    /// the 30.0 as a car (refused there).
    pub computer_ease_speed: u32,
    /// Each car's type 1 .. 3, 89 rooms; also the cars by start
    /// (`race::set_up_mode_2_cars`, `drive::start_cars_behind`, `race::panel_neighbours`).
    pub arcade_car_kinds: [u32; 89],
    /// Read as the number at place -1 by `race::panel_neighbours`; `arcade_car_numbers`
    /// follows it.
    pub number_before_first: u32,
    /// Each car's number by start (`race::set_up_mode_2_cars`, `drive::start_cars_behind`,
    /// `drive::start_car_on_line`, `race::panel_neighbours`).
    pub arcade_car_numbers: [u32; 90],
    /// The noise seed (`race::set_up_mode_2_cars`, `race::race_end`, `race::credits_race`).
    pub noise_seed: u32,
    /// The start in use (`drive::start_car_on_line`, `drive::start_cars_behind`).
    pub start_slot: u32,
    /// The share of the last start place (`lo` of
    /// `rc2k_core::drive::start_places::start_share`, which blends it to `start_share_first` by the
    /// start's place); set by `race::set_up_mode_2_cars`.
    pub start_share_last: f32,
    /// The share of the first start place (`hi` of `start_share`); set by
    /// `race::set_up_mode_2_cars`.
    pub start_share_first: f32,
    /// The start's share (`drive::start_car_on_line`).
    pub start_share: f32,
    /// The start speed, loaded as a float (`drive::start_car_on_line`,
    /// `drive::start_cars_behind`).
    pub start_speed: f32,
    /// "NUM arcadecars", the starts count (`race::set_up_mode_2_cars`,
    /// `race::panel_neighbours`, `drive::start_cars_behind`).
    pub arcade_cars: u32,
    /// No code names it; it keeps its place between the starts count and the start place,
    /// which `dword_from` reads over when a table's index runs past its end.
    #[hash_path = "reserved_b7c"]
    pub padding_after_arcade_cars: u32,
    /// "arc start pos (1-n)" (`race::set_up_mode_2_cars`, `race::settings_copy`,
    /// `race::race_shell`).
    pub start_place: u32,
    /// "bestpos" (`race::set_up_mode_2_cars`).
    pub best_place: u32,
    /// The first pace car's start (`drive::start_cars_behind`).
    pub pace_start_a: u32,
    /// The second pace car's start (`drive::start_cars_behind`). Written with the three
    /// before it as a run.
    pub pace_start_b: u32,
    /// The first pace car's distance (`drive::start_cars_behind`).
    pub pace_distance_a: u32,
    /// The second pace car's distance (`drive::start_cars_behind`).
    pub pace_distance_b: u32,
    /// The gap at which the lead has passed a pace car (`drive::start_cars_behind`).
    pub pace_pass_gap: u32,
    /// The gap a pace car is moved by (`drive::start_cars_behind`).
    pub pace_back_gap: u32,
    /// The sum of the two gaps (`drive::start_cars_behind`).
    pub pace_gap_sum: u32,
    /// The order of the car kinds, 0x22 entries (the last two overlap `view_share` and
    /// `camera_turn_step`); `race::index_of_kind` searches it.
    pub kind_order: [u32; 32],
    /// The share of a view change done (`physics::ease_view_angles`, `ease_view_blend`,
    /// `physics::camera_view`).
    pub view_share: f32,
    /// The camera's turn step, -1 or 0x4000000 and down (`physics::camera_avoid_ground`).
    pub camera_turn_step: u32,
    /// 0 / -1 flag set by the camera's ground check (`physics::camera_avoid_ground`).
    pub camera_ground_flag: u32,
}

/// The tables the start set-up and the panel read by an index that may run past the table
/// (`RaceTables::dword_from`), numbered by their place among the fields from `arcade_cars_by_rally`
/// on.
#[derive(Clone, Copy)]
pub enum Listed {
    ArcadeCarsByRally = 0,
    BestPlaceByStage = 1,
    StartShareLastByRally = 2,
    StartShareFirstByRally = 3,
    ComputerEaseSpeed = 9,
    ArcadeCarKinds = 10,
    NumberBeforeFirst = 11,
    ArcadeCarNumbers = 12,
    KindOrder = 30,
}

impl RaceTables {
    /// Dword `n` of the table `from`. `n` is not held to the table's end: reading goes on through
    /// the fields after the table in order, to the end of the record (`n` past that is refused).
    pub fn dword_from(&self, from: Listed, n: usize) -> Result<u32, crate::errors::BadInput> {
        let fields: [Run<'_>; 34] = [
            Run::Words(&self.arcade_cars_by_rally),
            Run::Words(&self.arcade_best_place_by_stage),
            Run::Words(&self.start_share_last_by_rally),
            Run::Words(&self.start_share_first_by_rally),
            Run::Words(&self.time_percentages),
            Run::Floats(&self.kind_time_factors),
            Run::Words(&self.car_data_text),
            Run::Floats(std::slice::from_ref(&self.start_blend_step)),
            Run::Floats(std::slice::from_ref(&self.pace_push_scale)),
            Run::Words(std::slice::from_ref(&self.computer_ease_speed)),
            Run::Words(&self.arcade_car_kinds),
            Run::Words(std::slice::from_ref(&self.number_before_first)),
            Run::Words(&self.arcade_car_numbers),
            Run::Words(std::slice::from_ref(&self.noise_seed)),
            Run::Words(std::slice::from_ref(&self.start_slot)),
            Run::Floats(std::slice::from_ref(&self.start_share_last)),
            Run::Floats(std::slice::from_ref(&self.start_share_first)),
            Run::Floats(std::slice::from_ref(&self.start_share)),
            Run::Floats(std::slice::from_ref(&self.start_speed)),
            Run::Words(std::slice::from_ref(&self.arcade_cars)),
            Run::Words(std::slice::from_ref(&self.padding_after_arcade_cars)),
            Run::Words(std::slice::from_ref(&self.start_place)),
            Run::Words(std::slice::from_ref(&self.best_place)),
            Run::Words(std::slice::from_ref(&self.pace_start_a)),
            Run::Words(std::slice::from_ref(&self.pace_start_b)),
            Run::Words(std::slice::from_ref(&self.pace_distance_a)),
            Run::Words(std::slice::from_ref(&self.pace_distance_b)),
            Run::Words(std::slice::from_ref(&self.pace_pass_gap)),
            Run::Words(std::slice::from_ref(&self.pace_back_gap)),
            Run::Words(std::slice::from_ref(&self.pace_gap_sum)),
            Run::Words(&self.kind_order),
            Run::Floats(std::slice::from_ref(&self.view_share)),
            Run::Words(std::slice::from_ref(&self.camera_turn_step)),
            Run::Words(std::slice::from_ref(&self.camera_ground_flag)),
        ];
        let mut n = n;
        for run in &fields[from as usize..] {
            if n < run.len() {
                return Ok(run.word(n));
            }
            n -= run.len();
        }
        Err(crate::errors::BadInput(
            "a read of the race tables past the end of the record",
        ))
    }
}

/// A run of the record's dwords, whole numbers or floats.
enum Run<'a> {
    Words(&'a [u32]),
    Floats(&'a [f32]),
}

impl Run<'_> {
    fn len(&self) -> usize {
        match self {
            Run::Words(w) => w.len(),
            Run::Floats(f) => f.len(),
        }
    }

    /// Dword `n` of the run, a float as its bits.
    fn word(&self, n: usize) -> u32 {
        match self {
            Run::Words(w) => w[n],
            Run::Floats(f) => f[n].to_bits(),
        }
    }
}

/// The starting values of `stage_time_factors_last`.
#[rustfmt::skip]
const STAGE_TIME_FACTORS_LAST: [f32; 6] = [
    1.07, 1.03, 1.01, 0.99, 1.0, 0.99,
];

/// The starting values of `stage_time_factors_first`.
#[rustfmt::skip]
const STAGE_TIME_FACTORS_FIRST: [f32; 6] = [
    1.05, 1.02, 0.99, 0.98, 0.99, 0.99,
];

/// The starting values of `arcade_cars_by_rally`.
#[rustfmt::skip]
const ARCADE_CARS_BY_RALLY: [u32; 6] = [
    50, 55, 30, 70, 85, 85,
];

/// The starting values of `arcade_best_place_by_stage`.
#[rustfmt::skip]
const ARCADE_BEST_PLACE_BY_STAGE: [u32; 6] = [
    15, 10, 7, 5, 3, 1,
];

/// The starting values of `start_share_last_by_rally`.
#[rustfmt::skip]
const START_SHARE_LAST_BY_RALLY: [u32; 6] = [
    0x3F19999A, 0x3F23D70A, 0x3F2E147B, 0x3F3851EC, 0x3F428F5C, 0x3F4CCCCD,
];

/// The starting values of `start_share_first_by_rally`.
#[rustfmt::skip]
const START_SHARE_FIRST_BY_RALLY: [u32; 6] = [
    0x3F4CCCCD, 0x3F570A3D, 0x3F6147AE, 0x3F6B851F, 0x3F75C28F, 0x3F800000,
];

/// The starting values of `time_percentages`.
#[rustfmt::skip]
const TIME_PERCENTAGES: [u32; 36] = [
    25, 23, 21, 19, 17, 15, 22, 20, 18, 16, 14, 12, 19, 17, 15, 13, 11, 9, 16, 14, 12, 10, 8, 6, 13,
    11, 9, 7, 5, 3, 10, 8, 6, 4, 2, 0,
];

/// The starting values of `kind_time_factors`.
#[rustfmt::skip]
const KIND_TIME_FACTORS: [f32; 23] = [
    1.07, 1.08, 1.04, 1.09, 1.02, 1.13, 0.99, 1.0, 1.09, 1.09, 1.05, 1.12, 1.12, 1.15, 1.01, 1.1,
    1.1, 1.09, 1.13, 1.14, 1.1, 1.15, 1.03,
];

/// The line of numbers the cars data text has for `stage` (its start time, then each split's
/// extension, in seconds); none when the text has no line for it.
#[cfg(debug_ui)]
pub(crate) fn base_car_numbers(stage: u32) -> Vec<u32> {
    let text: Vec<u8> = CAR_DATA_TEXT
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    rc2k_core::race::stage::stage_car_numbers(&text[..], text.len() as u32, stage)
        .map(|found| found.numbers)
        .unwrap_or_default()
}

/// The starting values of `car_data_text`.
#[rustfmt::skip]
const CAR_DATA_TEXT: [u32; 450] = [
    0x2031324C, 0x20323330, 0x20373230, 0x20373230, 0x20323330, 0x20373330, 0x20303430, 0x20363330,
    0x20393230, 0xD333230, 0x32324C0A, 0x31343020, 0x31343020, 0x32333020, 0x35333020, 0x37333020,
    0x31343020, 0x36333020, 0x35333020, 0x39333020, 0x35333020, 0x36333020, 0x324C0A0D, 0x34302033,
    0x35302030, 0x34302037, 0x35302036, 0x34302031, 0x34302031, 0x35302034, 0x34302036, 0x34302039,
    0x34302031, 0x34302036, 0x34302030, 0x4C0A0D34, 0x30203432, 0x30203732, 0x30203632, 0x30203333,
    0x30203232, 0x30203731, 0x30203732, 0x30203332, 0xA0D3033, 0x2035324C, 0x20333430, 0x20383430,
    0x20373430, 0x20353430, 0x20303530, 0x20373430, 0x20353430, 0x20333430, 0x20313530, 0x20353330,
    0x20313430, 0xD363330, 0x36324C0A, 0x38333020, 0x32343020, 0x34343020, 0x34343020, 0x33343020,
    0x32343020, 0x31343020, 0x30353020, 0x39333020, 0x38333020, 0x38333020, 0x34343020, 0x33343020,
    0x334C0A0D, 0x34302031, 0x34302035, 0x34302035, 0x34302035, 0x34302032, 0x33302035, 0x33302036,
    0x34302033, 0x34302038, 0x34302034, 0x33302032, 0x4C0A0D37, 0x30203233, 0x30203533, 0x30203433,
    0x30203733, 0x30203433, 0x30203633, 0x30203433, 0x30203533, 0xA0D3333, 0x2033334C, 0x20383330,
    0x20343330, 0x20363330, 0x20373330, 0x20353230, 0x20333330, 0x20373330, 0x20323330, 0xD323330,
    0x34334C0A, 0x31343020, 0x36333020, 0x34333020, 0x34333020, 0x39333020, 0x33343020, 0x30333020,
    0x39323020, 0x36333020, 0x37333020, 0x334C0A0D, 0x36302035, 0x36302036, 0x36302035, 0x36302035,
    0x35302032, 0x36302035, 0x36302039, 0x35302031, 0x37302039, 0x36302030, 0x36302035, 0x36302036,
    0x36302037, 0x36302039, 0x4C0A0D30, 0x31203633, 0x30203330, 0x30203536, 0x30203336, 0x30203536,
    0x30203636, 0x30203137, 0x30203436, 0x30203336, 0x30203836, 0x30203037, 0x30203836, 0x30203936,
    0x30203237, 0xA0D3836, 0x2031344C, 0x20333530, 0x20373430, 0x20313530, 0x20383430, 0x20313530,
    0x20333530, 0x20393330, 0x20303530, 0x20373430, 0x20393530, 0xD393430, 0x32344C0A, 0x37343020,
    0x33343020, 0x39343020, 0x33343020, 0x32343020, 0x37333020, 0x35343020, 0x34343020, 0x34343020,
    0x31343020, 0x30343020, 0x344C0A0D, 0x34302033, 0x35302035, 0x35302034, 0x35302035, 0x35302034,
    0x35302031, 0x35302039, 0x36302035, 0x35302031, 0x35302035, 0x35302037, 0x35302035, 0x35302039,
    0x4C0A0D35, 0x30203434, 0x30203635, 0x30203435, 0x30203335, 0x30203235, 0x30203834, 0x30203335,
    0x30203234, 0x30203634, 0x30203334, 0x30203634, 0x30203934, 0x30203535, 0x30203235, 0xA0D3234,
    0x2035344C, 0x20393330, 0x20363530, 0x20383530, 0x20363430, 0x20393530, 0x20373630, 0x20343730,
    0x20343630, 0x20363530, 0x20363530, 0x20383530, 0x20383630, 0xD373630, 0x36344C0A, 0x31373020,
    0x36353020, 0x32353020, 0x33353020, 0x36353020, 0x35353020, 0x30353020, 0x38343020, 0x36353020,
    0x34353020, 0x30363020, 0x35343020, 0x354C0A0D, 0x34302031, 0x34302037, 0x33302032, 0x33302038,
    0x34302037, 0x33302033, 0x34302032, 0x33302034, 0x34302038, 0x33302031, 0x33302039, 0x33302037,
    0x4C0A0D39, 0x30203235, 0x30203834, 0x30203434, 0x30203933, 0x30203235, 0x30203934, 0x30203234,
    0x30203534, 0x30203235, 0x30203934, 0x30203235, 0x30203634, 0xA0D3734, 0x2033354C, 0x20373330,
    0x20373430, 0x20303530, 0x20353430, 0x20393430, 0x20323530, 0x20313430, 0x20323530, 0x20363430,
    0x20383430, 0x20373430, 0xD393430, 0x34354C0A, 0x35353020, 0x30353020, 0x33353020, 0x38343020,
    0x33353020, 0x36343020, 0x37353020, 0x39353020, 0x32343020, 0x34353020, 0x32343020, 0x354C0A0D,
    0x34302035, 0x33302039, 0x33302039, 0x34302037, 0x34302032, 0x34302036, 0x35302030, 0x34302031,
    0x33302036, 0x34302039, 0x4C0A0D31, 0x30203635, 0x30203833, 0x30203833, 0x30203733, 0x30203034,
    0x30203234, 0x30203433, 0x30203633, 0x30203633, 0x30203833, 0x30203034, 0xA0D3333, 0x2031364C,
    0x20303630, 0x20343630, 0x20313830, 0x20343630, 0x20393530, 0x20383630, 0x20333730, 0x20363630,
    0x20303830, 0x20353730, 0x20373730, 0x20393730, 0x20303830, 0x20373630, 0x20333630, 0xD393630,
    0x32364C0A, 0x37363020, 0x33373020, 0x37363020, 0x36353020, 0x31363020, 0x32373020, 0x35363020,
    0x31363020, 0x36363020, 0x32363020, 0x39353020, 0x32363020, 0x30363020, 0x36363020, 0x364C0A0D,
    0x35302033, 0x36302038, 0x36302034, 0x36302032, 0x35302031, 0x35302034, 0x36302032, 0x35302037,
    0x35302034, 0x36302039, 0x37302032, 0x34302030, 0x34302037, 0x35302038, 0x4C0A0D35, 0x30203436,
    0x30203238, 0x30203335, 0x30203635, 0x30203336, 0x30203936, 0x30203236, 0x30203136, 0x30203936,
    0x30203138, 0x30203137, 0x30203436, 0x30203135, 0x30203836, 0x30203637, 0xA0D3636, 0x2035364C,
    0x20323430, 0x20373330, 0x20303430, 0x20363330, 0x20373330, 0x20313430, 0x20363430, 0x20393430,
    0x20323430, 0xD333330, 0x36364C0A, 0x34373020, 0x36353020, 0x30363020, 0x34353020, 0x30353020,
    0x34343020, 0x38353020, 0x36343020, 0x31353020, 0x34363020, 0x30363020, 0x39353020, 0x38363020,
    0x38363020, 0x374C0A0D, 0x33302031, 0x32302032, 0x32302031, 0x32302033, 0x32302035, 0x32302033,
    0x32302039, 0x32302033, 0x4C0A0D34, 0x30203237, 0x30203034, 0x30203133, 0x30203433, 0x30203233,
    0x30203633, 0x30203233, 0x30203134, 0x30203633, 0xA0D3433, 0x2033374C, 0x20303430, 0x20393230,
    0x20393230, 0x20303430, 0x20363230, 0x20323330, 0x20363230, 0x20303330, 0xD343330, 0x34374C0A,
    0x35333020, 0x32333020, 0x39333020, 0x33333020, 0x36333020, 0x37323020, 0x31333020, 0x35333020,
    0x33333020, 0x374C0A0D, 0x33302035, 0x32302033, 0x32302033, 0x31302036, 0x4C0A0D37, 0x30203637,
    0x30203933, 0x30203632, 0x30203933, 0x30203632, 0x30203034, 0x30203533, 0x30203132, 0x30203633,
    0x30203333, 0xA0D3932,
];

/// The starting values of `kind_order`.
#[rustfmt::skip]
const KIND_ORDER: [u32; 32] = [
    7, 14, 6, 4, 22, 2, 10, 0, 1, 3, 8, 9, 17, 20, 16, 15, 12, 11, 5, 18, 19, 21, 13, 0xFFFFFFFF,
    0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
];

impl RaceTables {
    pub const fn new() -> Self {
        Self {
            stage_time_factors_last: STAGE_TIME_FACTORS_LAST,
            stage_time_factors_first: STAGE_TIME_FACTORS_FIRST,
            arcade_cars_by_rally: ARCADE_CARS_BY_RALLY,
            arcade_best_place_by_stage: ARCADE_BEST_PLACE_BY_STAGE,
            start_share_last_by_rally: START_SHARE_LAST_BY_RALLY,
            start_share_first_by_rally: START_SHARE_FIRST_BY_RALLY,
            time_percentages: TIME_PERCENTAGES,
            kind_time_factors: KIND_TIME_FACTORS,
            car_data_text: CAR_DATA_TEXT,
            start_blend_step: -0.02,
            pace_push_scale: 0.05,
            computer_ease_speed: 0x41F00000,
            arcade_car_kinds: [0; 89],
            number_before_first: 0,
            arcade_car_numbers: [0; 90],
            noise_seed: 0,
            start_slot: 0,
            start_share_last: 0.0,
            start_share_first: 0.0,
            start_share: 0.0,
            start_speed: 0.0,
            arcade_cars: 0,
            padding_after_arcade_cars: 0,
            start_place: 0,
            best_place: 0,
            pace_start_a: 0,
            pace_start_b: 0,
            pace_distance_a: 0,
            pace_distance_b: 0,
            pace_pass_gap: 0,
            pace_back_gap: 0,
            pace_gap_sum: 0,
            kind_order: KIND_ORDER,
            view_share: 0.0,
            camera_turn_step: 0,
            camera_ground_flag: 0,
        }
    }
}

#[cfg(test)]
mod run_on_tests {
    use super::*;
    /// The record's whole bytes, as a checksum: a wrong dword in a row shows here.
    #[test]
    fn the_race_tables_keep_the_bytes_of_the_image() {
        let tables = RaceTables::new();
        // Every dword in field order: the two factor rows, then the listed run from the first
        // table to the record's end.
        let words: Vec<u32> = tables
            .stage_time_factors_last
            .iter()
            .chain(&tables.stage_time_factors_first)
            .map(|f| f.to_bits())
            .chain((0..).map_while(|n| tables.dword_from(Listed::ArcadeCarsByRally, n).ok()))
            .collect();
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let hash = rc2k_core::checksum::fnv1a(&bytes);
        assert_eq!(bytes.len(), 3120);
        assert_eq!(hash, 0xbad7_6d84_2ed4_3bd4);
    }

    /// A dword from each listed table is read by index inside the table, and an index far past the
    /// record is refused.
    #[test]
    fn dword_from_reads_the_tables_and_refuses_far_past_them() {
        let mut t = Box::new(RaceTables::new());
        for n in 0..6 {
            t.arcade_cars_by_rally[n] = 0x8000 + n as u32;
            t.arcade_best_place_by_stage[n] = 0x8000 + n as u32;
            t.start_share_last_by_rally[n] = 0x8000 + n as u32;
            t.start_share_first_by_rally[n] = 0x8000 + n as u32;
        }
        for listed in [
            Listed::ArcadeCarsByRally,
            Listed::BestPlaceByStage,
            Listed::StartShareLastByRally,
            Listed::StartShareFirstByRally,
        ] {
            for n in 0..6 {
                assert_eq!(t.dword_from(listed, n).ok(), Some(0x8000 + n as u32), "{n}");
            }
            assert!(t.dword_from(listed, 1 << 20).is_err());
        }
    }

    /// The kind order is read by index from its first entry.
    #[test]
    fn kind_order_reads_the_entries() {
        let mut t = Box::new(RaceTables::new());
        for (k, entry) in t.kind_order.iter_mut().enumerate() {
            *entry = 0x300 + k as u32;
        }
        for k in 0..t.kind_order.len() {
            assert_eq!(
                t.dword_from(Listed::KindOrder, k).ok(),
                Some(0x300 + k as u32)
            );
        }
    }
}
