//! "Make the map" (the Stage details window): the stage seen from above as the game's own maps are
//! drawn (`rc2k_core::stage_edit::top_view`), made once and kept two ways, as the game keeps its
//! own: the race's minimap (`map.sq`) and the stage page's picture (`menu.png`), which is that same
//! map fitted to the page with a fading edge. Both are shown first and written into the stage's
//! folder in the mod when the player says so; a file the stage already has is replaced only after
//! the player agrees. Nothing is made unless the button is pressed.

use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::{
    Context, Key, ManagedTextureId, OwnedTextureData, TextureFormat, TextureRegion,
    TextureSubresource, Ui, WindowFlags,
};
use crate::race::owner::Race;
use rc2k_core::mods::stage;
use rc2k_core::stage_edit::check::{CHECK, FIRST, TIMED, route};
use rc2k_core::stage_edit::describe::Class;
use rc2k_core::stage_edit::image::{CHAIN, UNIT, dword};
use rc2k_core::stage_edit::menu_picture;
use rc2k_core::stage_edit::route_map::{self, Land, RouteDrawn};
use rc2k_core::stage_edit::stage_save::map_key;
use rc2k_core::stage_edit::top_view::{Material, Patch};
use std::cell::RefCell;

/// The side of the preview's texture, in texels.
const SIDE: u32 = 1024;
/// What the menu picture's preview is laid over where the picture lets the page show: the dark
/// blue of the page's own map of the country.
const PAGE: [u8; 3] = [22, 34, 96];
/// The word at which a checkpoint marker keeps the place it has on the map picture.
const WORDS: usize = 0x2C;

/// The two files written, in the stage's folder.
const FILES: [&str; 2] = [stage::MENU_PICTURE, stage::MAP];

/// A picture made and waiting for the player's answer.
struct Made {
    stage: String,
    /// The page's picture and the minimap, as files.
    page: Vec<u8>,
    map: Vec<u8>,
    /// The preview's size in texels.
    size: [u32; 2],
    /// The files the stage's folder already has.
    replaces: Vec<&'static str>,
}

/// The window's state in an editor.
#[derive(Default)]
pub struct State {
    /// A button was pressed: the run loop shows the working message, then makes the picture.
    pub ask: bool,
    /// The working message is up (a frame is drawn with it before the picture is made, which
    /// takes seconds on a big stage).
    working: bool,
    made: Option<Made>,
}

/// What the stage is seen from above as: its faces and route.
struct Gathered {
    patches: Vec<Patch>,
    /// The lines of the road lines: the side roads and the main road under the route.
    roads: Vec<Vec<[f64; 2]>>,
    route: Vec<[f64; 2]>,
    timed: Vec<[f64; 2]>,
    /// The route's markers that carry a place on the map picture.
    anchors: Vec<([f64; 2], [u16; 2])>,
}

fn gather(race: &Race, editor: &Editor) -> Result<Gathered, String> {
    let unit = f64::from(UNIT);
    let xz =
        |p: rc2k_core::stage_edit::image::Point| [f64::from(p[0]) / unit, f64::from(p[2]) / unit];
    let mut patches = Vec::new();
    for (n, face) in editor.image.faces.iter().enumerate() {
        if editor.session.is_removed(n as u32) {
            continue;
        }
        let Some(seen) = super::overview::seen(editor, face, &mut |face| {
            super::run::first_surface(race, face)
        }) else {
            continue;
        };
        if !matches!(seen.class, Class::Road | Class::Ground | Class::Scenery) {
            continue;
        }
        let is_road = seen.class == Class::Road;
        let material = seen
            .surface
            .map_or(Material::Other, |s| Material::of_surface(s, is_road));
        let count = seen.count;
        let mut corners = [[0.0; 2]; 4];
        let mut heights = [0.0; 4];
        for (k, p) in seen.corners[..count].iter().enumerate() {
            corners[k] = xz(*p);
            heights[k] = f64::from(p[1]) / unit;
        }
        let height = seen.height;
        patches.push(Patch {
            corners,
            count,
            material,
            height,
            heights,
        });
    }
    let roads = super::lines::road_lines(editor)
        .into_iter()
        .map(|line| {
            line.points
                .iter()
                .map(|p| [f64::from(p.x) / 1000.0, f64::from(p.z) / 1000.0])
                .collect()
        })
        .collect();
    let chain = route(&editor.image, CHAIN);
    let mut places = Vec::new();
    let (mut timed, mut anchors) = (Vec::new(), Vec::new());
    for n in chain {
        let face = &editor.image.faces[n as usize];
        let Some(point) = editor.image.points.get(dword(face, 4) as usize) else {
            continue;
        };
        let at = xz(*point);
        places.push(at);
        if face[CHECK] == FIRST || face[CHECK] == TIMED {
            timed.push(at);
        }
        let words = [
            u16::from_le_bytes([face[WORDS], face[WORDS + 1]]),
            u16::from_le_bytes([face[WORDS + 2], face[WORDS + 3]]),
        ];
        if words != [0, 0] {
            anchors.push((at, words));
        }
    }
    if places.len() < 2 {
        return Err("the stage has no route to draw (a stage needs its route markers)".to_owned());
    }
    Ok(Gathered {
        patches,
        roads,
        route: places,
        timed,
        anchors,
    })
}

/// The map made for the stage, and kept for the player's answer. Called by the run loop after the
/// button asked.
pub(super) fn make(race: &Race, editor: &mut Editor) {
    if std::mem::take(&mut editor.pictures.ask) {
        // The message is drawn in this iteration's frame; the picture is made in the next.
        editor.pictures.working = true;
        return;
    }
    if !std::mem::take(&mut editor.pictures.working) {
        return;
    }
    match try_make(race, editor) {
        Ok(made) => editor.pictures.made = Some(made),
        Err(why) => {
            editor.message = format!("the map was not made: {why}");
            crate::program_log::log(&format!("editor: {}", editor.message));
        }
    }
}

/// The remote driver's way of pressing the button: the map made, and written at once when `save`
/// (else left on the question). The answer says what happened.
#[cfg(feature = "remote")]
pub(super) fn remote(race: &Race, editor: &mut Editor, save: bool) -> String {
    let made = match try_make(race, editor) {
        Ok(made) => made,
        Err(why) => return format!("not made: {why}"),
    };
    let note = format!(
        "made: menu.png {} bytes, map.sq {} bytes (replaces {:?})",
        made.page.len(),
        made.map.len(),
        made.replaces
    );
    if !save {
        editor.pictures.made = Some(made);
        return note;
    }
    match write(editor, made) {
        Ok(()) => format!("saved: {note}"),
        Err(why) => format!("not saved: {why}"),
    }
}

/// Writes the two files into the stage's folder. The minimap is the stage's from then on: a save
/// does not put the plain one of the roads' build over it.
fn write(editor: &mut Editor, made: Made) -> Result<(), String> {
    super::save::save_stage_files(
        &editor.mod_id,
        &made.stage,
        &[(stage::MENU_PICTURE, &made.page), (stage::MAP, &made.map)],
    )?;
    let key = map_key(editor.session.lines(), editor.session.junctions());
    let place = super::save_job::place_of(&editor.mod_id, &made.stage);
    editor.maps.drawn(&place, key, made.map.into());
    Ok(())
}

fn try_make(race: &Race, editor: &Editor) -> Result<Made, String> {
    let Target::Stage(stage) = &editor.target else {
        return Err("only a stage of a mod keeps one: make the stage first".to_owned());
    };
    let name = stage.name.clone();
    let found = gather(race, editor)?;
    let frame = route_map::frame_from_markers(&found.anchors).ok_or(
        "the stage's route carries no places on a map (only a stage made from a road line has them)",
    )?;
    let drawn = RouteDrawn {
        route: &found.route,
        timed: &found.timed,
    };
    let land = Land {
        patches: &found.patches,
        roads: &found.roads,
    };
    let made = route_map::picture_with_land(&frame, &drawn, &land).map_err(|e| e.0)?;
    let picture = menu_picture::render(&made.page).ok_or("the map has no tile")?;
    let mut replaces = Vec::new();
    for file in FILES {
        if super::save::stage_file_exists(&editor.mod_id, &name, file)? {
            replaces.push(file);
        }
    }
    let (width, height, rgba) = over_page(&picture);
    STORE.with_borrow_mut(|store| store.pending = Some((width, height, rgba)));
    Ok(Made {
        stage: name,
        page: menu_picture::png_of(&picture).map_err(|e| e.0)?,
        map: made.file,
        size: [width, height],
        replaces,
    })
}

/// The menu picture laid on the page's blue as the page lays it, as texels.
fn over_page(picture: &rc2k_core::programs::route_picture::RoutePicture) -> (u32, u32, Vec<u8>) {
    let mut rgba = Vec::with_capacity(picture.pixels.len() * 4);
    for (&pixel, &alpha) in picture.pixels.iter().zip(&picture.alpha) {
        let a = u32::from(alpha);
        for (k, under) in PAGE.iter().enumerate() {
            let over = (pixel >> (16 - 8 * k)) & 0xFF;
            rgba.push(((u32::from(*under) * (255 - a) + over * a + 127) / 255) as u8);
        }
        rgba.push(255);
    }
    (picture.width as u32, picture.height as u32, rgba)
}

#[derive(Default)]
struct Store {
    texture: Option<ManagedTextureId>,
    pending: Option<(u32, u32, Vec<u8>)>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

/// The preview put into its texture (called between frames).
pub fn feed(context: &mut Context) {
    let Some((width, height, pixels)) = STORE.with_borrow_mut(|store| store.pending.take()) else {
        return;
    };
    let texture = match STORE.with_borrow(|store| store.texture) {
        Some(texture) => texture,
        None => {
            let blank = vec![0u8; SIDE as usize * SIDE as usize * 4];
            let Ok(made) = OwnedTextureData::from_pixels(TextureFormat::RGBA32, SIDE, SIDE, &blank)
                .inspect_err(|e| {
                    crate::program_log::log(&format!("editor: the preview's texture: {e}"));
                })
            else {
                return;
            };
            let id = context.register_texture(made);
            STORE.with_borrow_mut(|store| store.texture = Some(id));
            id
        }
    };
    let region = match TextureRegion::new(0, 0, width, height) {
        Ok(region) => region,
        Err(e) => {
            crate::program_log::log(&format!(
                "editor: the preview of {width} x {height} is not stored: {e}"
            ));
            return;
        }
    };
    let update = TextureSubresource::new(region, width as usize * 4, &pixels);
    if let Err(e) = context.try_with_texture_mut(texture, |mut t| t.update_subresource(update)) {
        crate::program_log::log(&format!("editor: the preview is not stored: {e}"));
    }
}

/// The texture forgotten: the debug UI's context it was made in is gone.
pub fn forget() {
    STORE.with_borrow_mut(|store| *store = Store::default());
}

/// The question that shows the picture made: write it into the mod, or leave it. Run with the
/// editor's other popups.
pub(super) fn question(ui: &Ui, editor: &mut Editor) {
    working(ui, editor);
    const TITLE: &str = "The picture made";
    if editor.pictures.made.is_some() && !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    let mut save = false;
    let mut leave = false;
    let shown = STORE.with_borrow(|store| store.texture);
    let made = editor.pictures.made.as_ref();
    ui.modal_popup(TITLE, || {
        let Some(made) = made else {
            ui.close_current_popup();
            return;
        };
        ui.text(format!(
            "The map of the stage {}: the stage page's picture (the race's minimap is this same map).",
            made.stage
        ));
        let room = ui.text_line_height() * 22.0;
        let fit = (room / made.size[1] as f32).min(room / made.size[0] as f32);
        let size = [made.size[0] as f32 * fit, made.size[1] as f32 * fit];
        let at = ui.cursor_screen_pos();
        ui.dummy(size);
        if let Some(texture) = shown {
            ui.get_window_draw_list().add_image(
                texture,
                at,
                [at[0] + size[0], at[1] + size[1]],
                [0.0, 0.0],
                [
                    made.size[0] as f32 / SIDE as f32,
                    made.size[1] as f32 / SIDE as f32,
                ],
                [1.0; 4],
            );
        }
        if !made.replaces.is_empty() {
            ui.text_colored(
                [1.0, 0.8, 0.35, 1.0],
                format!(
                    "The stage already has {}: saving replaces {}.",
                    made.replaces.join(" and "),
                    if made.replaces.len() == 1 { "it" } else { "them" }
                ),
            );
        }
        if ui.button(if made.replaces.is_empty() {
            "Save it in the mod"
        } else {
            "Replace them"
        }) {
            save = true;
        }
        ui.same_line();
        if ui.button("Leave it") || ui.is_key_pressed(Key::Escape) {
            leave = true;
        }
        if save || leave {
            ui.close_current_popup();
        }
    });
    if editor.pictures.made.is_some() && !save && !leave && !ui.is_popup_open(TITLE) {
        leave = true;
    }
    if !(save || leave) {
        return;
    }
    let Some(made) = editor.pictures.made.take() else {
        return;
    };
    if leave {
        return;
    }
    let name = made.stage.clone();
    editor.message = match write(editor, made) {
        Ok(()) => format!("the map of {name} saved in mods/{}", editor.mod_id),
        Err(why) => format!("the map was not saved: {why}"),
    };
    crate::program_log::log(&format!("editor: {}", editor.message));
}

/// The message that stands while the map is being made (the editor does not answer meanwhile).
fn working(ui: &Ui, editor: &Editor) {
    const TITLE: &str = "Making the map";
    if editor.pictures.working && !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    let flags = WindowFlags::NO_SAVED_SETTINGS | WindowFlags::ALWAYS_AUTO_RESIZE;
    if let Some(_open) = ui.begin_modal_popup_config(TITLE).flags(flags).begin() {
        if editor.pictures.working {
            ui.text("Making the map of the stage: drawing it from above, a moment.");
        } else {
            ui.close_current_popup();
        }
    }
}
