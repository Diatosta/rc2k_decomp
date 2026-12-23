//! The carousel of a mod's program page, turned on the game's own ring. The ring is the menus'
//! carousel (`menu::carousel_store`): the front entry, the turn, `menu::step_carousel` moving it by
//! the time passed, `scene::carousel::drawn` choosing the entries seen and `ring_place` where each
//! stands. The page's items are pictures, so each entry is a flat picture standing at its place
//! and seen through the menu's camera, laid in the scene like the stage editor's reference
//! pictures (a car of the car choice is a model drawn there).

use crate::errors::{BadInput, Refused};
use crate::menu::owner::Menus;
use crate::owners::Owners;
use rc2k_core::menu::navigation::{Way, turn as turn_counter};
use rc2k_core::scene::carousel::{CARS_RING, CarouselMenu, Drawn, drawn, ring_place};
use rc2k_core::scene::render_states::{PictureDepth, scene_picture};
use rc2k_core::screens::settings_pages::{picture_box, picture_room};
use rc2k_core::stage_edit::view::Projection;
use rc2k_program::page::PictureSource;
use std::sync::{Mutex, MutexGuard};

/// The matrix of a view that has no turn or place of its own: the menus' camera.
const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// The farthest depth a picture is laid at, and the factor of a perspective view's 1/w
/// (`scene::draw_polygon`'s own).
const FARTHEST_DEPTH: f32 = 0.999_99;
const W_FACTOR: f32 = crate::race::overlay_store::W_FACTOR;

/// A picture made a texture: the level to note fans with, and the picture's size in pixels.
#[derive(Clone, Copy)]
pub(super) struct Made {
    id: crate::render::TextureId,
    pub(super) width: u32,
    pub(super) height: u32,
}

/// The menus' camera as a projection, with what a picture's depth is scaled by; none for a view
/// without a scale.
pub(super) fn menu_projection(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
) -> Option<(Projection, f64, f32)> {
    let window = ctx.view.polygon.window.borrow();
    let scale = f64::from(window.view_scale);
    (scale > 0.0).then(|| {
        (
            Projection::new(
                IDENTITY,
                scale as f32,
                window.view_centre.map(f64::from).map(|v| v as f32),
            ),
            scale,
            window.one_over_farthest,
        )
    })
}

/// The render states a picture standing in the menus' scene is laid with.
pub(super) fn picture_states() -> Vec<(u32, u32)> {
    scene_picture(PictureDepth::Over)
        .iter()
        .map(|s| (s.state, s.value))
        .collect()
}

/// Lays the picture `picture` in the menus' scene, upright and facing the camera, its middle at
/// `at` and `half` its half width and half height in the scene's units.
pub(super) fn lay_picture(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
    projection: &Projection,
    one_over_farthest: f32,
    states: &[(u32, u32)],
    picture: Made,
    at: [f64; 3],
    [half_w, half_h]: [f64; 2],
) {
    let corners = [
        ([at[0] - half_w, at[1] + half_h, at[2]], [0.0, 0.0]),
        ([at[0] + half_w, at[1] + half_h, at[2]], [1.0, 0.0]),
        ([at[0] + half_w, at[1] - half_h, at[2]], [1.0, 1.0]),
        ([at[0] - half_w, at[1] - half_h, at[2]], [0.0, 1.0]),
    ];
    let Some(note) = crate::draw_calls::texture_store::levels::picture_note(
        picture.id,
        picture.width,
        picture.height,
    ) else {
        return;
    };
    let vertices: Vec<crate::render::rasteriser::Vertex> = projection
        .project_textured(&corners)
        .iter()
        .map(|seen| {
            let depth =
                (seen.depth as f32 * one_over_farthest).clamp(f32::MIN_POSITIVE, FARTHEST_DEPTH);
            [
                (seen.at[0] as f32).to_bits(),
                (seen.at[1] as f32).to_bits(),
                depth.to_bits(),
                (W_FACTOR / depth).to_bits(),
                0xFFFF_FFFF,
                0,
                (seen.uv[0] as f32).to_bits(),
                (seen.uv[1] as f32).to_bits(),
            ]
        })
        .collect();
    crate::draw_calls::fans::note_fan::draw_picture_fan(ctx.part, &vertices, note, states);
}

/// The textures made for the open page's pictures, by mod and source.
static MADE: Mutex<Vec<(String, PictureSource, Made)>> = Mutex::new(Vec::new());

fn made() -> MutexGuard<'static, Vec<(String, PictureSource, Made)>> {
    MADE.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The pictures' textures are let go (the page was left or opened afresh).
pub fn forget() {
    *SET_UP_FOR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    for (_, _, texture) in made().drain(..) {
        crate::draw_calls::texture_store::levels::release_picture_level(texture.id);
    }
}

/// The texture of `source`, made from the picture the page read when it is not yet.
pub(super) fn texture(mod_id: &str, source: &PictureSource) -> Option<Made> {
    if let Some((_, _, made)) = made().iter().find(|(m, s, _)| m == mod_id && s == source) {
        return Some(*made);
    }
    let picture = super::page_pictures::kept(mod_id, source)?;
    let bytes: Vec<u8> = picture
        .pixels
        .iter()
        .flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8])
        .collect();
    let made_one = Made {
        id: crate::draw_calls::texture_store::levels::make_picture_level(picture.width, bytes),
        width: picture.width,
        height: picture.height,
    };
    made().push((mod_id.to_owned(), source.clone(), made_one));
    Some(made_one)
}

/// A key on the carousel: the ring turns to the item after (`up`) or before, as the menus' ring
/// does on left and right.
pub fn turn(menus: &Menus, up: bool) {
    let carousel = &menus.screens.carousel;
    let turned = turn_counter(carousel.read().turn(), up);
    carousel.write().keep_turn(turned);
}

/// The ring made to have `count` entries with `selected` in front when it does not (the page was
/// built afresh, or the program chose another item) and is not turning towards it.
fn keep_in_step(menus: &Menus, count: u32, selected: u32) {
    let carousel = &menus.screens.carousel;
    let (has, front, way) = {
        let c = carousel.read();
        (c.count, c.front, c.direction)
    };
    if has != count || (way == Way::Still && front != selected) {
        let mut c = carousel.write();
        c.count = count;
        c.front = selected.min(count.saturating_sub(1));
        c.direction = Way::Still;
        c.angle = 0;
    }
}

/// The carousel's cars: for each item the game's car it is (a picture's place holds the first
/// car, never drawn), in the list the cars' carousels are set up from.
fn set_up_cars(o: Owners<'static>, view: &super::program_page::RingView) -> Result<(), Refused> {
    use crate::game_data::cars_store::car_handle;
    use crate::menu::lists_store::{CarList, CarListParts};
    {
        let mut tables = o.menus.lists.write();
        tables.picked_cars.fill(u32::MAX);
        for (slot, item) in tables.picked_cars.iter_mut().zip(&view.items) {
            *slot = car_handle(match item {
                PictureSource::Car(car) => usize::from(*car),
                _ => 0,
            });
        }
    }
    o.menus.screens.carousel.write().menu = CarouselMenu::GivenCars;
    crate::scene::set_up_carousel::set_up_carousel(
        CarListParts::of(o.menus, o.data),
        &o.scene.scratch,
        Some(CarList::Picked),
    )
}

/// What the cars' ring was last set up for: the mod and its items.
static SET_UP_FOR: Mutex<Option<(String, Vec<PictureSource>)>> = Mutex::new(None);

/// The ring of the page's carousel in the scene, if the screen shows one (the scene list's step).
pub fn draw(o: Owners<'static>) -> Result<(), Refused> {
    let Some(view) = super::program_page::ring_view() else {
        return Ok(());
    };
    if picture_room(view.slot, view.rows).is_none() {
        return Ok(());
    }
    let menus = o.menus;
    let cars = view
        .items
        .iter()
        .any(|item| matches!(item, PictureSource::Car(_)));
    if cars {
        let wanted = (view.mod_id.clone(), view.items.clone());
        let stale = SET_UP_FOR
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            != Some(&wanted);
        if stale {
            set_up_cars(o, &view)?;
            *SET_UP_FOR
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(wanted);
        }
    }
    keep_in_step(menus, view.items.len() as u32, view.selected);
    super::step_carousel::step_carousel(&menus.screens, o.race).map_err(Refused::from)?;
    let (front, count, angle) = {
        let c = menus.screens.carousel.read();
        (c.front, c.count, c.angle)
    };
    let entries = match drawn(count, || front, || angle != 0) {
        Drawn::Nothing => return Ok(()),
        Drawn::Lone => vec![(0, 0)],
        Drawn::Row(entries) => entries,
    };
    if cars {
        crate::scene::draw_main_menu_objects::prepare(o)?;
    }
    crate::scene::draw_main_menu_objects::draw(o, |menus, ctx| {
        ctx.scene.light_work_mut().draw_mode = 0;
        let Some((projection, scale, one_over_farthest)) = menu_projection(ctx) else {
            return Err(BadInput("a menu view without a scale").into());
        };
        // The ring stands where the cars' does on the car choice (the view is its own), a
        // picture in front at rest filling its box, and the entries stand at the game's own
        // places and depths.
        let ring = CARS_RING;
        let front_depth = f64::from(CARS_RING.z - CARS_RING.forward);
        let mut standing: Vec<(f64, usize, u32, [f64; 3])> = entries
            .iter()
            .map(|&(entry, place)| {
                let [x, y, z] = ring_place(ring, angle, place).map(|w| f64::from(w as i32));
                (z, entry as usize, place, [x, y, z])
            })
            .collect();
        // The farthest first, so that the nearer is laid over it.
        standing.sort_by(|a, b| b.0.total_cmp(&a.0));
        let states = picture_states();
        for (_, entry, place, at) in standing {
            let Some(source) = view.items.get(entry) else {
                continue;
            };
            if matches!(source, PictureSource::Car(_)) {
                crate::scene::draw_carousel_entry::draw_carousel_entry(
                    &ctx.race.shared,
                    ctx.view,
                    menus,
                    ctx.scene,
                    entry as u32,
                    place,
                    &mut || crate::scene::draw_menu_object::draw_menu_object_with_steps(ctx),
                )?;
                continue;
            }
            let Some(picture) = texture(&view.mod_id, source) else {
                continue;
            };
            let Some((_, _, w, h)) = picture_box(
                view.slot,
                view.rows,
                (picture.width as usize, picture.height as usize),
            ) else {
                continue;
            };
            let (half_w, half_h) = (
                f64::from(w) / 2.0 * front_depth / scale,
                f64::from(h) / 2.0 * front_depth / scale,
            );
            lay_picture(
                ctx,
                &projection,
                one_over_farthest,
                &states,
                picture,
                at,
                [half_w, half_h],
            );
        }
        Ok(())
    })
}
