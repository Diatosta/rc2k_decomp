//! The race panel: the HUD values, the start lights and the sound spots shared with the audio side.

use crate::errors::{BadInput, Refused};
use crate::race::owner::Race;
use crate::race::owner_frame::Frame;
use crate::race::owner_shared::RaceShared;
use crate::race::panel_store::{Marks, Panel};
use crate::race::tables_store::Listed;
use rc2k_core::words::optional_from_word;
use smallvec::SmallVec;

/// The panel's seven-byte label " CAR nn" for the neighbouring car: `car_number`'s two digits (tens
/// and units, each + '0' as a byte), or seven spaces when `neighbour` is -1 (no car there). The
/// label's eighth byte is kept.
pub fn car_label(label_at: &mut [u32; 2], car_number: u32, neighbour: Option<u32>) {
    let label = rc2k_core::race::start::car_label(car_number, neighbour.is_none());
    let kept = label_at[1].to_le_bytes()[3];
    label_at[0] = u32::from_le_bytes([label[0], label[1], label[2], label[3]]);
    label_at[1] = u32::from_le_bytes([label[4], label[5], label[6], kept]);
}

/// Sets the first `count` of the car's `colours` to 0xC (not reached); then for each of the car
/// block's split times passed (none when the number passed is 0 or negative) the colour is 8 when
/// the time is not above the one before (0x63 before the first; the sign of the difference), else
/// 4 (rather than 8). Refused (before anything): a count past the buffer's 0x40 dwords, and more
/// splits passed than the block's 16 times.
pub fn split_colours(
    cars: crate::race::frame_view::FrameCarsRef<'_>,
    car: usize,
    colours: &mut [u32; 64],
    count: u32,
) -> Result<(), Refused> {
    use rc2k_core::race::frame::{SPLIT_UNREACHED, check_split_colours, split_colours};
    let block = cars.car(car)?;
    let n = block.splits_passed;
    check_split_colours(count, n)?;
    if n as i32 > 0 && n as usize > block.split_times.len() {
        return Err(BadInput("more splits than a block's times").into());
    }
    for cell in &mut colours[..count as usize] {
        *cell = SPLIT_UNREACHED;
    }
    if n as i32 <= 0 {
        return Ok(());
    }
    let splits: SmallVec<[u32; 64]> = block.split_times[..n as usize].iter().copied().collect();
    let wanted = split_colours(&splits);
    for (cell, &c) in colours.iter_mut().zip(wanted.iter()) {
        *cell = c;
    }
    Ok(())
}

/// Unless `run_kind` is set, sets `race().frame.panel.view_a.place` and
/// `view_b.place` to -1; with more than one player also `view_a.back` and `view_a.front` to -1, and
/// `view_a.place` / `view_b.place` to the two view blocks' `two_car_place`.
pub fn panel_players(race: &Race) -> Result<(), BadInput> {
    let shared = &race.shared;
    let frame = &race.frame;
    use rc2k_core::race::frame::{PanelPlayers, panel_players};
    {
        let step = panel_players(shared.vars().run_kind, || shared.view().players);
        if step == PanelPlayers::Kept {
            return Ok(());
        }
        frame.panel.borrow_mut().view_a.place = None;
        frame.panel.borrow_mut().view_b.place = None;
        if step == PanelPlayers::One {
            return Ok(());
        }
        frame.panel.borrow_mut().view_a.back = None;
        frame.panel.borrow_mut().view_a.front = None;
        // Each view block's `two_car_place`, as far as the race works it out (`shown_place`).
        let field = |n: usize| -> Result<u32, BadInput> {
            let kept = shared
                .view_car(n)
                .ok_or(BadInput("a view without its car block"))?
                .two_car_place;
            let number = shared.view().view_number(n)?;
            Ok(shown_place(race, number, kept))
        };
        frame.panel.borrow_mut().view_a.place = optional_from_word(field(0)?);
        frame.panel.borrow_mut().view_b.place = optional_from_word(field(1)?);
    }
    Ok(())
}

/// Sets `lamps_wanted` = `lamp_count`, with bit 0 set when a race car has `driver_kind` and
/// `lights_on` both set. Refused (before anything): more than eight cars (past `car_blocks`).
pub fn lamps_wanted(
    frame_cars: crate::race::frame_view::FrameCarsRef<'_>,
    work: &crate::race::work_store::RaceWork,
    race_view: crate::race::view_store::DrawnViewRef<'_>,
    lamps: &crate::race::lamp_work::LampWork,
) -> Result<(), Refused> {
    use rc2k_core::race::frame::{car_lit, lamps_wanted};
    let cars: u32 = race_view.race_cars();
    if cars > 8 {
        return Err(BadInput("more than eight race cars").into());
    }
    let mut any_lit = false;
    for n in 0..cars {
        let this_car = frame_cars.car(work.block_number(n as usize)?)?;
        any_lit |= car_lit(this_car.driver_kind, || this_car.lights_on);
    }
    let count = lamps.borrow().lamp_count;
    lamps.borrow_mut().lamps_wanted = lamps_wanted(count, any_lit);
    Ok(())
}

/// The number of the view block the drawn view `n` names (`view_blocks[]`; the view's own
/// `ViewScratch::drawn_view` is read); refused: an index past the four
/// and a view without its block.
pub(super) fn drawn_view(
    race_view: crate::race::view_store::DrawnViewRef<'_>,
    n: u32,
) -> Result<usize, Refused> {
    if n > 3 {
        return Err(BadInput("a view past the four").into());
    }
    Ok(race_view.view_number(n as usize)?)
}

/// Stores the drawn view's block `eased_target` = the view's sun on the screen (`sun_on_screen`).
/// The block and the value are worked out at the scene's end and stored by the game's thread in the
/// views' order (`ViewOutput::store_view_value`).
pub fn view_value(
    race_view: crate::race::view_store::DrawnViewRef<'_>,
    sun: &crate::scene::polygon_work_store::ViewSun,
    view: u32,
) -> Result<(usize, u32), Refused> {
    Ok((
        drawn_view(race_view, view)?,
        u32::from(sun.borrow().on_screen),
    ))
}

/// The value into the view's block `eased_target` (`view_value`).
pub fn store_view_value(race: &Race, block: usize, value: u32) -> Result<(), Refused> {
    race.car_blocks_mut().cars[block].eased_target = value;
    Ok(())
}

/// The view's value (`ViewSun::view_out`, `FrameWork.view_out`) = the drawn view's block
/// `eased_value`.
pub fn fetch_view_value(
    cars: crate::race::frame_view::FrameCarsRef<'_>,
    race_view: crate::race::view_store::DrawnViewRef<'_>,
    sun: &crate::scene::polygon_work_store::ViewSun,
    view: u32,
) -> Result<(), Refused> {
    let b = drawn_view(race_view, view)?;
    let value = cars.car(b)?.eased_value;
    sun.borrow_mut().view_out = value;
    Ok(())
}

/// Sets the shared count = the frame's sound spots' count and copies that many
/// 0x14-byte spots (read by the sound side, `sound::match_spot_voices`). Refused (before anything):
/// more than 36 (past both tables).
pub fn share_sound_spots(race: &Race, sound: &crate::sound::owner::Sound) -> Result<(), Refused> {
    let frame = &race.frame;
    let spots = frame.sound_spots();
    let n: u32 = spots.count();
    let bytes = rc2k_core::race::view::shared_spot_bytes(n)?;
    let mut stage = sound.race.stage.get().borrow_mut();
    stage.shared_count = n;
    for (spot, d) in stage
        .shared_spots
        .iter_mut()
        .zip(spots.spots())
        .take(bytes as usize / 0x14)
    {
        spot.id = d.point;
        spot.place = d.place.map(f32::from_bits);
        spot.kind = d.sound;
    }
    Ok(())
}

/// Clears the point records, on its variables: the 0x1000 point records of 0x20 bytes at
/// `point_records`: each first dword -1; `part` is the drawing part clearing them
/// (`scene::point_records::first_records_everywhere`).
pub fn clear_point_records(
    scratch: &crate::scene::scratch_store::DrawingScratch,
    part: &crate::scene::scratch_store::PartScratch,
) -> Result<(), BadInput> {
    for record in crate::scene::point_records::first_records_everywhere(scratch, part, 0x1000)? {
        record[0].set(u32::MAX);
    }
    Ok(())
}

/// For each of the 0x100 objects (the record in each `texture_infos` entry, its first dword the
/// kind, then a flags byte): out0 = bit 0 of the record's flags byte, out1 = 1, out2 = the kinds'
/// byte (`place_slot`) of the record's kind, out3 = 0xFF, or with faces (`face_counts`, first
/// `first_face` in `faces`) the kinds' byte of the first face's first point's low word. Outputs:
/// the view's four face tables (`race::view_course`; `face_table_a` ...)
pub fn object_bytes(
    reads: crate::scene::workers::DrawReads<'_>,
    mine: &crate::race::view_course::ViewCourse,
) -> Result<(), BadInput> {
    let kind = |n: u32| -> Result<u32, BadInput> {
        reads
            .place_slots
            .place_slot(n as usize)
            .ok_or(BadInput("an object kind past the kinds' table"))
    };
    for n in 0..0x100usize {
        let record: [u32; 8] = reads.polygon_tables.read(|tables| {
            tables.texture_infos[n].words[8..]
                .try_into()
                .expect("eight words")
        });
        let flags = record[3].to_le_bytes()[2];
        let record_kind = kind(record[0])?;
        let face_kind = if reads.object_slots.face_count(n) != 0 {
            let first = reads.object_slots.first_face(n) as usize;
            let face = reads
                .faces
                .read(|table| table.faces.get(first).copied())
                .ok_or(BadInput("an object's first face past the faces"))?;
            // The face is a place of `scene::object_faces_store`.
            let word = reads.stage.object_faces.array::<2>(face.wrapping_add(4))?;
            let word = u16::from_le_bytes(word);
            Some(kind(word as u32)?)
        } else {
            None
        };
        let bytes = rc2k_core::race::frame::object_bytes(flags, record_kind, face_kind);
        let mut mine = mine.borrow_mut();
        for (own, b) in mine.face_tables.iter_mut().zip(bytes) {
            own[n] = b;
        }
    }
    Ok(())
}

/// The four face table bytes of texture `n` of the extended course format (the first 0x100 are
/// `object_bytes`'s): as an object without faces has them.
pub(super) fn texture_bytes(
    reads: crate::scene::workers::DrawReads<'_>,
    n: u32,
) -> Result<[u8; 4], BadInput> {
    let record: [u32; 8] = reads
        .polygon_tables
        .read(|tables| {
            tables
                .texture_info(n as usize)
                .map(|info| info.words[8..].try_into().expect("eight words"))
        })
        .ok_or(BadInput("a texture past the stage's texture records"))?;
    let kind = reads
        .place_slots
        .place_slot(record[0] as usize)
        .ok_or(BadInput("an object kind past the kinds' table"))?;
    Ok(rc2k_core::race::frame::object_bytes(
        record[3].to_le_bytes()[2],
        kind,
        None,
    ))
}

/// One view's half of `panel_values_plain`: the car block at `car`'s values into the panel fields
/// (the rounded engine speed, the engine sound speed, the gear, the distance, the stage time x
/// 10, the split gaps, and for the first view also its front and back gaps and the two last
/// ones).
pub(super) fn panel_half(race: &Race, car: usize, first: bool) -> Result<(), BadInput> {
    use rc2k_core::race::panel::shown_whole;
    let view = if first { 0 } else { 1 };
    // Each write is its own short borrow: the network helpers below borrow the panel too.
    let put = |k: usize, value: u32| put_shown(&mut race.frame.panel.borrow_mut(), first, k, value);
    // The shown engine speed is the drawing's own (`race::car_parts`), in the block.
    let whole = shown_whole(race.car_parts().cars[car].shown_engine_speed);
    let car = race.frame.cars.car(car)?;
    put(0, whole as u32);
    put(1, car.engine_sound_speed_int);
    put(2, car.gear as u32);
    let from: u32 = race.physics.split_tables().checkpoints[0];
    let (unit, miles) = (
        race.course.numbers.k65536.get(),
        race.course.numbers.metres_in_mile.get(),
    );
    let shown = distance_bits(race, car.checkpoint, from, unit, miles);
    race.frame.panel.borrow_mut().distance[view] = shown;
    if first {
        network_car_distances(race, unit, miles, from)?;
        network_disc_cars(race);
    }
    put(4, car.stage_time.wrapping_mul(10));
    put(3, car.split_gaps[0]);
    // The negated gap: `-(split_gaps[1])`.
    put(6, car.split_gaps[1].wrapping_neg());
    put(5, car.split_gaps[2]);
    if first {
        let mut panel = race.frame.panel.borrow_mut();
        panel.view_a.front = optional_from_word(car.split_gaps[3]);
        panel.view_a.back = optional_from_word(car.split_gaps[4]);
        panel.split_6 = car.split_gaps[6];
    }
    Ok(())
}

/// Sets the `k`th of a view's seven shown values (the two views' records have the same fields in
/// two types): whole, speed, gear, place, time, split 2, negated gap.
fn put_shown(panel: &mut Panel, first: bool, k: usize, value: u32) {
    macro_rules! put_field {
        ($v:expr) => {
            match k {
                0 => $v.whole = value,
                1 => $v.speed = value,
                2 => $v.gear = value,
                3 => $v.place = optional_from_word(value),
                4 => $v.time = value,
                5 => $v.split2 = value,
                6 => $v.negated = value,
                _ => unreachable!("a shown value past the seven"),
            }
        };
    }
    if first {
        put_field!(panel.view_a);
    } else {
        put_field!(panel.view_b);
    }
}

/// A network race's cars' distances shown, for the stage bar's markers of the other cars (the
/// same figure as the first view's distance).
fn network_car_distances(race: &Race, unit: f32, miles: f32, from: u32) -> Result<(), BadInput> {
    let count = race.frame.panel.borrow().network_cars.min(8) as usize;
    let own = race.shared.view().view_number(0)? as u32;
    race.frame.panel.borrow_mut().network_own = own;
    car_distances(race, count, unit, miles, from)
}

/// A network race's other cars that are on the course, as the map disc shows them: where each lies
/// on the map from the first view's car, in map pixels. A car that is out of the race (a player
/// who left) or whose place on the map cannot be worked out is left out.
fn network_disc_cars(race: &Race) {
    let (count, own, mut offsets) = {
        let panel = race.frame.panel.borrow();
        (
            panel.network_cars.min(8) as usize,
            panel.network_own as usize,
            panel.disc_offsets,
        )
    };
    let mut shown = 0u32;
    if count > 1 && race.shared.vars().checkpoint_count >= 2 {
        let at = |n: usize| {
            let car = race.shared.race_car(n).ok()?;
            crate::race::map_scroll::map_position(race, &car).ok()
        };
        if let Some(from) = at(own) {
            for n in (0..count).filter(|&n| n != own) {
                let in_race = race
                    .shared
                    .race_car(n)
                    .is_ok_and(|car| car.driver_kind.is_car());
                let Some(place) = at(n).filter(|_| in_race) else {
                    continue;
                };
                for k in 0..2 {
                    let away = place[k].wrapping_sub(from[k]) as i32;
                    offsets[n][k] = away as f32 / 65536.0;
                }
                shown |= 1 << n;
            }
        }
    }
    let mut panel = race.frame.panel.borrow_mut();
    panel.disc_offsets = offsets;
    panel.disc_cars = shown;
}

/// The place car `car` shows from its kept `two_car_place` (`places::shown_place`).
fn shown_place(race: &Race, car: usize, kept: u32) -> u32 {
    rc2k_core::drive::places::shown_place(
        race.shared.vars().run_kind,
        race.shared.view().players,
        car,
        kept,
    )
}

/// The players a split screen of three or four shows on every part's stage bar.
fn panel_split_players(race: &Race, players: usize) {
    let shown = if players > 2 { players.min(4) } else { 0 };
    race.frame.panel.borrow_mut().split_players = shown as u32;
}

/// A split screen's other players as the map discs show them: for each view, the players' cars
/// other than the view's own with where each lies on the map from the view's car, in map pixels.
/// Computer cars are not shown. With one player the discs keep what `network_disc_cars` made (the
/// first) or show nothing (the others).
fn split_disc_cars(race: &Race) -> Result<(), BadInput> {
    let view = race.shared.view();
    let players = (view.split_parts() as usize).min(4);
    if players < 2 {
        race.frame.panel.borrow_mut().disc_cars_more = [0; 3];
        return Ok(());
    }
    let at = |car: usize| {
        let car = race.shared.race_car(car).ok()?;
        crate::race::map_scroll::map_position(race, &car).ok()
    };
    let enough = race.shared.vars().checkpoint_count >= 2;
    let cars = (0..players)
        .map(|p| view.view_number(p))
        .collect::<Result<SmallVec<[_; 4]>, _>>()?;
    // The first view's disc and the three others', worked on as copies and put back at the end.
    let (mut discs, mut all_offsets) = {
        let panel = race.frame.panel.borrow();
        let [second, third, fourth] = panel.disc_cars_more;
        let [more_a, more_b, more_c] = panel.disc_offsets_more;
        (
            [panel.disc_cars, second, third, fourth],
            [panel.disc_offsets, more_a, more_b, more_c],
        )
    };
    for slot in 0..4 {
        let offsets = &mut all_offsets[slot];
        let places = offsets.len();
        let mut shown = 0u32;
        if let Some(own) = cars.get(slot)
            && let Some(from) = enough.then(|| at(*own)).flatten()
        {
            for &n in cars.iter().filter(|&n| n != own && *n < places) {
                let Some(place) = at(n) else { continue };
                for k in 0..2 {
                    let away = place[k].wrapping_sub(from[k]) as i32;
                    offsets[n][k] = away as f32 / 65536.0;
                }
                shown |= 1 << n;
            }
        }
        discs[slot] = shown;
    }
    let mut panel = race.frame.panel.borrow_mut();
    let [first, second, third, fourth] = discs;
    panel.disc_cars = first;
    panel.disc_cars_more = [second, third, fourth];
    let [first, second, third, fourth] = all_offsets;
    panel.disc_offsets = first;
    panel.disc_offsets_more = [second, third, fourth];
    Ok(())
}

/// The first `count` cars' distances shown into `car_distances`.
fn car_distances(
    race: &Race,
    count: usize,
    unit: f32,
    miles: f32,
    from: u32,
) -> Result<(), BadInput> {
    for n in 0..count.min(8) {
        // Part `n` shows the car `view_number(n)`: the same car but in a group of players.
        let car = race.frame.cars.car(race.shared.view().view_number(n)?)?;
        race.frame.panel.borrow_mut().car_distances[n] =
            distance_bits(race, car.checkpoint, from, unit, miles);
    }
    Ok(())
}

/// The distance shown (as float bits) for a car at checkpoint `checkpoint`, from checkpoint `from`:
/// along the line without the 32-bit wrap of the engine's distance table, which a course past
/// 65.5 km would overrun. The game's stages are far inside it and show the engine's figure.
fn distance_bits(race: &Race, checkpoint: u32, from: u32, unit: f32, miles: f32) -> u32 {
    use rc2k_core::race::panel::{distance_shown_wide, travelled_wide};
    let at = |n: u32| {
        crate::race::checkpoints_store::wide_distance_run_on(race.checkpoints(), n as usize)
    };
    distance_shown_wide(travelled_wide(at(checkpoint), at(from)), unit, miles).to_bits()
}

/// Both view blocks' values into the panel (see `panel_half`).
pub fn panel_values_plain(race: &Race) -> Result<(), BadInput> {
    {
        // A split screen of more than two players: each player's values for the HUD of the
        // player's part, taken the way the first view's are, before the two views' own.
        let players = race.shared.view().split_parts() as usize;
        if players > 2 {
            for n in 0..players.min(4) {
                // The part's own player's car (the first to the fourth, or those of a group).
                let car = race.shared.view().view_number(n)?;
                panel_half(race, car, true)?;
                let place = shown_place(race, car, race.frame.cars.car(car)?.two_car_place);
                let mut panel = race.frame.panel.borrow_mut();
                panel.parts[n] = panel.view_a;
                panel.parts[n].place = optional_from_word(place);
                panel.part_cars[n] = car as u32;
            }
        }
        // Each view's number read on its own: the halves are drawn with the race in hand.
        let numbers = [
            race.shared.view().view_number(0)?,
            race.shared.view().view_number(1)?,
        ];
        panel_half(race, numbers[0], true)?;
        panel_half(race, numbers[1], false)?;
        split_disc_cars(race)?;
        // A split screen of more than two players shows each player's progress on its own part's
        // bar (`hud::layout_many`), from the same distances the network markers use.
        let players = race.shared.view().split_parts() as usize;
        panel_split_players(race, players);
        if players > 2 {
            let (unit, miles) = (
                race.course.numbers.k65536.get(),
                race.course.numbers.metres_in_mile.get(),
            );
            let from: u32 = race.physics.split_tables().checkpoints[0];
            car_distances(race, players.min(4), unit, miles, from)?;
        }
    }
    crate::race::snapshot::check_against_panel(race);
    Ok(())
}

/// Wakes the part sounds: for each race car (car 0 at least: the loop tests at its end) and each of
/// its six slots, when `part_woken` is 0 and `part_wake_counts` at least 10, `part_woken` = 1;
/// then, only when the count was exactly 10, and when
/// `race().frame.frame_work.listed_car_sounds[current_car]` is not -1, the car's sound object
/// (`SoundObject` `car & 7`) `slot_c.start` = 1 and `new_revs` = 1. Refused (before anything): more
/// than eight cars, a null block or object it would write, and `current_car` past 7 when it is
/// read.
pub fn wake_part_sounds(race: &Race, sound: &crate::sound::owner::Sound) -> Result<(), Refused> {
    let shared = &race.shared;
    let cars = shared.view().race_cars.max(1);
    if cars > 8 {
        return Err(BadInput("more than eight race cars").into());
    }
    let current: u32 = shared.work().current_car;
    // The plan: (block slot to set, whether to wake the object) by car.
    // At most eight cars of six parts each, so nothing here reaches the heap.
    let mut plan: SmallVec<[(usize, usize); 48]> = SmallVec::new();
    let mut woken: SmallVec<[&crate::sound::store::SoundObjectCell; 8]> = SmallVec::new();
    for car in 0..cars {
        let object = crate::sound::store::SoundObject::of(sound, car & 7)?;
        let mut wake = false;
        let block_number = shared.race_index_or_in_pub(car as usize, "a null car block")?;
        let block = std::cell::Ref::map(shared.car_blocks(), |blocks| &blocks.cars[block_number]);
        // Every flag set: each slot is `Left` whatever its count, nothing to plan (the flags only
        // go 0 -> 1, `part_woken` has no other writer).
        if block.part_woken.iter().all(|flag| *flag) {
            continue;
        }
        for slot in 0..6usize {
            use rc2k_core::race::lights::{PartWake, part_wake};
            let count = block.part_wake_counts[slot];
            let part = part_wake(block.part_woken[slot], count);
            if part == PartWake::Left {
                continue;
            }
            plan.push((block_number, slot));
            if part != PartWake::WokenNow {
                continue;
            }
            if current > 7 {
                return Err(BadInput("g_currentCar past the eight").into());
            }
            let view = race.frame.frame_work.borrow().listed_car_sounds[current as usize];
            if view.is_some() {
                wake = true;
            }
        }
        if wake {
            woken.push(object);
        }
    }
    for (block, slot) in plan {
        shared.car_blocks_mut().cars[block].part_woken[slot] = true;
    }
    for object in woken {
        let mut object = object.borrow_mut();
        object.slot_c.start = true;
        object.new_revs = true;
    }
    Ok(())
}

/// In mode 2 (`run_kind`), puts the first view's place (`mode2_place`) and its neighbours into the
/// panel: `view_a.place` the place, `view_a.time` `time_left` x 10, `view_a.back` the car behind's
/// `car_kind` (-1 at the last place), its label (`car_label` of `arcade_car_numbers[place]`),
/// `view_a.split2` `pace_gaps_eased[1]`, `view_a.front` the car ahead's `car_kind` (-1 at place 1),
/// its label (`number_before_first[place]`), `view_a.negated` -`pace_gaps_eased[0]`; all fields of
/// `race().frame.panel`. Refused (before anything): a neighbour's car number past
/// 7 or a null block.
pub fn panel_neighbours(race: &Race) -> Result<(), Refused> {
    let frame = &race.frame;
    let shared = &race.shared;
    if shared.vars().run_kind != 2 {
        return Ok(());
    }
    let a = race.frame.cars.car(shared.view().view_number(0)?)?;
    let place = a.mode2_place;
    // The place indexes unchecked: the cars by place start at `computer_ease_speed` (slot 0, the
    // float 30.0) and run on into `arcade_car_kinds`; the numbers' `number_before_first` is the
    // entry at place -1.
    let on = |first: Listed, n: u32| shared.tables().dword_from(first, n as usize);
    let block_of = |car: u32| -> Result<_, Refused> {
        if car > 7 {
            return Err(BadInput("a neighbour's car past the eight").into());
        }
        if !shared.work().has_car_block(car as usize) {
            return Err(BadInput("a neighbour's block is null").into());
        }
        Ok(race
            .frame
            .cars
            .car(shared.work().block_number(car as usize)?)?)
    };
    let behind = block_of(on(Listed::ComputerEaseSpeed, place.wrapping_add(1))?)?;
    let ahead = block_of(on(Listed::ComputerEaseSpeed, place)?)?;
    frame.panel.borrow_mut().view_a.place = optional_from_word(place);
    frame.panel.borrow_mut().view_a.time = a.time_left.wrapping_mul(10);
    use rc2k_core::race::frame::neighbour_number;
    let number = behind.car_kind;
    let back = neighbour_number(place == shared.tables().arcade_cars, number);
    frame.panel.borrow_mut().view_a.back = back;
    let number_behind = on(Listed::ArcadeCarNumbers, place)?;
    car_label(&mut frame.overlay_mut().label_behind, number_behind, back);
    frame.panel.borrow_mut().view_a.split2 = a.pace_gaps_eased[1];
    let front = neighbour_number(place == 1, ahead.car_kind);
    frame.panel.borrow_mut().view_a.front = front;
    let number_ahead = on(Listed::NumberBeforeFirst, place)?;
    car_label(&mut frame.overlay_mut().label_ahead, number_ahead, front);
    frame.panel.borrow_mut().view_a.negated = a.pace_gaps_eased[0].wrapping_neg();
    Ok(())
}

/// For each view block, stores `map_picture_place[0]` and `[1]` x 0.5 / 65536 (floats) and the
/// heading, (-`car_heading`) >> 14 x pi x 0.5 / 65536, into the panel
/// (`race().frame.panel.view_a.motion[0]`.. for the first, `view_b.motion[0]`..
/// for the second). The heading turn and `scene_clock` less the shown-since clock and 800 are not
/// stored: nothing reads them.
pub fn panel_motion_plain(race: &Race) -> Result<(), BadInput> {
    use rc2k_core::race::panel::{heading, heading_turn, motion};
    {
        // NUMBERS.half (0.5), NUMBERS.one_over_65536, NUMBERS.k65536 (65536.0)
        let (half, small, big) = (
            race.course.numbers.half.get(),
            race.course.numbers.one_over_65536.get(),
            race.course.numbers.k65536.get(),
        );
        for view in 0..2 {
            let b = race.shared.view().view_number(view)?;
            let car = &race.car_blocks().cars[b];
            let mut out = [0; 3];
            out[0] = motion(car.map_picture_place[0] as i32, half, small).to_bits();
            out[1] = motion(car.map_picture_place[1] as i32, half, small).to_bits();
            let turn = heading_turn(race.frame.cars.car(b)?.car_heading);
            out[2] = heading(turn as i32, half, big).to_bits();
            let mut panel = race.frame.panel.borrow_mut();
            if view == 0 {
                panel.view_a.motion = out;
            } else {
                panel.view_b.motion = out;
            }
        }
        // A split screen of three or four: the further players' maps move with their cars too.
        let players = race.shared.view().split_parts() as usize;
        for n in 2..players.min(4) {
            let car = &race.car_blocks().cars[race.shared.view().view_number(n)?];
            let mut out = [0; 3];
            out[0] = motion(car.map_picture_place[0] as i32, half, small).to_bits();
            out[1] = motion(car.map_picture_place[1] as i32, half, small).to_bits();
            let turn = heading_turn(
                race.frame
                    .cars
                    .car(race.shared.view().view_number(n)?)?
                    .car_heading,
            );
            out[2] = heading(turn as i32, half, big).to_bits();
            race.frame.panel.borrow_mut().parts[n].motion = out;
        }
    }
    Ok(())
}

/// Sets the mark dwords 0; for each view block (the third and fourth of a split screen too),
/// `race().frame.panel.marks[0].base` / `marks[1].base` = 400 +
/// `car_event_position`, and its first `car_event_count` (at most 4) `car_event_codes`, each + 1.
pub fn panel_marks(race: &Race) -> Result<(), BadInput> {
    let frame = &race.frame;
    {
        {
            let mut panel = frame.panel.borrow_mut();
            let panel = &mut *panel;
            for view in panel.marks.iter_mut().chain(&mut panel.marks_more) {
                view.marks = [0; 4];
            }
        }
        // The split screen's third and fourth views have signs of their own, when they are shown.
        let views = race.shared.view().views.clamp(2, 4) as usize;
        for view in 0..views {
            let b = race.shared.view().view_number(view)?;
            let offset = race.frame.cars.car(b)?.car_event_position;
            let count = race.frame.cars.car(b)?.car_event_count;
            let codes = &race.frame.cars.car(b)?.car_event_codes;
            let past = std::cell::Cell::new(false);
            let m = rc2k_core::race::frame::view_marks(offset, count, |k| {
                codes.get(k as usize).map_or_else(
                    || {
                        past.set(true);
                        0
                    },
                    |&code| code,
                )
            });
            if past.get() {
                return Err(BadInput("a view block's mark past its eight"));
            }
            let mut panel = frame.panel.borrow_mut();
            let shown = marks_of_view_mut(&mut panel, view);
            shown.base = m.base;
            for k in 0..m.shown as usize {
                shown.marks[k] = m.marks[k];
            }
        }
    }
    Ok(())
}

/// View `view`'s marks to write (as `Panel::marks_of_view`).
fn marks_of_view_mut(panel: &mut Panel, view: usize) -> &mut Marks {
    match view {
        0 | 1 => &mut panel.marks[view],
        _ => &mut panel.marks_more[(view - 2).min(1)],
    }
}

/// One view's start lights: `view` the view's light fields and forget flag, `block` the view's
/// car block.
pub fn countdown_lights(frame: &Frame, view: usize, block: usize) -> Result<(), BadInput> {
    {
        {
            let mut panel = frame.panel.borrow_mut();
            panel.lights[view].width = 0;
            panel.lights[view].drop = 0;
        }
        frame.overlay_mut().forget_flags[view] = 0;
        if frame.cars.car(block)?.false_start_count != 0 {
            return Ok(());
        }
        use rc2k_core::race::start::lights;
        let Some(l) = lights(
            frame
                .cars
                .car(block)?
                .run_ticks
                .wrapping_sub(crate::race::overlay_store::COUNTDOWN_START),
        ) else {
            return Ok(());
        };
        let mut panel = frame.panel.borrow_mut();
        let lights = &mut panel.lights[view];
        lights.lit = l.lit;
        if l.whole {
            frame.overlay_mut().forget_flags[view] = 1;
        }
        lights.alpha = l.alpha;
        lights.width = l.width;
        lights.drop = l.drop;
    }
    Ok(())
}

/// Runs `countdown_lights` for the first view and the second.
fn both_countdown_lights(race: &Race) -> Result<(), BadInput> {
    let frame = &race.frame;
    {
        for view in 0..2 {
            countdown_lights(frame, view, race.shared.view().view_number(view)?)?;
        }
    }
    Ok(())
}

/// `split_colours`' refusal, for both views, before anything is written.
pub fn check_split_colours(race: &Race) -> Result<(), Refused> {
    // A course made of sections colours its own parts, not the game's splits (a course may time
    // more places than the game's colour buffer holds).
    if crate::race::sections::is_active() || crate::race::course_splits::places().is_some() {
        return Ok(());
    }
    let fill: u32 = race.physics.split_tables().split_colour_count;
    for view in 0..2 {
        let n = race
            .frame
            .cars
            .car(race.shared.view().view_number(view)?)?
            .splits_passed;
        rc2k_core::race::frame::check_split_colours(fill, n)?;
    }
    Ok(())
}

/// Runs `split_colours` for the first view's block into
/// `race().frame.overlay.overlay_part_kinds_a`, then the second's into
/// `overlay_part_kinds_b`. Refused (before anything) as `split_colours` would for either.
fn both_split_colours(race: &Race) -> Result<(), Refused> {
    check_split_colours(race)?;
    for view in 0..2 {
        let car = race.shared.view().view_number(view)?;
        if let Some(bounds) = crate::race::course_splits::bar_boundaries() {
            // A built course: a part between the places the bar keeps, coloured by the car's
            // crossing of the place its part ends at, the rest not reached.
            let crossed = crate::race::course_splits::crossings(car);
            let figures: Vec<u32> = bounds
                .iter()
                .skip(1)
                .map_while(|&place| crossed.get(place.checked_sub(1)?).map(|c| c.figure))
                .collect();
            let mut colours = rc2k_core::race::frame::split_colours(&figures);
            colours.resize(bounds.len() - 1, rc2k_core::race::frame::SPLIT_UNREACHED);
            let mut overlay = race.frame.overlay_mut();
            let buffer = if view == 0 {
                &mut overlay.overlay_part_kinds_a
            } else {
                &mut overlay.overlay_part_kinds_b
            };
            buffer[..colours.len()].copy_from_slice(&colours);
            continue;
        }
        if let Some(table) = crate::race::sections::table() {
            // A course made of sections: a part for each, coloured by the section's end the car
            // crossed, the rest not reached.
            let figures: Vec<u32> = crate::race::sections::crossings(car)
                .iter()
                .map(|c| c.figure)
                .collect();
            let mut colours = rc2k_core::race::frame::split_colours(&figures);
            colours.resize(table.len(), rc2k_core::race::frame::SPLIT_UNREACHED);
            let mut overlay = race.frame.overlay_mut();
            let buffer = if view == 0 {
                &mut overlay.overlay_part_kinds_a
            } else {
                &mut overlay.overlay_part_kinds_b
            };
            buffer[..colours.len()].copy_from_slice(&colours);
            continue;
        }
        let count = race.physics.split_tables().split_colour_count;
        let mut overlay = race.frame.overlay_mut();
        let buffer = if view == 0 {
            &mut overlay.overlay_part_kinds_a
        } else {
            &mut overlay.overlay_part_kinds_b
        };
        split_colours((&race.frame.cars).into(), car, buffer, count)?;
    }
    Ok(())
}

/// `panel_neighbours`' refusal, before anything is written.
pub(super) fn check_panel_neighbours(
    cars: crate::race::frame_view::FrameCarsRef<'_>,
    shared: &RaceShared,
) -> Result<(), Refused> {
    if shared.vars().run_kind != 2 {
        return Ok(());
    }
    let place = cars.car(shared.view().view_number(0)?)?.mode2_place;
    // The cars by place (from `computer_ease_speed`, see `panel_neighbours`) at the place and the
    // one after.
    for n in [place, place.wrapping_add(1)] {
        let car = shared
            .tables()
            .dword_from(Listed::ComputerEaseSpeed, n as usize)?;
        if car > 7 || !shared.work().has_car_block(car as usize) {
            return Err(BadInput("a neighbour's car past the eight or null").into());
        }
    }
    Ok(())
}

/// Runs `panel_values_plain`, `panel_neighbours`, `panel_players`, `panel_motion_plain`,
/// `panel_marks`, `both_countdown_lights` and `both_split_colours`. Refused (before anything): what
/// `panel_neighbours` or `both_split_colours` would refuse.
pub fn set_up_panel(race: &Race) -> Result<(), Refused> {
    check_panel_neighbours((&race.frame.cars).into(), &race.shared)?;
    check_split_colours(race)?;
    panel_values_plain(race)?;
    panel_neighbours(race)?;
    panel_players(race)?;
    panel_motion_plain(race)?;
    panel_marks(race)?;
    both_countdown_lights(race)?;
    both_split_colours(race)
}

/// Sets `lamp_count`, the view's two sort lists' counts and `race().frame.frame_work.flare_count`
/// to 0, then runs `object_bytes`.
pub fn reset_lamps(ctx: &crate::race::view_scratch::DrawCtx) -> Result<(), BadInput> {
    let crate::race::view_scratch::DrawCtx { view, reads, .. } = *ctx;
    view.lamps.borrow_mut().lamp_count = 0;
    view.lists.depth_entry_count.set(0);
    view.lists.sort_entry_count.set(0);
    view.lamps.borrow_mut().flare_count = 0;
    object_bytes(reads, &view.course)
}

/// Holds `value` to `patch_settings` (unsigned).
pub fn hold_to_limit(work: &crate::race::work_store::RaceWork, value: u32) -> u32 {
    rc2k_core::race::frame::hold_to_limit(value, work.patch_settings()[0])
}
