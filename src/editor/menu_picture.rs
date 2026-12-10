//! "Make the menu picture" and "Make the minimap" (the Stage details window): the stage seen from
//! above as the game's own stage maps are drawn (`rc2k_core::stage_edit::top_view`), made into the
//! picture the stage page shows (`menu.png`) or the route map the race draws in its corner
//! (`map.sq`), shown first, and written into the stage's folder in the mod when the player says
//! so. A file the stage already has is replaced only after the player agrees. Nothing is made
//! unless the button is pressed.

use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::{
    Context, Key, ManagedTextureId, OwnedTextureData, TextureFormat, TextureRegion,
    TextureSubresource, Ui,
};
use crate::race::owner::Race;
use rc2k_core::mods::stage;
use rc2k_core::stage_edit::check::{CHECK, FIRST, TIMED, route};
use rc2k_core::stage_edit::describe::{Class, classify};
use rc2k_core::stage_edit::image::{CHAIN, UNIT, dword, is_drawn};
use rc2k_core::stage_edit::menu_picture::{self, Scene};
use rc2k_core::stage_edit::route_map::{self, RouteDrawn};
use rc2k_core::stage_edit::top_view::{Material, Patch, Raster, View};
use std::cell::RefCell;

/// The side of the preview's texture, in texels.
const SIDE: u32 = 1024;
/// What the menu picture's preview is laid over where the picture lets the page show: the dark
/// blue of the page's own map of the country.
const PAGE: [u8; 3] = [22, 34, 96];
/// The word at which a checkpoint marker keeps the place it has on the map picture.
const WORDS: usize = 0x2C;

/// Which of the two files is being made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Menu,
    Minimap,
}

impl Kind {
    fn file(self) -> &'static str {
        match self {
            Kind::Menu => stage::MENU_PICTURE,
            Kind::Minimap => stage::MAP,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Menu => "menu picture",
            Kind::Minimap => "minimap",
        }
    }
}

/// A picture made and waiting for the player's answer.
struct Made {
    kind: Kind,
    stage: String,
    bytes: Vec<u8>,
    /// The preview's size in texels.
    size: [u32; 2],
    /// The stage's folder already has the file.
    replaces: bool,
}

/// The window's state in an editor.
#[derive(Default)]
pub struct State {
    /// A button was pressed: the run loop makes the picture.
    pub ask: Option<Kind>,
    made: Option<Made>,
}

/// What the stage is seen from above as: its faces and route.
struct Gathered {
    patches: Vec<Patch>,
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
        if editor.session.is_removed(n as u32) || !is_drawn(face) {
            continue;
        }
        let shown = editor.shown_corners(face);
        if shown.len() < 3 {
            continue;
        }
        let surface = super::run::first_surface(race, face);
        let class = classify(&editor.image, face, surface);
        let is_road = class == Class::Road;
        if !matches!(class, Class::Road | Class::Ground | Class::Scenery) {
            continue;
        }
        let material = surface.map_or(Material::Other, |s| Material::of_surface(s, is_road));
        let count = shown.len().min(4);
        let mut corners = [[0.0; 2]; 4];
        for (k, p) in shown[..count].iter().enumerate() {
            corners[k] = xz(*p);
        }
        let height = shown.iter().map(|p| f64::from(p[1])).sum::<f64>() / shown.len() as f64 / unit;
        patches.push(Patch {
            corners,
            count,
            material,
            height,
        });
    }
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
        route: places,
        timed,
        anchors,
    })
}

/// The picture or map made for the stage, and kept for the player's answer. Called by the run loop
/// after a button asked.
pub(super) fn make(race: &Race, editor: &mut Editor) {
    let Some(kind) = editor.pictures.ask.take() else {
        return;
    };
    match try_make(race, editor, kind) {
        Ok(made) => editor.pictures.made = Some(made),
        Err(why) => {
            editor.message = format!("the {} was not made: {why}", kind.name());
            crate::program_log::log(&format!("editor: {}", editor.message));
        }
    }
}

/// The remote driver's way of pressing a button: the picture made, and written at once when `save`
/// (else left on the question). The answer says what happened.
// Only the remote driver's probe calls it, and a build without the `remote` feature has no probe.
#[cfg_attr(not(feature = "remote"), allow(dead_code))]
pub(super) fn remote(race: &Race, editor: &mut Editor, kind: Kind, save: bool) -> String {
    let made = match try_make(race, editor, kind) {
        Ok(made) => made,
        Err(why) => return format!("not made: {why}"),
    };
    if !save {
        let note = format!(
            "made, {} bytes (replaces: {})",
            made.bytes.len(),
            made.replaces
        );
        editor.pictures.made = Some(made);
        return note;
    }
    match super::save::save_stage_file(&editor.mod_id, &made.stage, made.kind.file(), &made.bytes) {
        Ok(()) => format!("saved {} bytes as {}", made.bytes.len(), kind.file()),
        Err(why) => format!("not saved: {why}"),
    }
}

fn try_make(race: &Race, editor: &Editor, kind: Kind) -> Result<Made, String> {
    let Target::Stage(stage) = &editor.target else {
        return Err("only a stage of a mod keeps one: make the stage first".to_owned());
    };
    let name = stage.name.clone();
    let found = gather(race, editor)?;
    let (bytes, preview) = match kind {
        Kind::Menu => {
            let scene = Scene {
                patches: &found.patches,
                route: &found.route,
                timed: &found.timed,
            };
            let picture = menu_picture::render(&scene).ok_or("the stage has nothing to draw")?;
            let png = menu_picture::png_of(&picture);
            (png, over_page(&picture))
        }
        Kind::Minimap => {
            let frame = route_map::frame_from_markers(&found.anchors).ok_or(
                "the stage's route carries no places on a map (only a stage made from a road line has them)",
            )?;
            let drawn = RouteDrawn {
                route: &found.route,
                timed: &found.timed,
            };
            let file =
                route_map::picture_with_land(&frame, &drawn, &found.patches).map_err(|e| e.0)?;
            let preview = minimap_preview(&frame, &found, &drawn)?;
            (file, preview)
        }
    };
    let replaces = super::save::stage_file_exists(&editor.mod_id, &name, kind.file())?;
    let size = [preview.0, preview.1];
    STORE.with_borrow_mut(|store| store.pending = Some(preview));
    Ok(Made {
        kind,
        stage: name,
        bytes,
        size,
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

/// The minimap's land and route in a picture small enough for the preview texture, the map's own
/// scale halved as often as it takes.
fn minimap_preview(
    frame: &route_map::MapFrame,
    found: &Gathered,
    drawn: &RouteDrawn,
) -> Result<(u32, u32, Vec<u8>), String> {
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in drawn.route {
        let px = frame.pixel(*p);
        for k in 0..2 {
            low[k] = low[k].min(px[k]);
            high[k] = high[k].max(px[k]);
        }
    }
    let margin = 40.0;
    let origin = [low[0] - margin, low[1] - margin];
    let size = [
        (high[0] - low[0] + 2.0 * margin).ceil() as usize,
        (high[1] - low[1] + 2.0 * margin).ceil() as usize,
    ];
    let shrink = size[0].max(size[1]).div_ceil(SIDE as usize).max(1);
    // The route is drawn at the map's own scale; the preview shows it as it is, then is shrunk.
    let mut raster = Raster::filled(size, [214, 222, 178]);
    let view = View::of_frame(frame, origin);
    raster.patches(&view, &found.patches);
    raster.route(&view, drawn.route, drawn.timed);
    let (w, h) = (size[0] / shrink, size[1] / shrink);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 3];
            for dy in 0..shrink {
                for dx in 0..shrink {
                    let p = raster.rgb[(y * shrink + dy) * size[0] + x * shrink + dx];
                    for k in 0..3 {
                        sum[k] += u32::from(p[k]);
                    }
                }
            }
            let n = (shrink * shrink) as u32;
            rgba.extend_from_slice(&[
                (sum[0] / n) as u8,
                (sum[1] / n) as u8,
                (sum[2] / n) as u8,
                255,
            ]);
        }
    }
    if w == 0 || h == 0 {
        return Err("the route is too small to draw".to_owned());
    }
    Ok((w as u32, h as u32, rgba))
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
    let Ok(region) = TextureRegion::new(0, 0, width, height) else {
        return;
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
            "The {} of the stage {} as the game draws its maps.",
            made.kind.name(),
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
        if made.replaces {
            ui.text_colored(
                [1.0, 0.8, 0.35, 1.0],
                format!(
                    "The stage already has a {}: saving replaces it.",
                    made.kind.name()
                ),
            );
        }
        if ui.button(if made.replaces {
            "Replace it"
        } else {
            "Save it in the mod"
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
    editor.message = match super::save::save_stage_file(
        &editor.mod_id,
        &made.stage,
        made.kind.file(),
        &made.bytes,
    ) {
        Ok(()) => format!(
            "the {} of {} saved in mods/{}",
            made.kind.name(),
            made.stage,
            editor.mod_id
        ),
        Err(why) => format!("the {} was not saved: {why}", made.kind.name()),
    };
    crate::program_log::log(&format!("editor: {}", editor.message));
}
