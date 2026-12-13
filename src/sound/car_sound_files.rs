//! `sound::car_sound_files`: the engine sounds a car a mod added gave itself.
//!
//! Each player's car has a record of its own for its engine's revs and throttle sounds (the sound
//! of its kind, offset by the player), which names the file the sound is read from. A car whose
//! file (`[sounds]`) names its own has its player's two records name that file instead of its
//! model's; the others have their records' own names back. Done before a race's sounds are loaded.

use crate::audio::sample_records::SampleRecords;
use crate::errors::BadInput;
use crate::sound::store::SoundObject;
use rc2k_core::race::car_media::Slot;
use rc2k_core::sound::engine::player_sound;

/// The players' sound objects there are.
const OBJECTS: u32 = 8;

/// The two records of a player's engine (`sound_offset`) for a kind: revs and throttle.
fn records(
    sound: &crate::sound::owner::Sound,
    kind: u32,
    offset: u32,
) -> Result<[(usize, Slot); 2], BadInput> {
    let record = sound.race.kinds.get().record(kind)?;
    Ok([
        (player_sound(offset, record.revs.sound) as usize, Slot::Revs),
        (
            player_sound(offset, record.throttle.sound) as usize,
            Slot::Throttle,
        ),
    ])
}

/// Every player's engine records name the file their car's file gave them, or their own.
pub fn apply(
    sound: &crate::sound::owner::Sound,
    records_of: &SampleRecords,
) -> Result<(), BadInput> {
    for n in 0..OBJECTS {
        let object = SoundObject::of(sound, n)?;
        let (offset, kind, car) = {
            let o = object.borrow();
            (o.sound_offset, o.kind, o.car)
        };
        // A computer's car has the shared engine sounds.
        if (offset as i32) < 0 {
            continue;
        }
        for (record, slot) in records(sound, kind, offset)? {
            if record >= rc2k_core::audio::voices::SAMPLES as usize {
                return Err(BadInput("a car's engine sound past the sample records"));
            }
            records_of.reset_data_key(record);
            if let Some(path) = crate::race::active_cars::media_path(car, slot) {
                records_of.set_data_key(record, crate::audio::mod_names::key_of(&path)?);
            }
        }
    }
    Ok(())
}
