//! The views along an axis of the editors, as Blender has them: numpad 1 (front), 3 (right) and 7
//! (top), with Ctrl for the opposite side, 5 for perspective or orthographic, 9 for the opposite
//! side of the view that is up. An orthographic view looks at a target with a scale (pixels for a
//! metre); the scene is drawn with that scale at every depth (`scene::project_point` divides by the
//! view window's `ortho_divisor`), from an eye put behind the target along the view so that what
//! lies in front of the target is in the picture. The rules and the figures are
//! `rc2k_core::stage_edit::ortho`.

use super::state::Camera;
use crate::owners::Owners;
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::ortho::{
    FIRST_SCALE, LEAST_SCALE, MOST_SCALE, Ortho, Side, basis, view_name,
};

/// How far ahead of a perspective camera what an orthographic view looks at is, in metres, and the
/// scale it gets (the pixels a metre is at that distance, so that the picture keeps its size).
const FOCUS_DISTANCE: f64 = 30.0;

/// The nearest and the farthest a perspective camera is put from the target when the view goes back
/// to perspective, in metres.
const LEAST_BACK: f64 = 2.0;
const MOST_BACK: f64 = 2000.0;

/// How far the eye is behind the target, as a share of how far the scene is drawn, and the least
/// and the most in metres: what lies in front of the target by that much is in the picture, and
/// what lies behind it by the rest.
const BACK_SHARE: f64 = 0.5;
const LEAST_EYE_BACK: f64 = 50.0;
const MOST_EYE_BACK: f64 = 6000.0;

/// How fast the keys pan an orthographic view, in screen pixels a second (Shift: four times).
const PAN_PIXELS: f64 = 500.0;

/// The scale of the game's picture assumed before a frame has said it.
const FIRST_SCREEN_SCALE: f64 = 500.0;

/// The editor's views: whether the camera is orthographic, and what the last frame said about the
/// picture it drew.
pub struct Views {
    /// The orthographic view, when the camera is one (the camera's turns are its direction; its
    /// place is worked out from the target).
    pub ortho: Option<Ortho>,
    /// The picture's scale (the game's view scale) as the last frame drew it.
    screen_scale: f64,
    /// How far the scene is drawn along the view, in metres.
    reach: f64,
}

impl Views {
    pub fn new() -> Self {
        Self {
            ortho: None,
            screen_scale: FIRST_SCREEN_SCALE,
            reach: 0.0,
        }
    }

    pub fn is_ortho(&self) -> bool {
        self.ortho.is_some()
    }

    /// What the camera looks at in the plan: the target of an orthographic view, else its place.
    pub fn focus(&self, camera: &Camera) -> [f64; 3] {
        self.ortho.map_or(camera.place, |o| o.target)
    }

    /// The camera is put somewhere else by something that is not a view: a perspective one.
    pub fn leave(&mut self) {
        self.ortho = None;
    }

    /// The text of the view's name ("Top ortho", "User persp").
    pub fn name(&self, camera: &Camera) -> String {
        view_name(self.is_ortho(), camera.yaw, camera.pitch)
    }

    /// The view turned to look along a side, orthographic (as Blender's numpad does).
    pub fn go_to(&mut self, camera: &mut Camera, side: Side) {
        let ortho = self.ortho_of(camera);
        let (yaw, pitch) = side.turns();
        camera.yaw = yaw;
        camera.pitch = pitch;
        self.ortho = Some(ortho);
    }

    /// The orthographic view the camera is: its own, or the one that looks where a perspective
    /// camera looks, at the scale that keeps what is there as large as it is.
    fn ortho_of(&self, camera: &Camera) -> Ortho {
        self.ortho.unwrap_or_else(|| {
            let (_, _, ahead) = basis(camera.yaw, camera.pitch);
            let target = std::array::from_fn(|k| camera.place[k] + ahead[k] * FOCUS_DISTANCE);
            let scale = self.screen_scale / FOCUS_DISTANCE;
            Ortho::new(
                target,
                if scale.is_finite() {
                    scale
                } else {
                    FIRST_SCALE
                },
            )
        })
    }

    /// Perspective and orthographic taken by turns, looking the same way at what is in the middle.
    pub fn toggle(&mut self, camera: &mut Camera) {
        match self.ortho.take() {
            Some(ortho) => {
                let back = (self.screen_scale / ortho.scale).clamp(LEAST_BACK, MOST_BACK);
                camera.place = ortho.eye(camera.yaw, camera.pitch, back);
            }
            None => self.ortho = Some(self.ortho_of(camera)),
        }
    }

    /// The view looking the other way: the opposite side of a named one, else turned half way round.
    pub fn flip(&mut self, camera: &mut Camera) {
        match Side::of_turns(camera.yaw, camera.pitch) {
            Some(side) => {
                let (yaw, pitch) = side.opposite().turns();
                camera.yaw = yaw;
                camera.pitch = pitch;
            }
            None => {
                camera.yaw += std::f64::consts::PI;
                camera.pitch = -camera.pitch;
            }
        }
    }

    /// A pan or a fly by the keys (or the pad's stick): `across` and `up` the picture's, `depth`
    /// along the way it looks, each from -1 to 1, in `seconds`; `fast` is Shift.
    pub fn fly(&mut self, camera: &Camera, by: [f64; 3], seconds: f64, fast: bool, speed: f64) {
        let Some(ortho) = self.ortho.as_mut() else {
            return;
        };
        let pixels = PAN_PIXELS * seconds * if fast { 4.0 } else { 1.0 };
        ortho.moved(
            camera.yaw,
            camera.pitch,
            by[0] * pixels / ortho.scale,
            by[1] * pixels / ortho.scale,
        );
        let (_, _, ahead) = basis(camera.yaw, camera.pitch);
        for k in 0..3 {
            ortho.target[k] += ahead[k] * by[2] * speed * seconds;
        }
    }

    /// The wheel's `notches` zoom an orthographic view about the place `about` of the picture (game
    /// pixels from its middle): what is under the cursor stays under it. Whether it was one.
    pub fn zoom(&mut self, camera: &Camera, notches: i32, about: [f64; 2]) -> bool {
        let Some(ortho) = self.ortho.as_mut() else {
            return false;
        };
        ortho.zoomed(camera.yaw, camera.pitch, notches, about);
        true
    }

    /// The picture dragged by `delta` game pixels: the ground goes with the cursor.
    pub fn drag(&mut self, camera: &Camera, delta: [f64; 2]) {
        if let Some(ortho) = self.ortho.as_mut() {
            ortho.dragged(camera.yaw, camera.pitch, [0.0, 0.0], delta);
        }
    }

    /// The view in words for a test: its name, and for an orthographic one the target, the scale and
    /// how far the scene is drawn.
    #[cfg(feature = "remote")]
    pub fn describe(&self, camera: &Camera) -> String {
        match self.ortho {
            Some(o) => format!(
                "{} target {:.1} {:.1} {:.1} scale {:.3} px/m screen scale {:.1} reach {:.0} m",
                self.name(camera),
                o.target[0],
                o.target[1],
                o.target[2],
                o.scale,
                self.screen_scale,
                self.reach
            ),
            None => self.name(camera),
        }
    }

    /// How far behind the target the eye is, in metres.
    fn eye_back(&self) -> f64 {
        (self.reach * BACK_SHARE).clamp(LEAST_EYE_BACK, MOST_EYE_BACK)
    }

    /// The frame's view: what the window drew last time is noted (the scale, how far it reaches), the
    /// camera is put where an orthographic view's eye is, and the scene is told to be drawn
    /// orthographically or not.
    pub fn prepare(&mut self, o: &Owners<'static>, camera: &mut Camera) {
        let window = &o.scene.scratch.main_view(0).polygon.window;
        let (scale, farthest) = {
            let window = window.borrow();
            (f64::from(window.view_scale), f64::from(window.farthest))
        };
        if scale > 0.0 && scale.is_finite() {
            self.screen_scale = scale;
        }
        if farthest > 0.0 && farthest.is_finite() {
            self.reach = farthest / f64::from(UNIT);
        }
        let back = self.eye_back();
        let divisor = match self.ortho.as_mut() {
            Some(ortho) if scale > 0.0 => {
                ortho.scale = ortho.scale.clamp(LEAST_SCALE, MOST_SCALE);
                camera.place = ortho.eye(camera.yaw, camera.pitch, back);
                ortho.divisor(scale, f64::from(UNIT))
            }
            _ => 0.0,
        };
        window.borrow_mut().ortho_divisor = divisor as f32;
    }
}

/// The scene drawn in perspective again: the editor is closing.
pub fn finish(o: &Owners<'static>) {
    o.scene
        .scratch
        .main_view(0)
        .polygon
        .window
        .borrow_mut()
        .ortho_divisor = 0.0;
}
