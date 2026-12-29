//! The objects the entries of the mods' programs have on the rally modes menu's ring
//! (`rc2k_program::menu::MenuObject`): one of the game's own menu objects, a car standing as on
//! the car choice, a 3D model of the mod's (`menu::ring_models`), or a flat picture of the mod's. The entries are asked for when the menu opens
//! (`programs::menus`); here is what each needs from the scene, and the drawing of what is not an
//! object of the menu's own.

use crate::errors::{BadInput, Refused};
use crate::menu::carousel_store::EntryLook;
use crate::menu::lists_store::CarListParts;
use crate::menu::owner::Menus;
use crate::owners::Owners;
use rc2k_core::scene::carousel::{CarouselMenu, Drawn, RingGeometry, drawn, ring_place};
use rc2k_program::menu::MenuObject;
use rc2k_program::page::PictureSource;
use std::sync::Mutex;

/// The pictures a menu holds for its objects.
pub const PICTURE_ROOM: usize = 8;

/// The kind of the game's menu objects: object `n` is the kind after it by `n` + 1, and stands in
/// the front end's object slot `n` + 1.
const MENU_KIND: u32 = 0x258;

/// The pictures' numbers begin here: a face that names a lower number has no picture.
const FIRST_PICTURE: u32 = 1000;

/// The side of the square a picture is fitted into, in pixels of the game's 800 by 600 screen
/// when it stands in front: about what the menu's own objects fill.
const PICTURE_BOX: f64 = 190.0;

/// The menu pictures each of the game's objects the entries chose needs, found when the entries
/// were checked.
static OBJECT_PICTURES: Mutex<Vec<(u8, Vec<u32>)>> = Mutex::new(Vec::new());

/// The pictures the rally modes menu holds for its own objects.
pub fn own_pictures() -> Vec<u32> {
    crate::scene::set_up_carousel::menu_pictures(CarouselMenu::StartRally)
}

/// The menu pictures the game's menu object `number` is drawn with, as the numbers a menu holds
/// (`Carousel::textures`): the list its file gave when the front end loaded it. Kept for
/// `shown_as`.
pub fn pictures_of_object(o: Owners<'static>, number: u8) -> Result<Vec<u32>, String> {
    use rc2k_core::scene::objects::{RECORD_LEN, RECORD_SLOTS};
    let slot = u32::from(number) + 1;
    if slot >= RECORD_SLOTS {
        return Err(format!(
            "the game keeps no pictures for its menu object {number}"
        ));
    }
    // The object's faces name their pictures by the pictures' own numbers; a menu holds a
    // picture by its place among the menus' pictures.
    let named: Vec<u32> = {
        let places = o.scene.texture_places();
        let record = slot as usize * RECORD_LEN / 4;
        let count = places.object_texture_records[record] as usize;
        places
            .object_texture_records
            .get(record + 1..record + 1 + count)
            .ok_or_else(|| format!("the pictures of the game's menu object {number} do not read"))?
            .to_vec()
    };
    let menu_pictures = &crate::scene::set_up_front_end_scene::MENU_PICTURES;
    let mut pictures = Vec::new();
    for picture in named {
        match menu_pictures.iter().position(|&of| of == picture) {
            Some(place) => pictures.push(place as u32),
            // A face of plain colour names no picture.
            None if picture < FIRST_PICTURE => {}
            None => {
                return Err(format!(
                    "the game's menu object {number} is drawn with the picture {picture}, which is none of the menus'"
                ));
            }
        }
    }
    let mut kept = OBJECT_PICTURES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|(of, _)| *of != number);
    kept.push((number, pictures.clone()));
    Ok(pictures)
}

/// What the ring shows for one entry.
pub struct Shown {
    /// The object's kind; none: the kind every program's entry has.
    pub kind: Option<u32>,
    /// How the entry is shown when not as the menu's own objects are.
    pub look: Option<EntryLook>,
    /// The menu pictures the object needs.
    pub pictures: Vec<u32>,
}

/// What the ring shows for an entry that chose `object` (checked when the entries were asked
/// for).
pub fn shown_as(parts: CarListParts, object: Option<&MenuObject>) -> Result<Shown, BadInput> {
    let plain = Shown {
        kind: None,
        look: None,
        pictures: Vec::new(),
    };
    Ok(match object {
        None => plain,
        Some(MenuObject::Game(number)) => Shown {
            kind: Some(MENU_KIND + 1 + u32::from(*number)),
            pictures: OBJECT_PICTURES
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .find(|(of, _)| of == number)
                .map(|(_, pictures)| pictures.clone())
                .ok_or(BadInput("a menu object whose pictures were not found"))?,
            ..plain
        },
        Some(MenuObject::Car(car)) => {
            let number = u32::from(*car);
            Shown {
                kind: Some(crate::scene::set_up_carousel::car_kind(parts, number)?),
                look: Some(EntryLook::Car { number }),
                ..plain
            }
        }
        Some(MenuObject::Picture(_)) => Shown {
            look: Some(EntryLook::Picture),
            ..plain
        },
        Some(MenuObject::Model(id)) => {
            let (kind, place, reach) = super::ring_models::standing(id)
                .ok_or(BadInput("a model that does not stand in the scene"))?;
            Shown {
                kind: Some(kind),
                look: Some(EntryLook::Model { place, reach }),
                ..plain
            }
        }
        // An object of a later version of the API than this game's.
        #[allow(unreachable_patterns, reason = "the list is closed for the game")]
        Some(_) => return Err(BadInput("a menu object this game does not know")),
    })
}

/// On the rally modes menu, the pictures of the cars and models its entries show are made the ones
/// the carousel holds: those of the entries in sight on the ring (the car choice does this for the
/// cars it shows), however many entries the ring has.
pub fn choose_car_pictures(
    menus: &Menus,
    scene: &crate::scene::owner::Scene,
) -> Result<(), BadInput> {
    let places: Vec<u32> = {
        let carousel = menus.screens.carousel.read();
        if carousel.menu != CarouselMenu::StartRally || carousel.looks.is_empty() {
            return Ok(());
        }
        let in_sight = rc2k_core::scene::carousel::visible_entries(carousel.front, carousel.count);
        let mut places = Vec::new();
        for entry in in_sight {
            let place = match carousel.look_of(entry) {
                Some(EntryLook::Car { number }) => {
                    let place = crate::menu::car_bodies::front_place_of(number);
                    // A car whose body is not there yet has no pictures to hold.
                    if place == rc2k_core::scene::carousel::NONE {
                        continue;
                    }
                    place
                }
                Some(EntryLook::Model { place, .. }) => place,
                Some(EntryLook::Picture) | None => continue,
            };
            if !places.contains(&place) {
                places.push(place);
            }
        }
        places
    };
    let Some(&first) = places.first() else {
        return Ok(());
    };
    // Four pictures are held, as many as the ring has entries in sight.
    let wanted = std::array::from_fn(|n| places.get(n).copied().unwrap_or(first));
    crate::scene::carousel_pictures::show(menus, scene, wanted)
}

/// The mod and the file of the picture the carousel's entry `entry` shows, when it is one.
fn picture_of(menus: &Menus, entry: u32) -> Option<(String, PictureSource)> {
    if menus.screens.carousel.read().look_of(entry) != Some(EntryLook::Picture) {
        return None;
    }
    // The programs' entries stand after the game's own, in their order.
    let own = crate::menu::rally_modes::ring().game_objects as usize;
    let row = crate::programs::menus::rally_mode_row((entry as usize).checked_sub(own)?)?;
    let (rc2k_core::menu::places::Origin::Mod { mod_id, .. }, Some(MenuObject::Picture(file))) =
        (row.origin, row.object)
    else {
        return None;
    };
    Some((mod_id, PictureSource::Own(file)))
}

/// On the rally modes menu, the entries that are flat pictures are laid at their places on the
/// ring, facing the player, the farthest first.
pub fn draw_pictures(o: Owners<'static>) -> Result<(), Refused> {
    let menus = o.menus;
    let (ring, front, count, angle) = {
        let carousel = menus.screens.carousel.read();
        if carousel.menu != CarouselMenu::StartRally
            || !carousel
                .looks
                .iter()
                .any(|(_, look)| *look == EntryLook::Picture)
        {
            return Ok(());
        }
        (
            RingGeometry {
                spacing: carousel.spacing,
                y: carousel.y,
                z: carousel.z,
                forward: carousel.forward,
            },
            carousel.front,
            carousel.count,
            carousel.angle,
        )
    };
    let entries = match drawn(count, || front, || angle != 0) {
        Drawn::Nothing => return Ok(()),
        Drawn::Lone => vec![(0, 0)],
        Drawn::Row(entries) => entries,
    };
    let mut standing: Vec<(f64, [f64; 3], super::page_ring::Made)> = Vec::new();
    for (entry, place) in entries {
        let Some((mod_id, source)) = picture_of(menus, entry) else {
            continue;
        };
        // The picture was read when the entries were checked; a page left since may have let
        // it go.
        if super::page_pictures::kept(&mod_id, &source).is_none()
            && let Err(why) = super::page_pictures::read(&mod_id, &source)
        {
            crate::programs::session::refuse(&mod_id, &why);
            continue;
        }
        let Some(picture) = super::page_ring::texture(&mod_id, &source) else {
            continue;
        };
        let at = ring_place(ring, angle, place).map(|w| f64::from(w as i32));
        standing.push((at[2], at, picture));
    }
    if standing.is_empty() {
        return Ok(());
    }
    standing.sort_by(|a, b| b.0.total_cmp(&a.0));
    crate::scene::draw_main_menu_objects::draw(o, |_, ctx| {
        let Some((projection, scale, one_over_farthest)) = super::page_ring::menu_projection(ctx)
        else {
            return Err(BadInput("a menu view without a scale").into());
        };
        let states = super::page_ring::picture_states();
        // A picture in front fills its box; one farther back is as much smaller as an object
        // there is.
        let front_depth = f64::from(ring.z.wrapping_sub(ring.forward) as i32);
        for (_, at, picture) in standing {
            let (width, height) = (f64::from(picture.width), f64::from(picture.height));
            let fit = PICTURE_BOX / width.max(height);
            let half = [width, height].map(|side| side * fit / 2.0 * front_depth / scale);
            super::page_ring::lay_picture(
                ctx,
                &projection,
                one_over_farthest,
                &states,
                picture,
                at,
                half,
            );
        }
        Ok(())
    })
}
