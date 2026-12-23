//! Reads the course's data (`cdat00c`): its first 0x100 bytes are the header (the
//! counts of the layout in `race/norms.rs`), the 0x20-byte records are grouped by kind, the faces'
//! lights reset, then the best line is built. This file holds the small steps.

use crate::errors::{BadInput, Refused};
use crate::race::owner::Race;
use crate::race::owner_course::{Course, PendingCourse};
use crate::race::owner_physics::Physics;
use rc2k_core::race::loading::{FIRST_PART, HEADER_WORDS, MOD_COURSE_ROOM, is_held_whole};

const KINDS: u32 = 0x100;
/// The records a course file's room (`FIRST_PART` bytes) can hold.
pub const MOST_RECORDS: u32 = 0x7_8000;

/// Writes `number`'s two digits (its low byte's div 10, + '0') into both cdat paths.
pub(super) fn set_cdat_number(course: &Course, number: u32) {
    let digits = rc2k_core::race::stage::two_digits(number as u8);
    course.level_paths_mut().set_cdat_number(digits);
}

/// Stores the header dwords the game reads: the counts, the camera's first figure, the start
/// place's heading and place and the flat depth (the file's other header words are read by
/// nothing).
fn store_course_header(course: &Course, header: &[u32; HEADER_WORDS]) {
    let mut work = course.course.borrow_mut();
    work.course_record_count = header[1];
    work.course_face_count = header[2];
    work.scene_point_count = header[3];
    work.camera_first = header[11];
    work.place_heading = header[19];
    work.flat_depth = header[27];
    work.place_x = header[35];
    work.place_y = header[43];
    work.place_z = header[51];
}

/// Forgets what the cars knew of the course before it: each probe point's face (the ground search
/// starts from it) and the probes' lists. The faces of a course loaded again with the editor's
/// edits are numbered anew, so the old numbers name other faces, or none.
#[cfg(debug_ui)]
pub fn forget_ground(race: &Race) {
    *race.physics.probes().borrow_mut() = crate::physics::contact_store::ProbeLists::new();
    for car in &mut race.car_blocks_mut().cars[..8] {
        car.probe_point_face = [0; 64];
    }
    race.shared.car_mut().probe_point_face = [0; 64];
}

/// Notes whether the course just loaded has ground for the cars (a drawn face): the editor can
/// take every drawn face away, and a car over a course of markers only would touch an edge of a
/// face that has none.
pub fn note_ground(race: &Race) -> Result<(), Refused> {
    let course = &race.course;
    let count: u32 = course.course.borrow().course_face_count;
    // The faces are looked at one by one, up to the first drawn one: the table is not copied.
    let mut present = false;
    for face in 0..count {
        let kind = crate::race::course_places::face_field::<u8>(course.reads(), face, 0)?;
        if rc2k_core::race::faces::is_drawn_kind(kind) {
            present = true;
            break;
        }
    }
    race.shared
        .ground_present
        .store(present, std::sync::atomic::Ordering::Relaxed);
    if !present && !crate::race::frame_draw::FREE_VIEW.load(std::sync::atomic::Ordering::Relaxed) {
        // Only the stage editor may hold a stage with no ground (to build it again).
        return Err(crate::errors::BadInput(
            "the stage has no drawn face: there is no ground to race on (open it in the stage editor)",
        )
        .into());
    }
    if !present {
        crate::program_log::log("race: the course has no drawn face: the cars are not stepped");
    }
    Ok(())
}

/// Sets the lit faces' count to 0.
fn clear_lit_faces(physics: &Physics) {
    physics.lit_faces.borrow_mut().count = 0;
}

/// Gives each face of the lit kind (0xFF) its lit normals and light marks 0
/// (`faces::reset_lights`); then `clear_lit_faces`. Refused: no faces or 0x100000 or more.
pub fn reset_face_lights(race: &Race) -> Result<(), Refused> {
    let course = &race.course;
    let physics = &race.physics;
    {
        let count: u32 = course.course.borrow().course_face_count;
        rc2k_core::race::faces::check_face_count(count)?;
        // Each record is read inside the faces; it is written back only when changed
        // (`rc2k_core::race::faces::reset_lights`).
        const FACE: usize = rc2k_core::race::faces::FACE_BYTES;
        let all = crate::race::course_places::faces_table(course, count)?;
        for (n, bytes) in all.as_chunks::<FACE>().0.iter().enumerate() {
            let mut face = *bytes;
            let kept = face;
            rc2k_core::race::faces::reset_lights(&mut face);
            if face != kept {
                crate::race::course_places::write_face_number(
                    course,
                    n as u32,
                    rc2k_core::race::faces::Face(face),
                )?;
            }
        }
        clear_lit_faces(physics);
    }
    Ok(())
}

/// Puts the course's 0x20-byte records in order of kind (low four bits of the first dword, + bits
/// 11 .. 14 times 16), each kind's in the order met, by swapping each one found into the next
/// place; `first_records` and `last_records` get each kind's first and last number, -1
/// for both with none. Refused: more records than a course file's room holds.
fn group_records_by_kind(course: &Course) -> Result<(), Refused> {
    // The records are read whole: every one is swapped into place, so all of them are read
    // (`rc2k_core::race::stage::group_by_kind`).
    {
        let count: u32 = course.course.borrow().course_record_count;
        if count > MOST_RECORDS {
            return Err(BadInput("more records than a course file holds").into());
        }
        let bytes = crate::race::course_places::records_table(course.reads(), count)?;
        let mut list: Vec<[u32; 8]> = bytes
            .as_chunks::<32>()
            .0
            .iter()
            .map(|r| {
                std::array::from_fn(|k| {
                    u32::from_le_bytes([r[4 * k], r[4 * k + 1], r[4 * k + 2], r[4 * k + 3]])
                })
            })
            .collect();
        let grouped = rc2k_core::race::stage::group_by_kind(&mut list, |r| r[0]);
        let out: Vec<u8> = list
            .iter()
            .flat_map(|r| r.iter().flat_map(|v| v.to_le_bytes()))
            .collect();
        crate::race::course_places::write_records_table(course, &out)?;
        let mut records = course.kind_records().borrow_mut();
        for kind in 0..KINDS as usize {
            records.first_records[kind] = grouped.first[kind];
            records.last_records[kind] = grouped.last[kind];
        }
    }
    Ok(())
}

/// The log's words: "loadlevel", "done", "next", "this", "then", "ok".
const LOAD_LOG: [&std::ffi::CStr; 6] = [c"loadlevel", c"done", c"next", c"this", c"then", c"ok"];
/// What the player is told when the stage's data cannot be read: the race is left and the
/// game goes back to the main menu.
const NOT_READ: crate::errors::Recover =
    crate::errors::Recover("The data of the stage could not be read (see rc2k.log).");

/// A log line ("loadlevel" .. "ok").
fn load_log(n: usize) {
    crate::logfile::log_write::log_nul(&LOAD_LOG[n], false, 1);
}

/// The course file `data` taken apart and held: the header's figures stored, the scene points, the
/// faces and the cell records put in their places (everything the ground search, the contacts and the
/// drawing read the stage from). A course of the plain format (`extended` false) has no high texture
/// bits: what its drawn faces keep in their byte is cleared. Refused: a file that is not a course.
fn take_course_apart(
    course: &Course,
    data: &[u8],
    extended: bool,
    wide: bool,
) -> Result<(), Refused> {
    let read = if wide {
        rc2k_core::race::loading::read_wide_course(data)
    } else {
        rc2k_core::race::loading::read_course(data)
    };
    let mut parts = read.map_err(|e| crate::errors::Recover(e.0))?;
    if !extended {
        rc2k_core::race::faces::clear_high_textures(&mut parts.faces);
    }
    store_course_header(course, &parts.header);
    crate::race::scene_points::take(&course.stage.course, &parts.points)?;
    crate::race::course_places::take(&course.stage.course, &parts.faces, &parts.records)?;
    Ok(())
}

/// What a course file carries for the stage's tables, the ids of the added models and pictures it
/// names turned into the numbers the mods in force give them now. A course that names one no mod in
/// force holds is not loaded (the id is in the log).
fn resolved_extras(
    mut extras: rc2k_core::race::extended_course::Extras,
) -> Result<rc2k_core::race::extended_course::Extras, Refused> {
    extras.resolved(&crate::mods::assets()).map_err(|why| {
        crate::program_log::log(&format!("race::load_level: the course: {why}"));
        NOT_READ
    })?;
    Ok(extras)
}

/// Reads the course file (cdat 0) into a buffer of `FIRST_PART` bytes (a failed read is a trouble
/// the game goes back to the menu from; a mod's stage's file whole, up to `MOD_COURSE_ROOM`), with
/// the stage's edit list applied (a mod's course past `FIRST_PART` is then held whole, `wide`), and looks into it for
/// what an extended course adds (`Course::extras`: the pictures it needs are listed in the stage's
/// settings before the textures are set up, so the file is read ahead of the course's load). The
/// bytes wait in the course for `load_level`.
pub(super) fn read_ahead(race: &Race) -> Result<(), Refused> {
    let course = &race.course;
    use crate::files::read_level_file;
    set_cdat_number(course, 0);
    // A course a program built is in memory.
    if let Some(built) = crate::race::program_course::built() {
        // The editor, when it is open, keeps this course and may read its own in its place.
        let file = crate::editor::load::program_course(&built.file);
        let parts = rc2k_core::race::extended_course::split(&file).map_err(|e| {
            crate::program_log::log(&format!("race::load_level: the built course: {}", e.0));
            NOT_READ
        })?;
        *course.extras_mut() = resolved_extras(parts.extras)?;
        *course.pending_file() = Some(PendingCourse {
            length: file.len(),
            data: file,
            wide: true,
        });
        return Ok(());
    }
    // A stage of a mod has its own course file, which may be larger than the game's room for one:
    // it is read whole, up to the room for a mod's course (one byte more tells a longer file).
    let modded = crate::mods::stage_redirect::current().is_some();
    let mut data = vec![
        0u8;
        if modded {
            MOD_COURSE_ROOM + 1
        } else {
            FIRST_PART
        }
    ];
    crate::logfile::load_times::mark("read_level_file");
    let read = read_level_file::read_level_file(&course.level_paths().cdat_src_text(), &mut data)?;
    let Some(read) = read else {
        // The path named, for the reports.
        crate::program_log::log(&format!(
            "race::load_level: the course data \"{}\" could not be read",
            String::from_utf8_lossy(&course.level_paths().cdat_src_text())
        ));
        return Err(crate::fatal::missing::or_missing(NOT_READ).into());
    };
    let read = read as usize;
    if modded {
        if read > MOD_COURSE_ROOM {
            return Err(BadInput(
                "the mod's stage has a course file larger than the game's room for a course",
            )
            .into());
        }
        // The buffer of a course the file's room holds, as the game's own are read into.
        data.truncate(read.max(FIRST_PART));
        data.shrink_to_fit();
    }
    // The stage's edit list of a mod, when it has one.
    let course_path = course.level_paths().cdat_src_text();
    let length = crate::editor::load::apply(&course_path, &mut data, read)?;
    // A stage of a mod may be in the extended format: more textures than a byte names.
    let parts = rc2k_core::race::extended_course::split(&data[..length]).map_err(|e| {
        crate::program_log::log(&format!(
            "race::load_level: the course data \"{}\": {}",
            String::from_utf8_lossy(&course_path),
            e.0
        ));
        NOT_READ
    })?;
    *course.extras_mut() = resolved_extras(parts.extras)?;
    // A mod's course past the file's room is held whole, as a built course is.
    let wide = is_held_whole(length);
    if wide {
        data.truncate(length);
    }
    *course.pending_file() = Some(PendingCourse { data, length, wide });
    Ok(())
}

/// Takes the course file read ahead (`read_ahead`) apart (`rc2k_core::race::loading::read_course`),
/// stores the header and the parts, lays the course out and resets the faces' lights, with
/// "loadlevel", "done", "next", "this", "then", "ok" in the log.
pub(super) fn load_level(race: &Race) -> Result<(), Refused> {
    let course = &race.course;
    set_cdat_number(course, 0);
    load_log(0);
    let pending = course.pending_file().take();
    let PendingCourse { data, length, wide } = match pending {
        Some(read) => read,
        None => {
            read_ahead(race)?;
            course.pending_file().take().ok_or(NOT_READ)?
        }
    };
    load_log(1);
    load_log(2);
    crate::logfile::load_times::mark("read_course, store header and parts");
    let parts = rc2k_core::race::extended_course::split(&data[..length]).map_err(|_| NOT_READ)?;
    // A plain course is taken from the whole buffer, as the room after its points (where the scene
    // points the drawing adds go) is what the read left in it; a container's course is its section.
    let whole = if parts.extended {
        parts.course
    } else {
        &data[..]
    };
    take_course_apart(course, whole, parts.extended, wide)?;
    drop(data);
    load_log(3);
    load_log(4);
    crate::logfile::load_times::mark("reset_face_lights");
    reset_face_lights(race)?;
    load_log(5);
    Ok(())
}

/// Sets `cdat_number` 0 and runs `load_level`, `group_records_by_kind` and `build_best_line`;
/// the stage's "locacurrcourse" step.
pub(super) fn locate_current_course(
    race: &Race,
    scene: &crate::scene::owner::Scene,
) -> Result<(), Refused> {
    let course = &race.course;
    course.stage_prefs.borrow_mut().cdat_number = 0u32;
    crate::logfile::load_times::mark("load_level");
    load_level(race)?;
    // The records of the textures the course file adds (the best line reads them).
    crate::race::level_init::build_wide_texture_infos(race)?;
    crate::logfile::load_times::mark("group_records_by_kind");
    group_records_by_kind(course)?;
    crate::logfile::load_times::mark("build_best_line");
    crate::race::best_line::build_best_line(race, scene)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::ground_query::{GroundEnv, GroundSearch};
    use rc2k_core::stage_edit::edits::{EditList, PointMove};
    use rc2k_core::stage_edit::image::{CourseImage, FACE, HEADER, UNIT};

    /// A course of two flat ground quads side by side along x, 8 units each (x 0 .. 16, height 10 units,
    /// z running from 0 down to -8: the faces wind as the game's own do), the second sharing its left
    /// edge's points with the first.
    fn two_quads() -> CourseImage {
        let at = |x: i32, z: i32| [x * UNIT, 10 * UNIT, -z * UNIT];
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: vec![at(0, 0), at(8, 0), at(0, 8), at(8, 8), at(16, 0), at(16, 8)],
            faces: Vec::new(),
        };
        for corners in [[0u32, 1, 2, 3], [1, 4, 3, 5]] {
            let mut face = [0u8; FACE];
            for (k, p) in corners.into_iter().enumerate() {
                face[4 + 4 * k..8 + 4 * k].copy_from_slice(&p.to_le_bytes());
            }
            image.faces.push(face);
        }
        image
    }

    /// What the game's own ground search finds under a place.
    #[derive(Clone, Copy, Debug)]
    struct Found {
        /// The ground's height there, in units.
        height: f64,
        /// The face, and its switches word (the wall bits are among them).
        face: u32,
        switches: u32,
    }

    /// The ground the game's own search finds under each of the places (x, z in units, z counted
    /// down the way the test course runs), once the course file `file` has been taken apart as a
    /// stage load does: `None` where there is none (a car's point there has left the ground: the
    /// contact the game makes at the edge of the ground).
    fn ground_under(file: &[u8], places: &[(f64, f64)]) -> Vec<Option<Found>> {
        let _lock = crate::test_support::test_lock();
        let race = crate::test_support::own::race();
        take_course_apart(&race.course, file, false, false).unwrap();
        // As the stage load goes on: the cell records put in order of kind, which the search reads them by.
        group_records_by_kind(&race.course).unwrap();
        let own = crate::race::scene_points::no_own();
        let found: Vec<Option<Found>> = places
            .iter()
            .map(|&(x, z)| {
                let mut q = GroundSearch::new();
                q.x = (x * f64::from(UNIT)) as i32 as u32;
                q.z = (-z * f64::from(UNIT)) as i32 as u32;
                q.last = u32::MAX;
                let env = GroundEnv {
                    course: race.course.reads(),
                    points: &own,
                    mark: 0x80,
                };
                crate::physics::ground::ground_search_at(env, &mut q)
                    .unwrap()
                    .then(|| Found {
                        height: f64::from(q.height as i32) / f64::from(UNIT),
                        face: q.slot,
                        switches: u32::from(
                            crate::race::course_places::face_field::<u16>(
                                race.course.reads(),
                                q.slot,
                                2,
                            )
                            .unwrap(),
                        ),
                    })
            })
            .collect();
        crate::race::course_places::give_back(&race.course.stage.course);
        crate::race::scene_points::give_back(&race.course.stage.course);
        found
    }

    /// The height of the ground under one place.
    fn height_at(file: &[u8], x: f64, z: f64) -> Option<f64> {
        ground_under(file, &[(x, z)])[0].map(|f| f.height)
    }

    fn edited(list: &EditList, image: &CourseImage) -> Vec<u8> {
        list.apply_to_file(&image.pack()).unwrap()
    }

    /// The texture numbers the loaded course gives its first two faces (the first face on texture
    /// `first`, the second on `second`), as `file` is taken apart for a stage load.
    fn textures_of_loaded(file: &[u8]) -> Vec<u32> {
        let _lock = crate::test_support::test_lock();
        let race = crate::test_support::own::race();
        let parts = rc2k_core::race::extended_course::split(file).unwrap();
        take_course_apart(&race.course, parts.course, parts.extended, false).unwrap();
        let found = (0..2)
            .map(|n| {
                crate::race::course_places::drawn_face_texture(race.course.reads(), n).unwrap()
            })
            .collect();
        crate::race::course_places::give_back(&race.course.stage.course);
        crate::race::scene_points::give_back(&race.course.stage.course);
        found
    }

    #[test]
    fn a_stage_of_the_extended_format_has_its_wide_texture_numbers_and_a_plain_one_has_none() {
        use rc2k_core::stage_edit::look::Look;
        let mut image = two_quads();
        for (face, texture) in [(0, 300u16), (1, 5)] {
            let mut look = Look::of(&image.faces[face]);
            look.texture = texture;
            look.put(&mut image.faces[face]);
        }
        let kinds: Vec<u32> = (0..45).map(|n| 0x100 + n).collect();
        let extras = rc2k_core::race::extended_course::Extras {
            textures: kinds
                .iter()
                .map(|&kind| rc2k_core::race::extended_course::ExtraTexture {
                    kind,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let extended = image.to_file(&extras).unwrap();
        assert!(rc2k_core::race::extended_course::is_extended(&extended));
        // The faces are numbered as the file packs them.
        let mut numbers = textures_of_loaded(&extended);
        numbers.sort_unstable();
        assert_eq!(numbers, [5, 300]);
        // A plain file whose drawn faces keep something in the byte has no high bits.
        let mut plain = image.pack();
        let faces_at = rc2k_core::stage_edit::image::HEADER
            + rc2k_core::stage_edit::image::dword(&plain, 4) as usize
                * rc2k_core::stage_edit::image::RECORD;
        for n in 0..2 {
            plain[faces_at + n * FACE + rc2k_core::race::faces::HIGH_TEXTURES_AT] = 0x33;
        }
        assert!(!rc2k_core::race::extended_course::is_extended(&plain));
        let mut numbers = textures_of_loaded(&plain);
        numbers.sort_unstable();
        // The low bytes: 300 is 44 in a byte.
        assert_eq!(numbers, [5, 44]);
    }

    #[test]
    fn the_games_ground_search_sees_the_points_the_edit_list_moved() {
        let image = two_quads();
        let vanilla = image.pack();
        // The course as made: ground at height 10 from x 0 to 16, none beyond or before.
        assert_eq!(height_at(&vanilla, 4.0, 2.0), Some(10.0));
        assert_eq!(height_at(&vanilla, 12.0, 2.0), Some(10.0));
        assert_eq!(height_at(&vanilla, 20.0, 2.0), None);
        assert_eq!(height_at(&vanilla, 30.0, 2.0), None);

        // The right edge's two points (4 and 5) moved to x 28: the ground now reaches x 20 and
        // not x 30. The edge of the ground, where a car's point leaves it, moved with the points.
        let mut list = EditList::new(1);
        let packed = CourseImage::parse(&vanilla).unwrap();
        for (n, p) in packed.points.iter().enumerate() {
            if p[0] == 16 * UNIT {
                let to = [28 * UNIT, p[1], p[2]];
                list.moved.insert(n as u32, PointMove { from: *p, to });
            }
        }
        assert_eq!(list.moved.len(), 2);
        let wider = edited(&list, &image);
        assert_eq!(height_at(&wider, 20.0, 2.0), Some(10.0));
        assert_eq!(height_at(&wider, 30.0, 2.0), None);

        // The same two points moved in to x 10: x 12, which had ground, has none.
        for m in list.moved.values_mut() {
            m.to[0] = 10 * UNIT;
        }
        let narrower = edited(&list, &image);
        assert_eq!(height_at(&narrower, 12.0, 2.0), None);
        assert_eq!(height_at(&narrower, 9.0, 2.0), Some(10.0));
    }

    #[test]
    fn a_raised_ground_point_raises_the_ground_the_search_measures() {
        let image = two_quads();
        let vanilla = image.pack();
        let packed = CourseImage::parse(&vanilla).unwrap();
        // The point at (8, 8) is shared by both quads; raised by 6 units, the height at it and
        // near it goes up, and a place far from it stays as it was.
        let (n, p) = packed
            .points
            .iter()
            .enumerate()
            .find(|(_, p)| p[0] == 8 * UNIT && p[2] == -8 * UNIT)
            .unwrap();
        let mut list = EditList::new(1);
        list.moved.insert(
            n as u32,
            PointMove {
                from: *p,
                to: [p[0], p[1] + 6 * UNIT, p[2]],
            },
        );
        let raised = edited(&list, &image);
        let near = height_at(&raised, 7.9, 7.9).unwrap();
        assert!(near > 15.0, "{near}");
        assert_eq!(height_at(&raised, 0.1, 0.1).map(f64::round), Some(10.0));
        let beyond = height_at(&raised, 12.0, 6.0).unwrap();
        assert!(beyond > 10.0 && beyond < near, "{beyond}");
    }

    /// Whether a car's probe point going from one place to another meets a wall, as the game works it
    /// out (`physics::wall_contacts`: the faces it was on and is on, their switches against the wall
    /// bits), over the course file `file`.
    fn meets_wall(file: &[u8], from: (f64, f64), to: (f64, f64)) -> bool {
        use rc2k_core::physics::walls::{ProbeFaces, Walk, walk};
        let found = ground_under(file, &[from, to]);
        let (before, now) = (found[0].unwrap(), found[1].unwrap());
        let faces = ProbeFaces {
            now_word: now.switches,
            before_word: (now.face != before.face).then_some(before.switches),
        };
        matches!(walk::<()>(1, |_| Ok(faces)).unwrap(), Walk::Met { .. })
    }

    #[test]
    fn a_wall_moved_with_the_edit_list_stops_a_probe_where_it_now_stands() {
        // The two quads as a wall: the first face has the one wall bit, the second the other, so
        // the edge they share (x 8) is a wall a probe point meets going from one to the other.
        let mut image = two_quads();
        image.faces[0][2..4].copy_from_slice(&0x400u16.to_le_bytes());
        image.faces[1][2..4].copy_from_slice(&0x800u16.to_le_bytes());
        let vanilla = image.pack();
        // From x 4 to x 6: on the first face throughout. From x 6 to x 12: over the wall at x 8.
        assert!(!meets_wall(&vanilla, (4.0, 2.0), (6.0, 2.0)));
        assert!(meets_wall(&vanilla, (6.0, 2.0), (12.0, 2.0)));

        // The shared edge's points (x 8) moved to x 14, the wall's two ends together. The
        // faces keep their other corners, so the first now reaches x 14 and the second is the narrow
        // sliver from there to x 16.
        let packed = CourseImage::parse(&vanilla).unwrap();
        let mut list = EditList::new(1);
        for (n, p) in packed.points.iter().enumerate() {
            if p[0] == 8 * UNIT {
                let to = [14 * UNIT, p[1], p[2]];
                list.moved.insert(n as u32, PointMove { from: *p, to });
            }
        }
        assert_eq!(list.moved.len(), 2);
        let moved = edited(&list, &image);
        // x 6 to x 12 now stays on the first face: no wall. The wall is met going from x 12 to x 15.
        assert!(!meets_wall(&moved, (6.0, 2.0), (12.0, 2.0)));
        assert!(meets_wall(&moved, (12.0, 2.0), (15.0, 2.0)));
    }

    /// The stage the editor makes flat has ground under its whole route and its verges, at the one
    /// height, and none past them: what the game's own ground search says, over the file as the
    /// stage load takes it apart.
    #[test]
    fn a_flat_stage_has_ground_under_its_route_and_none_beyond_its_verges() {
        use rc2k_core::stage_edit::look::Look;
        use rc2k_core::stage_edit::new_stage::{
            FlatSpec, HEIGHT, RUN_OUT, RUN_UP, TILE, VERGE_TILES, flat,
        };
        let look = Look {
            kind: 4,
            texture: 3,
            ..Look::default()
        };
        let span = 40;
        let file = flat(FlatSpec {
            road: look,
            ground: look,
            span,
        })
        .unwrap()
        .pack();
        let last = f64::from((RUN_UP + span + RUN_OUT) as i32 * TILE);
        let verge = f64::from(VERGE_TILES * TILE);
        let on_road: Vec<(f64, f64)> = (0..=(last as i32 / TILE))
            .map(|k| (f64::from(k * TILE) + 0.5, 0.5))
            .collect();
        let found = ground_under(&file, &on_road);
        assert!(
            found
                .iter()
                .all(|f| f.map(|f| f.height) == Some(f64::from(HEIGHT)))
        );
        // The edge of the ground: the road's half width and the verge each side of it, and none
        // past that; along the road from a verge before the first checkpoint to one after the last.
        let side = verge + f64::from(TILE) / 2.0;
        assert!(height_at(&file, 40.0, side - 1.0).is_some());
        assert!(height_at(&file, 40.0, -(side - 1.0)).is_some());
        assert_eq!(height_at(&file, 40.0, side + 1.0), None);
        assert_eq!(height_at(&file, 40.0, -(side + 1.0)), None);
        assert_eq!(height_at(&file, -verge - 1.0, 0.5), None);
        assert_eq!(height_at(&file, last + verge + 1.0, 0.5), None);
    }

    #[test]
    fn a_wall_the_editor_added_stops_a_probe_where_the_course_had_none() {
        use rc2k_core::race::extended_course::Extras;
        use rc2k_core::stage_edit::edits::Base;
        use rc2k_core::stage_edit::lines::{Ground, Line, LinePoint, Spec, Wall, build_wall};
        use rc2k_core::stage_edit::session::Session;
        // The two quads with no wall bits: a probe crosses their shared edge (x 8) freely.
        let packed = CourseImage::parse(&two_quads().pack()).unwrap();
        let vanilla = packed.pack();
        assert!(!meets_wall(&vanilla, (6.0, 2.0), (12.0, 2.0)));
        assert!(!meets_wall(&vanilla, (12.0, 2.0), (6.0, 2.0)));
        // A wall line along the shared edge (x 8), 3 units high and solid, applied as the Lines tool
        // does it: one step of new points and faces.
        let mut image = packed.clone();
        let mut session = Session::new(EditList::new(1), Base::of(&image));
        let mut line = Line::new(
            1,
            Spec::Wall(Wall {
                texture: 3,
                height: 3000,
                ..Wall::default()
            }),
        );
        line.points = vec![LinePoint::new(8000, -7500), LinePoint::new(8000, -500)];
        session.set_lines(&mut image, vec![line.clone()]);
        let ground = Ground::new(&image, |_| true);
        let Spec::Wall(settings) = line.spec else {
            unreachable!()
        };
        let made = build_wall(
            &line,
            &settings,
            &ground,
            &image,
            &|_| true,
            &std::collections::HashSet::new(),
        )
        .unwrap();
        session
            .apply_line(&mut image, 1, &made, &Extras::default())
            .unwrap();
        // The list as a mod would save it and the game would read it back.
        let list = EditList::parse(&session.list().to_text()).unwrap();
        assert!(!list.added_faces.is_empty());
        // The line cut the two ground faces along the wall: they are taken away and their pieces,
        // which carry the wall bits, are added with the wall's own faces.
        assert_eq!(list.removed.len(), 2);
        let walled = list.apply_to_file(&vanilla).unwrap();
        // Across the edge either way the probe meets the wall; along either side it does not.
        assert!(meets_wall(&walled, (6.0, 2.0), (12.0, 2.0)));
        assert!(meets_wall(&walled, (12.0, 2.0), (6.0, 2.0)));
        assert!(!meets_wall(&walled, (2.0, 2.0), (6.0, 2.0)));
        assert!(!meets_wall(&walled, (10.0, 2.0), (14.0, 2.0)));
        // The ground under the probe is the same as before: the upright face does not take its place.
        for x in [2.0, 6.0, 10.0, 14.0] {
            assert_eq!(height_at(&walled, x, 2.0), height_at(&vanilla, x, 2.0));
        }
    }
}
