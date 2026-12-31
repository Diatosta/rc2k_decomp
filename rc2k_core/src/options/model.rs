//! The options by area. Every value of the old file (`var\ral.dat`, 69 pieces, 0xB656 bytes
//! after its head) has a field here; `Options::visit` lists them in the file's order, the one
//! place that order is written.

use crate::audio::modes::SoundMode;
use serde::{Deserialize, Serialize};

/// The pieces' lengths together.
pub const PIECES_LEN: usize = 0xB656;
/// How many pieces the old file has.
pub(crate) const PIECE_COUNT: usize = 69;

/// A value of the old file, one piece.
pub trait Field {
    /// The piece's length in the old file.
    fn byte_len(&self) -> usize;
    /// Appends the piece's bytes.
    fn put(&self, out: &mut Vec<u8>);
    /// Takes the piece's bytes (`byte_len()` of them).
    fn take(&mut self, bytes: &[u8]);
}

impl Field for SoundMode {
    fn byte_len(&self) -> usize {
        4
    }
    fn put(&self, out: &mut Vec<u8>) {
        self.bits().put(out);
    }
    fn take(&mut self, bytes: &[u8]) {
        let mut bits = 0u32;
        bits.take(bytes);
        *self = SoundMode::from_bits(bits);
    }
}

impl Field for u32 {
    fn byte_len(&self) -> usize {
        4
    }
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_le_bytes());
    }
    fn take(&mut self, bytes: &[u8]) {
        *self = u32::from_le_bytes(bytes.try_into().expect("a piece of its length"));
    }
}

/// A run of bytes (a name, a record, a table) as the old file holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bytes<const N: usize>(pub Vec<u8>);

impl<const N: usize> Default for Bytes<N> {
    fn default() -> Self {
        Self(vec![0; N])
    }
}

impl<const N: usize> Field for Bytes<N> {
    fn byte_len(&self) -> usize {
        N
    }
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0);
    }
    fn take(&mut self, bytes: &[u8]) {
        self.0.copy_from_slice(bytes);
    }
}

/// A list of dwords (a page's switches, the car numbers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words<const N: usize>(pub Vec<u32>);

impl<const N: usize> Default for Words<N> {
    fn default() -> Self {
        Self(vec![0; N])
    }
}

impl<const N: usize> Field for Words<N> {
    fn byte_len(&self) -> usize {
        4 * N
    }
    fn put(&self, out: &mut Vec<u8>) {
        for w in &self.0 {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }
    fn take(&mut self, bytes: &[u8]) {
        for (w, b) in self.0.iter_mut().zip(bytes.as_chunks::<4>().0) {
            *w = u32::from_le_bytes(*b);
        }
    }
}

/// The screen modes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Display {
    pub menu_mode: u32,
    pub race_mode: u32,
    /// Mipmapping, off or on.
    pub mipmapping: u32,
    /// The frame rate limit (only in the new file; the display's pace when missing).
    #[serde(
        default,
        skip_serializing_if = "crate::gfx::frame_limit::is_default",
        with = "crate::gfx::frame_limit::as_option"
    )]
    pub frame_limit: crate::gfx::frame_limit::FrameLimit,
    /// The race's 3D drawn at this percent of the screen's size (only in the new file; 100
    /// when missing).
    #[serde(
        default = "crate::gfx::render_scale::default_percent",
        skip_serializing_if = "crate::gfx::render_scale::is_default",
        with = "crate::gfx::render_scale::as_option"
    )]
    pub render_scale: u32,
    /// Anisotropic filtering of the textures, as the number of samples (only in the new file;
    /// 1, off, when missing).
    #[serde(
        default = "crate::gfx::sampling_levels::anisotropy_option::default_value",
        skip_serializing_if = "crate::gfx::sampling_levels::Levels::is_off",
        with = "crate::gfx::sampling_levels::anisotropy_option"
    )]
    pub anisotropic_filtering: u32,
    /// Multisample anti-aliasing of the 3D, as the number of samples (only in the new file; 1,
    /// off, when missing).
    #[serde(
        default = "crate::gfx::sampling_levels::multisampling_option::default_value",
        skip_serializing_if = "crate::gfx::sampling_levels::Levels::is_off",
        with = "crate::gfx::sampling_levels::multisampling_option"
    )]
    pub multisampling: u32,
    /// A 3D drawn smaller than the screen (the 3D resolution under 100 percent) enlarged with
    /// sharp pixels blended only across their edges, in place of the nearest pixel (only in the
    /// new file; off when missing).
    #[serde(default, skip_serializing_if = "is_off")]
    pub sharp_scaling: bool,
    /// The driver left out of the car seen from inside, whose steering wheel then turns as the
    /// player's own (only in the new file; off when missing).
    #[serde(default, skip_serializing_if = "is_off")]
    pub driver_hidden: bool,
    /// The renderer tried first at start (`"gpu"` or `"software"`; the advanced page sets it).
    /// Only in the new file; left out when nothing was chosen, which is the normal order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renderer: Option<String>,
    /// How the pages are laid out: `"mouse"` or `"touch"` (only in the new file; left out for
    /// the build's own: touch on a phone or tablet, the mouse elsewhere).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointer: Option<crate::system::pointer_style::PointerStyle>,
    /// The race's size when it is none of the game's own list (`[width, height]`; only in the
    /// new file, left out when the size is one of the list's, which `race_mode` names).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race_size: Option<[u32; 2]>,
    /// The display's size the race's size was settled for while the window covers the display
    /// (`[width, height]`; only in the new file, left out for a window). On a display of another
    /// size the race takes that display's own size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race_desktop: Option<[u32; 2]>,
    /// A size set by hand: the race uses it and the page lists it as "custom" (only in the new
    /// file, with `custom_height`; left out when unset).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_height: Option<u32>,
    /// How the window is shown: `"window"`, `"fullscreen"` or `"borderless"` (only in the new
    /// file; left out for a window).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_mode: Option<String>,
    /// The box the HUD keeps to: `"4:3"`, `"16:9"` or `"21:9"` (only in the new file; left out
    /// for the whole screen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hud_box: Option<String>,
    /// The graphics card the GPU renderer runs on, by its identity ("vendor:device" in hex, as
    /// `gfx::gpu_choice::GpuInfo::id` has it); only in the new file, left out for the driver's
    /// own pick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu: Option<String>,
    /// How many parts of a frame may be drawn at once (1 = one after another); only in the new
    /// file, left out for as many as the machine has cores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw_threads: Option<u32>,
    /// The race's quit question with the controller's pictures in its text (only in the new
    /// file; on when missing).
    #[serde(default = "on", skip_serializing_if = "is_on")]
    pub quit_pictures: bool,
    /// The race drawn between the simulation's ticks, so that a screen faster than a hundred
    /// frames a second shows motion in every frame (only in the new file; on when missing).
    /// Off, a frame shows the last tick, at most a hundred a second.
    #[serde(default = "on", skip_serializing_if = "is_on")]
    pub smooth_frames: bool,
    /// Pictures bigger than their texture drawn as they are by the GPU renderers (a `TX0900.png`
    /// or a bigger `TX0900.pcx`; only in the new file; when missing, on, except on the handheld
    /// where the memory is short). Off, the GPU draws the game's copy at the texture's size, as
    /// every renderer does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hires: Option<bool>,
    /// The memory the GPU may spend on big pictures, in megabytes (only in the new
    /// file; left out for the program's own figure).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hires_memory: Option<u32>,
    /// The other players' names stand over their cars in a network race and its replay (only in
    /// the new file; on when missing).
    #[serde(default = "on", skip_serializing_if = "is_on")]
    pub car_names: bool,
    /// Each finished stage's replay is saved into the auto replays (only in the new file; off
    /// when missing).
    #[serde(default, skip_serializing_if = "is_off")]
    pub auto_save_replays: bool,
    /// A championship's saved game is saved into the auto saved games after each stage (only
    /// in the new file; off when missing).
    #[serde(default, skip_serializing_if = "is_off")]
    pub auto_save_progress: bool,
    /// How many different cars the computer drivers of the arcade and of a network race drive
    /// (only in the new file; the original's three when missing).
    #[serde(
        default = "least_opponent_kinds",
        skip_serializing_if = "is_least_opponent_kinds"
    )]
    pub opponent_kinds: u32,
    /// Which cars those are, as `race::opponents::Which::word` (only in the new file; as the
    /// original chooses them when missing).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub opponents: u32,
    /// The car choice has a row of categories (only in the new file; off when missing).
    #[serde(default, skip_serializing_if = "is_off")]
    pub cars_by_category: bool,
    /// The layout of a split screen of three or four players, by its place in the layouts the
    /// race cycles through (only in the new file; the first when missing).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub split_layout: u32,
    /// Whether the status in the Discord app is kept (only in the new file; on when missing).
    #[serde(default = "on", skip_serializing_if = "is_on")]
    pub discord_status: bool,
    /// The Discord application whose status is set, in place of the one built in (only in the
    /// new file; left out for the built-in one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discord_application_id: Option<String>,
    /// What the replay viewer's render dialog was last set to (only in the new file; the
    /// defaults when missing).
    #[serde(default, skip_serializing_if = "VideoChoices::is_default")]
    pub video: VideoChoices,
}

/// The render dialog's choices that are kept between runs, each only when it differs from the
/// dialog's default (`race::render_dialog`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoChoices {
    /// The video's size when it is not the screen's (`[width, height]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[u32; 2]>,
    /// The frames a second, when not 60.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    /// The encoder's quality (`low`, `medium`, `high`, `best`), when not `high`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    /// Which encoder writes the picture (`software`), when not the automatic choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoder: Option<String>,
    /// Whether the video has the sound, when it has not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<bool>,
}

impl VideoChoices {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

fn on() -> bool {
    true
}

fn is_on(value: &bool) -> bool {
    *value
}

fn is_off(value: &bool) -> bool {
    !*value
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

fn least_opponent_kinds() -> u32 {
    crate::race::opponents::LEAST_KINDS
}

fn is_least_opponent_kinds(value: &u32) -> bool {
    *value == crate::race::opponents::LEAST_KINDS
}

impl Default for Display {
    fn default() -> Self {
        Display {
            menu_mode: 0,
            race_mode: 0,
            mipmapping: 0,
            frame_limit: Default::default(),
            render_scale: crate::gfx::render_scale::DEFAULT,
            anisotropic_filtering: crate::gfx::sampling_levels::OFF,
            multisampling: crate::gfx::sampling_levels::OFF,
            sharp_scaling: false,
            driver_hidden: false,
            race_size: None,
            race_desktop: None,
            custom_width: None,
            custom_height: None,
            window_mode: None,
            hud_box: None,
            gpu: None,
            renderer: None,
            pointer: None,
            draw_threads: None,
            quit_pictures: true,
            smooth_frames: true,
            hires: None,
            hires_memory: None,
            auto_save_replays: false,
            auto_save_progress: false,
            car_names: true,
            opponent_kinds: least_opponent_kinds(),
            opponents: 0,
            cars_by_category: false,
            split_layout: 0,
            discord_status: true,
            discord_application_id: None,
            video: VideoChoices::default(),
        }
    }
}

/// The films' volume at its fullest (the sliders' range is 0 ..= 0x40).
pub(crate) const FILM_VOLUME_FULL: u32 = 0x40;

fn film_volume_full() -> u32 {
    FILM_VOLUME_FULL
}

/// The sound settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sound {
    pub menu_sound_mode: SoundMode,
    pub race_sound_mode: SoundMode,
    pub master_volume: u32,
    /// Kept in the old file; only the original's CD audio start read it (1: take the music
    /// volumes from the CD's own), and this game has no CD audio.
    pub unread_option_f0: u32,
    pub race_music_on: u32,
    /// Which tune comes next.
    pub tune_turn: u32,
    pub music_volume: u32,
    pub race_music_volume: u32,
    /// The sound page's "general volume" slider.
    pub general_volume: u32,
    /// The "menu music" slider.
    pub menu_music_volume: u32,
    /// The "race music" slider (read by the music "up" step).
    pub race_music_level: u32,
    /// The "menu effects" slider.
    pub menu_effects_volume: u32,
    /// The "race effects" slider.
    pub race_effects_volume: u32,
    /// The "menu voices" slider.
    pub menu_voices_volume: u32,
    /// The "co-driver's voice" slider.
    pub codriver_voice_volume: u32,
    /// The "car engine" slider.
    pub engine_volume: u32,
    /// The films' volume, 0 ..= `FILM_VOLUME_FULL` (only in the new file; an old file or a file
    /// without it gives full volume).
    #[serde(default = "film_volume_full")]
    pub film_volume: u32,
    /// Whether the sound goes on while the window is not in front (only in the new file; off
    /// when missing).
    #[serde(default)]
    pub sound_in_background: bool,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            menu_sound_mode: SoundMode::NONE,
            race_sound_mode: SoundMode::NONE,
            master_volume: 0,
            unread_option_f0: 0,
            race_music_on: 0,
            tune_turn: 0,
            music_volume: 0,
            race_music_volume: 0,
            general_volume: 0,
            menu_music_volume: 0,
            race_music_level: 0,
            menu_effects_volume: 0,
            race_effects_volume: 0,
            menu_voices_volume: 0,
            codriver_voice_volume: 0,
            engine_volume: 0,
            film_volume: FILM_VOLUME_FULL,
            sound_in_background: false,
        }
    }
}

/// The network settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Network {
    pub machine_name: Bytes<0x40>,
    /// The most players a hosted session takes.
    pub most_players: u32,
    pub host_address: Bytes<0x40>,
    pub port: u32,
    /// The saved connection's GUID.
    pub saved_connection: Bytes<0x10>,
    /// The password a hosted session is locked by (only in the new file; none when missing).
    pub password: Bytes<0x40>,
    /// The address of the last host joined, probed again when the address is left empty (only
    /// in the new file; none when missing).
    pub last_host: Bytes<0x40>,
}

/// The options pages' own settings and what the front end keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pages {
    /// The pages' work copies, the first switch up to the headlights.
    pub switches: Words<11>,
    /// The audio quality, three switches no longer used (3D sound, EAX and Aureal's A3D, which
    /// the files still hold, always off), Dolby and the channels.
    pub audio: Words<6>,
    /// The services counted.
    pub services: u32,
    /// Kept by the event races.
    pub event_kept: u32,
    /// The race settings' first word.
    pub race_settings: u32,
    /// The arcade levels won, a byte each.
    pub arcade_levels_won: Bytes<6>,
}

/// The car number lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cars {
    pub first_numbers: Words<40>,
    /// 20 entries.
    pub second_numbers: Words<20>,
}

/// The four players: their records and names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Players {
    pub records: [Bytes<0x28C>; 4],
    pub names: [Bytes<0x20>; 4],
    /// The controller each player chose, by what it is (only in the new file: the old one
    /// has the record's number alone).
    pub devices: [Option<crate::input::device_id::DeviceId>; 4],
    /// Each player's profile for every controller the player has used (only in the new
    /// file).
    pub profiles: [Vec<crate::input::profile::Profile>; 4],
}

/// The best times and records kept in the options file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Records {
    pub tyre_change_holder: Bytes<0x20>,
    pub tyre_change_time: u32,
    pub championship: Bytes<0x2A48>,
    /// The twelve events' tables, by event number.
    pub events: [Bytes<0x47C>; 12],
    /// The six rallies' best times.
    pub rallies: [Bytes<0xC30>; 6],
}

/// Words the old file keeps and no other code reads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub runs: u32,
    pub saved_games_a: u32,
    pub saved_games_b: u32,
    pub set_ups: u32,
    pub options: [u32; 4],
}

/// Everything the old file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub display: Display,
    pub sound: Sound,
    pub network: Network,
    pub pages: Pages,
    pub cars: Cars,
    pub players: Players,
    pub records: Records,
    pub kept: Kept,
    /// The mods the player has and which are on, in order (only in the new file).
    pub mods: crate::mods::settings::ModList,
}

impl Options {
    /// Options read from a file of when the game had 3D sound, EAX or Aureal's A3D become the
    /// same in plain stereo: the sound modes without the bits of those (an A3D mode on
    /// DirectSound), and the audio page's switches for them off (the A3D switch took Dolby's
    /// place: Dolby off with it).
    pub fn in_plain_stereo(&mut self) {
        use crate::audio::modes::plain_mode;
        self.sound.menu_sound_mode = plain_mode(self.sound.menu_sound_mode);
        self.sound.race_sound_mode = plain_mode(self.sound.race_sound_mode);
        if let [_, ds3d, eax, a3d, dolby, _] = self.pages.audio.0.as_mut_slice() {
            if *a3d != 0 {
                *dolby = 0;
            }
            (*ds3d, *eax, *a3d) = (0, 0, 0);
        }
    }

    /// Calls `f` with every value, in the old file's order.
    #[rustfmt::skip]
    pub fn visit(&mut self, f: &mut dyn FnMut(&mut dyn Field)) {
        f(&mut self.kept.runs);
        f(&mut self.display.menu_mode);
        f(&mut self.display.race_mode);
        f(&mut self.display.mipmapping);
        f(&mut self.sound.menu_sound_mode);
        f(&mut self.sound.race_sound_mode);
        f(&mut self.sound.master_volume);
        f(&mut self.sound.unread_option_f0);
        f(&mut self.sound.race_music_on);
        f(&mut self.sound.tune_turn);
        f(&mut self.sound.music_volume);
        f(&mut self.sound.race_music_volume);
        f(&mut self.network.machine_name);
        f(&mut self.network.most_players);
        f(&mut self.network.host_address);
        f(&mut self.network.port);
        f(&mut self.network.saved_connection);
        f(&mut self.kept.saved_games_a);
        f(&mut self.kept.saved_games_b);
        f(&mut self.kept.set_ups);
        f(&mut self.records.tyre_change_holder);
        f(&mut self.records.tyre_change_time);
        for item in self.kept.options.iter_mut().take(4) {
            f(item);
        }
        for item in self.players.records.iter_mut().take(4) {
            f(item);
        }
        f(&mut self.sound.general_volume);
        f(&mut self.sound.menu_music_volume);
        f(&mut self.sound.race_music_level);
        f(&mut self.sound.menu_effects_volume);
        f(&mut self.sound.race_effects_volume);
        f(&mut self.sound.menu_voices_volume);
        f(&mut self.sound.codriver_voice_volume);
        f(&mut self.sound.engine_volume);
        f(&mut self.pages.switches);
        f(&mut self.pages.audio);
        f(&mut self.pages.services);
        f(&mut self.pages.event_kept);
        f(&mut self.pages.race_settings);
        f(&mut self.pages.arcade_levels_won);
        f(&mut self.cars.first_numbers);
        f(&mut self.cars.second_numbers);
        f(&mut self.records.championship);
        // The events' tables are in the file in this order.
        for n in [5, 4, 3, 2, 1, 0, 6, 7, 8, 9, 10, 11] {
            f(&mut self.records.events[n]);
        }
        for item in self.records.rallies.iter_mut().take(6) {
            f(item);
        }
        for item in self.players.names.iter_mut().take(4) {
            f(item);
        }
    }

    /// The pieces' bytes, one `Vec` for each, in the old file's order.
    pub fn to_pieces(&self) -> Vec<Vec<u8>> {
        let mut pieces = Vec::with_capacity(PIECE_COUNT);
        self.clone().visit(&mut |field| {
            let mut bytes = Vec::with_capacity(field.byte_len());
            field.put(&mut bytes);
            pieces.push(bytes);
        });
        pieces
    }

    /// The lengths of the pieces, in the old file's order.
    pub fn piece_lengths() -> Vec<usize> {
        let mut lengths = Vec::with_capacity(PIECE_COUNT);
        Self::default().visit(&mut |field| lengths.push(field.byte_len()));
        lengths
    }

    /// Takes the pieces (as `to_pieces` gives them) into the options; the number and lengths
    /// must be right.
    pub fn take_pieces(&mut self, pieces: &[&[u8]]) -> bool {
        let mut at = 0;
        let mut right = true;
        self.visit(&mut |field| match pieces.get(at) {
            Some(bytes) if bytes.len() == field.byte_len() => {
                field.take(bytes);
                at += 1;
            }
            _ => right = false,
        });
        right && at == pieces.len()
    }
}
