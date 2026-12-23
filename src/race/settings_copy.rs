//! The race's settings copied between the front end's variables and car blocks and the race's, and
//! logged: `race::copy_settings_in` (front end to race, before a race) and
//! `race::copy_settings_out` (race to front end, after it). Each is a plain
//! function that loops over the two cars and the `GAUGES` table and does the few steps that
//! differ by hand, in a fixed order (the log's lines are in that order too). A step-list machine
//! is kept as a test reference (`old_machine`), against which `new_copies_match_the_machine`
//! compares the cells written and the log text.

use crate::errors::Refused;
use crate::gfx::owner::Gfx;
use crate::math::x87;
use crate::owners::Owners;
use crate::physics::car_store::Car;
use crate::race::owner::Race;
use crate::race::state_store::RaceCar;
use rc2k_core::hud::pieces::bits_from_settings;
use rc2k_core::race::outcome::RaceOutcome;
use rc2k_core::words::optional_to_word;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
#[cfg(test)]
mod old_machine;

/// A named cell: one of the physics block's cells, a field of a car's block, or a store's
/// dword (the front end's items and the credits race's settings name theirs by it).
#[derive(Clone, Copy)]
pub enum StepOperand {
    /// A cell of the physics block (the reference machine's tables).
    #[cfg(test)]
    Cell(&'static AtomicU32),
    /// A word of player `n`'s settings in the race's variables (`settings.cars[n]`), by field.
    #[cfg(test)]
    Setting(usize, SettingWord),
    /// A car's result float (`results[n].secs`), by its bits.
    #[cfg(test)]
    ResultSecs(usize),
    /// A car's result impact mark (`results[n].impact_marks[k]`).
    #[cfg(test)]
    ResultMark(usize, usize),
    /// A word of car block n, by field (`car!`, a float by its bits: `car_bits!`).
    CarCell(usize, for<'a> fn(&'a mut Car) -> WordMut<'a>),
    /// A dword of car block n picked by a field function (for tests).
    #[cfg(test)]
    CarWordAt(usize, CarWord),
    /// A float of car block n picked by a field function, by its bits (for tests).
    #[cfg(test)]
    CarFloatAt(usize, CarFloat),
    /// A plain dword cell of one of the owners (`var!(@o gfx.display.choices.mipmapping)`).
    Owned(for<'a> fn(&'a Owners<'a>) -> &'a std::cell::Cell<u32>),
    /// A dword of one of the owners that other threads read (`var!(@atomic audio.levels.engine_volume)`).
    OwnedAtomic(for<'a> fn(&'a Owners<'a>) -> &'a AtomicU32),
    /// A field of a store of plain values, read and written by functions
    /// (`var!(@plain menus.options; lens_flare)`).
    Plain {
        get: fn(&Owners<'static>) -> u32,
        set: fn(&Owners<'static>, u32),
    },
}
use crate::memory::plain_place::WordMut;
use StepOperand::{CarCell, Owned, OwnedAtomic, Plain};
#[cfg(test)]
use StepOperand::{CarFloatAt, CarWordAt};
#[cfg(test)]
use StepOperand::{Cell, ResultMark, ResultSecs, Setting};

impl StepOperand {
    /// Its dword (a float's bits), in the live owners (for tests).
    #[cfg(test)]
    pub fn get(self) -> u32 {
        self.get_with(&Owners::the())
    }

    /// Sets its dword (a float's bits), in the live owners (for tests).
    #[cfg(test)]
    pub fn set(self, v: u32) {
        self.set_with(&Owners::the(), v);
    }

    /// Its dword (a float's bits), the owners' being `o`'s.
    pub fn get_with(self, o: &Owners<'static>) -> u32 {
        match self {
            #[cfg(test)]
            Cell(cell) => cell.load(Relaxed),
            #[cfg(test)]
            Setting(n, f) => *f(&mut o.race.shared.state.data_mut().settings.cars[n]),
            #[cfg(test)]
            ResultSecs(n) => o.race.shared.state.data().results.results[n].secs.to_bits(),
            #[cfg(test)]
            ResultMark(n, k) => o.race.shared.state.data().results.results[n].impact_marks[k],
            CarCell(n, f) => f(&mut o.race.car_blocks_mut().cars[n]).bits(),
            #[cfg(test)]
            CarWordAt(n, f) => *f(&mut o.race.car_blocks_mut().cars[n]),
            #[cfg(test)]
            CarFloatAt(n, f) => f(&mut o.race.car_blocks_mut().cars[n]).to_bits(),
            Owned(f) => f(o).get(),
            OwnedAtomic(f) => f(o).load(Relaxed),
            Plain { get, .. } => get(o),
        }
    }

    /// Sets its dword (a float's bits), in the owners `o`.
    pub fn set_with(self, o: &Owners<'static>, v: u32) {
        match self {
            #[cfg(test)]
            Cell(cell) => cell.store(v, Relaxed),
            #[cfg(test)]
            Setting(n, f) => *f(&mut o.race.shared.state.data_mut().settings.cars[n]) = v,
            #[cfg(test)]
            ResultSecs(n) => {
                o.race.shared.state.data_mut().results.results[n].secs = f32::from_bits(v);
            }
            #[cfg(test)]
            ResultMark(n, k) => {
                o.race.shared.state.data_mut().results.results[n].impact_marks[k] = v;
            }
            CarCell(n, f) => f(&mut o.race.car_blocks_mut().cars[n]).set_bits(v),
            #[cfg(test)]
            CarWordAt(n, f) => *f(&mut o.race.car_blocks_mut().cars[n]) = v,
            #[cfg(test)]
            CarFloatAt(n, f) => *f(&mut o.race.car_blocks_mut().cars[n]) = f32::from_bits(v),
            Owned(f) => f(o).set(v),
            OwnedAtomic(f) => f(o).store(v, Relaxed),
            Plain { set, .. } => set(o, v),
        }
    }
}

/// `car!(n, field)`: car block n's word `field` (a dword, or a float by its bits) as a
/// `StepOperand` (a `fn` item, so the tables stay `const`); `car!(n, row[i])` one element of a
/// row.
macro_rules! car {
    ($n:literal, $f:ident[$i:literal]) => {
        $crate::race::settings_copy::StepOperand::CarCell($n, {
            fn f(c: &mut $crate::physics::car_store::Car) -> $crate::memory::plain_place::WordMut<'_> {
                (&mut c.$f[$i]).into()
            }
            f
        })
    };
    ($n:literal, $($f:tt)+) => {
        $crate::race::settings_copy::StepOperand::CarCell($n, {
            fn f(c: &mut $crate::physics::car_store::Car) -> $crate::memory::plain_place::WordMut<'_> {
                (&mut c.$($f)+).into()
            }
            f
        })
    };
}

/// `car_bits!(n, field)`: as `car!`, for a float.
macro_rules! car_bits {
    ($($t:tt)+) => {
        $crate::race::settings_copy::car!($($t)+)
    };
}

/// `var!(@tables field)` / `var!(@replay_file field)`: a dword of the race's start and tables record / of the replay file's state (`@shared read, write, field`: through the race's shared accessors). `var!(@o field ..)`: a dword of one of the owners as a `StepOperand` (a `fn` item, as `car!`);
/// `var!(@gfx field ..)` one of the graphics owner's; `var!(@vars field ..)` / `var!(@view field ..)` a field of the race's variables / views.
macro_rules! var {
    (@plain $($store:ident).+; $($f:tt)+) => {
        $crate::race::settings_copy::StepOperand::Plain {
            get: {
                fn get(o: &$crate::owners::Owners<'static>) -> u32 {
                    $crate::race::settings_copy::AsWord::to_word(o.$($store).+.read().$($f)+)
                }
                get
            },
            set: {
                fn set(o: &$crate::owners::Owners<'static>, value: u32) {
                    o.$($store).+.write().$($f)+ = $crate::race::settings_copy::AsWord::from_word(value);
                }
                set
            },
        }
    };
    (@state $($f:tt)+) => {
        $crate::race::settings_copy::StepOperand::Plain {
            get: {
                fn get(o: &$crate::owners::Owners<'static>) -> u32 {
                    $crate::race::settings_copy::AsWord::to_word(o.race.shared.state.data().$($f)+)
                }
                get
            },
            set: {
                fn set(o: &$crate::owners::Owners<'static>, value: u32) {
                    o.race.shared.state.data_mut().$($f)+ = $crate::race::settings_copy::AsWord::from_word(value);
                }
                set
            },
        }
    };
    (@tables $f:ident) => {
        var!(@shared tables, tables_mut, $f)
    };
    (@replay_file $f:ident) => {
        var!(@shared replay_file, replay_file_mut, $f)
    };
    (@shared $read:ident, $write:ident, $f:ident) => {
        $crate::race::settings_copy::StepOperand::Plain {
            get: {
                fn get(o: &$crate::owners::Owners<'static>) -> u32 {
                    $crate::race::settings_copy::AsWord::to_word(o.race.shared.$read().$f)
                }
                get
            },
            set: {
                fn set(o: &$crate::owners::Owners<'static>, value: u32) {
                    o.race.shared.$write().$f = $crate::race::settings_copy::AsWord::from_word(value);
                }
                set
            },
        }
    };
    (@vars $($f:tt)+) => {
        $crate::race::settings_copy::StepOperand::Plain {
            get: {
                fn get(o: &$crate::owners::Owners<'static>) -> u32 {
                    $crate::race::settings_copy::AsWord::to_word(o.race.shared.vars().$($f)+)
                }
                get
            },
            set: {
                fn set(o: &$crate::owners::Owners<'static>, value: u32) {
                    o.race.shared.vars_mut().$($f)+ = $crate::race::settings_copy::AsWord::from_word(value);
                }
                set
            },
        }
    };
    (@view $($f:tt)+) => {
        $crate::race::settings_copy::StepOperand::Plain {
            get: {
                fn get(o: &$crate::owners::Owners<'static>) -> u32 {
                    $crate::race::settings_copy::AsWord::to_word(o.race.shared.view().$($f)+)
                }
                get
            },
            set: {
                fn set(o: &$crate::owners::Owners<'static>, value: u32) {
                    o.race.shared.view_mut().$($f)+ = $crate::race::settings_copy::AsWord::from_word(value);
                }
                set
            },
        }
    };
    (@o $($f:tt)+) => {
        $crate::race::settings_copy::StepOperand::Owned({
            fn f<'a>(o: &'a $crate::owners::Owners<'a>) -> &'a std::cell::Cell<u32> {
                &o.$($f)+
            }
            f
        })
    };
    (@atomic $($f:tt)+) => {
        $crate::race::settings_copy::StepOperand::OwnedAtomic({
            fn f<'a>(o: &'a $crate::owners::Owners<'a>) -> &'a std::sync::atomic::AtomicU32 {
                &o.$($f)+
            }
            f
        })
    };
    (@gfx $($f:tt)+) => {
        $crate::race::settings_copy::StepOperand::Owned({
            fn f<'a>(o: &'a $crate::owners::Owners<'a>) -> &'a std::cell::Cell<u32> {
                &o.gfx.$($f)+
            }
            f
        })
    };
}
pub(crate) use {car, car_bits, var};

/// A field of the race's stores a table entry names, as the word the tables move: the numbers
/// the front end and the log know (a flag is 0 or 1; any other word read into one is "set").
pub trait AsWord: Sized {
    fn to_word(self) -> u32;
    fn from_word(word: u32) -> Self;
}

impl AsWord for u32 {
    fn to_word(self) -> u32 {
        self
    }
    fn from_word(word: u32) -> Self {
        word
    }
}

impl AsWord for bool {
    fn to_word(self) -> u32 {
        u32::from(self)
    }
    fn from_word(word: u32) -> Self {
        word != 0
    }
}

impl AsWord for RaceOutcome {
    fn to_word(self) -> u32 {
        self.word()
    }
    fn from_word(word: u32) -> Self {
        RaceOutcome::from_word(word)
    }
}

/// The effects of the copies besides moving cells: the log and the three routines the
/// end of a copy runs. The live one is `GameEffects`; the test captures them.
trait Effects {
    /// A log text (`log_write`), with a line break after it if `newline`.
    fn text(&mut self, text: &str, newline: bool);
    /// A signed number and a line break (`log_int`).
    fn int(&mut self, value: u32);
    /// Eight hex digits and a line break (`log_hex8`).
    fn hex8(&mut self, value: u32);
    /// A float with two decimals and a line break (`log_float`).
    fn float(&mut self, value: f32);
    /// `race::clear_player_absences`.
    fn clear_player_absences(&mut self, race: &Race);
    /// `race::copy_league_table`.
    fn copy_league_table(&mut self, race: &Race) -> Result<(), Refused>;
    /// `race::store_results_by_mode`.
    fn store_results_by_mode(&mut self, race: &Race);
}

/// The log and routines of the running game.
struct GameEffects<'a>(&'a crate::saves::best_times::BestTables);

impl Effects for GameEffects<'_> {
    fn text(&mut self, text: &str, newline: bool) {
        crate::logfile::log_write::log_nul(text.as_bytes(), newline, 1);
    }
    fn int(&mut self, value: u32) {
        crate::logfile::log_int::log_int(value as i32, true, 1);
    }
    fn hex8(&mut self, value: u32) {
        crate::logfile::log_hex8::log_hex8(value, true, 1);
    }
    fn float(&mut self, value: f32) {
        crate::logfile::log_float::log_float(value, 2, true, 1);
    }
    fn clear_player_absences(&mut self, race: &Race) {
        crate::race::race_shell::clear_player_absences(race);
    }
    fn copy_league_table(&mut self, race: &Race) -> Result<(), Refused> {
        Ok(crate::race::race_shell::copy_league_table(race, self.0)?)
    }
    fn store_results_by_mode(&mut self, race: &Race) {
        crate::race::race_shell::store_results_by_mode(race);
    }
}

/// `race::copy_settings_in`: the front end's settings into the race's (logged as a copy in).
pub fn copy_settings_in(
    race: &Race,
    gfx: &Gfx,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), Refused> {
    copy_in(race, gfx, &mut GameEffects(tables))
}

/// `race::copy_settings_out`: the race's settings back to the front end's (logged as a copy out); skipped (and logged so)
/// while a replay is shown.
pub(super) fn copy_settings_out(
    race: &Race,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), Refused> {
    copy_out(race, &mut GameEffects(tables))
}

const RULE: &str = "-------------------------------------";

/// A label and its number logged on one line (`log_write`, then `log_int`).
fn logged_int(fx: &mut impl Effects, label: &str, value: u32) {
    fx.text(label, false);
    fx.int(value);
}

/// Both cars' logged values `[carN.name]`: the three identity words, the 43 gauges, the
/// eight impact marks; car 2's only when there are two players.
fn log_cars(race: &Race, fx: &mut impl Effects) {
    let shared = &race.shared;
    for car in 0..2 {
        let mut c = race.car_blocks().cars[car].clone();
        let c = &mut c;
        let label = |name: &str| format!("[car{}.{name}]", car + 1);
        logged_int(fx, &label("shauncarnum1"), c.car_kind);
        fx.text(&label("carpartsleft"), false);
        fx.hex8(c.parts_present);
        logged_int(fx, &label("shauntyretype1"), optional_to_word(c.tyre_kind));
        for ((gauge, _), name) in GAUGES.iter().zip(GAUGE_NAMES) {
            fx.text(&label(name), false);
            fx.float(*gauge(c));
        }
        for (n, mark) in c.impact_octant_marks.iter().enumerate() {
            fx.text(&label(&format!("caroctdamage{n}")), false);
            fx.float(*mark);
        }
        // Car 2's lines are logged only when the race has exactly two players.
        if car == 0 && shared.view().players != 2 {
            break;
        }
    }
}

/// The arcade positions, logged at the end of both copies.
fn log_arcade_positions(race: &Race, fx: &mut impl Effects) {
    let shared = &race.shared;
    logged_int(fx, "[arcadestartposition]", shared.tables().start_place);
    logged_int(
        fx,
        "[car1.arcadeposition]",
        race.car_blocks().cars[0].mode2_place,
    );
    logged_int(
        fx,
        "[onerace.car1arcadeposition]",
        shared.state.data().results.figure_000,
    );
}

use crate::race::race_cars::seats;

/// The race's players in order (0 the current player's, 1 player 1's, then 3 and 4's when the split
/// screen has them): the number and a copy of the settings (the car block is
/// `car_blocks().cars[number]`).
fn players(race: &Race) -> Vec<(usize, RaceCar)> {
    let data = race.shared.state.data();
    (0..seats(race)).map(|k| (k, data.car(k).clone())).collect()
}

/// The front end's settings into the race's (`copy_settings_in`), in the log's order.
fn copy_in(race: &Race, gfx: &Gfx, fx: &mut impl Effects) -> Result<(), Refused> {
    let shared = &race.shared;
    fx.text(RULE, true);
    fx.text("COPY GRAHAM TO SHAUN", true);

    // The race's variables take the front end's settings first.
    let (settings, results) = {
        let data = shared.state.data();
        (data.settings.clone(), data.results.clone())
    };
    {
        let mut vars = shared.vars_mut();
        vars.no_replay = settings.no_replay != 0;
        vars.rivals = settings.rivals;
        vars.race_car_kinds[0] = settings.car_kind_current;
        vars.race_car_kinds[1] = settings.car_kind_first;
        shared.view_mut().players = settings.race_mode;
        vars.split = settings.kept;
        vars.stage_number = settings.stage;
        vars.direction = settings.direction;
        vars.race_level = results.race_level;
        // The race's stage counts from 0, the front end's from 1.
        vars.race_stage = results.race_stage.wrapping_sub(1);
        vars.run_kind = settings.run_kind;
        let players = shared.view().players;
        shared.view_mut().race_cars = players;
        // Players 3 and 4 (a split screen of more than two): their kinds and tyres.
        let data = shared.state.data();
        for (k, kind) in vars.race_car_kinds[..seats(race)]
            .iter_mut()
            .enumerate()
            .skip(2)
        {
            *kind = data.car_kind(k);
        }
        for (k, tyre) in vars.car_tyres[..seats(race)].iter_mut().enumerate() {
            *tyre = data.car(k).tyre;
        }
        vars.mip_setting = gfx.display.choices.mipmapping.get();
        vars.graphics = settings.visual_options();
    }

    let logged: [(&str, u32); 14] = {
        let vars = shared.vars();
        [
            ("[shaunnumplayers]", shared.view().players),
            ("[shaunsplitmode]", vars.split),
            ("[shauntracknum]", vars.stage_number),
            ("[shauncrsdirec]", vars.direction),
            ("[shaunrallynumber]", vars.race_level),
            ("[shaunstagenumber]", vars.race_stage),
            ("[shaungmode]", vars.run_kind),
            ("[shaunnumcars]", shared.view().race_cars),
            ("[shaunmipmapping]", vars.mip_setting),
            ("[shaunlensflare]", vars.graphics.lens_flare),
            ("[shaunreflections]", vars.graphics.reflections),
            ("[shauncarshadow]", vars.graphics.car_shadows),
            ("[shauncardetail]", vars.graphics.car_detail),
            ("[shaunheadlights]", vars.graphics.headlights),
        ]
    };
    for (label, value) in logged {
        logged_int(fx, label, value);
    }

    // The car blocks' settings. The brake-like settings are percentages: below 0 is 0,
    // 100 or more is 0x100 (full), else the setting x 2.56 (the x87's product, rounded).
    let brake_scale = race.course.numbers.brake_scale.get();
    for (k, mut s) in players(race) {
        let c = &mut race.car_blocks_mut().cars[k];
        for (field, setting) in SETTING_BRAKES {
            let held = rc2k_core::race::cars::held_brake(*setting(&mut s) as i32, |v| {
                x87::int_times_to_int(v, brake_scale) as u32
            });
            *field(c) = held;
        }
        c.gear_ratio_setting = s.gear_ratio;
    }
    // The first car's brake balance is turned round: 0x100 less itself.
    {
        let balance = &mut race.car_blocks_mut().cars[0].brake_balance;
        *balance = 0x100u32.wrapping_sub(*balance);
    }
    for car in 0..seats(race) {
        let gearing = shared.state.controls[car].gearing();
        shared.vars_mut().car_gearings[car] = gearing;
    }
    for (k, s) in players(race) {
        race.car_blocks_mut().cars[k].start_slot_value = s.race_number;
    }
    for (k, s) in players(race) {
        let c = &mut race.car_blocks_mut().cars[k];
        c.camera_view = s.view;
        c.camera_blend_view = s.view;
    }

    logged_int(fx, "[onerace.car1overbits]", results.hud_bits_current);
    logged_int(fx, "[onerace.car2overbits]", results.hud_bits_first);
    // The head-up display's option bits: the results' word, unless it is -1 (all ones);
    // then the bits are made from the player's own on/off settings.
    for (car, _) in players(race) {
        let bits = hud_bits_of(race, car);
        race.car_blocks_mut().cars[car].option_bits = bits;
        if let Some(options) = shared.view_mut().player_options.get_mut(car) {
            *options = bits;
        }
    }

    // The gauges: the front end keeps them as whole numbers, the cars as floats (converted exactly
    // as the x87 does, so large numbers round as they always did).
    for (car, mut s) in players(race) {
        let marks = shared.state.data().result(car).impact_marks;
        let c = &mut race.car_blocks_mut().cars[car];
        for (gauge, setting) in GAUGES {
            *gauge(c) = x87::from_int(*setting(&mut s) as i32);
        }
        for (mark, saved) in c.impact_octant_marks.iter_mut().zip(marks) {
            *mark = f32::from_bits(saved);
        }
    }

    for car in 0..seats(race) {
        let flags = shared.state.data().flags(car);
        race.car_blocks_mut().cars[car].parts_present = flags;
    }
    shared.tables_mut().start_place = results.figure_000;
    race.car_blocks_mut().cars[0].mode2_place = results.figure_000;

    log_cars(race, fx);

    fx.clear_player_absences(race);
    for (car, _) in players(race) {
        let result = shared.state.data().result(car).result;
        race.car_blocks_mut().cars[car].stop_state = result;
    }
    log_arcade_positions(race, fx);
    fx.copy_league_table(race)?;
    fx.text("COPY GRAHAM TO SHAUN", true);
    fx.text(RULE, true);
    Ok(())
}

/// The race's settings back to the front end's (`copy_settings_out`), in the log's order; while a
/// replay is shown (`hold_car_revs` not 0) nothing is copied.
fn copy_out(race: &Race, fx: &mut impl Effects) -> Result<(), Refused> {
    let shared = &race.shared;
    fx.text(RULE, true);
    fx.text("COPY SHAUN TO GRAHAM", true);
    if shared.replay_file().hold_car_revs {
        fx.text("SKIPPING - REPLAY!", true);
    } else {
        for car in 0..seats(race) {
            let bits = race.car_blocks().cars[car].option_bits;
            *shared.state.data_mut().hud_bits_mut(car) = bits;
        }
        // The gauges back to whole numbers (rounded as the x87's control
        // word says, to the nearest by default), the impact marks' bits as they are.
        for car in 0..seats(race) {
            let mut c = race.car_blocks().cars[car].clone();
            let mut data = shared.state.data_mut();
            for (gauge, setting) in GAUGES {
                *setting(data.car_mut(car)) = x87::to_int(*gauge(&mut c)) as u32;
            }
            for (saved, mark) in data
                .result_mut(car)
                .impact_marks
                .iter_mut()
                .zip(&c.impact_octant_marks)
            {
                *saved = mark.to_bits();
            }
        }
        fx.store_results_by_mode(race);
        for car in 0..seats(race) {
            let stop_state = race.car_blocks().cars[car].stop_state;
            shared.state.data_mut().result_mut(car).result = stop_state;
        }
        for car in 0..seats(race) {
            let top_speed = race.car_blocks().cars[car].top_speed;
            shared.state.data_mut().result_mut(car).secs = x87::loaded(top_speed);
        }
        for car in 0..seats(race) {
            let parts_present = race.car_blocks().cars[car].parts_present;
            *shared.state.data_mut().flags_mut(car) = parts_present;
        }
        log_cars(race, fx);
        log_arcade_positions(race, fx);
    }
    fx.text("COPY SHAUN TO GRAHAM", true);
    fx.text(RULE, true);
    Ok(())
}

/// A float of a car block, picked by field.
type CarFloat = for<'a> fn(&'a mut Car) -> &'a mut f32;
/// A dword of a car block, picked by field.
type CarWord = fn(&mut Car) -> &mut u32;
/// A word of a player's settings record in the race's variables, picked by field.
type SettingWord = fn(&mut RaceCar) -> &mut u32;

/// The race's car blocks and the front end's per-car settings records: the 43 gauges of a
/// car (damage and wear), each with the settings word it is kept in.
const GAUGES: [(CarFloat, SettingWord); 43] = [
    (|c| &mut c.engine_damage, |r| &mut r.damage[0]),
    (|c| &mut c.exhaust_damage, |r| &mut r.damage[2]),
    (|c| &mut c.electrics_damage, |r| &mut r.damage[3]),
    (|c| &mut c.turbo_damage, |r| &mut r.damage[4]),
    (|c| &mut c.cooling_damage, |r| &mut r.damage[6]),
    (|c| &mut c.steering_damage, |r| &mut r.damage[7]),
    (|c| &mut c.clutch_damage, |r| &mut r.damage[8]),
    (|c| &mut c.differential_damage, |r| &mut r.damage[10]),
    (|c| &mut c.overall_suspension_damage, |r| &mut r.wear[27]),
    (|c| &mut c.tyre_wear, |r| &mut r.wear[35]),
    (|c| &mut c.brake_damage, |r| &mut r.wear[30]),
    (|c| &mut c.lights_damage, |r| &mut r.wear[22]),
    (|c| &mut c.gearbox_damage, |r| &mut r.wear[9]),
    (|c| &mut c.body_damage, |r| &mut r.damage[1]),
    (|c| &mut c.gear_wear[0], |r| &mut r.wear[0]),
    (|c| &mut c.gear_wear[2], |r| &mut r.wear[2]),
    (|c| &mut c.gear_wear[3], |r| &mut r.wear[3]),
    (|c| &mut c.gear_wear[4], |r| &mut r.wear[4]),
    (|c| &mut c.gear_wear[5], |r| &mut r.wear[5]),
    (|c| &mut c.gear_wear[6], |r| &mut r.wear[6]),
    (|c| &mut c.gear_wear[7], |r| &mut r.wear[7]),
    (|c| &mut c.gear_wear[8], |r| &mut r.wear[8]),
    (|c| &mut c.wheel_hit_damage[0], |r| &mut r.wear[10]),
    (|c| &mut c.wheel_hit_damage[1], |r| &mut r.wear[11]),
    (|c| &mut c.wheel_hit_damage[2], |r| &mut r.wear[12]),
    (|c| &mut c.wheel_hit_damage[3], |r| &mut r.wear[13]),
    (|c| &mut c.body_hit_damage, |r| &mut r.wear[14]),
    (|c| &mut c.light_damage[0], |r| &mut r.wear[16]),
    (|c| &mut c.light_damage[1], |r| &mut r.wear[17]),
    (|c| &mut c.light_damage[2], |r| &mut r.wear[18]),
    (|c| &mut c.light_damage[3], |r| &mut r.wear[19]),
    (|c| &mut c.light_damage[4], |r| &mut r.wear[20]),
    (|c| &mut c.light_damage[5], |r| &mut r.wear[21]),
    (|c| &mut c.suspension_damage[0], |r| &mut r.wear[23]),
    (|c| &mut c.suspension_damage[1], |r| &mut r.wear[24]),
    (|c| &mut c.suspension_damage[2], |r| &mut r.wear[25]),
    (|c| &mut c.suspension_damage[3], |r| &mut r.wear[26]),
    (|c| &mut c.brake_wear_a, |r| &mut r.wear[28]),
    (|c| &mut c.brake_wear_b, |r| &mut r.wear[29]),
    (|c| &mut c.tyre_wears[0], |r| &mut r.wear[31]),
    (|c| &mut c.tyre_wears[1], |r| &mut r.wear[32]),
    (|c| &mut c.tyre_wears[2], |r| &mut r.wear[33]),
    (|c| &mut c.tyre_wears[3], |r| &mut r.wear[34]),
];

/// A program's start state (gauges by their place among the 51 a HUD sees, as whole numbers)
/// written into player `car`'s settings, where the race takes the car's damage and wear from.
/// Only the gauges the game keeps from one race to the next have a settings word (the 43 of
/// `GAUGES`); the heats, the brake fade, the dampers' wear and the failure flag are the race's
/// own and start as it starts them.
pub(crate) fn set_start_gauges(car: &mut RaceCar, writes: &[(usize, u32)]) {
    use crate::physics::reset_car_grades::gauge_words;
    // No gauge's float is this pattern (a NaN no write makes): it marks the places not written.
    const UNWRITTEN: u32 = u32::MAX;
    let mut scratch = Car::new();
    {
        let mut words = gauge_words(&mut scratch);
        for word in &mut words {
            word.set_bits(UNWRITTEN);
        }
        for &(place, value) in writes {
            words[place].set_bits((value as f32).to_bits());
        }
    }
    for (gauge, setting) in GAUGES {
        let value = *gauge(&mut scratch);
        if value.to_bits() != UNWRITTEN {
            *setting(car) = value as u32;
        }
    }
}

/// The log names of the gauges in `GAUGES` (`[carN.name]`).
const GAUGE_NAMES: [&str; 43] = [
    "dam_engine",
    "dam_exhaust",
    "dam_elect",
    "dam_turbo",
    "dam_cooling",
    "dam_steer",
    "dam_clutch",
    "dam_diff",
    "dam_susp",
    "dam_tyres",
    "dam_brakes",
    "dam_lights",
    "dam_gearbox",
    "dam_body",
    "dam_gearrvs",
    "dam_gear1",
    "dam_gear2",
    "dam_gear3",
    "dam_gear4",
    "dam_gear5",
    "dam_gear6",
    "dam_gear7",
    "dam_whl1",
    "dam_whl2",
    "dam_whl3",
    "dam_whl4",
    "dam_bdywrk",
    "dam_lights1",
    "dam_lights2",
    "dam_lights3",
    "dam_lights4",
    "dam_lightsf",
    "dam_lightsb",
    "dam_susp1",
    "dam_susp2",
    "dam_susp3",
    "dam_susp4",
    "dam_brakef",
    "dam_brakeb",
    "dam_tyre1",
    "dam_tyre2",
    "dam_tyre3",
    "dam_tyre4",
];

/// The settings words of a car that are held to 0 .. 0x100 (`Brake`), then the gear ratio.
const SETTING_BRAKES: [(CarWord, SettingWord); 4] = [
    (
        |c| &mut c.steering_sensitivity,
        |r| &mut r.steering_sensitivity,
    ),
    (|c| &mut c.brake_balance, |r| &mut r.brake_balance),
    (|c| &mut c.ride_height, |r| &mut r.ride_height),
    (
        |c| &mut c.suspension_stiffness,
        |r| &mut r.suspension_stiffness,
    ),
];

/// Car `car`'s HUD pieces as a race takes them in: the results' word, unless it is -1 (all ones);
/// then the bits are made from the player's own on/off settings.
fn hud_bits_of(race: &Race, car: usize) -> u32 {
    let (bits, mut player) = {
        let data = race.shared.state.data();
        (data.hud_bits(car), data.car(car).clone())
    };
    if bits != 0xFFFF_FFFF {
        return bits;
    }
    bits_from_settings(OPTION_SETTINGS.map(|setting| *setting(&mut player)))
}

/// A player record's HUD pieces, by the same rule as `hud_bits_of`: its own word unless it is -1,
/// then its on/off settings (the visual preferences page's).
pub fn player_hud_bits(p: &crate::game_data::player::Player) -> u32 {
    if p.hud_bits != -1 {
        return p.hud_bits as u32;
    }
    bits_from_settings([
        p.map_area,
        p.rear_mirror,
        p.rev_counter,
        p.message_display,
        p.driver_info,
        p.metric_units,
        p.progress_bar,
        p.car_info,
        p.pace_notes,
    ])
}

/// The head-up display's on/off settings of a race car, in the order of `SETTING_PIECES`.
const OPTION_SETTINGS: [SettingWord; 9] = [
    |r| &mut r.map_area,
    |r| &mut r.rear_mirror,
    |r| &mut r.rev_counter,
    |r| &mut r.message_display,
    |r| &mut r.driver_info,
    |r| &mut r.metric_units,
    |r| &mut r.progress_bar,
    |r| &mut r.car_info,
    |r| &mut r.pace_notes,
];

#[cfg(test)]
mod tests {
    use super::old_machine::{self, Step};
    use super::*;
    use crate::test_support::own::race;

    /// A player record and the race's copy of it give the same HUD pieces, each setting its bit.
    #[test]
    fn a_players_hud_bits_follow_the_races_rule() {
        let mut p = crate::game_data::player::Player::from_file_bytes([0; 0x28c]);
        p.hud_bits = -1;
        assert_eq!(player_hud_bits(&p), 0);
        p.rev_counter = 1;
        p.map_area = 1;
        p.pace_notes = 1;
        assert_eq!(player_hud_bits(&p), 0x1 | 0x10 | 0x80);
        p.hud_bits = 0x40;
        assert_eq!(player_hud_bits(&p), 0x40);
    }

    /// A program's start state reaches the settings the race takes the car's damage and wear from:
    /// each of the 43 gauges the game keeps from one race to the next sets its own word and no other,
    /// and the eight it does not keep (heats, fade, dampers, the failure flag, the neutral gear) set
    /// nothing.
    #[test]
    fn a_start_gauge_sets_its_own_setting_and_the_gauges_the_game_does_not_keep_set_none() {
        const SENTINEL: u32 = 7;
        let fresh = || {
            let mut car = crate::race::state_store::starting_car(0x61);
            car.damage = [SENTINEL; 13];
            car.wear = [SENTINEL; 36];
            car
        };
        let words = |car: &RaceCar| -> Vec<u32> {
            car.damage.iter().chain(car.wear.iter()).copied().collect()
        };
        let mut kept = 0;
        let mut set_words = std::collections::BTreeSet::new();
        for place in 0..51 {
            let mut car = fresh();
            set_start_gauges(&mut car, &[(place, 55)]);
            let changed: Vec<usize> = words(&car)
                .iter()
                .enumerate()
                .filter(|&(_, &w)| w != SENTINEL)
                .map(|(k, _)| k)
                .collect();
            assert!(changed.len() <= 1, "gauge {place} set {changed:?}");
            if let Some(&k) = changed.first() {
                assert_eq!(words(&car)[k], 55, "gauge {place}");
                assert!(set_words.insert(k), "word {k} is two gauges'");
                kept += 1;
            }
        }
        assert_eq!(kept, 43, "the gauges the game keeps");
        // All together: each kept gauge its own value; nothing else touched.
        let mut car = fresh();
        let writes: Vec<(usize, u32)> = (0..51).map(|p| (p, 10 + p as u32)).collect();
        set_start_gauges(&mut car, &writes);
        let untouched = words(&car).iter().filter(|&&w| w == SENTINEL).count();
        assert_eq!(untouched, 49 - 43, "49 words in all, 43 of them set");
        // No writes: the car is as it was.
        let mut car = fresh();
        set_start_gauges(&mut car, &[]);
        assert_eq!(words(&car), words(&fresh()));
    }

    /// A log and routine calls captured as text (floats by their bits).
    #[derive(Default, PartialEq, Debug)]
    struct Capture(Vec<String>);

    impl Effects for Capture {
        fn text(&mut self, text: &str, newline: bool) {
            self.0.push(format!("text {text} {newline}"));
        }
        fn int(&mut self, value: u32) {
            self.0.push(format!("int {}", value as i32));
        }
        fn hex8(&mut self, value: u32) {
            self.0.push(format!("hex8 {value:08X}"));
        }
        fn float(&mut self, value: f32) {
            self.0.push(format!("float {:08X}", value.to_bits()));
        }
        fn clear_player_absences(&mut self, _: &Race) {
            self.0.push("call clear_player_absences".into());
        }
        fn copy_league_table(&mut self, _: &Race) -> Result<(), Refused> {
            self.0.push("call copy_league_table".into());
            Ok(())
        }
        fn store_results_by_mode(&mut self, _: &Race) {
            self.0.push("call store_results_by_mode".into());
        }
    }

    /// Xorshift64*: a seeded generator, no crates.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
        }

        /// A word the settings might hold, or the floats of the gauges: small numbers
        /// (the 0 .. 3 the compares look at), percentages incl. out of range, -1, floats
        /// (also huge ones and NaNs, for the conversions), anything.
        fn word(&mut self) -> u32 {
            let r = self.next();
            match r % 9 {
                0 | 7 => (r >> 8) % 4,
                1 => 0,
                2 => ((r >> 8) % 300).wrapping_sub(20),
                3 => 0xFFFF_FFFF,
                4 => (((r >> 8) % 32_000) as f32 / 100.0 - 20.0).to_bits(),
                5 => ((r >> 8) as f32 * 700.0).to_bits(),
                6 => self.next(),
                _ => (((r >> 8) % 1000) as f32 + 0.5).to_bits(),
            }
        }
    }

    /// Every cell the old step lists name.
    fn operands(steps: &[Step<StepOperand>]) -> Vec<StepOperand> {
        let mut out = Vec::new();
        for step in steps {
            match *step {
                Step::Value(a, _)
                | Step::Float(a)
                | Step::Dec(a)
                | Step::BitIf(a, _)
                | Step::Load(a)
                | Step::Store(a)
                | Step::SubEax(a)
                | Step::JumpIfNot(a, ..) => out.push(a),
                Step::Copy(a, b)
                | Step::IntToFloat(a, b)
                | Step::FloatToInt(a, b)
                | Step::FloatCopy(a, b)
                | Step::Brake(a, b) => out.extend([a, b]),
                Step::Text(..)
                | Step::LoadImm(_)
                | Step::JumpIfEaxNot(..)
                | Step::Jump(_)
                | Step::Call(_)
                | Step::Return => {}
            }
        }
        out
    }

    fn snapshot(cells: &[StepOperand]) -> Vec<u32> {
        cells.iter().map(|c| c.get()).collect()
    }

    fn restore(cells: &[StepOperand], values: &[u32]) {
        for (c, v) in cells.iter().zip(values) {
            c.set(*v);
        }
    }

    /// Both copies over randomised states: the step-list machine (`old_machine`) and the
    /// plain functions start from the same cells and must leave the same values in every
    /// cell the machine names, with the same log lines (floats by their bits) and
    /// routine calls, in the same order, and return the same result.
    #[test]
    fn new_copies_match_the_machine() {
        let _lock = crate::test_support::test_lock();
        let race = race();
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let in_steps = old_machine::front_end_to_race();
        let out_steps = old_machine::race_to_front_end();
        for (copy_in, steps) in [(true, &in_steps), (false, &out_steps)] {
            let cells = operands(steps);
            let kept = snapshot(&cells);
            let mut branches = [0u32; 4];
            for round in 0..1500 {
                for c in &cells {
                    c.set(rng.word());
                }
                let start = snapshot(&cells);
                branches[0] += u32::from(race.shared.view().players == 2);
                branches[1] += u32::from(race.shared.replay_file().hold_car_revs);

                let mut old_log = Capture::default();
                let old_result = old_machine::run(race, &mut old_log, steps);
                let old_cells = snapshot(&cells);

                restore(&cells, &start);
                let mut new_log = Capture::default();
                let new_result = if copy_in {
                    super::copy_in(race, crate::test_support::own::gfx(), &mut new_log)
                } else {
                    super::copy_out(race, &mut new_log)
                };
                let new_cells = snapshot(&cells);

                assert_eq!(old_result.is_ok(), new_result.is_ok());
                assert_eq!(old_log, new_log, "log, round {round}, in: {copy_in}");
                for (n, (o, w)) in old_cells.iter().zip(&new_cells).enumerate() {
                    assert_eq!(o, w, "cell {n}, round {round}, in: {copy_in}");
                }
                restore(&cells, &start);
            }
            // The compares were both ways in a good share of the rounds.
            assert!(branches[0] > 30 || copy_in, "two players");
            assert!(branches[1] > 30 || copy_in, "a replay shown");
            restore(&cells, &kept);
        }
    }
}
