//! The sample records: sound number -> its record, as the audio thread and the game's thread read
//! them. `SAMPLE_CONSTANTS` holds the twelve fields that never change and `SampleRecords` the two
//! that do, `data_key` and `first_voice`; the names and volume levels the records point at are
//! handles (a name's key into `names_store`). The table the constants are built
//! from is `audio::sample_table`.
//!
//! `data_key` is written by the game's thread when a race is set up (`sound::load_race_sounds`),
//! before the Load command, and read by the audio thread when it loads (the command queue's lock
//! orders them); `first_voice` and the facts of that voice (`FirstVoiceFacts`) are written by the
//! audio thread (`audio::load_sounds`, `free_voices`) and read by both; the rest is read by both,
//! written by none.

use crate::audio::sample_table::first_records;
use crate::memory::shared_record::SharedRecord;
use rc2k_core::audio::voices::{SAMPLES, SampleRecord, VolumeLevel};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const SAMPLE_COUNT: usize = SAMPLES as usize;

/// The sample records: sound number -> its record. Of a record's 14 fields only
/// two change after the start, and these are all that is shared here: `data_key` (the game's thread
/// sets the race voices' file names, then sends the load command, which the locked queue orders
/// before the audio thread's read) and `first_voice` (the audio thread's loads and `free_voices`
/// set it, `sample_settings` of the game's thread reads it). The other twelve are constants
/// (`SAMPLE_CONSTANTS`, read by both threads), so `record` gives a whole `SampleRecord` made of
/// both.
pub struct SampleRecords {
    data_keys: [AtomicU32; SAMPLE_COUNT],
    first_voices: [AtomicU32; SAMPLE_COUNT],
    first_voice_facts: [SharedRecord<Option<FirstVoiceFacts>>; SAMPLE_COUNT],
}

/// The sample records' fields that never change (`data_key` and `first_voice` are 0 here: they are
/// `SampleRecords`'), by sound number.
pub static SAMPLE_CONSTANTS: [SampleRecord; SAMPLE_COUNT] = constants();

/// The records as the image holds them, without the two fields that change.
const fn constants() -> [SampleRecord; SAMPLE_COUNT] {
    let mut out = first_records();
    let mut n = 0;
    while n < SAMPLE_COUNT {
        out[n].data_key = 0;
        n += 1;
    }
    out
}

/// The name of `key` in `names`, read to its NUL inside the list that holds it: the last name of
/// every list ends in a NUL, so a name never runs on into the next list.
pub fn name_in(
    names: &crate::audio::names_store::SampleNames,
    key: u32,
) -> Result<Vec<u8>, crate::errors::BadInput> {
    use crate::audio::names_store::NameList;
    if let Some(path) = crate::audio::mod_names::path_of(key) {
        return Ok(path);
    }
    let key = key as usize;
    let Some((list, start)) = NameList::ALL.into_iter().find_map(|list| {
        let start = list.first_key() as usize;
        (start..start + list.len())
            .contains(&key)
            .then_some((list, start))
    }) else {
        return Err(crate::errors::BadInput(
            "a sample record's name key off the names",
        ));
    };
    let len = list.len();
    let text: Vec<u8> = (key - start..len)
        .map(|at| names.byte(list, at))
        .take_while(|&b| b != 0)
        .collect();
    if key - start + text.len() == len {
        return Err(crate::errors::BadInput(
            "a sample name with no end in its field",
        ));
    }
    Ok(text)
}

/// The volume factor of the unit level: no scaling.
const UNIT_VOLUME_FACTOR: u32 = 0x40;

/// The level a record's `volume_factor` names, now.
pub(super) fn volume_level(audio: &crate::audio::own::AudioThread, level: VolumeLevel) -> u32 {
    let levels = &audio.levels;
    match level {
        VolumeLevel::Unit => UNIT_VOLUME_FACTOR,
        VolumeLevel::RaceEffects => levels.race_effects_volume.load(Relaxed),
        VolumeLevel::CodriverVoice => levels.codriver_voice_volume.load(Relaxed),
        VolumeLevel::Engine => levels.engine_volume.load(Relaxed),
    }
}

/// What the game's thread reads of a loaded sample's first voice (its own rate, its format word and
/// its frames: the sound's duration and rate). Published whole, once the voice is ready.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FirstVoiceFacts {
    pub own_frequency: u32,
    pub format: u32,
    pub frames: u32,
}

impl SampleRecords {
    pub const fn new() -> Self {
        let first = first_records();
        let mut data_keys = [const { AtomicU32::new(0) }; SAMPLE_COUNT];
        let mut n = 0;
        while n < SAMPLE_COUNT {
            data_keys[n] = AtomicU32::new(first[n].data_key);
            n += 1;
        }
        SampleRecords {
            data_keys,
            first_voices: [const { AtomicU32::new(0) }; SAMPLE_COUNT],
            first_voice_facts: [const { SharedRecord::new(None) }; SAMPLE_COUNT],
        }
    }

    /// Sound `number`'s record as it is now, or `None` past the records.
    pub fn record(&self, number: u32) -> Option<SampleRecord> {
        let n = number as usize;
        let mut record = *SAMPLE_CONSTANTS.get(n)?;
        record.data_key = self.data_keys[n].load(Relaxed);
        record.first_voice = self.first_voices[n].load(Relaxed);
        Some(record)
    }

    /// Sound `number`'s file name key set (a race's voices, by the game's thread).
    pub fn set_data_key(&self, number: usize, key: u32) {
        self.data_keys[number].store(key, Relaxed);
    }

    /// Sound `number`'s file name key put back to the one the game starts with (a car's own sound
    /// given up, `sound::car_sound_files`).
    pub fn reset_data_key(&self, number: usize) {
        static START: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
        let start = START.get_or_init(|| first_records().iter().map(|r| r.data_key).collect());
        self.data_keys[number].store(start[number], Relaxed);
    }

    /// Sound `number`'s first voice's facts, all taken together; none until `load_sounds` has the
    /// voice ready (or after the voices are freed).
    pub fn first_voice_facts(&self, number: usize) -> Option<FirstVoiceFacts> {
        self.first_voice_facts[number].get()
    }

    /// Sound `number`'s first voice's facts published (by the audio thread, once the voice is
    /// ready) or taken back (none).
    pub fn set_first_voice_facts(&self, number: usize, facts: Option<FirstVoiceFacts>) {
        self.first_voice_facts[number].set(facts);
    }

    /// Sound `number`'s first voice set (by the audio thread's loads and `free_voices`).
    pub fn set_first_voice(&self, number: usize, voice: u32) {
        self.first_voices[number].store(voice, Relaxed);
    }
}
