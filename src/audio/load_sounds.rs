//! Command 3: loads a list of sounds. For each sound whose record has a file and a copy count
//! above 0, that many voices are made (while fewer than `VOICES` are in use): found shared voice or
//! sample read, new voice, `fill_voice`, sample mode, prepare, keep, make and fill buffer; the
//! voice is marked loaded. Quitting ends it after any entry. Refuses, before anything is
//! done: a list without its -1 within 0x1000 entries, and a sound of 0x1CD or more.

use crate::audio::own::AudioThread;
use crate::audio::sample_records::FirstVoiceFacts;
use crate::audio::voices::*;
use crate::errors::{BadInput, Refused};
use crate::sound::sets_store::{MenuSounds, SoundSets};
use crate::system::owner::System;
use rc2k_core::audio::commands::SoundList;
use rc2k_core::audio::load::Read;
use std::sync::atomic::Ordering::Relaxed;

struct GameLoader<'a> {
    audio: &'a AudioThread,
    system: &'a System,
}

impl rc2k_core::audio::load::Loader for GameLoader<'_> {
    type Error = Refused;
    fn record(&mut self, sound: u32) -> SampleRecord {
        self.audio
            .sample_records
            .record(sound)
            .expect("a sound inside the records")
    }
    fn set_first_voice(&mut self, sound: u32, voice: u32) {
        self.audio
            .sample_records
            .set_first_voice(sound as usize, voice);
    }
    fn full(&mut self) -> bool {
        self.audio.state.facts.voice_count.load(Relaxed) == VOICES
    }
    fn shared(&mut self, at: rc2k_core::audio::load::At) -> Result<u32, Refused> {
        let audio = self.audio;
        let count = audio.state.facts.voice_count.load(Relaxed);
        Ok({
            crate::audio::samples::find_shared_voice(
                audio,
                &audio
                    .sample_records
                    .record(at.sound)
                    .expect("a sound inside the records"),
                count.min(VOICES),
            )
        })
    }
    fn read(&mut self, at: rc2k_core::audio::load::At) -> Result<Read, Refused> {
        use crate::audio::samples::SampleRead;
        use crate::audio::{read_sample_of, samples};
        read_sample_of::read_sample_of(
            &self
                .audio
                .sample_records
                .record(at.sound)
                .expect("a sound inside the records"),
            &mut |p| {
                let name = crate::audio::sample_records::name_in(&self.audio.sample_names, p)?;
                let problem = match samples::read_sample_into_work(&self.audio.state, &name) {
                    Ok(SampleRead::Found) => {
                        if p >= crate::audio::mod_names::MOD_KEY_BASE {
                            crate::program_log::log(&format!(
                                "audio: sound {} read from the mod's file {}",
                                at.sound,
                                rc2k_core::files::paths::shown_file_name(&name)
                            ));
                        }
                        return Ok(Read::Done);
                    }
                    // A file that is not a sound the game can use stays silent, with one notice.
                    Err(Refused::BadInput(why)) => why.0,
                    Ok(SampleRead::FileUnreadable) => {
                        let shown = rc2k_core::files::paths::shown_file_name(&name);
                        let there = crate::files::resolve_path::resolve(&name)
                            .and_then(|path| crate::files::file_exists::file_exists(&path))
                            .unwrap_or(false);
                        if !there {
                            // The stock game's lists name sounds it does not ship: silent, said
                            // in the log only.
                            crate::program_log::log(&format!(
                                "audio: the sound {shown} is not there"
                            ));
                            return Ok(Read::Failed);
                        }
                        "the file holds no sample the mixer can play"
                    }
                    Ok(SampleRead::NotASample) => "the file holds no sample the mixer can play",
                    Err(other) => return Err(other),
                };
                let shown = rc2k_core::files::paths::shown_file_name(&name);
                crate::program_log::log(&format!(
                    "audio: the sound {shown} cannot be used: {problem}"
                ));
                crate::notices::notice_own_once(
                    &shown,
                    rc2k_core::strings::own::id::BAD_SOUND,
                    &shown,
                );
                Ok(Read::Failed)
            },
        )
    }
    fn new_voice(&mut self, _: rc2k_core::audio::load::At, _: u32) -> Result<u32, Refused> {
        crate::audio::new_voice::new_voice(&self.audio.state)
    }
    fn make_ready(
        &mut self,
        at: rc2k_core::audio::load::At,
        voice_at: u32,
        shared: u32,
    ) -> Result<(), Refused> {
        use crate::audio::*;
        let state = &self.audio.state;
        fill_voice::fill_new_voice(self.audio, voice_at, self.record(at.sound), shared)?;
        let mode = sample_mode::sample_mode_of(
            &self.audio.sample_records,
            self.audio.state.facts.sound_mode.get(),
            voice_of(state, voice_at).sound,
        )?;
        update_voice(state, voice_at, |v| samples::prepare_sample(state, v, mode))?;
        update_voice(state, voice_at, |v| keep_sample::keep_sample(state, v))?;
        make_buffer::make_buffer(state, voice_at)?;
        let ready = voice_of(state, voice_at);
        fill_buffer::fill_buffer(state, &ready)?;
        // The game's thread reads the first voice's facts: they stand once it is ready.
        let record = self.record(at.sound);
        if record.first_voice == voice_at {
            self.audio.sample_records.set_first_voice_facts(
                at.sound as usize,
                Some(FirstVoiceFacts {
                    own_frequency: ready.own_frequency,
                    format: ready.format,
                    frames: ready.frames,
                }),
            );
        }
        Ok(())
    }
    fn mark_loaded(&mut self, voice: u32) {
        update_voice(&self.audio.state, voice, |v| v.loaded = true);
    }
    fn quitting(&mut self) -> bool {
        self.system.session.flags.quitting.is_set()
    }
}

/// A list of sounds, read by position up to its -1: a race list may run on through the next fields
/// of the sets (`SoundSets::list_entry`); a read past the sets is refused.
fn list_entries<'a>(
    sets: &'a SoundSets,
    menu_sounds: &'a MenuSounds,
    list: SoundList,
) -> Result<Box<dyn Fn(usize) -> Option<u32> + 'a>, BadInput> {
    match list {
        SoundList::Menu => Ok(Box::new(|n| menu_sounds.sound(n))),
        SoundList::One(sound) => Ok(Box::new(move |n| match n {
            0 => Some(sound),
            _ => Some(rc2k_core::audio::load::END),
        })),
        SoundList::Range { first, count } => Ok(Box::new(move |n| match n as u32 {
            n if n < count => Some(first + n),
            _ => Some(rc2k_core::audio::load::END),
        })),
        SoundList::Race { field, entry } => {
            sets.list_entry(field, entry, 0)?;
            Ok(Box::new(move |n| {
                sets.list_entry(field, entry, n).ok().flatten()
            }))
        }
    }
}

pub(super) fn load_sounds(
    audio: &AudioThread,
    system: &System,
    sets: &SoundSets,
    menu_sounds: &MenuSounds,
    list: Option<SoundList>,
) -> Result<(), Refused> {
    let Some(list) = list else {
        return Ok(());
    };
    let entry = list_entries(sets, menu_sounds, list)?;
    let refusal = std::cell::Cell::new(None);
    let entries = rc2k_core::audio::load::entries(|n| {
        entry(n).unwrap_or_else(|| {
            refusal.set(Some(BadInput(
                "a list of sounds without its end in its field",
            )));
            rc2k_core::audio::load::END
        })
    })?;
    if let Some(e) = refusal.get() {
        return Err(e.into());
    }
    let mut l = GameLoader { audio, system };
    let loaded = rc2k_core::audio::load::load(&mut l, &entries);
    crate::remote::sound_loaded(audio.state.facts.voice_count.load(Relaxed), VOICES, &list);
    loaded
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every list a command can name ends in -1 inside its store, and holds only sounds.
    #[test]
    fn lists_end_inside_their_store() {
        let mut lists = vec![SoundList::Menu];
        for n in 0..72 {
            lists.push(SoundSets::kind_list_of(n).unwrap());
        }
        for set in crate::sound::sets_store::NamedSet::ALL {
            lists.push(set.list());
        }
        let sound = crate::test_support::own::sound();
        for list in lists {
            let entry =
                list_entries(&sound.threads.sets, &sound.threads.menu_sounds, list).unwrap();
            let entries = rc2k_core::audio::load::entries(|n| {
                entry(n).expect("a list runs out of its field")
            });
            assert!(entries.is_ok(), "{list:?}");
        }
        assert!(
            list_entries(
                &sound.threads.sets,
                &sound.threads.menu_sounds,
                SoundList::Race {
                    field: rc2k_core::audio::commands::RaceField::Tail,
                    entry: 1
                }
            )
            .is_err()
        );
    }
}
