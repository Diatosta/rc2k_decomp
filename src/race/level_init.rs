//! The small steps of a stage's level initialisation (`race::loadlevel_init`). The course's memory
//! is counted as 0x1300000 bytes on `CourseLists.course_memory_list`: the course file's room
//! and, as `course_info`, 0x400000 bytes where the texture and mark info files are read.

use crate::errors::{BadInput, Refused};
use crate::memory::session::TextPlace;
use crate::race::owner::Race;
use crate::race::owner_course::Course;
use crate::race::owner_frame::Frame;
use crate::race::trap::Trap;
use crate::scene::file_numbers_store::texts;

const FIRST_PART: u32 = rc2k_core::race::loading::FIRST_PART as u32;
const INFO_PART: u32 = 0x40_0000;
const TEXTURES: u32 = 0x100;

/// Counts the course's memory (the file's room and the course info) on `list` and takes the course
/// info (`CourseData::info`).
pub(super) fn allocate_course_memory(
    course: &Course,
    list: &crate::memory::PlainList,
) -> Result<(), Refused> {
    {
        let mut lists = course.lists.borrow_mut();
        lists.course_bytes_total = lists
            .course_bytes_total
            .wrapping_add(FIRST_PART + INFO_PART);
    }
    crate::memory::owned::count_on(list, FIRST_PART + INFO_PART)?;
    crate::race::course_places::take_info(&course.stage.course, INFO_PART)?;
    Ok(())
}

/// Reads `files\a\textinfo`, `files\m\markinfo` and `files\b\textinfo` into the course info
/// (`CourseInfo` lays them out and makes their finish) and takes it into the course info table.
/// Refuses no course info.
pub(super) fn load_texture_info(
    course: &Course,
    scene: &crate::scene::owner::Scene,
) -> Result<(), Refused> {
    use rc2k_core::race::stage_files::{CourseInfo, MARK_INFO, TEXTURE_INFO_A, TEXTURE_INFO_B};
    if !crate::race::course_places::info_held(&course.stage.course) {
        return Err(BadInput("no course info to read the info files into").into());
    }
    let mut info = CourseInfo::new();
    for (texts_at, part) in [
        (texts::TEXTURE_INFO_A, TEXTURE_INFO_A),
        (texts::MARK_INFO, MARK_INFO),
        (texts::TEXTURE_INFO_B, TEXTURE_INFO_B),
    ] {
        let path = scene.path_text(texts_at).text("a course info path")?;
        let mut file = vec![0u8; part.1];
        let read = crate::files::read_whole_file::read_whole_file_len(&path, &mut file)?;
        info.lay_file(part, &file[..read])?;
    }
    info.finish_texture_info();
    // A built course's roads fade their textures through pictures of their own: their textures'
    // records are laid in the info beyond the files'.
    if let Some(built) = crate::race::program_course::built() {
        for record in &built.result.parts.info_records {
            let at = record.texture as usize * rc2k_core::race::stage_files::KIND_RECORD;
            info.lay_file((at, record.record.len()), &record.record)?;
        }
    }
    crate::race::course_places::set_info(&course.stage.course, info.bytes())?;
    Ok(())
}

/// Writes the course's two digits (tens, units, from the low byte divided by 10) into the nine
/// path strings (the stage's files) that hold the course's number.
pub(super) fn set_course_number(
    eax: u32,
    race: &'static Race,
    scene: &crate::scene::owner::Scene,
) -> Result<(), BadInput> {
    // Logic in `rc2k_core::race::stage::two_digits`.
    let [tens, units] = rc2k_core::race::stage::two_digits(eax as u8);
    race.course
        .level_paths_mut()
        .set_course_number([tens, units]);
    for text in [
        texts::NUMBER_PLACE_A,
        texts::NUMBER_PLACE_B,
        texts::NUMBER_PLACE_C,
    ] {
        scene
            .path_text(text)
            .write_text_at(0, &[tens, units], "a path's course number")?;
    }
    Ok(())
}

/// Reads the named file, 0x2000 bytes at most, into the error list.
pub(super) fn load_error_list(
    frame: &Frame,
    scene: &crate::scene::owner::Scene,
) -> Result<(), Refused> {
    crate::files::read_whole_file::read_whole_file_len(
        &scene
            .path_text(texts::ERROR_LIST_PATH)
            .text("the error list's path")?,
        &mut frame.error_list_mut().list,
    )?;
    Ok(())
}

/// Builds the texture infos: nothing without course info; else for each of the 256 textures, from
/// its kind k (`texture_kinds`) and the info's record at k * 0x80, a record of 0x40
/// (`rc2k_core::race::stage_files::texture_infos`). Refuses a kind whose record lies past the
/// info, before any is written.
pub(super) fn build_texture_infos(race: &Race) -> Result<(), Refused> {
    let kinds: [u32; TEXTURES as usize] = race.course.stage_prefs.borrow().texture_kinds;
    let infos = made_infos(race, |record| {
        rc2k_core::race::stage_files::texture_infos(&kinds, record)
    })?;
    let Some(infos) = infos else {
        return Ok(());
    };
    let mut tables = race.shared.buffers.polygon_tables.borrow_mut();
    for (n, t) in infos.iter().enumerate() {
        fill_record(&mut tables.texture_infos[n].words, t);
    }
    Ok(())
}

/// Builds the records of the textures past the first 256 (the extended course format's, whose kinds
/// the course file gave: `Course::extras`), none when the stage has none. As `build_texture_infos`;
/// made once the course is read, before anything reads a face's texture.
pub(super) fn build_wide_texture_infos(race: &Race) -> Result<(), Refused> {
    let extras = race.course.extras().clone();
    let wide = if extras.textures.is_empty() {
        Some(Vec::new())
    } else {
        made_infos(race, |record| {
            rc2k_core::race::stage_files::extra_texture_infos(&extras.textures, record)
        })?
    };
    let Some(wide) = wide else {
        return Ok(());
    };
    race.shared.buffers.polygon_tables.borrow_mut().wide_infos = wide
        .iter()
        .map(|t| {
            let mut info = crate::scene::polygon_store::TextureInfo::new();
            fill_record(&mut info.words, t);
            info
        })
        .collect();
    Ok(())
}

/// The texture infos `make` builds from the course info's records (it is given the reader of a
/// kind's record); `None` without the course info.
fn made_infos(
    race: &Race,
    make: impl FnOnce(
        &mut dyn FnMut(u32) -> Option<Vec<u8>>,
    ) -> Result<Vec<rc2k_core::race::stage::TextureInfo>, rc2k_core::Invalid>,
) -> Result<Option<Vec<rc2k_core::race::stage::TextureInfo>>, Refused> {
    use rc2k_core::race::stage_files::{INFO_SIZE, KIND_RECORD};
    let course = &race.course;
    if !crate::race::course_places::info_held(&course.stage.course) {
        return Ok(None);
    }
    let trap = Trap::new();
    let mut record = |kind: u32| -> Option<Vec<u8>> {
        if kind as usize >= INFO_SIZE / KIND_RECORD {
            return None;
        }
        trap.keep_read(
            crate::race::course_places::info_bytes(
                &course.stage.course,
                kind * KIND_RECORD as u32,
                KIND_RECORD,
            )
            .map(Some),
        )
    };
    let infos = make(&mut record);
    trap.finish()?;
    Ok(Some(infos?))
}

/// A texture's record made from what its kind's info record gives (`texture_infos`).
fn fill_record(out: &mut [u32; 16], t: &rc2k_core::race::stage::TextureInfo) {
    out[9] = t.row;
    out[8] = t.group;
    for (k, &value) in t.values.iter().enumerate() {
        out[4 + k] = value;
    }
    // One byte of the record's seventh dword and three of its twelfth are stored inside those
    // dwords.
    out[7] = out[7] & !0xFF | u32::from(t.byte);
    out[11] = out[11] & !0x00FF_FFFF | u32::from_le_bytes([t.bytes[0], t.bytes[1], t.bytes[2], 0]);
    for (k, &value) in t.first.iter().enumerate() {
        out[k] = value;
    }
    out[10] = t.marked;
    out[PLACE_WORDS..PLACE_WORDS + 2].copy_from_slice(&t.place);
    out[MIRROR_WORD] = t.mirror;
}

/// Where a texture's record keeps its own place: two dwords, the least and the most of the
/// picture's u (u16 each), then of its v (`rc2k_core::stage_edit::placement::own_place`).
pub(crate) const PLACE_WORDS: usize = 12;

/// Where it keeps whether the picture repeats mirrored (bit 0 across, bit 1 up and down; the record's byte `0x38`).
const MIRROR_WORD: usize = 14;

/// Resets `grid_x` and `grid_z`, the course grid's corner (each view keeps its own,
/// `race::view_grid`), so every view makes its grid again.
pub(super) fn reset_refresh(scratch: &crate::scene::scratch_store::DrawingScratch) {
    crate::race::view_grid::reset_corners(scratch);
}

/// The checkpoints the split tables list: of the table entries 1 .. `last_checkpoint`, those whose
/// face has its check byte set. None with fewer than two checkpoints. Reads the loaded course
/// and writes nothing. Refused: an end below 2, or more found than the list's 0x201 (a real
/// stage's end is past 0x201).
pub fn listed_checkpoints(race: &Race) -> Result<Option<Vec<u32>>, Refused> {
    let shared = &race.shared;
    if (shared.vars().checkpoint_count.wrapping_sub(2) as i32) < 0 {
        return Ok(None);
    }
    let end = shared.vars().last_checkpoint;
    let table = race.checkpoints();
    let trap = Trap::new();
    let listed = rc2k_core::race::checkpoints::listed_checkpoints(end, |n| {
        // n < `last_checkpoint`, one less than the chain's length, which `race::best_line`
        // wrote into the table's entries: inside the table.
        let face = trap.keep_read(
            table
                .read(|tables| tables.checkpoint_faces.get(n as usize).copied())
                .ok_or(BadInput("a checkpoint past the checkpoint table")),
        );
        trap.keep_read(crate::race::course_places::face_field::<u8>(
            race.course.reads(),
            face,
            0x26,
        )) != 0
    })?;
    trap.finish()?;
    Ok(Some(listed))
}

/// Lists the checkpoints (`listed_checkpoints`) in the split tables and sets
/// `split_colour_count` to their count - 1 (0 with fewer than two checkpoints). The list holds
/// 0x101 entries but may run on for up to 0x201, over the stage's numbers that follow it (0x100
/// entries: the two fields end together at 0x201); such a stage is refused later by
/// `race::init_overlay` (more than 0x40 parts).
pub(super) fn init_checkpoints(race: &Race) -> Result<(), Refused> {
    let Some(listed) = listed_checkpoints(race)? else {
        race.physics.split_tables_mut().split_colour_count = 0;
        return Ok(());
    };
    let mut tables = race.physics.split_tables_mut();
    for (k, &n) in listed.iter().enumerate() {
        let list_len = tables.checkpoints.len();
        let entry = if k < list_len {
            tables.checkpoints.get_mut(k)
        } else {
            tables.stage_numbers.get_mut(k - list_len)
        };
        *entry.ok_or(BadInput(
            "a split past the split list and the stage's numbers",
        ))? = n;
    }
    tables.split_colour_count = (listed.len() as u32).wrapping_sub(1);
    Ok(())
}
