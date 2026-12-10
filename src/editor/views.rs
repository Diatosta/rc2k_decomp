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

    /// Where an eye that sees `world` as the camera does is: the camera's place in perspective; in
    /// an orthographic view the eye is at the same distance behind `world` along the view (every
    /// place has its own, as the rays are parallel).
    pub fn eye_toward(&self, camera: &Camera, world: [f64; 3]) -> [f64; 3] {
        match self.ortho {
            Some(o) => std::array::from_fn(|k| world[k] + camera.place[k] - o.target[k]),
            None => camera.place,
        }
    }

    /// The camera is put somewhere else by something that is not a view: a perspective one.
    pub fn leave(&mut self) {
        self.ortho = None;
    }

    /// The side an orthographic view looks along, when it is exactly one.
    pub fn side(&self, camera: &Camera) -> Option<Side> {
        self.ortho
            .and_then(|_| Side::of_turns(camera.yaw, camera.pitch))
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
    /// What the view looks at: the orthographic view's target, or, in perspective, the point a view
    /// would look at if it were made orthographic from here.
    pub fn looked_at(&self, camera: &Camera) -> [f64; 3] {
        self.ortho_of(camera).target
    }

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

    /// A pan or a slide by the keys (or the pad's stick) over `seconds`: `by` is how far across and up
    /// the picture and along the way it looks, each from -1 to 1 (the first two at the pan's pixels a
    /// second, the third at `speed` metres a second); `fast` is Shift.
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

    /// The picture's scale as the last frame drew it: the number a view's distance is worked out from
    /// (an orthographic view's scale is this over the distance it is equivalent to).
    pub fn screen_scale(&self) -> f64 {
        self.screen_scale
    }

    /// How far behind the target the eye is, in metres (also an orthographic second view's).
    pub fn eye_back(&self) -> f64 {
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

/// The scene drawn in perspective again: the editor is closing. Every view the editor's frames may
/// have copied the orthographic divisor into goes back to perspective, the front end's among them
/// (the menus' models draw on it, and an ortho divisor there shrinks them to a speck).
pub fn finish(o: &Owners<'static>) {
    let scratch = &o.scene.scratch;
    for slot in 0..crate::race::view_scratch::SLOT_COUNT {
        scratch.slot(slot).polygon.window.borrow_mut().ortho_divisor = 0.0;
    }
    scratch
        .front_end_polygon()
        .window
        .borrow_mut()
        .ortho_divisor = 0.0;
    scratch.taken().polygon.window.borrow_mut().ortho_divisor = 0.0;
    scratch.car_view().polygon.window.borrow_mut().ortho_divisor = 0.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        Camera {
            place: [100.0, 50.0, -20.0],
            yaw: 0.4,
            pitch: -0.2,
        }
    }

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
    }

    #[test]
    fn a_side_view_looks_at_what_the_camera_looked_at_and_keeps_its_size() {
        let (mut views, mut cam) = (Views::new(), camera());
        let (_, _, ahead) = basis(cam.yaw, cam.pitch);
        views.go_to(&mut cam, Side::Top);
        let ortho = views.ortho.expect("orthographic");
        let wanted: [f64; 3] =
            std::array::from_fn(|k| camera().place[k] + ahead[k] * FOCUS_DISTANCE);
        assert!(near(ortho.target, wanted));
        assert!((ortho.scale - FIRST_SCREEN_SCALE / FOCUS_DISTANCE).abs() < 1e-9);
        assert_eq!(views.name(&cam), "Top ortho");
        assert_eq!(views.side(&cam), Some(Side::Top));
        // Another side keeps the target and the scale.
        views.go_to(&mut cam, Side::Right);
        assert_eq!(views.ortho, Some(ortho));
        assert_eq!(views.name(&cam), "Right ortho");
    }

    #[test]
    fn perspective_and_orthographic_are_taken_by_turns_looking_the_same_way() {
        let (mut views, mut cam) = (Views::new(), camera());
        views.toggle(&mut cam);
        assert!(views.is_ortho());
        assert_eq!(views.name(&cam), "User ortho");
        views.toggle(&mut cam);
        assert!(!views.is_ortho());
        // Back where the camera was: the same distance from the target as the scale says.
        assert!(near(cam.place, camera().place), "{:?}", cam.place);
        assert_eq!((cam.yaw, cam.pitch), (0.4, -0.2));
    }

    #[test]
    fn the_opposite_side_and_the_half_turn_of_a_user_view() {
        let (mut views, mut cam) = (Views::new(), camera());
        views.go_to(&mut cam, Side::Front);
        views.flip(&mut cam);
        assert_eq!(views.side(&cam), Some(Side::Back));
        views.go_to(&mut cam, Side::Top);
        views.flip(&mut cam);
        assert_eq!(views.side(&cam), Some(Side::Bottom));
        cam.yaw = 0.4;
        cam.pitch = -0.2;
        views.flip(&mut cam);
        assert!((cam.yaw - (0.4 + std::f64::consts::PI)).abs() < 1e-9);
        assert_eq!(cam.pitch, 0.2);
    }

    #[test]
    fn the_keys_pan_the_picture_and_slide_the_slice() {
        let (mut views, mut cam) = (Views::new(), camera());
        views.go_to(&mut cam, Side::Top);
        let first = views.ortho.expect("ortho").target;
        let scale = views.ortho.expect("ortho").scale;
        // A second of W: up the picture (z in the top view) by the pan's pixels over the scale.
        views.fly(&cam, [0.0, 1.0, 0.0], 1.0, false, 40.0);
        let moved = views.ortho.expect("ortho").target;
        assert!((moved[2] - first[2] - PAN_PIXELS / scale).abs() < 1e-2);
        assert!((moved[0] - first[0]).abs() < 1e-6);
        // E: along the way the view looks (down in the top view) by the flying speed.
        views.fly(&cam, [0.0, 0.0, 1.0], 0.5, false, 40.0);
        assert!((views.ortho.expect("ortho").target[1] - (moved[1] - 20.0)).abs() < 1e-3);
    }

    #[test]
    fn a_perspective_camera_is_not_flown_by_the_picture_keys() {
        let (mut views, cam) = (Views::new(), camera());
        views.fly(&cam, [1.0, 1.0, 1.0], 1.0, false, 40.0);
        assert!(!views.is_ortho());
    }

    #[test]
    fn an_eye_that_sees_a_place_is_behind_it_along_the_view() {
        let (mut views, mut cam) = (Views::new(), camera());
        assert_eq!(views.eye_toward(&cam, [1.0, 2.0, 3.0]), cam.place);
        views.go_to(&mut cam, Side::Front);
        let ortho = views.ortho.expect("ortho");
        cam.place = ortho.eye(cam.yaw, cam.pitch, 160.0);
        let eye = views.eye_toward(&cam, [10.0, 20.0, 30.0]);
        assert!(near(eye, [10.0, 20.0, 30.0 - 160.0]));
    }
}
