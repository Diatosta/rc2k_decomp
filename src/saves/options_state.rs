//! The options as the game's state holds them: `capture` reads every owner's field into an
//! `rc2k_core::options::Options`, `apply` puts one back. This file is the one place that names
//! each owner field behind an option. The 69 pieces of `pieces_of` (0xB656 bytes: the screen
//! modes, the sound's and the network's settings, the four players, the record table, the
//! players' names and much else) are the old file's layout, kept as the frozen reference the
//! model is read through.

use crate::audio::store::ModeCell;
use crate::errors::{BadInput, Refused};
use crate::game_data::player::Player;
use crate::memory::plain_buffer::PlainBuffer;
use crate::memory::session::PlayerSlot;
use crate::owners::Owners;
use crate::records::stages_store::{RECORD_LEN, RecordTable};
use rc2k_core::gfx::resolutions::Settled;
use rc2k_core::menu::stage_screens::SimulationSwitch;
use rc2k_core::options::Options;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The options as the game's stores hold them now.
pub fn capture(o: Owners<'static>) -> Result<Options, Refused> {
    let mut owned = Vec::new();
    for piece in pieces_of(o) {
        owned.push(piece.read()?);
    }
    let refs: Vec<&[u8]> = owned.iter().map(Vec::as_slice).collect();
    let mut options = Options::default();
    if !options.take_pieces(&refs) {
        return Err(BadInput("the options' pieces do not fit the model").into());
    }
    options.players.devices = crate::input::device_ids::kept(o.input);
    options.players.profiles = crate::input::profiles::kept(o.input);
    options.sound.film_volume = crate::platform::sound::FILM_VOLUME.load(Relaxed);
    options.sound.sound_in_background = crate::platform::sound::SOUND_IN_BACKGROUND.load(Relaxed);
    options.network.password.0 = crate::net::password::get();
    options.network.password.0.resize(0x40, 0);
    options.network.last_host.0 = crate::net::last_host::get();
    options.network.last_host.0.resize(0x40, 0);
    options.display.frame_limit = crate::platform::pacing::frame_limit();
    options.display.render_scale = crate::render::render_scale();
    options.display.anisotropic_filtering = crate::render::sampling::chosen_anisotropy();
    options.display.multisampling = crate::render::sampling::chosen_samples();
    options.display.sharp_scaling = crate::render::sampling::sharp_scaling();
    options.display.driver_hidden = crate::race::cabin_view::driver_hidden();
    options.display.renderer = crate::render::choice::wanted();
    options.display.pointer = crate::platform::pointer::chosen();
    options.display.draw_threads = crate::scene::workers::chosen_threads();
    options.display.quit_pictures = crate::drive::quit_question::pictures_on();
    // A race size beyond the game's table is kept as its size; the mode word has the table's
    // 800 x 600 in its place, which the old file reads.
    let race = o.gfx.display.mode.race_mode.get();
    options.display.race_mode = crate::gfx::monitor_sizes::kept_mode(race);
    options.display.race_size = crate::gfx::monitor_sizes::size_of_mode(race).map(|(w, h)| [w, h]);
    let custom = crate::gfx::monitor_sizes::custom();
    options.display.custom_width = custom.map(|c| c.0);
    options.display.custom_height = custom.map(|c| c.1);
    let window = crate::platform::window_mode::get();
    options.display.window_mode = (window != Default::default()).then(|| window.name().to_owned());
    options.display.race_desktop = match crate::gfx::monitor_sizes::settled_for() {
        Settled::Display((w, h)) if window != Default::default() => Some([w, h]),
        _ => None,
    };
    let hud_box = crate::hud::box_ratio::get();
    options.display.hud_box = (hud_box != Default::default()).then(|| hud_box.name().to_owned());
    options.display.gpu = crate::render::gpu_choice::chosen();
    options.display.smooth_frames = crate::race::blend::smooth_on();
    options.display.hires = crate::render::hires::chosen();
    options.display.hires_memory = crate::render::hires::budget_mb();
    options.display.car_names = crate::net::car_names::on();
    options.display.auto_save_replays = crate::saves::auto_save::replays_on();
    options.display.auto_save_progress = crate::saves::auto_save::progress_on();
    let opponents = crate::race::opponents::chosen();
    options.display.opponent_kinds = opponents.kinds;
    options.display.opponents = opponents.which.word();
    options.display.cars_by_category = crate::menu::car_categories::on();
    options.display.split_layout = crate::race::split_layout::index();
    options.display.video = crate::race::render_row::kept();
    options.mods = crate::mods::list();
    #[cfg(discord_support)]
    {
        options.display.discord_status = crate::platform::discord::enabled();
        options.display.discord_application_id = crate::platform::discord::id_override();
    }
    Ok(options)
}

/// Puts the options into the game's stores (nothing else: the car lists and the loaded flag
/// are the caller's).
pub fn apply(o: Owners<'static>, options: &Options) -> Result<(), Refused> {
    let pieces = options.to_pieces();
    for (place, bytes) in pieces_of(o).iter().zip(&pieces) {
        place.write(bytes)?;
    }
    crate::input::device_ids::keep(o.input, options.players.devices.clone());
    crate::input::profiles::keep(o.input, options.players.profiles.clone());
    crate::platform::sound::FILM_VOLUME.store(options.sound.film_volume, Relaxed);
    crate::platform::sound::SOUND_IN_BACKGROUND.store(options.sound.sound_in_background, Relaxed);
    crate::net::password::set(&options.network.password.0);
    crate::net::last_host::set(&options.network.last_host.0);
    crate::platform::pacing::set_frame_limit(options.display.frame_limit);
    crate::render::set_render_scale(options.display.render_scale);
    crate::render::sampling::set_chosen(
        options.display.anisotropic_filtering,
        options.display.multisampling,
    );
    crate::render::sampling::set_sharp_scaling(options.display.sharp_scaling);
    crate::race::cabin_view::set_driver_hidden(options.display.driver_hidden);
    crate::render::choice::set_wanted(options.display.renderer.clone());
    crate::platform::pointer::set_chosen(options.display.pointer);
    crate::scene::workers::set_threads(options.display.draw_threads);
    crate::drive::quit_question::set_pictures_on(options.display.quit_pictures);
    crate::render::hires::set_enabled(options.display.hires);
    crate::render::hires::set_budget_mb(options.display.hires_memory);
    let d = &options.display;
    #[cfg(discord_support)]
    crate::platform::discord::configure(d.discord_status, d.discord_application_id.clone());
    crate::gfx::monitor_sizes::set_custom(d.custom_width.zip(d.custom_height));
    crate::platform::window_mode::set(
        d.window_mode
            .as_deref()
            .map(crate::platform::window_mode::WindowMode::of)
            .unwrap_or_default(),
    );
    crate::hud::box_ratio::set(
        d.hud_box
            .as_deref()
            .map(rc2k_core::hud::anchor::BoxRatio::of)
            .unwrap_or_default(),
    );
    crate::render::gpu_choice::set_chosen(d.gpu.clone());
    // The size set by hand wins; else the size the file kept beyond the game's table.
    // A video's size, or a service area's picture's, wins over both.
    let wanted = crate::video::size()
        .or(crate::race::car_picture::size())
        .or(crate::gfx::monitor_sizes::custom())
        .or(d.race_size.map(|[w, h]| (w, h)));
    // A phone with no size kept starts at its own screen's size (the game's list has only
    // sizes far below it).
    #[cfg(phone)]
    let wanted = wanted.or_else(|| {
        (d.race_mode == Options::default().display.race_mode)
            .then(crate::shell::screen::phone_default_size)
            .flatten()
    });
    // The handheld with no size kept starts at its panel's size.
    #[cfg(handheld)]
    let wanted = wanted.or_else(|| {
        (d.race_mode == Options::default().display.race_mode)
            .then_some(crate::platform::handheld::SCREEN)
    });
    if let Some((w, h)) = wanted {
        let race = o.gfx.display.mode.race_mode.get();
        if let Some(mode) =
            crate::gfx::monitor_sizes::race_mode_for(&o.gfx.display.modes.borrow(), race, w, h)
        {
            o.gfx.display.mode.race_mode.set(mode);
        }
    }
    // The size the file kept beyond the game's table was the window's: the list offers it when
    // nothing else does.
    crate::gfx::monitor_sizes::set_window(d.race_size.map(|[w, h]| (w, h)));
    let covers = crate::platform::window_mode::get() != Default::default();
    crate::gfx::monitor_sizes::set_settled_for(match d.race_desktop {
        _ if !covers => Settled::Window,
        Some([w, h]) => Settled::Display((w, h)),
        None => Settled::Unnamed,
    });
    // A video's frames between the ticks need the blend, whatever the options say.
    crate::race::blend::set_smooth(options.display.smooth_frames || crate::video::active());
    crate::net::car_names::set_on(options.display.car_names);
    crate::saves::auto_save::set_replays_on(options.display.auto_save_replays);
    crate::saves::auto_save::set_progress_on(options.display.auto_save_progress);
    // A choice the file names that this program does not know is the original's.
    crate::race::opponents::set_chosen(rc2k_core::race::opponents::Rules::held(
        options.display.opponent_kinds,
        rc2k_core::race::opponents::Which::from_word(options.display.opponents).unwrap_or_default(),
    ));
    crate::menu::car_categories::set_on(options.display.cars_by_category);
    crate::race::split_layout::set_index(options.display.split_layout);
    crate::race::render_row::set_kept(options.display.video.clone());
    Ok(())
}

/// Reads a plain store's bytes.
type BytesGet<'a> = dyn Fn() -> Vec<u8> + 'a;
/// Writes a plain store's bytes.
type BytesSet<'a> = dyn Fn(&[u8]) + 'a;

/// Reads a plain store's dword.
type WordGet<'a> = dyn Fn() -> u32 + 'a;
/// Writes a plain store's dword.
type WordSet<'a> = dyn Fn(u32) + 'a;

/// A plain dword cell as a field.
fn cell_field(cell: &Cell<u32>) -> Field<'_> {
    Field::Value {
        get: Box::new(|| cell.get()),
        set: Box::new(|word| cell.set(word)),
    }
}

/// A dword the audio or another thread shares as a field.
fn atomic_field(word: &AtomicU32) -> Field<'_> {
    Field::Value {
        get: Box::new(|| word.load(Relaxed)),
        set: Box::new(|bits| word.store(bits, Relaxed)),
    }
}

/// A sound mode as a field: its number.
fn mode_field(mode: &ModeCell) -> Field<'_> {
    Field::Value {
        get: Box::new(|| mode.bits()),
        set: Box::new(|bits| mode.set_bits(bits)),
    }
}

/// A buffer's bytes as a field: read whole, written whole.
fn buffer_field<const N: usize>(buffer: &'static PlainBuffer<N>) -> Field<'static> {
    Field::Bytes {
        len: N,
        get: Box::new(move || buffer.read().to_vec()),
        set: Box::new(move |bytes| {
            if let Err(e) = buffer.write_at(0, bytes, "an options text") {
                crate::fatal::raise::end("saves::options_state", e);
            }
        }),
    }
}

/// One entry of the options file: named fields of the game's state, in the file's order.
pub(crate) enum Field<'a> {
    /// One dword of a plain store, read and written through functions.
    Value {
        get: Box<WordGet<'a>>,
        set: Box<WordSet<'a>>,
    },
    /// `len` bytes of a plain store, read and written through functions.
    Bytes {
        len: usize,
        get: Box<BytesGet<'a>>,
        set: Box<BytesSet<'a>>,
    },
    /// A player's record.
    Player(&'a dyn PlayerSlot),
}

/// Where a field's values go to, or come from: the file's bytes, in order.
trait Move {
    /// A dword of a plain store.
    fn value(&mut self, get: &dyn Fn() -> u32, set: &dyn Fn(u32)) -> Result<(), BadInput>;
    fn bytes(
        &mut self,
        len: usize,
        get: &dyn Fn() -> Vec<u8>,
        set: &dyn Fn(&[u8]),
    ) -> Result<(), BadInput>;
    fn player(&mut self, field: &dyn PlayerSlot) -> Result<(), BadInput>;
}

/// The file's bytes made from the fields.
struct Put(Vec<u8>);

impl Move for Put {
    fn value(&mut self, get: &dyn Fn() -> u32, _: &dyn Fn(u32)) -> Result<(), BadInput> {
        self.0.extend_from_slice(&get().to_le_bytes());
        Ok(())
    }

    fn bytes(
        &mut self,
        len: usize,
        get: &dyn Fn() -> Vec<u8>,
        _: &dyn Fn(&[u8]),
    ) -> Result<(), BadInput> {
        let mut bytes = get();
        bytes.resize(len, 0);
        self.0.extend_from_slice(&bytes);
        Ok(())
    }

    fn player(&mut self, field: &dyn PlayerSlot) -> Result<(), BadInput> {
        self.0.extend_from_slice(&field.get().to_le_bytes());
        Ok(())
    }
}

/// The fields set from the file's bytes.
struct Take<'b>(&'b [u8]);

impl Take<'_> {
    fn next(&mut self, len: usize) -> Result<&[u8], BadInput> {
        let (now, rest) = self
            .0
            .split_at_checked(len)
            .ok_or(BadInput("too few bytes for an option"))?;
        self.0 = rest;
        Ok(now)
    }

    fn dword(&mut self) -> Result<u32, BadInput> {
        let b = self.next(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

impl Move for Take<'_> {
    fn value(&mut self, _: &dyn Fn() -> u32, set: &dyn Fn(u32)) -> Result<(), BadInput> {
        set(Take::dword(self)?);
        Ok(())
    }

    fn bytes(
        &mut self,
        len: usize,
        _: &dyn Fn() -> Vec<u8>,
        set: &dyn Fn(&[u8]),
    ) -> Result<(), BadInput> {
        set(self.next(len)?);
        Ok(())
    }

    fn player(&mut self, field: &dyn PlayerSlot) -> Result<(), BadInput> {
        let bytes = self
            .next(size_of::<Player>())?
            .try_into()
            .map_err(|_| BadInput("too few bytes for a player"))?;
        field.set(Player::from_le_bytes(bytes));
        Ok(())
    }
}

/// A table's records as a field: their dwords in the options file's bytes (without the table's
/// end mark).
fn records_field(system: &crate::system::owner::System, table: RecordTable) -> Field<'_> {
    let rows = table.rows(&system.records().stage_tables()).len();
    Field::Bytes {
        len: rows * RECORD_LEN as usize,
        get: Box::new(move || table.rows_bytes(&system.records().stage_tables())),
        set: Box::new(move |bytes| {
            // Only the game's own tables are in the file.
            if let Err(e) = table.set_rows_bytes(&mut system.records().stage_tables_mut(), bytes) {
                crate::fatal::raise::end("saves::options_state", e);
            }
        }),
    }
}

/// Rally `n`'s best times as a field: the table's twenty entries in the file's bytes.
fn rally_field(saves: &crate::saves::owner::Saves, n: usize) -> Field<'_> {
    Field::Bytes {
        len: 20 * rc2k_core::saves::entries::TIME_LEN,
        get: Box::new(move || saves.rally_times.table_bytes(n)),
        set: Box::new(move |bytes| saves.rally_times.set_table_bytes(n, bytes)),
    }
}

impl Field<'_> {
    /// How many bytes it takes in the file.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Value { .. } => 4,
            Self::Bytes { len, .. } => *len,
            Self::Player(_) => size_of::<Player>(),
        }
    }

    fn walk(&self, m: &mut impl Move) -> Result<(), BadInput> {
        match self {
            Self::Value { get, set } => m.value(get, set),
            Self::Bytes { len, get, set } => m.bytes(*len, get, set),
            Self::Player(player) => m.player(*player),
        }
    }

    /// Its bytes as the file holds them.
    pub(crate) fn read(&self) -> Result<Vec<u8>, BadInput> {
        let mut put = Put(Vec::with_capacity(self.len()));
        self.walk(&mut put)?;
        Ok(put.0)
    }

    /// Sets its fields from the file's bytes (the first `len()` of them).
    pub(crate) fn write(&self, bytes: &[u8]) -> Result<(), BadInput> {
        self.walk(&mut Take(bytes))
    }
}

/// The file's pieces after its head, in order, each a named field or a run of them.
#[rustfmt::skip]
fn pieces_of(o: Owners<'static>) -> [Field<'static>; 69] {
    let data = o.data;
    let race = o.race;
    let net = o.net;
    let audio = o.audio;
    let system = o.system;
    let saves = o.saves;
    let display = &o.gfx.display;
    let menus = o.menus;

    let work = &menus.options;
    let numbers = &data.cars.numbers;
    let names = |n: usize| Field::Bytes {
        len: 0x20,
        get: Box::new(move || data.slots.names.player_names.read()[0x20 * n..][..0x20].to_vec()),
        set: Box::new(move |bytes| {
            if let Err(e) = data
                .slots
                .names
                .player_names
                .write_at(0x20 * n, bytes, "a player's name")
            {
                crate::fatal::raise::end("saves::options_state", e);
            }
        }),
    };
    [
        cell_field(&system.start().run_count.runs),                   // how many times the game was run
        cell_field(&display.mode.menu_mode),                     // the menus' screen mode
        cell_field(&display.mode.race_mode),                     // the race's screen mode
        cell_field(&display.choices.mipmapping),                 // mipmapping, off or on
        mode_field(&audio.state.settings.menu_sound_mode),                     // the menus' sound mode
        mode_field(&audio.state.settings.race_sound_mode),                     // the race's sound mode
        atomic_field(&audio.state.settings.master_volume),                       // the master volume
        Field::Value { get: Box::new(|| o.sound.menu.options.read().adopt_cd_volume), set: Box::new(|v| o.sound.menu.options.write().adopt_cd_volume = v) },                     // the sound option the original's CD audio start reads: kept as it is
        Field::Value { get: Box::new(|| o.sound.menu.options.read().race_music_on), set: Box::new(|v| o.sound.menu.options.write().race_music_on = v) },                 // the race music switch
        atomic_field(&audio.state.settings.tune_turn),                   // which tune comes next
        Field::Value { get: Box::new(|| o.sound.menu.options.read().music_volume), set: Box::new(|v| o.sound.menu.options.write().music_volume = v) },                // the music volume
        Field::Value { get: Box::new(|| o.sound.menu.options.read().race_music_volume), set: Box::new(|v| o.sound.menu.options.write().race_music_volume = v) },           // the race music's volume
        buffer_field(&net.setup().machine_name),                         // the machine's name
        Field::Value { get: Box::new(|| net.setup().vals().most_players), set: Box::new(|v| net.setup().vals_mut().most_players = v) },                          // the most players a hosted session takes
        buffer_field(&net.setup().host_address),                         // the host's address (TCP/IP)
        Field::Value { get: Box::new(|| net.setup().vals().port), set: Box::new(|v| net.setup().vals_mut().port = v) },                                  // the TCP/IP port
        buffer_field(&net.setup().saved_connection),                     // the saved connection's GUID
        cell_field(&saves.save_games.kept_a),                         // a saved-games word kept in the file and read by no other code
        cell_field(&saves.save_games.kept_b),                         // a saved-games word kept in the file and read by no other code
        cell_field(&o.data.service.set_ups.kept),                              // a car set-ups word kept in the file and read by no other code
        Field::Bytes {                                          // the tyre change record holder's name
            len: 0x20,
            get: Box::new(|| race.shared.tyre_change().record_name.to_vec()),
            set: Box::new(|bytes| race.shared.tyre_change_mut().record_name.copy_from_slice(bytes)),
        },
        Field::Value {                                          // the tyre change record time
            get: Box::new(|| race.shared.tyre_change().record),
            set: Box::new(|time| race.shared.tyre_change_mut().record = time),
        },
        Field::Value { get: Box::new(|| saves.files.options_kept.borrow()[0]), set: Box::new(|v| saves.files.options_kept.borrow_mut()[0] = v) },                                   // four dwords nothing else reads
        Field::Value { get: Box::new(|| saves.files.options_kept.borrow()[1]), set: Box::new(|v| saves.files.options_kept.borrow_mut()[1] = v) },
        Field::Value { get: Box::new(|| saves.files.options_kept.borrow()[2]), set: Box::new(|v| saves.files.options_kept.borrow_mut()[2] = v) },
        Field::Value { get: Box::new(|| saves.files.options_kept.borrow()[3]), set: Box::new(|v| saves.files.options_kept.borrow_mut()[3] = v) },
        Field::Player(&data.slots.records[0]),                 // the four players' records
        Field::Player(&data.slots.records[1]),
        Field::Player(&data.slots.records[2]),
        Field::Player(&data.slots.records[3]),
        atomic_field(&audio.levels.general_volume),           // the "general volume" slider
        Field::Value { get: Box::new(|| work.read().menu_music_volume), set: Box::new(|v| work.write().menu_music_volume = v) },                   // the "menu music" slider
        Field::Value { get: Box::new(|| work.read().race_music_level), set: Box::new(|v| work.write().race_music_level = v) },                  // the "race music" slider
        Field::Value { get: Box::new(|| work.read().menu_effects_volume), set: Box::new(|v| work.write().menu_effects_volume = v) },                 // the "menu effects" slider
        atomic_field(&audio.levels.race_effects_volume),                 // the "race effects" slider
        Field::Value { get: Box::new(|| work.read().menu_voices_volume), set: Box::new(|v| work.write().menu_voices_volume = v) },                  // the "menu voices" slider
        atomic_field(&audio.levels.codriver_voice_volume),                      // the "co-driver's voice" slider
        atomic_field(&audio.levels.engine_volume),                      // the "car engine" slider
        Field::Bytes {                                          // the options pages' work copies, mipmapping .. headlights
            len: 0x2C,
            get: Box::new(|| work.visual_run_bytes()),
            set: Box::new(|bytes| work.set_visual_run(bytes)),
        },
        Field::Bytes {                                          // the audio quality, the 3D switches and the channels
            len: 0x18,
            get: Box::new(|| work.audio_run_bytes()),
            set: Box::new(|bytes| work.set_audio_run(bytes)),
        },
        Field::Value {                                          // the services counted
            get: Box::new(|| menus.play.champ_view.read().services),
            set: Box::new(|services| menus.play.champ_view.write().services = services),
        },
        Field::Value {                                          // kept by the event races
            get: Box::new(|| menus.screens.flow.read().kept),
            set: Box::new(|kept| menus.screens.flow.write().kept = kept),
        },
        Field::Value {                                          // the race settings' first word
            get: Box::new(|| race.shared.state.data().settings.a8_game.word()),
            set: Box::new(|word| {
                race.shared.state.data_mut().settings.a8_game = SimulationSwitch::from_word(word);
            }),
        },
        Field::Bytes {                                          // the arcade levels won, a byte each
            len: 6,
            get: Box::new(|| menus.play.arcade.read().levels_won[..6].to_vec()),
            set: Box::new(|bytes| menus.play.arcade.write().levels_won[..6].copy_from_slice(bytes)),
        },
        Field::Bytes {                                          // the first list of car numbers
            len: 0xA0,
            get: Box::new(|| numbers.first_bytes()),
            set: Box::new(|bytes| numbers.set_first(bytes)),
        },
        Field::Bytes {                                          // the second list of car numbers, 20 entries
            len: 0x50,
            get: Box::new(|| numbers.second_bytes()),
            set: Box::new(|bytes| numbers.set_second(bytes)),
        },
        records_field(system, RecordTable::Championship),              // the championship's records
        records_field(system, RecordTable::Event(5)),          // the events' record tables, in the file's order
        records_field(system, RecordTable::Event(4)),
        records_field(system, RecordTable::Event(3)),
        records_field(system, RecordTable::Event(2)),
        records_field(system, RecordTable::Event(1)),
        records_field(system, RecordTable::Event(0)),
        records_field(system, RecordTable::Event(6)),
        records_field(system, RecordTable::Event(7)),
        records_field(system, RecordTable::Event(8)),
        records_field(system, RecordTable::Event(9)),
        records_field(system, RecordTable::Event(10)),
        records_field(system, RecordTable::Event(11)),
        rally_field(saves, 0),                  // the six rallies' best times
        rally_field(saves, 1),
        rally_field(saves, 2),
        rally_field(saves, 3),
        rally_field(saves, 4),
        rally_field(saves, 5),
        names(0),                                               // the four players' names
        names(1),
        names(2),
        names(3),
    ]
}

#[cfg(test)]
pub fn pieces() -> [Field<'static>; 69] {
    pieces_of(crate::test_support::own::owners())
}

#[cfg(test)]
mod tests {

    /// The lengths of the pieces, in the file's order.
    #[rustfmt::skip]
    const OPTIONS: [usize; 69] = [0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x40, 0x4, 0x40, 0x4, 0x10, 0x4, 0x4, 0x4, 0x20, 0x4, 0x4, 0x4, 0x4, 0x4, 0x28C, 0x28C, 0x28C, 0x28C, 0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x4, 0x2C, 0x18, 0x4, 0x4, 0x4, 0x6, 0xA0, 0x50, 0x2A48, 0x47C, 0x47C, 0x47C, 0x47C, 0x47C, 0x47C, 0x47C, 0x47C, 0x47C, 0x47C, 0x47C, 0x47C, 0xC30, 0xC30, 0xC30, 0xC30, 0xC30, 0xC30, 0x20, 0x20, 0x20, 0x20];

    /// Each piece has its length and lies whole in its field.
    #[test]
    fn pieces_are_the_options_places() {
        let pieces = super::pieces();
        assert_eq!(
            OPTIONS.iter().sum::<usize>(),
            rc2k_core::options::model::PIECES_LEN
        );
        for (n, (&len, piece)) in OPTIONS.iter().zip(pieces.iter()).enumerate() {
            assert_eq!(piece.len(), len, "piece {n} has another length");
        }
    }

    /// The varied value of byte `i` of piece `n`.
    fn pattern(n: usize, i: usize, flip: u8) -> u8 {
        ((n * 37 + i * 11 + (i >> 8) * 5 + 5) as u8) ^ flip
    }

    fn fill(flip: u8) {
        for (n, piece) in super::pieces().iter().enumerate() {
            let bytes: Vec<u8> = (0..piece.len()).map(|i| pattern(n, i, flip)).collect();
            piece.write(&bytes).unwrap();
        }
    }

    fn file_now() -> Vec<u8> {
        let owned: Vec<Vec<u8>> = super::pieces().iter().map(|p| p.read().unwrap()).collect();
        let refs: Vec<&[u8]> = owned.iter().map(Vec::as_slice).collect();
        rc2k_core::saves::kept::options_file(0x1234_5678, &refs)
    }

    /// The options file of a state with a varied value in every byte of every piece is the
    /// bytes kept in `golden/options.bin` (made by the code before the pieces became named
    /// fields), and reading those bytes back gives the same state.
    #[test]
    fn options_file_of_a_varied_state_is_the_golden_file() {
        let _lock = crate::test_support::test_lock();
        let saved: Vec<Vec<u8>> = super::pieces().iter().map(|p| p.read().unwrap()).collect();
        fill(0);
        let file = file_now();
        if std::env::var_os("RC2K_WRITE_GOLDEN").is_some() {
            std::fs::write(
                concat!(env!("CARGO_MANIFEST_DIR"), "/src/saves/golden/options.bin"),
                &file,
            )
            .unwrap();
        }
        let golden: &[u8] = include_bytes!("golden/options.bin");
        let same = file == golden;
        // Another state, then the golden file's pieces put in.
        fill(0xFF);
        let sizes: Vec<usize> = super::pieces().iter().map(super::Field::len).collect();
        let (pieces, ended) = rc2k_core::saves::kept::pieces(golden, &sizes).unwrap();
        assert!(ended);
        for (place, bytes) in super::pieces().iter().zip(&pieces) {
            place.write(bytes).unwrap();
        }
        let loaded = file_now();
        for (place, bytes) in super::pieces().iter().zip(&saved) {
            place.write(bytes).unwrap();
        }
        assert!(same, "the options file changed (len {})", file.len());
        assert!(loaded == golden, "the golden file does not load back");
    }

    /// A state with a varied value in every byte of every piece, captured, overwritten by another
    /// state and applied again, is captured the same, and its pieces are the state's pieces.
    #[test]
    fn capture_then_apply_restores_the_whole_state() {
        let _lock = crate::test_support::test_lock();
        let o = crate::test_support::own::owners();
        let saved: Vec<Vec<u8>> = super::pieces().iter().map(|p| p.read().unwrap()).collect();
        fill(0);
        let first = super::capture(o).unwrap();
        let state: Vec<Vec<u8>> = super::pieces().iter().map(|p| p.read().unwrap()).collect();
        fill(0xFF);
        assert_ne!(super::capture(o).unwrap(), first);
        super::apply(o, &first).unwrap();
        let again = super::capture(o).unwrap();
        let restored: Vec<Vec<u8>> = super::pieces().iter().map(|p| p.read().unwrap()).collect();
        for (place, bytes) in super::pieces().iter().zip(&saved) {
            place.write(bytes).unwrap();
        }
        assert_eq!(again, first);
        assert_eq!(first.to_pieces(), state);
        assert_eq!(restored, state);
    }
}
