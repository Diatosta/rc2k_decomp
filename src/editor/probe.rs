//! Questions a test driver (`tools/remote.py editorcam`, `editorat`, `editorcorner`, `editorinfo`)
//! asks of the open editor: where the camera is put, where a place or a point is on the window,
//! what is picked. A request waits for the editor's next frame, which answers it with the window's
//! pixels in hand.

use super::panel::Screen;
use super::state::{Editor, Mode, Tool};
use crate::owners::Owners;
use rc2k_core::race::faces::{second_texture_of, texture_of};
use rc2k_core::stage_edit::image::{UNIT, is_drawn};
use rc2k_core::stage_edit::lines::Spec;
use rc2k_core::stage_edit::pick::Ray;
use std::sync::Mutex;

/// The texture kinds a program's fade sheets give, and the most faces `fades` lists.
const FADE_KINDS: u32 = 16000;
const MOST_FADES_LISTED: usize = 12;
/// The most objects `objects` lists.
const MOST_OBJECTS_LISTED: usize = 12;
/// The most faces `pick` lists.
const MOST_PICKS: usize = 8;
/// The height (metres) the ray of `below` starts at.
const BELOW_FROM: f64 = 2000.0;

/// What is asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// The camera put at a place (metres), looking along a yaw and pitch (degrees).
    Camera {
        place: [f64; 3],
        yaw: f64,
        pitch: f64,
    },
    /// Where a place (metres) is on the window.
    At([f64; 3]),
    /// Where a point of the course is on the window.
    Point(u32),
    /// The view's ray through a place of the window (its pixels): where it starts and which way it
    /// goes (metres), for a measuring tool that casts it against a course.
    Ray([f64; 2]),
    /// The faces the view's ray through a place of the window (its pixels) meets, nearest first:
    /// each one's number, class, type byte, switches and the place it is met at (metres).
    Pick([f64; 2]),
    /// The drawn faces with a corner within a radius of a place (x and z, radius, metres): how
    /// many, and the first few with their class and height range.
    Near([f64; 3]),
    /// The gaps in red within a radius of a place (x and z, radius, metres), as the editor finds
    /// them: the face, and the ends of each stretch.
    Gaps([f64; 3]),
    /// The pairs of faces lying on each other within a radius of a place (x and z, radius,
    /// metres), or over the whole course (`None`), as the editor finds them: how many, how long
    /// the search took, and the first few pairs.
    Overlaps(Option<[f64; 3]>),
    /// The faces a ray straight down meets at a place (x and z, metres), as `Pick` lists them.
    Below([f64; 2]),
    /// A face's corners: each point's number, place (metres) and place on the window.
    Face(u32),
    /// The faces of a texture fade of a built course: those with a fade sheet's texture (a kind
    /// of 16000 and up) for a texture or a second texture, and those with a second picture whose
    /// opacity is between none and all at one of the corners (a blend along the road): how many,
    /// and the first few with their centres (metres).
    Fades,
    /// The first car: its place (metres), heading, pitch and roll (degrees).
    Car,
    /// The first car's engine sound: how far it is heard from and how loud.
    Sound,
    /// The editor's state in a line or two.
    Info,
    /// The map window opened (`Some(true)`) or closed, and what it holds: where its picture lies
    /// on the window (pixels), the view, the camera's place on it.
    Map(Option<bool>),
    /// A picture made as its button does, and written at once when asked.
    MakePicture(bool),
    /// The stage's measure with the game's driver: started, stopped or asked how it stands.
    Measure(super::measure_ui::Ask),
    /// The camera put behind a checkpoint of the route, looking along the route, for the sections'
    /// preview; the answer is where the checkpoint is (metres).
    Checkpoint(u32),
    /// The sections the editor holds and the checkpoint the camera is at (no words), or a change
    /// of the selected section's look as its window makes it (`sections_ui::remote`).
    Sections(Vec<String>),
    /// The pace notes the editor holds (no words), or a change of them, an undo or a redo
    /// (`pace_notes::remote`).
    Pace(Vec<String>),
    /// The Stage details: told, a field typed, or their Save pressed.
    Details(Vec<String>),
    /// The Repair window: what is wrong told, or a button of it pressed.
    Repair(Vec<String>),
    /// A copy of the open stage made as a new stage of the mod with this folder name, as the New
    /// stage form's Create does.
    NewStage(String),
    /// The texture put on the selected faces, as a click on it in the browser does.
    Put(u16),
    /// What the next texture put goes on: the faces' own picture or the picture over it (the
    /// browser's two radio buttons).
    Target(super::over_ui::TextureTarget),
    /// A texture of the game chosen by its kind, as a click on it in the browser does (a texture the
    /// course's table lacks is added to it first).
    Choose(u32),
    /// A picture file added to the stage as a texture, as the browser's "Add it as a texture" does
    /// (the texture chosen last is what it is like).
    AddPicture(String),
    /// A picture a mod adds, by its id, added as the browser's "Add it as a texture" does (made like
    /// the texture chosen last, with the surface the mod names for it).
    AddAsset(String),
    /// The Picture section's button pressed for the selected faces (`turn-left`, `turn-right`,
    /// `flip-along`, `flip-across`, `lay-along`, `from-above`, `repeat-2`, `repeat-half`, `mirror-across`, `mirror-across-off`,
    /// `mirror-up-down`, `mirror-up-down-off`,
    /// `shift-left`, `shift-right`, `shift-up`, `shift-down`).
    Picture(String),
    /// The New object tool up, with the object of this kind chosen (as a click on its picture).
    Object(u32),
    /// The Lines tool up, with line `id` the line being edited (as a click on it in the outliner);
    /// Enter then applies it.
    Line(u32),
    /// Point `n` (from 1) of the line being edited chosen, alone.
    /// The points of a line chosen: the first (1-based) and the last of the run when there is one.
    LinePoint(usize, Option<usize>),
    /// The chosen point's section started, or its Pick... button of this name pressed
    /// (`section`, or `pick section-verge`, `pick line-road`, ...).
    LineButton(String),
    /// The objects standing on the course: face, kind, turn (degrees), place (metres) and where
    /// on the window; the nearest to the camera first, of one kind when it is given.
    Objects(Option<u32>, usize),
    /// The scene's object slot: the kind loaded into it and how many faces its model has.
    Slot(u32),
    /// The scene's faces against the editor's: how many show another look (type, textures, switches,
    /// lights, opacities) or other corners than the editor's image has, and the first few.
    Scene,
    /// Whether the next second phase is shown by a new scene whatever it did (a test of that path).
    ForceNewScene(bool),
    /// The Sculpt tool's Bumps stroke up and its settings set (`sculpt_bumps::probe`).
    Bumps(Vec<String>),
}

static ASKED: Mutex<Option<(String, Request)>> = Mutex::new(None);
static ANSWER: Mutex<Option<(String, String)>> = Mutex::new(None);

fn lock<T>(cell: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    cell.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Asks the editor, which answers at its next frame (`answered`). The driver runs on the thread
/// that draws the frames, so the question cannot wait for its answer.
pub fn ask(id: &str, request: Request) -> Result<(), String> {
    if !super::state::active() {
        return Err("the editor is not open".to_owned());
    }
    *lock(&ASKED) = Some((id.to_owned(), request));
    Ok(())
}

/// The answer to the last question, once the editor has given it: the question's id and the words.
pub fn answered() -> Option<(String, String)> {
    lock(&ANSWER).take()
}

/// The request put in words by the driver's command line: `cam X Y Z YAW PITCH`, `at X Y Z`,
/// `point N`, `info`.
pub fn parse(words: &[&str]) -> Result<Request, String> {
    let numbers = |from: usize, count: usize| -> Result<Vec<f64>, String> {
        let list: Vec<f64> = words
            .iter()
            .skip(from)
            .map(|w| w.parse::<f64>().map_err(|_| format!("{w} is not a number")))
            .collect::<Result<_, _>>()?;
        if list.len() == count {
            Ok(list)
        } else {
            Err(format!("{count} numbers expected"))
        }
    };
    match words.first().copied() {
        Some("cam") => {
            let n = numbers(1, 5)?;
            Ok(Request::Camera {
                place: [n[0], n[1], n[2]],
                yaw: n[3],
                pitch: n[4],
            })
        }
        Some("at") => {
            let n = numbers(1, 3)?;
            Ok(Request::At([n[0], n[1], n[2]]))
        }
        Some("ray") => {
            let n = numbers(1, 2)?;
            Ok(Request::Ray([n[0], n[1]]))
        }
        Some("pick") => {
            let n = numbers(1, 2)?;
            Ok(Request::Pick([n[0], n[1]]))
        }
        Some("near") => {
            let n = numbers(1, 3)?;
            Ok(Request::Near([n[0], n[1], n[2]]))
        }
        Some("gaps") => {
            let n = numbers(1, 3)?;
            Ok(Request::Gaps([n[0], n[1], n[2]]))
        }
        Some("overlaps") => {
            if words.get(1) == Some(&"all") {
                return Ok(Request::Overlaps(None));
            }
            let n = numbers(1, 3)?;
            Ok(Request::Overlaps(Some([n[0], n[1], n[2]])))
        }
        Some("below") => {
            let n = numbers(1, 2)?;
            Ok(Request::Below([n[0], n[1]]))
        }
        Some("point") => words
            .get(1)
            .and_then(|w| w.parse().ok())
            .map(Request::Point)
            .ok_or_else(|| "a point's number expected".to_owned()),
        Some("face") => words
            .get(1)
            .and_then(|w| w.parse().ok())
            .map(Request::Face)
            .ok_or_else(|| "a face's number expected".to_owned()),
        Some("fades") => Ok(Request::Fades),
        Some("sound") => Ok(Request::Sound),
        Some("car") => Ok(Request::Car),
        Some("info") => Ok(Request::Info),
        Some("map") => match words.get(1).copied() {
            None => Ok(Request::Map(None)),
            Some("open") => Ok(Request::Map(Some(true))),
            Some("close") => Ok(Request::Map(Some(false))),
            Some(other) => Err(format!("map: open or close expected, not {other}")),
        },
        Some("makepicture") => Ok(Request::MakePicture(words.get(1) == Some(&"save"))),
        Some("measure") => match words.get(1) {
            None => Ok(Request::Measure(super::measure_ui::Ask::Status)),
            Some(&"start") => Ok(Request::Measure(super::measure_ui::Ask::Start)),
            Some(&"cancel") => Ok(Request::Measure(super::measure_ui::Ask::Cancel)),
            Some(other) => Err(format!("measure: start or cancel expected, not {other}")),
        },
        Some("checkpoint") => words
            .get(1)
            .and_then(|w| w.parse().ok())
            .map(Request::Checkpoint)
            .ok_or_else(|| "a checkpoint's number expected".to_owned()),
        Some("sections") => Ok(Request::Sections(
            words[1..].iter().map(|w| (*w).to_owned()).collect(),
        )),
        Some("pace") => Ok(Request::Pace(
            words[1..].iter().map(|w| (*w).to_owned()).collect(),
        )),
        Some("newstage") => words
            .get(1)
            .map(|name| Request::NewStage((*name).to_owned()))
            .ok_or_else(|| "the new stage's folder name expected".to_owned()),
        Some("details") => Ok(Request::Details(
            words[1..].iter().map(|w| (*w).to_owned()).collect(),
        )),
        Some("repair") => Ok(Request::Repair(
            words[1..].iter().map(|w| (*w).to_owned()).collect(),
        )),
        Some("put") => words
            .get(1)
            .and_then(|w| w.parse().ok())
            .map(Request::Put)
            .ok_or_else(|| "a texture number expected".to_owned()),
        Some("target") => match words.get(1).copied() {
            Some("own") => Ok(Request::Target(super::over_ui::TextureTarget::Face)),
            Some("over") => Ok(Request::Target(super::over_ui::TextureTarget::Over)),
            _ => Err("own or over expected".to_owned()),
        },
        Some("choose") => words
            .get(1)
            .and_then(|w| w.parse().ok())
            .map(Request::Choose)
            .ok_or_else(|| "a texture kind expected".to_owned()),
        Some("addpicture") => words
            .get(1)
            .map(|w| Request::AddPicture((*w).to_owned()))
            .ok_or_else(|| "a picture file's path expected".to_owned()),
        Some("addasset") => words
            .get(1)
            .map(|w| Request::AddAsset((*w).to_owned()))
            .ok_or_else(|| "a picture's id (mod/name) expected".to_owned()),
        Some("picture") => words
            .get(1)
            .map(|w| Request::Picture((*w).to_owned()))
            .ok_or_else(|| "a Picture button's name expected".to_owned()),
        Some("object") => words
            .get(1)
            .and_then(|w| w.parse().ok())
            .map(Request::Object)
            .ok_or_else(|| "an object kind expected".to_owned()),
        Some("bumps") => Ok(Request::Bumps(
            words[1..].iter().map(|w| (*w).to_owned()).collect(),
        )),
        Some("line") => match words.get(1).copied() {
            Some("point") => words
                .get(2)
                .and_then(|w| w.parse().ok())
                .map(|first| Request::LinePoint(first, words.get(3).and_then(|w| w.parse().ok())))
                .ok_or_else(|| "a point's number expected".to_owned()),
            Some("button") => Ok(Request::LineButton(words[2..].join(" "))),
            other => other
                .and_then(|w| w.parse().ok())
                .map(Request::Line)
                .ok_or_else(|| "a line's number expected".to_owned()),
        },
        Some("objects") => {
            // `objects [KIND|all [HOW-MANY]]`
            let only = match words.get(1).copied() {
                None | Some("all") => None,
                Some(w) => Some(w.parse().map_err(|_| "an object kind expected".to_owned())?),
            };
            let most = match words.get(2) {
                None => MOST_OBJECTS_LISTED,
                Some(w) => w.parse().map_err(|_| "a count expected".to_owned())?,
            };
            Ok(Request::Objects(only, most))
        }
        Some("slot") => words
            .get(1)
            .and_then(|w| w.parse().ok())
            .map(Request::Slot)
            .ok_or_else(|| "an object slot's number expected".to_owned()),
        Some("scene") => Ok(Request::Scene),
        Some("newscene") => match words.get(1).copied() {
            Some("on") => Ok(Request::ForceNewScene(true)),
            Some("off") => Ok(Request::ForceNewScene(false)),
            _ => Err("newscene on | off".to_owned()),
        },
        _ => Err(
            "cam X Y Z YAW PITCH | at X Y Z | ray X Y | pick X Y | below X Z | near X Z R | gaps X Z R | overlaps X Z R|all | point N | face N | fades | car | sound | checkpoint N | sections | object KIND | objects [KIND|all [COUNT]] | line N | slot N | scene | newscene on|off | info"
                .to_owned(),
        ),
    }
}

/// The frame's turn: a request asked is answered.
pub(super) fn serve(o: &Owners<'static>, screen: &Screen, editor: &mut Editor) {
    let Some((id, request)) = lock(&ASKED).take() else {
        return;
    };
    let answer = answer(&request, o, screen, editor);
    *lock(&ANSWER) = Some((id, answer));
}

fn pixels(screen: &Screen, place: [i32; 3]) -> String {
    screen.on_window(place).map_or_else(
        || "not in view".to_owned(),
        |p| format!("{:.0} {:.0}", p[0], p[1]),
    )
}

/// The faces a ray meets, nearest first (the first `MOST_PICKS`).
fn pick_answer(o: &Owners<'static>, editor: &Editor, ray: &Ray) -> String {
    let hits = rc2k_core::stage_edit::pick::pick(&editor.image, ray, |f| {
        !editor.session.is_removed(f) && editor.image.faces.get(f as usize).is_some_and(is_drawn)
    });
    let lines: Vec<String> = hits
        .into_iter()
        .take(MOST_PICKS)
        .filter_map(|hit| {
            let face = editor.image.faces.get(hit.face as usize)?;
            let class = rc2k_core::stage_edit::describe::classify(
                &editor.image,
                face,
                super::run::first_surface(o.race, face),
            );
            let m: [f64; 3] =
                std::array::from_fn(|k| ray.origin[k] + ray.direction[k] * hit.distance);
            Some(format!(
                "face {} {} type {:#x} switches {:#06x} at {:.2} {:.2} {:.2}",
                hit.face,
                class.word(),
                face[0],
                rc2k_core::stage_edit::image::switches(face),
                m[0],
                m[1],
                m[2]
            ))
        })
        .collect();
    lines.join(" | ")
}

/// The drawn faces with a corner within `at[2]` metres of (`at[0]`, `at[1]`) in x and z.
/// The gaps the editor would show in red within `at[2]` metres of (`at[0]`, `at[1]`).
fn gaps_answer(editor: &Editor, at: [f64; 3]) -> String {
    use rc2k_core::stage_edit::gaps;
    let centre = (at[0], at[1]);
    let wire = gaps::faces_near(&editor.image, centre, at[2] + 8.0, |n| {
        !editor.session.is_removed(n)
    });
    let found = gaps::gaps(&editor.image, centre, at[2], &wire);
    let lines: Vec<String> = found
        .iter()
        .take(MOST_PICKS * 3)
        .map(|g| {
            format!(
                "face {} ({:.3} {:.3} {:.3}) -> ({:.3} {:.3} {:.3})",
                g.face, g.from[0], g.from[1], g.from[2], g.to[0], g.to[1], g.to[2]
            )
        })
        .collect();
    format!("{} gaps | {}", found.len(), lines.join(" | "))
}

/// The overlaps the editor would show within `at[2]` metres of (`at[0]`, `at[1]`), or over the
/// whole course.
fn overlaps_answer(editor: &Editor, at: Option<[f64; 3]>) -> String {
    use rc2k_core::stage_edit::{gaps, overlaps};
    let begun = std::time::Instant::now();
    let found = match at {
        Some(at) => {
            let centre = (at[0], at[1]);
            let faces = gaps::faces_near(&editor.image, centre, at[2] + 8.0, |n| {
                !editor.session.is_removed(n)
            });
            overlaps::overlaps(&editor.image, centre, at[2], &faces)
        }
        None => {
            let faces: Vec<u32> = (0..editor.image.faces.len() as u32)
                .filter(|&n| !editor.session.is_removed(n))
                .collect();
            overlaps::overlaps(&editor.image, (0.0, 0.0), f64::INFINITY, &faces)
        }
    };
    let area: f64 = found.iter().map(|o| o.area).sum();
    let lines: Vec<String> = found
        .iter()
        .take(MOST_PICKS * 3)
        .map(|o| {
            format!(
                "face {} on {} ({:.2} m2 at {:.2} {:.2} {:.2})",
                o.upper, o.lower, o.area, o.at[0], o.at[1], o.at[2]
            )
        })
        .collect();
    format!(
        "{} overlaps ({area:.1} m2, {} ms) | {}",
        found.len(),
        begun.elapsed().as_millis(),
        lines.join(" | ")
    )
}

fn near_answer(o: &Owners<'static>, editor: &Editor, at: [f64; 3]) -> String {
    let unit = f64::from(UNIT);
    let found: Vec<u32> = (0..editor.image.faces.len() as u32)
        .filter(|&n| {
            let face = &editor.image.faces[n as usize];
            is_drawn(face)
                && !editor.session.is_removed(n)
                && editor.image.corners(face).iter().any(|p| {
                    let (dx, dz) = (
                        f64::from(p[0]) / unit - at[0],
                        f64::from(p[2]) / unit - at[1],
                    );
                    dx * dx + dz * dz <= at[2] * at[2]
                })
        })
        .collect();
    let lines: Vec<String> = found
        .iter()
        .take(MOST_PICKS * 3)
        .map(|&n| {
            let face = &editor.image.faces[n as usize];
            let class = rc2k_core::stage_edit::describe::classify(
                &editor.image,
                face,
                super::run::first_surface(o.race, face),
            );
            let ys: Vec<f64> = editor
                .image
                .corners(face)
                .iter()
                .map(|p| f64::from(p[1]) / unit)
                .collect();
            let (low, high) = ys
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), &y| (l.min(y), h.max(y)));
            format!(
                "{n} {} type {:#x} y {low:.1}..{high:.1}",
                class.word(),
                face[0]
            )
        })
        .collect();
    format!("{} faces: {}", found.len(), lines.join(" | "))
}

fn answer(request: &Request, o: &Owners<'static>, screen: &Screen, editor: &mut Editor) -> String {
    match request {
        Request::Camera { place, yaw, pitch } => {
            editor.views.leave();
            editor.camera.place = *place;
            editor.camera.yaw = yaw.to_radians();
            editor.camera.pitch = pitch.to_radians();
            "ok".to_owned()
        }
        Request::At(place) => pixels(screen, place.map(|v| (v * f64::from(UNIT)).round() as i32)),
        Request::Ray(at) => screen
            .projection
            .ray([
                at[0] / f64::from(screen.scale[0]),
                at[1] / f64::from(screen.scale[1]),
            ])
            .map_or_else(
                || "no ray".to_owned(),
                |r| {
                    format!(
                        "origin {:.4} {:.4} {:.4} direction {:.6} {:.6} {:.6}",
                        r.origin[0],
                        r.origin[1],
                        r.origin[2],
                        r.direction[0],
                        r.direction[1],
                        r.direction[2]
                    )
                },
            ),
        Request::Pick(at) => match screen.projection.ray([
            at[0] / f64::from(screen.scale[0]),
            at[1] / f64::from(screen.scale[1]),
        ]) {
            Some(ray) => pick_answer(o, editor, &ray),
            None => "no ray".to_owned(),
        },
        Request::Near(at) => near_answer(o, editor, *at),
        Request::Gaps(at) => gaps_answer(editor, *at),
        Request::Overlaps(at) => overlaps_answer(editor, *at),
        Request::Below(at) => pick_answer(
            o,
            editor,
            &Ray {
                origin: [at[0], BELOW_FROM, at[1]],
                direction: [0.0, -1.0, 0.0],
            },
        ),
        Request::Point(n) => editor.shown(*n).map_or_else(
            || "no such point".to_owned(),
            |at| {
                let m = at.map(|v| f64::from(v) / f64::from(UNIT));
                format!(
                    "{} at {:.3} {:.3} {:.3}",
                    pixels(screen, at),
                    m[0],
                    m[1],
                    m[2]
                )
            },
        ),
        Request::Face(n) => {
            let Some(bytes) = editor.image.faces.get(*n as usize) else {
                return "no such face".to_owned();
            };
            let corners: Vec<String> = editor
                .image
                .face_points(bytes)
                .into_iter()
                .filter_map(|p| {
                    let at = editor.shown(p)?;
                    let m = at.map(|v| f64::from(v) / f64::from(UNIT));
                    Some(format!(
                        "point {p} ({:.3} {:.3} {:.3}) window {}",
                        m[0],
                        m[1],
                        m[2],
                        pixels(screen, at)
                    ))
                })
                .collect();
            let table = editor.texture_table();
            let kind = |t: u16| table.get(usize::from(t)).copied().unwrap_or(0);
            let (first, second) = (texture_of(bytes), second_texture_of(bytes));
            // The scene's own record of a marker, to set beside the image's.
            let record = |b: &[u8]| b.iter().map(|v| format!("{v:02x}")).collect::<String>();
            let marker = if bytes[0] == 0xFF {
                let scene = editor.scene_face(*n).and_then(|at| {
                    crate::race::course_places::face_field::<[u8; 0x40]>(
                        o.race.course.reads(),
                        at,
                        0,
                    )
                    .ok()
                });
                format!(
                    " [image {}] [scene {}]",
                    record(&bytes[..0x40]),
                    scene.map_or_else(|| "none".to_owned(), |s| record(&s))
                )
            } else {
                String::new()
            };
            format!(
                "face {n} type {:#x} texture {first} (kind {}) second {second} (kind {}) over opacity {:?} switches {:#06x} lights {:?}: {}",
                bytes[0],
                kind(first),
                kind(second),
                rc2k_core::stage_edit::over::opacity_of(bytes),
                rc2k_core::stage_edit::image::switches(bytes),
                &bytes[0x14..0x18],
                corners.join("; ")
            ) + &marker
                + &editor
                    .image
                    .pictures
                    .get(n)
                    .map_or_else(String::new, |c| format!(" picture corners {c:?}"))
        }
        Request::Choose(kind) => {
            super::browser::choose_game_texture(editor, *kind);
            editor.message.clone()
        }
        Request::AddPicture(path) => {
            editor.add_picture = Some(path.clone());
            "ok: added by the next frame".to_owned()
        }
        Request::AddAsset(id) => match editor.chosen_texture {
            Some(template) => {
                super::browser::add_added_picture(editor, id, template);
                editor.message.clone()
            }
            None => "choose a texture first: the picture is made like it".to_owned(),
        },
        Request::Target(target) => {
            editor.texture_target = *target;
            "ok".to_owned()
        }
        Request::Put(texture) => {
            // As a click on the texture in the browser: it is the chosen one and new faces get it.
            editor.chosen_texture = Some(*texture);
            editor.new_look.texture = *texture;
            super::panel::retexture_selected(editor, *texture);
            editor.message.clone()
        }
        Request::Picture(name) => match super::picture_ui::op_named(name) {
            Some(op) => {
                editor.picture_op = Some(op);
                "ok: made by the next frame".to_owned()
            }
            None => "error: no such Picture button".to_owned(),
        },
        Request::Object(kind) => {
            // The list is read while the Objects window is open: a request reads on as it would.
            editor.objects.catalogue.step();
            if editor.objects.catalogue.entry(*kind).is_none() {
                return format!("object {kind} is not in the list (yet)");
            }
            editor.tool = Tool::Object;
            editor.objects.kind = Some(*kind);
            format!("object {kind} chosen")
        }
        Request::Line(id) => {
            if editor.session.line(*id).is_none() {
                return format!("line {id} is not on the stage");
            }
            editor.tool = Tool::Line;
            super::lines::choose_line(editor, *id);
            // (A tied line's tie as it stands, and its first and last points, in millimetres.)
            let line = editor.session.line(*id);
            let tie = line.and_then(|l| l.tie).map(|t| {
                format!(
                    "; tie road {} side {} from {} to {} distance {} round {}",
                    t.road,
                    t.side.label(),
                    t.from,
                    t.to,
                    t.distance,
                    t.round
                )
            });
            let ends = line
                .and_then(|l| Some((l.points.first()?, l.points.last()?)))
                .map(|(a, b)| format!("; first {} {} last {} {}", a.x, a.z, b.x, b.z));
            format!(
                "{}{}{}",
                editor.message,
                tie.unwrap_or_default(),
                ends.unwrap_or_default()
            )
        }
        Request::LinePoint(n, last) => super::lines::probe_choose_point(editor, *n, *last),
        Request::LineButton(what) => super::lines::probe_button(editor, what),
        Request::Bumps(words) => super::sculpt_bumps::probe(editor, words),
        Request::Objects(only, most) => {
            let prefs = super::objects::stage_prefs(editor);
            let eye = editor.camera.place;
            let mut found: Vec<(f64, String)> = editor
                .image
                .faces
                .iter()
                .enumerate()
                .filter(|(n, f)| {
                    rc2k_core::stage_edit::look::is_object(f)
                        && !editor.session.is_removed(*n as u32)
                })
                .filter_map(|(n, f)| {
                    let kind = prefs.as_ref().and_then(|p| p.slot_kind(f[1])).unwrap_or(0);
                    if only.is_some_and(|k| k != kind) {
                        return None;
                    }
                    let at = editor.shown_place(f)?;
                    let m = at.map(|v| f64::from(v) / f64::from(UNIT));
                    let far = (0..3).map(|k| (m[k] - eye[k]).powi(2)).sum::<f64>();
                    Some((
                        far,
                        format!(
                            "face {n} kind {kind} turn {:.1} at {:.2} {:.2} {:.2} window {}",
                            f64::from(rc2k_core::stage_edit::look::object_yaw(f)) / 256.0 * 360.0,
                            m[0],
                            m[1],
                            m[2],
                            pixels(screen, at)
                        ),
                    ))
                })
                .collect();
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            let lines: Vec<String> = found.into_iter().take(*most).map(|(_, l)| l).collect();
            lines.join(" | ")
        }
        Request::Checkpoint(n) => super::sections_ui::camera_behind(editor, *n),
        Request::Sections(words) => {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            super::sections_ui::remote(editor, &words).unwrap_or_else(|why| format!("error: {why}"))
        }
        Request::Pace(words) => {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            super::pace_notes::remote(editor, Some(screen), &words)
        }
        Request::Slot(slot) => {
            let slot = *slot as usize;
            let kinds = o.scene.objects.tables.borrow().object_kinds;
            let faces = o.scene.objects.slots.borrow().face_counts;
            match (kinds.get(slot), faces.get(slot)) {
                (Some(kind), Some(faces)) => format!("slot {slot}: kind {kind}, {faces} faces"),
                _ => format!("slot {slot} is past the scene's 256"),
            }
        }
        Request::Scene => scene_against_image(o, editor),
        Request::ForceNewScene(on) => {
            super::program::force_new_scene(*on);
            format!(
                "the next second phases are shown by {}",
                if *on {
                    "a new scene"
                } else {
                    "the scene's own way"
                }
            )
        }
        Request::Fades => {
            let table = editor.texture_table();
            let is_fade = |t: u16| table.get(usize::from(t)).is_some_and(|&k| k >= FADE_KINDS);
            let found: Vec<(usize, [f64; 3])> = editor
                .image
                .faces
                .iter()
                .enumerate()
                .filter(|(n, f)| {
                    // Of a stage's own faces only the sheets' kinds count; a blend along a face
                    // is a fade where the builder made the face.
                    let made = editor.program.as_ref().is_some_and(|program| {
                        program
                            .origin_of(*n as u32)
                            .is_none_or(|(label, _)| label == "made by the builder")
                    });
                    let blended = made
                        && second_texture_of(f) != 0
                        && f[0x22..0x26].iter().any(|&o| o != 0 && o != 255)
                        && f[0x22..0x26].windows(2).any(|w| w[0] != w[1]);
                    is_drawn(f)
                        && (is_fade(texture_of(f)) || is_fade(second_texture_of(f)) || blended)
                })
                .map(|(n, f)| {
                    let points = editor.image.face_points(f);
                    let mut sum = [0.0f64; 3];
                    for &p in &points {
                        for (k, v) in editor.image.points[p as usize].iter().enumerate() {
                            sum[k] += f64::from(*v) / f64::from(UNIT);
                        }
                    }
                    (n, sum.map(|v| v / points.len().max(1) as f64))
                })
                .collect();
            let list: Vec<String> = found
                .iter()
                .step_by((found.len() / MOST_FADES_LISTED).max(1))
                .take(MOST_FADES_LISTED)
                .map(|(n, c)| format!("{n} ({:.1} {:.1} {:.1})", c[0], c[1], c[2]))
                .collect();
            format!(
                "{} faces with a fade texture or a blended second picture: {}",
                found.len(),
                list.join(", ")
            )
        }
        Request::Car => {
            let blocks = o.race.car_blocks();
            let car = &blocks.cars[0];
            let metres = |k: usize| f64::from(car.position[k].to_bits() as i32) / f64::from(UNIT);
            let degrees = |turn: u32| f64::from(turn) / 4_294_967_296.0 * 360.0;
            format!(
                "car: place {:.3} {:.3} {:.3} heading {:.1} pitch {:.1} roll {:.1}",
                metres(0),
                metres(1),
                metres(2),
                degrees(car.car_heading),
                degrees(car.car_pitch),
                degrees(car.car_roll)
            )
        }
        Request::Sound => {
            let object = &o.sound.race.objects.get()[0];
            let so = object.borrow();
            format!(
                "engine sound: place {:?} distance {} volume factor {} revs {} state {:?}",
                so.place, so.distance, so.volume_factor, so.revs, so.state
            )
        }
        Request::Map(open) => super::overview_map::ask(editor, *open),
        Request::MakePicture(save) => super::menu_picture::remote(o.race, editor, *save),
        Request::Measure(ask) => super::measure_ui::remote(editor, *ask),
        Request::NewStage(name) => {
            editor.form.kind = super::state::NewKind::Copy;
            editor.form.name.clone_from(name);
            editor.form.name_typed = true;
            editor.form.display.clone_from(name);
            editor.form.create = true;
            format!("a copy of the stage asked for as the new stage {name}")
        }
        Request::Details(words) => {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            super::details_ui::remote(editor, &words)
        }
        Request::Repair(words) => {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            super::repair_ui::remote(editor, &words)
        }
        Request::Info => {
            let c = editor.camera;
            let tool = match editor.tool {
                Tool::Move => "move",
                Tool::Face => "face",
                Tool::Object => "object",
                Tool::Line => "lines",
                Tool::Sculpt => "sculpt",
                Tool::Mod => "mod",
            };
            let mode = match editor.mode {
                Mode::Faces => "faces",
                Mode::Corner => "corners",
            };
            let picks: Vec<String> = editor
                .merge_picks
                .iter()
                .map(|p| format!("{}:{}", p.face, p.point))
                .collect();
            // The stage's course and history: its faces, its lines (number, kind, faces each owns),
            // the steps of its edits and the road line's Applies to undo and redo.
            let lines: Vec<String> = editor
                .session
                .lines()
                .iter()
                .map(|l| {
                    let kind = match l.spec {
                        Spec::Road(_) => "road",
                        Spec::Wall(_) => "wall",
                        Spec::Poles(_) => "poles",
                        Spec::Stream(_) => "stream",
                    };
                    format!("{}:{kind}:{}", l.id, l.owned.len())
                })
                .collect();
            let stage = format!(
                "course {} faces; lines [{}]; steps {} undo, redo {}; applies {} undo {} redo",
                editor.image.faces.len(),
                lines.join(" "),
                editor.session.steps(),
                if editor.session.can_redo() {
                    "yes"
                } else {
                    "no"
                },
                editor.apply_history.undoable(),
                editor.apply_history.redoable()
            );
            let saved = if editor.save_job.writing() {
                "save: being written".to_owned()
            } else if editor.confirm_close {
                // The question before the editor closes is up, with what it names.
                format!(
                    "save: unsaved, asked about ({})",
                    super::panel::unsaved_words(editor)
                )
            } else if editor.unsaved() {
                "save: unsaved".to_owned()
            } else {
                "save: saved".to_owned()
            };
            format!(
                "placing {}; camera {:.1} {:.1} {:.1} yaw {:.1} pitch {:.1}; view {}; tool {tool}; mode {mode}; \
                 corners {:?}; merge_picks [{}]; faces {:?}; {}; tour {:?}; {}; {stage}; {saved}; message: {}",
                editor.placing,
                c.place[0],
                c.place[1],
                c.place[2],
                c.yaw.to_degrees(),
                c.pitch.to_degrees(),
                editor.views.describe(&c),
                editor.corners,
                picks.join(" "),
                editor.selected,
                super::inset::describe(editor),
                editor.tour.step(),
                super::context_menu::describe(editor),
                editor.message
            )
        }
    }
}

/// The scene's faces compared with the editor's image: a face whose scene record shows another type
/// byte (but for those taken away), texture, switches (the low byte: the high byte holds what the
/// game's load puts there), light, opacity or corner point than the image says is one the scene was
/// not made to show as the editor does.
fn scene_against_image(o: &Owners<'static>, editor: &Editor) -> String {
    use crate::race::course_places::face_field;
    use rc2k_core::race::faces::HIGH_TEXTURES_AT;
    let course = o.race.course.reads();
    let mut checked = 0usize;
    let mut wrong: Vec<String> = Vec::new();
    let mut count = 0usize;
    for (n, bytes) in editor.image.faces.iter().enumerate() {
        let n = n as u32;
        let Some(at) = editor.scene_face(n) else {
            continue;
        };
        if bytes[0] >= 0x10 {
            continue;
        }
        checked += 1;
        let mut off: Vec<String> = Vec::new();
        let mut check = |name: &str, offset: usize, scene: Option<u8>| {
            if scene != Some(bytes[offset]) {
                off.push(format!("{name} scene {scene:?} image {}", bytes[offset]));
            }
        };
        let byte = |offset: u32| face_field::<u8>(course, at, offset).ok();
        if !editor.hidden.contains(&n) {
            check("type", 0, byte(0));
        }
        check("texture", 1, byte(1));
        check("switches", 2, byte(2));
        check("second kind", 0x20, byte(0x20));
        check("second texture", 0x21, byte(0x21));
        check(
            "high textures",
            HIGH_TEXTURES_AT,
            byte(HIGH_TEXTURES_AT as u32),
        );
        for k in 0..4 {
            check("light", 0x14 + k, byte(0x14 + k as u32));
            check("opacity", 0x22 + k, byte(0x22 + k as u32));
        }
        for k in 0..4 {
            let point = rc2k_core::stage_edit::image::dword(bytes, 4 + 4 * k);
            if let (Some(scene_point), true) = (
                editor.scene_point(point),
                (point as usize) < editor.image.points.len(),
            ) && face_field::<u32>(course, at, 4 + 4 * k as u32).ok() != Some(scene_point)
            {
                off.push(format!("corner {k} is not point {point}'s scene place"));
            }
        }
        if !off.is_empty() {
            count += 1;
            if wrong.len() < 8 {
                wrong.push(format!("face {n}: {}", off.join(", ")));
            }
        }
    }
    // The points the faces stand on: the scene's place of each point of the image the scene has a
    // place for (the places a drag or a settling move shows are the editor's `shown`).
    let mut points_wrong: Vec<String> = Vec::new();
    let mut points_off = 0usize;
    for p in 0..editor.image.points.len() as u32 {
        let (Some(scene), Some(shown)) = (editor.scene_point(p), editor.shown(p)) else {
            continue;
        };
        let at: Option<Vec<u32>> = (0..3)
            .map(|k| {
                crate::race::scene_points::point_word(
                    course,
                    &crate::race::scene_points::no_own(),
                    scene,
                    k,
                )
                .ok()
            })
            .collect();
        if at.as_deref() != Some(&shown.map(|v| v as u32)[..]) {
            points_off += 1;
            if points_wrong.len() < 4 {
                points_wrong.push(format!("point {p}: scene {at:?} editor {shown:?}"));
            }
        }
    }
    format!(
        "scene: {checked} faces compared, {count} differ{}{}; {points_off} points differ{}{}",
        if wrong.is_empty() { "" } else { ": " },
        wrong.join(" | "),
        if points_wrong.is_empty() { "" } else { ": " },
        points_wrong.join(" | ")
    )
}
