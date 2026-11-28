//! `scene::set_object_fade`: how see-through an object is drawn by how far off it is, and
//! whether another, simpler object is drawn in its place.
//!
//! From the record of the object's kind (0x80 bytes in `object_materials`) two words: one to the
//! first `fade_words` entry (another kind to draw instead) and one to its second (a distance).
//! The object's `position` x and depth = 0, `object_fading` = 0 (no fading), `fade` = 0x100 (not
//! see-through). Nothing more if both words are 0 or the object's `object_place` (a point of the
//! scene) is none. Else that point's record (made if it is not there, the same as
//! `scene::project_point` makes one) gives the `position`: its x and depth in the view as whole
//! numbers. With the depth beyond the distance times 65536: both `fade` cells = (the distance times
//! 65536 less the depth, plus 0x100000, not under 0) over 0x1000, `object_fading` = 1, and if the
//! first word is not 0 and an object of that kind exists (`scene::find_object_of_kind`: the first
//! of the objects 1 ..= 0xFF with that kind), the current object becomes that object. Refuses an
//! object's number past the tables and, where a record has to be made, no records or no points.

use crate::errors::BadInput;
use crate::math::x87;
use crate::scene::object_place::SOLID;
use crate::scene::point_records::field;
use crate::scene::project_point::make_scene_record;

// ---- game data ----
const OBJECTS: u32 = 0x100;

fn record_at(
    lists: crate::race::course_lists_store::CourseListsRef<'_>,
    place: u32,
) -> Option<u32> {
    crate::scene::point_records::held(lists)
        .then(|| crate::scene::point_records::of_scene_point(place))
}

/// The two words of the object's kind, and the object's place when it is looked at (a place,
/// and a word that is not 0); None for an object's number past the tables.
fn words(
    tables: crate::scene::polygon_store::PolygonTablesRef,
    reads: crate::scene::workers::DrawReads<'_>,
    cars: &crate::race::car_draw_state::CarDrawState,
    place: Option<u32>,
) -> Result<Option<(u32, u32, Option<u32>)>, BadInput> {
    {
        let object: u32 = cars.borrow().object_number;
        if object >= OBJECTS {
            return Ok(None);
        }
        let kind: u32 = reads.object_tables.object_kind(object);
        let word =
            |at: u32| crate::scene::polygon::material_run_word(tables, kind, at).map(u32::from);
        let (other_kind, distance) = (word(0x1D)?, word(0x22)?);
        let looked_at = if (other_kind | distance) != 0 {
            place
        } else {
            None
        };
        Ok(Some((other_kind, distance, looked_at)))
    }
}

pub fn set_object_fade(ctx: &crate::race::view_scratch::DrawCtx<'_>) -> Result<(), BadInput> {
    let place: Option<u32> = ctx.view.object.borrow().object_place;
    let Some((other_kind, distance, looked_at)) =
        words(ctx.reads.polygon_tables, ctx.reads, &ctx.view.cars, place)?
    else {
        return Err(BadInput("an object's number past the tables"));
    };
    // What can refuse is asked before anything is written.
    let looked_at = match looked_at {
        None => None,
        Some(place) => match record_at(ctx.reads.course_lists, place) {
            None => return Err(BadInput("no records for the points")),
            Some(record) => {
                if field(ctx.part, record, 0)? != place
                    && !crate::race::scene_points::held(&ctx.reads.stage.course)
                {
                    return Err(BadInput("no points"));
                }
                Some((place, record))
            }
        },
    };
    ctx.view.cars.borrow_mut().fade_words = [other_kind, distance];
    ctx.view.object.borrow_mut().position[0] = 0u32;
    ctx.view.object.borrow_mut().position[2] = 0u32;
    ctx.view.object.borrow_mut().fading = 0u32;
    ctx.view.object.borrow_mut().fade[0] = SOLID;
    let Some((place, record)) = looked_at else {
        return Ok(());
    };
    if field(ctx.part, record, 0)? != place {
        make_scene_record(ctx.part, place, record, &ctx.reads, ctx.view)?;
    }
    ctx.view.object.borrow_mut().position[0] = x87::to_int(field(ctx.part, record, 0x10)?) as u32;
    let depth = x87::to_int(field(ctx.part, record, 0x18)?);
    ctx.view.object.borrow_mut().position[2] = depth as u32;
    let near = ((distance << 16) as i32).wrapping_sub(depth);
    if near >= 0 {
        return Ok(());
    }
    let fade = (near.wrapping_add(0x10_0000).max(0) as u32) >> 12;
    ctx.view.object.borrow_mut().fade = [fade, fade];
    ctx.view.object.borrow_mut().fading = 1u32;
    if other_kind != 0 {
        let kinds: [u32; 0x100] = ctx.reads.object_tables.object_kinds();
        if let Some(other) = (1..0x100).find(|&n| kinds[n] == other_kind) {
            ctx.view.cars.borrow_mut().object_number = other as u32;
        }
    }
    Ok(())
}
