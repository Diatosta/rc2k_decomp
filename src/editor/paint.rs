//! Paint mode and the eyedropper. Paint: hold X and sweep the left button over the course; every
//! face the brush touches takes the chosen picture, the taken look, or a step more or less light,
//! and the whole sweep is one step to undo (nothing is changed until the button is let go; the
//! faces the brush has reached are lit meanwhile). Eyedropper: hold I and click a face to take its
//! look (picture with its repeat and mirror, how it lies, light, switches); the clicks that follow
//! give the ticked parts to the faces clicked, until Escape. The rules (which faces a brush
//! covers, what a look is and how it is given) are `rc2k_core::stage_edit::{paint, dropper}`; the
//! gifts themselves are made in `give`.

use super::give::{Gift, give};
use super::panel::{Screen, game_place};
use super::state::Editor;
use crate::input::held_keys::is_down;
use crate::platform::ffi::imgui::ui::{Condition, MouseButton, SliderFlags, Ui, WindowFlags};
use rc2k_core::stage_edit::dropper::{Parts, Taken};
use rc2k_core::stage_edit::image::{Point, UNIT, is_drawn};
use rc2k_core::stage_edit::light::LightEdit;
use rc2k_core::stage_edit::paint::{self as rules, FIRST_RADIUS, RADIUS, Stroke, Surface};
use rc2k_core::stage_edit::pick::pick;

/// The key held for painting, and for taking a look.
const PAINT_KEY: usize = super::run::key::X;
const TAKE_KEY: usize = super::run::key::I;

/// How much a Lighten or Darken stroke changes the light of a corner, from the least to the most
/// and at the start (of 255).
pub const LIGHT_STEP: std::ops::RangeInclusive<f32> = 1.0..=64.0;
const FIRST_LIGHT_STEP: f32 = 16.0;
/// How much a wheel notch changes the brush's radius (a share), and with Shift.
const NOTCH: f32 = 1.15;
const FINE_NOTCH: f32 = 1.03;
/// The ring's segments.
const RING: usize = 64;
/// The dot the face-only brush is drawn as, its radius in pixels.
const FACE_ONLY_DOT: f32 = 5.0;
const RING_COLOUR: [f32; 4] = [0.4, 0.9, 1.0, 0.95];
const STROKE_COLOUR: [f32; 4] = [1.0, 0.85, 0.2, 0.95];

/// What a stroke gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum What {
    /// The picture chosen in the Textures window.
    #[default]
    Picture,
    /// The look the eyedropper took (its ticked parts).
    Look,
    Lighten,
    Darken,
    /// Every corner of the faces set to the Light section's value.
    SetLight,
}

impl What {
    pub const ALL: [What; 5] = [
        What::Picture,
        What::Look,
        What::Lighten,
        What::Darken,
        What::SetLight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            What::Picture => "picture",
            What::Look => "taken look",
            What::Lighten => "lighten",
            What::Darken => "darken",
            What::SetLight => "set light",
        }
    }

    fn colour(self) -> [f32; 4] {
        match self {
            What::Picture => [0.3, 1.0, 0.3, 0.35],
            What::Look => [1.0, 0.55, 0.2, 0.35],
            What::Lighten => [1.0, 1.0, 0.5, 0.35],
            What::Darken => [0.3, 0.4, 1.0, 0.35],
            What::SetLight => [0.9, 0.9, 0.9, 0.35],
        }
    }
}

/// A brush put down on the face the mouse points at: where, in metres.
#[derive(Clone, Copy)]
struct Hover {
    face: u32,
    centre: [f64; 3],
}

/// A stroke in progress.
struct Going {
    what: What,
    faces: Stroke,
    last: [f64; 3],
}

/// Paint mode's and the eyedropper's settings, and what they hold while they are up.
pub struct PaintTool {
    pub what: What,
    pub radius: f32,
    pub light_step: f32,
    /// The parts of a look that are given.
    pub parts: Parts,
    /// The look taken last: the eyedropper gives it, paint's `Look` too.
    pub taken: Option<Taken>,
    /// The eyedropper is up: a click gives the look to the face clicked.
    pub armed: bool,
    /// The kinds of the taken look's two textures while the course is loaded again numbered
    /// otherwise: their places in the new table are found once it is loaded.
    renumbering: Option<[u32; 2]>,
    /// The window is shown.
    pub open: bool,
    going: Option<Going>,
    hover: Option<Hover>,
    /// What the hover was found for: the mouse, the course's revision and the brush's radius (the
    /// search runs over the whole course, so it is made again only when one of them changed).
    found_for: Option<([f32; 2], u32, f32)>,
    /// The faces the brush would touch where it hovers.
    preview: Vec<u32>,
}

impl Default for PaintTool {
    fn default() -> Self {
        Self {
            what: What::Picture,
            radius: FIRST_RADIUS,
            light_step: FIRST_LIGHT_STEP,
            parts: Parts::DEFAULT,
            taken: None,
            armed: false,
            renumbering: None,
            open: false,
            going: None,
            hover: None,
            found_for: None,
            preview: Vec::new(),
        }
    }
}

/// The course is loaded again numbered otherwise (a mod's program built it again, a stage was saved
/// and loaded from its file): a stroke and the hover are forgotten, and the taken look is kept by
/// its textures' kinds, which `find_taken_again` gives their places in the new table once it is
/// loaded. A look whose texture the table does not name is forgotten.
pub(super) fn renumbered(editor: &mut Editor) {
    let kinds = editor.paint.taken.and_then(|taken| {
        let kind = |texture: u16| match texture {
            0 => Some(0),
            _ => editor.texture_kind(usize::from(texture)),
        };
        Some([kind(taken.look.texture)?, kind(taken.look.second_texture)?])
    });
    let tool = &mut editor.paint;
    tool.going = None;
    tool.hover = None;
    tool.found_for = None;
    tool.preview.clear();
    tool.renumbering = kinds;
    if kinds.is_none() {
        tool.taken = None;
        tool.armed = false;
    }
}

/// The course loaded again: the taken look's textures are those of the kinds it had, in the new
/// table. Forgotten, and said, when the course no longer has one of them.
pub(super) fn find_taken_again(editor: &mut Editor) {
    let Some(kinds) = editor.paint.renumbering.take() else {
        return;
    };
    let Some(taken) = editor.paint.taken else {
        return;
    };
    // The picture's entry is found again with its own record when it has one (an entry of the
    // kind laid another way is another entry).
    let records = [taken.record, None];
    let slots: [Option<u16>; 2] = std::array::from_fn(|k| {
        rc2k_core::stage_edit::dropper::slot_of_entry(
            editor.texture_entries(),
            kinds[k],
            records[k],
        )
    });
    match slots {
        [Some(first), Some(second)] => {
            editor.paint.taken = Some(taken.with_textures(first, second));
        }
        _ => {
            editor.paint.taken = None;
            editor.paint.armed = false;
            editor.message = "the taken look is forgotten: the course built again has none of its textures (take it again)".to_owned();
        }
    }
}

/// Escape: a stroke is given up, or else the eyedropper is put down. True when it did something.
pub(super) fn escape(editor: &mut Editor) -> bool {
    if editor.paint.going.take().is_some() {
        editor.message = "stroke given up".to_owned();
        true
    } else if editor.paint.armed {
        editor.paint.armed = false;
        editor.message = "eyedropper put down".to_owned();
        true
    } else {
        false
    }
}

/// Whether a grab (G) is going, a face's or the Lines tool's, or a turn or a scale (R): the keys
/// (X the axis's) are then its own.
fn grabbing(editor: &Editor) -> bool {
    editor.grab.is_some()
        || super::line_grab::active(editor)
        || editor.objects.turning.is_some()
        || editor.turn_scale.is_some()
}

/// Whether another gesture of the mouse is going on that paint must leave alone.
fn busy(editor: &Editor) -> bool {
    grabbing(editor)
        || editor.drag.is_some()
        || super::lines::dragging(editor)
        || editor.boxing.is_some()
        || editor.sculpt.is_stroking()
        || editor.placing
        || editor.map.is_some()
        || editor.merge_open
}

/// The faces a brush may touch: drawn, there, not hidden in the view.
fn live(editor: &Editor, face: u32) -> bool {
    !editor.session.is_removed(face)
        && !editor.view_hidden.contains(&face)
        && editor.image.faces.get(face as usize).is_some_and(is_drawn)
}

/// The face under a place of the window and where its line of sight meets it (metres).
fn under(editor: &Editor, screen: &Screen, at: [f32; 2]) -> Option<Hover> {
    let ray = screen.projection.ray(game_place(screen, at))?;
    let hit = pick(&editor.image, &ray, |f| live(editor, f))
        .into_iter()
        .next()?;
    Some(Hover {
        face: hit.face,
        centre: std::array::from_fn(|k| ray.origin[k] + ray.direction[k] * hit.distance),
    })
}

/// Whether the wheel is the brush's this frame: X held for painting, the mouse over the course and
/// no other gesture going. The editor's own mouse work then leaves the wheel alone, so the camera
/// does not move while the radius changes.
pub(super) fn takes_wheel(ui: &Ui, editor: &Editor) -> bool {
    let (painting, _) = rc2k_core::stage_edit::dropper::paint_keys(
        is_down(PAINT_KEY),
        is_down(TAKE_KEY),
        ui.io().key_ctrl(),
        grabbing(editor),
    );
    painting && !busy(editor) && !ui.io().want_capture_mouse()
}

/// The mouse's part of the frame: the brush follows the mouse, the wheel sets its radius, a press
/// begins a stroke (X held), takes a look (I held) or gives it (the eyedropper up). True when the
/// frame's mouse work was taken here and the editor's own must not run.
pub(super) fn frame(ui: &Ui, screen: &Screen, editor: &mut Editor) -> bool {
    let (painting, taking) = rc2k_core::stage_edit::dropper::paint_keys(
        is_down(PAINT_KEY),
        is_down(TAKE_KEY),
        ui.io().key_ctrl(),
        grabbing(editor),
    );
    if (painting || taking) && !editor.paint.open {
        editor.paint.open = true;
    }
    if busy(editor) {
        editor.paint.hover = None;
        editor.paint.going = None;
        return false;
    }
    let at = ui.mouse_pos();
    let over_panel = ui.io().want_capture_mouse();
    refresh_hover(
        editor,
        screen,
        at,
        !over_panel && (painting || editor.paint.going.is_some()),
    );
    if editor.paint.going.is_some() {
        if ui.is_mouse_clicked(MouseButton::Right) {
            editor.paint.going = None;
            editor.message = "stroke given up".to_owned();
        } else if ui.is_mouse_down(MouseButton::Left) {
            follow(editor);
        } else {
            release(editor);
        }
        return true;
    }
    if over_panel {
        return false;
    }
    if painting {
        let notches =
            rc2k_core::stage_edit::wheel::steps(&mut editor.wheel_sum, ui.io().mouse_wheel());
        if notches != 0 {
            let step = if ui.io().key_shift() {
                FINE_NOTCH
            } else {
                NOTCH
            };
            editor.paint.radius = rules::wheel_radius(editor.paint.radius, notches, step);
            editor.message = format!("brush: {}", rules::radius_text(editor.paint.radius));
        }
        if ui.is_mouse_clicked(MouseButton::Left) {
            begin(editor);
            return true;
        }
        return false;
    }
    if ui.is_mouse_clicked(MouseButton::Left) && (taking || editor.paint.armed) {
        let Some(hover) = under(editor, screen, at) else {
            editor.refuse("nothing there: click a face");
            return true;
        };
        if taking {
            take(editor, hover.face);
        } else if let Some(taken) = editor.paint.taken {
            let parts = editor.paint.parts;
            if give(editor, &[hover.face], Gift::Look(Box::new(taken), parts)) {
                editor.message = format!("face {} has the look", hover.face);
            }
        }
        return true;
    }
    false
}

/// The brush's place and the faces it would touch there, found again when the mouse, the course
/// or the radius changed; none when `wanted` is false.
fn refresh_hover(editor: &mut Editor, screen: &Screen, at: [f32; 2], wanted: bool) {
    if !wanted {
        editor.paint.hover = None;
        editor.paint.found_for = None;
        editor.paint.preview.clear();
        return;
    }
    let key = (at, editor.course_revision, editor.paint.radius);
    if editor.paint.found_for == Some(key) {
        return;
    }
    editor.paint.found_for = Some(key);
    editor.paint.hover = under(editor, screen, at);
    editor.paint.preview = match editor.paint.hover {
        Some(hover) => {
            let surface = editor
                .image
                .faces
                .get(hover.face as usize)
                .and_then(|f| Surface::of(&editor.image, f));
            rules::brush_faces(
                &editor.image,
                hover.face,
                hover.centre,
                f64::from(editor.paint.radius),
                surface,
                |f| live(editor, f),
            )
        }
        None => Vec::new(),
    };
}

/// The look of face `face` taken; the eyedropper is up for the clicks that follow.
fn take(editor: &mut Editor, face: u32) {
    let Some(taken) = super::give::taken_of(editor, face) else {
        editor.refuse("not taken: that is not a drawn face");
        return;
    };
    editor.paint.taken = Some(taken);
    editor.paint.armed = true;
    editor.paint.open = true;
    // A look is taken to be given: paint (X) gives it from now on too, not the Textures window's
    // picture.
    editor.paint.what = What::Look;
    editor.message = format!(
        "look of face {face} taken: click faces or paint (X) to give it (Esc puts the eyedropper down)"
    );
}

/// A stroke begun at the brush; refused with the reason when what it gives is not there.
fn begin(editor: &mut Editor) {
    let Some(hover) = editor.paint.hover else {
        editor.refuse("not painted: point at a face");
        return;
    };
    let what = editor.paint.what;
    match what {
        What::Picture if editor.chosen_texture.is_none_or(|t| t == 0) => {
            editor.refuse("not painted: choose a picture in the Textures window, or take a look (hold I and click a face)");
            return;
        }
        What::Picture if editor.texture_target == super::over_ui::TextureTarget::Over => {
            editor.refuse(
                "not painted: paint gives the face's own picture: choose \"Face's picture\" in the Textures window",
            );
            return;
        }
        What::Look if editor.paint.taken.is_none() => {
            editor.refuse("not painted: take a look first (hold I and click a face)");
            return;
        }
        _ => {}
    }
    let mut going = Going {
        what,
        faces: Stroke::default(),
        last: hover.centre,
    };
    touch(editor, &mut going, hover.face, hover.centre);
    editor.paint.going = Some(going);
}

/// The brush put down at `centre` over `face`.
fn touch(editor: &Editor, going: &mut Going, face: u32, centre: [f64; 3]) {
    going.faces.touch(
        &editor.image,
        face,
        centre,
        f64::from(editor.paint.radius),
        |f| live(editor, f),
    );
}

/// The brush moved with the button held: put down along the way, so a quick sweep leaves no gaps.
fn follow(editor: &mut Editor) {
    let (Some(hover), Some(mut going)) = (editor.paint.hover, editor.paint.going.take()) else {
        return;
    };
    if hover.centre == going.last {
        // The brush has not moved: nothing new is under it.
        editor.paint.going = Some(going);
        return;
    }
    let face_only = rules::is_face_only(editor.paint.radius);
    let from = going.last;
    let length = (0..3)
        .map(|k| (hover.centre[k] - from[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    // A sphere is put down at half its radius apart; the face-only brush at the places between
    // two the mouse was seen at, a good deal fewer than a metre apart (and not too many).
    let gap = if face_only {
        rules::POINT_STEP
    } else {
        f64::from(editor.paint.radius) * 0.5
    };
    let most = if face_only {
        rules::MOST_POINTS
    } else {
        usize::MAX
    };
    let steps = ((length / gap).ceil().max(1.0) as usize).min(most);
    for n in 1..=steps {
        let t = n as f64 / steps as f64;
        let at = std::array::from_fn(|k| from[k] + (hover.centre[k] - from[k]) * t);
        if face_only && n < steps {
            going.faces.pass(&editor.image, at, |f| live(editor, f));
        } else {
            touch(editor, &mut going, hover.face, at);
        }
    }
    going.last = hover.centre;
    editor.message = format!(
        "painting {}: {} face(s) so far",
        going.what.name(),
        going.faces.faces().len()
    );
    editor.paint.going = Some(going);
}

/// The button let go: the faces the brush reached take what the stroke gives, as one step.
fn release(editor: &mut Editor) {
    let Some(going) = editor.paint.going.take() else {
        return;
    };
    let faces = going.faces.faces().to_vec();
    if faces.is_empty() {
        editor.message = "nothing painted".to_owned();
        return;
    }
    let gift = match going.what {
        What::Picture => Gift::Picture(editor.chosen_texture.unwrap_or_default()),
        What::Look => match editor.paint.taken {
            Some(taken) => Gift::Look(Box::new(taken), editor.paint.parts),
            None => return,
        },
        What::Lighten => Gift::Light(LightEdit::Step(editor.paint.light_step as i16)),
        What::Darken => Gift::Light(LightEdit::Step(-(editor.paint.light_step as i16))),
        What::SetLight => Gift::Light(LightEdit::Set(editor.light_value.clamp(0, 255) as u8)),
    };
    if give(editor, &faces, gift) {
        editor.message = format!("{} face(s) painted: {}", faces.len(), going.what.name());
    }
}

/// The brush's ring, and the faces it covers (a stroke's, or what the next press would take).
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    let tool = &editor.paint;
    let Some(hover) = tool.hover else {
        return;
    };
    let list = ui.get_background_draw_list();
    let (what, faces): (What, &[u32]) = match &tool.going {
        Some(going) => (going.what, going.faces.faces()),
        None => (tool.what, &tool.preview),
    };
    let fill = what.colour();
    for &face in faces {
        let Some(bytes) = editor.image.faces.get(face as usize) else {
            continue;
        };
        let corners: Vec<Option<[f32; 2]>> = editor
            .image
            .corners(bytes)
            .into_iter()
            .map(|p| screen.on_window(p))
            .collect();
        let triangle = |a: usize, b: usize, c: usize| {
            if let (Some(Some(a)), Some(Some(b)), Some(Some(c))) =
                (corners.get(a), corners.get(b), corners.get(c))
            {
                list.add_triangle(*a, *b, *c, fill).filled(true).build();
            }
        };
        triangle(0, 1, 2);
        if corners.len() == 4 {
            triangle(3, 2, 1);
        }
    }
    // The ring: a circle of the brush's radius in the plane of the face under it.
    let Some(face) = editor.image.faces.get(hover.face as usize) else {
        return;
    };
    let Some((u, v)) = plane_of(editor, face) else {
        return;
    };
    if rules::is_face_only(tool.radius) {
        // The face-only brush has no size: a dot where the mouse meets the face.
        if let Some(at) = screen.on_window(std::array::from_fn(|a| {
            (hover.centre[a] * f64::from(UNIT)) as i32
        })) {
            let colour = if tool.going.is_some() {
                STROKE_COLOUR
            } else {
                RING_COLOUR
            };
            list.add_circle(at, FACE_ONLY_DOT, colour)
                .thickness(2.0)
                .build();
        }
        return;
    }
    let radius = f64::from(tool.radius);
    let ring: Vec<[f32; 2]> = (0..=RING)
        .filter_map(|k| {
            let turn = k as f64 / RING as f64 * std::f64::consts::TAU;
            let (sin, cos) = rc2k_core::math::portable::sin_cos(turn);
            let place: Point = std::array::from_fn(|a| {
                ((hover.centre[a] + radius * (cos * u[a] + sin * v[a])) * f64::from(UNIT)) as i32
            });
            screen.on_window(place)
        })
        .collect();
    if ring.len() > 2 {
        let colour = if tool.going.is_some() {
            STROKE_COLOUR
        } else {
            RING_COLOUR
        };
        list.add_polyline(ring, colour).thickness(2.0).build();
    }
}

/// Two unit vectors that span the plane of a drawn face (metres).
fn plane_of(
    editor: &Editor,
    face: &rc2k_core::stage_edit::image::FaceBytes,
) -> Option<([f64; 3], [f64; 3])> {
    let c = editor.image.corners(face);
    if c.len() < 3 {
        return None;
    }
    let p = |i: usize| rc2k_core::stage_edit::pick::units(c[i]);
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let unit = |a: [f64; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        (l > 0.0).then(|| a.map(|v| v / l))
    };
    let u = unit(sub(p(1), p(0)))?;
    let w = sub(p(2), p(0));
    let n = unit([
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ])?;
    let v = [
        n[1] * u[2] - n[2] * u[1],
        n[2] * u[0] - n[0] * u[2],
        n[0] * u[1] - n[1] * u[0],
    ];
    Some((u, v))
}

/// The window of the two tools: what a stroke gives, the brush, and the look taken.
pub(super) fn window(ui: &Ui, editor: &mut Editor) {
    if !editor.paint.open {
        return;
    }
    let mut open = true;
    let [width, _] = ui.io().display_size();
    let size = ui.current_font_size();
    ui.window("Paint and eyedropper##edit_paint")
        .opened(&mut open)
        .flags(WindowFlags::ALWAYS_AUTO_RESIZE)
        .position(
            [(width - size * 28.0) / 2.0, size * 3.0],
            Condition::FirstUseEver,
        )
        .build(|| contents(ui, editor));
    if !open {
        editor.paint.open = false;
        editor.paint.armed = false;
    }
}

/// The taken look's pictures in words: the texture's place and kind, and the picture over it.
fn taken_picture(editor: &Editor, taken: &Taken) -> String {
    let named = |texture: u16| match editor.texture_kind(usize::from(texture)) {
        Some(kind) => format!("texture {texture} (kind {kind})"),
        None => format!("texture {texture}"),
    };
    format!(
        "Picture: {}; {}",
        named(taken.look.texture),
        match taken.look.second_texture {
            0 => "no picture over it".to_owned(),
            over => format!("over it {}", named(over)),
        }
    )
}

fn contents(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(ui.current_font_size() * 28.0);
    let picture_text = editor
        .paint
        .taken
        .map(|taken| taken_picture(editor, &taken))
        .unwrap_or_default();
    let in_mode = editor.program.is_some();
    let tool = &mut editor.paint;
    ui.text("Paint (hold X and sweep with the left button)");
    for what in What::ALL {
        if ui.radio_button_bool(format!("{}##paint_what", what.name()), tool.what == what) {
            tool.what = what;
        }
        ui.same_line();
    }
    ui.new_line();
    // Logarithmic: fine steps among the centimetres, coarse among the tens of metres; the far
    // left (0) is the brush that covers the face under it alone.
    if let Ok(slider) = ui
        .slider_config("Brush radius (m)##paint", *RADIUS.start(), *RADIUS.end())
        .flags(SliderFlags::LOGARITHMIC | SliderFlags::ALWAYS_CLAMP)
        .try_display_format("%.3f")
    {
        slider.build(&mut tool.radius);
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "The size of the brush circle, in metres: a sphere that covers the faces within its \
             radius of the place the mouse points at. The wheel sets it while X is held (Shift: \
             finer). At 0 the brush covers the face under the mouse alone, however small it is \
             (a kerb strip, a sliver).",
        );
    }
    ui.text_disabled(format!("Brush: {}", rules::radius_text(tool.radius)));
    if matches!(tool.what, What::Lighten | What::Darken) {
        ui.slider(
            "Light step##paint",
            *LIGHT_STEP.start(),
            *LIGHT_STEP.end(),
            &mut tool.light_step,
        );
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "How much each sweep lightens or darkens the corners (0 is dark, 255 full).",
            );
        }
    }
    if tool.what == What::SetLight {
        ui.slider("Light##paint_set", 0, 255, &mut editor.light_value);
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "The light every corner of the swept faces is set to (0 is dark, 255 full).",
            );
        }
    }
    ui.text_disabled(
        "The wheel sets the radius while X is held. A sweep keeps to faces of the kind it began on \
         (ground or walls), each face once; the right button or Escape gives it up; one undo takes it back.",
    );
    ui.separator();
    ui.text("Eyedropper (hold I and click a face)");
    match tool.taken {
        None => ui.text_disabled("No look taken yet."),
        Some(taken) => {
            ui.text(&picture_text);
            ui.text(format!("Lay: turned {}", taken.look.kind & 7));
            ui.text(format!(
                "Light: {}, {}, {}, {} at the corners",
                taken.lights[0], taken.lights[1], taken.lights[2], taken.lights[3]
            ));
            if taken.look.second_texture != 0 {
                ui.text(format!(
                    "Opacity of the picture over: {}, {}, {}, {} at the corners",
                    taken.opacity[0], taken.opacity[1], taken.opacity[2], taken.opacity[3]
                ));
            }
            ui.text(format!("Switches: {:#06x}", taken.look.switches));
            if taken.record.is_some() {
                ui.text_disabled("Its texture entry has a record of its own (repeat, mirror): it goes with the picture.");
            }
            if taken.corners.iter().any(Option::is_some) {
                ui.text_disabled(if in_mode {
                    "It has picture corners of its own: not given in a mod's mode (its document has no entry for them)."
                } else {
                    "It has picture corners of its own: they go with the picture and the lay."
                });
            }
            ui.text("Give:");
            ui.same_line();
            ui.checkbox(
                "picture (with its repeat and mirror)##give",
                &mut tool.parts.picture,
            );
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "Gives the faces the taken picture, with its repeat and mirror.",
                );
            }
            ui.checkbox("lay##give", &mut tool.parts.lay);
            if ui.is_item_hovered() {
                crate::editor::hint::tip(
                    ui,
                    "Gives the faces the taken look's lay: how the picture is turned.",
                );
            }
            ui.same_line();
            ui.checkbox("light##give", &mut tool.parts.light);
            if ui.is_item_hovered() {
                crate::editor::hint::tip(
                    ui,
                    "Gives the faces the taken look's light at their corners.",
                );
            }
            ui.same_line();
            ui.checkbox("switches##give", &mut tool.parts.switches);
            if ui.is_item_hovered() {
                crate::editor::hint::tip(
                    ui,
                    "Gives the faces the taken look's switches (solid, driveable, wet).",
                );
            }
            if taken.look.second_texture != 0 {
                ui.same_line();
                ui.checkbox("opacity##give", &mut tool.parts.opacity);
                if ui.is_item_hovered() {
                    crate::editor::hint::tip(
                        ui,
                        "Gives the faces the taken opacity of the picture over.",
                    );
                }
            }
            let selected: Vec<u32> = editor.selected.iter().copied().collect();
            if ui.button("Give to the selected faces") {
                let parts = editor.paint.parts;
                if give(editor, &selected, Gift::Look(Box::new(taken), parts)) {
                    editor.message = format!("{} face(s) have the look", selected.len());
                }
            }
            if ui.is_item_hovered() {
                crate::editor::hint::tip(
                    ui,
                    "Gives the ticked parts of the taken look to the selected faces. One undo step.",
                );
            }
            ui.same_line();
            if editor.paint.armed {
                if ui.button("Put the eyedropper down (Esc)") {
                    editor.paint.armed = false;
                }
            } else {
                if ui.button("Click faces to give it") {
                    editor.paint.armed = true;
                }
                if ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        "Then each face you click gets the ticked parts of the look.",
                    );
                }
            }
        }
    }
}
