//! `scene::draw_object_faces`: draws the faces of an object that were listed for drawing.
//!
//! The list: the view's listed faces, entries of 0x10 bytes (`ListedFace`): the face's number
//! within the object and how see-through it is (to the object's `see_through`). For each: the
//! number to the view's face number; the face is entry number + the object's first face of the
//! faces table; from the face's head the first texture (the head's texture word plus the object's
//! texture base, with the top bit set), its kind (`face_kind`) and its unlit byte (`face_unlit`);
//! the polygon's colour is white, or with a shade byte not 0 that byte in all three places;
//! `scene::draw_object_face`; the colour white again. At the end a clip work cell is 0. Refuses a
//! face's number past the table and a face that is not there.

use crate::errors::{BadInput, Refused};

// ---- game data ----

const FACES: u32 = rc2k_core::scene::objects::FACES;

pub fn draw_object_faces(
    object_faces: &crate::scene::object_faces_store::ObjectFaces,
    faces_table: crate::scene::faces_store::FacesRef,
    poly: &crate::scene::polygon_work_store::PolygonWork,
    object: &crate::scene::object_place::ObjectPlace,
    work: &crate::race::face_work::FaceWork,
    list: &crate::scene::face_list::FaceList,
    draw: &mut dyn FnMut(usize) -> Result<(), Refused>,
) -> Result<(), Refused> {
    if list.is_empty() {
        return Ok(());
    }
    let first: u32 = object.borrow().first_face;
    // A face not there is a refusal.
    for listed in list {
        let number = listed[0].wrapping_add(first);
        if number >= FACES {
            return Err(BadInput("a face's number past the table").into());
        }
        let face = crate::scene::objects::face(faces_table, number as usize) as usize;
        if face == 0 {
            return Err(BadInput("a face that is not there").into());
        }
        object.borrow_mut().see_through = listed[3];
        work.borrow_mut().face_number = listed[0];
        let head: [u8; 0xC] = object_faces.array(face as u32)?;
        let texture = u16::from_le_bytes([head[4], head[5]]) as u32;
        poly.scalars.borrow_mut().polygon_textures[0] =
            texture.wrapping_add(object.borrow().texture_set) | 0x8000_0000;
        work.borrow_mut().face_kind = head[6] as u32;
        work.borrow_mut().face_unlit = head[0xB] as u32;
        let shade = head[0xA] as u32;
        poly.scalars.borrow_mut().polygon_colour = if shade == 0 {
            rc2k_core::scene::lamps::WHITE
        } else {
            0x0001_0101 * shade
        };
        draw(face)?;
        poly.scalars.borrow_mut().polygon_colour = rc2k_core::scene::lamps::WHITE;
    }
    Ok(())
}
