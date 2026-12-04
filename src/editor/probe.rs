//! Questions a test driver (`tools/remote.py editorcam`, `editorat`, `editorcorner`, `editorinfo`)
//! asks of the open editor: where the camera is put, where a place or a point is on the window,
//! what is picked. A request waits for the editor's next frame, which answers it with the window's
//! pixels in hand.

use super::panel::Screen;
use super::state::{Editor, Mode, Tool};
use crate::owners::Owners;
use rc2k_core::stage_edit::image::UNIT;
use std::sync::Mutex;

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
    /// A face's corners: each point's number, place (metres) and place on the window.
    Face(u32),
    /// The first car: its place (metres), heading, pitch and roll (degrees).
    Car,
    /// The first car's engine sound: how far it is heard from and how loud.
    Sound,
    /// The editor's state in a line or two.
    Info,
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
        Some("sound") => Ok(Request::Sound),
        Some("car") => Ok(Request::Car),
        Some("info") => Ok(Request::Info),
        _ => {
            Err("cam X Y Z YAW PITCH | at X Y Z | point N | face N | car | sound | info".to_owned())
        }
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

fn answer(request: &Request, o: &Owners<'static>, screen: &Screen, editor: &mut Editor) -> String {
    match request {
        Request::Camera { place, yaw, pitch } => {
            editor.camera.place = *place;
            editor.camera.yaw = yaw.to_radians();
            editor.camera.pitch = pitch.to_radians();
            "ok".to_owned()
        }
        Request::At(place) => pixels(screen, place.map(|v| (v * f64::from(UNIT)).round() as i32)),
        Request::Point(n) => editor
            .shown(*n)
            .map_or_else(|| "no such point".to_owned(), |at| pixels(screen, at)),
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
            format!("face {n} type {:#x}: {}", bytes[0], corners.join("; "))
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
        Request::Info => {
            let c = editor.camera;
            let tool = match editor.tool {
                Tool::Move => "move",
                Tool::Face => "face",
                Tool::Wall => "wall",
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
            format!(
                "placing {}; camera {:.1} {:.1} {:.1} yaw {:.1} pitch {:.1}; tool {tool}; mode {mode}; \
                 corners {:?}; merge_picks [{}]; faces {:?}; message: {}",
                editor.placing,
                c.place[0],
                c.place[1],
                c.place[2],
                c.yaw.to_degrees(),
                c.pitch.to_degrees(),
                editor.corners,
                picks.join(" "),
                editor.selected,
                editor.message
            )
        }
    }
}
