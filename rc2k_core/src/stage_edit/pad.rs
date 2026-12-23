//! The editor on a gamepad: the sticks fly the camera and turn it, a cursor at the middle of the
//! screen picks, the buttons do what the keys do. This is the mapping from a pad's state to what
//! the editor is asked for in a frame.

/// A pad's buttons, one bit each.
pub mod button {
    /// South: pick the face (or the corner) under the cursor.
    pub const A: u16 = 1 << 0;
    /// East: take the face away, or put it back.
    pub const B: u16 = 1 << 1;
    /// West: the next face under the cursor.
    pub const X: u16 = 1 << 2;
    /// North: the move tool's mode, faces or one corner.
    pub const Y: u16 = 1 << 3;
    /// Left shoulder: undo.
    pub const LEFT_SHOULDER: u16 = 1 << 4;
    /// Right shoulder: redo.
    pub const RIGHT_SHOULDER: u16 = 1 << 5;
    /// Press of the left stick: nudge down.
    pub const LEFT_STICK: u16 = 1 << 6;
    /// Press of the right stick: nudge up.
    pub const RIGHT_STICK: u16 = 1 << 7;
    pub const UP: u16 = 1 << 8;
    pub const DOWN: u16 = 1 << 9;
    pub const LEFT: u16 = 1 << 10;
    pub const RIGHT: u16 = 1 << 11;
    /// The view / back button: the camera's next speed (with Start: close).
    pub const BACK: u16 = 1 << 12;
    /// The menu / start button: save (with Back: close).
    pub const START: u16 = 1 << 13;
}

/// The part of a stick's travel (of 1.0) that counts as rest.
pub const DEAD_ZONE: f32 = 0.2;

/// A pad's state: sticks and triggers each from -1 to 1 (triggers 0 to 1), y of a stick up
/// positive, and the buttons' bits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadState {
    pub left: [f32; 2],
    pub right: [f32; 2],
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub buttons: u16,
}

/// What the editor is asked for in a frame by the pad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadActions {
    /// The camera's flight: sideways (right positive), up and forward, each from -1 to 1.
    pub fly: [f32; 3],
    /// The camera's turn: right and up, each from -1 to 1.
    pub look: [f32; 2],
    pub pick: bool,
    pub remove: bool,
    pub next_face: bool,
    pub mode: bool,
    pub undo: bool,
    pub redo: bool,
    /// A nudge's direction in each axis (-1, 0, 1): x, y, z.
    pub nudge: [i32; 3],
    pub next_speed: bool,
    pub save: bool,
    pub close: bool,
}

/// A stick's travel with the rest zone taken out and the rest stretched to the full range.
pub fn dead(value: f32) -> f32 {
    let size = value.abs();
    if size <= DEAD_ZONE {
        0.0
    } else {
        value.signum() * ((size - DEAD_ZONE) / (1.0 - DEAD_ZONE)).min(1.0)
    }
}

/// Follows a pad from frame to frame: what its buttons ask is what they have just been pressed for.
#[derive(Clone, Copy, Debug, Default)]
pub struct PadTracker {
    last: u16,
}

impl PadTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// What `now` asks for since the last frame.
    pub fn update(&mut self, now: &PadState) -> PadActions {
        let pressed = now.buttons & !self.last;
        self.last = now.buttons;
        let new = |b: u16| pressed & b != 0;
        // Back and Start together close: pressing either while the other is held, and neither of
        // them then does its own work.
        let chord = (new(button::BACK) || new(button::START))
            && now.buttons & button::BACK != 0
            && now.buttons & button::START != 0;
        let dpad = |plus: u16, minus: u16| i32::from(new(plus)) - i32::from(new(minus));
        PadActions {
            fly: [
                dead(now.left[0]),
                dead(now.right_trigger) - dead(now.left_trigger),
                dead(now.left[1]),
            ],
            look: [dead(now.right[0]), dead(now.right[1])],
            pick: new(button::A),
            remove: new(button::B),
            next_face: new(button::X),
            mode: new(button::Y),
            undo: new(button::LEFT_SHOULDER),
            redo: new(button::RIGHT_SHOULDER),
            nudge: [
                dpad(button::RIGHT, button::LEFT),
                dpad(button::RIGHT_STICK, button::LEFT_STICK),
                dpad(button::UP, button::DOWN),
            ],
            next_speed: new(button::BACK) && !chord,
            save: new(button::START) && !chord,
            close: chord,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(buttons: u16) -> PadState {
        PadState {
            buttons,
            ..PadState::default()
        }
    }

    #[test]
    fn the_rest_zone_is_dead_and_the_rest_is_stretched() {
        assert_eq!(dead(0.1), 0.0);
        assert_eq!(dead(-0.2), 0.0);
        assert_eq!(dead(1.0), 1.0);
        assert_eq!(dead(-1.0), -1.0);
        assert!((dead(0.6) - 0.5).abs() < 1e-6);
        assert_eq!(dead(2.0), 1.0);
    }

    #[test]
    fn the_sticks_fly_and_turn() {
        let mut tracker = PadTracker::new();
        let actions = tracker.update(&PadState {
            left: [1.0, -1.0],
            right: [0.0, 1.0],
            right_trigger: 1.0,
            ..PadState::default()
        });
        assert_eq!(actions.fly, [1.0, 1.0, -1.0]);
        assert_eq!(actions.look, [0.0, 1.0]);
        let down = tracker.update(&PadState {
            left_trigger: 1.0,
            ..PadState::default()
        });
        assert_eq!(down.fly, [0.0, -1.0, 0.0]);
    }

    #[test]
    fn a_button_asks_once_when_pressed() {
        let mut tracker = PadTracker::new();
        assert!(tracker.update(&state(button::A)).pick);
        assert!(!tracker.update(&state(button::A)).pick, "held");
        assert!(!tracker.update(&state(0)).pick);
        assert!(tracker.update(&state(button::A)).pick, "pressed again");
        let both = tracker.update(&state(button::A | button::B | button::X | button::Y));
        assert!(both.remove && both.next_face && both.mode && !both.pick);
        let shoulders = tracker.update(&state(button::LEFT_SHOULDER | button::RIGHT_SHOULDER));
        assert!(shoulders.undo && shoulders.redo);
    }

    #[test]
    fn the_d_pad_and_the_stick_presses_nudge() {
        let mut tracker = PadTracker::new();
        assert_eq!(tracker.update(&state(button::RIGHT)).nudge, [1, 0, 0]);
        assert_eq!(tracker.update(&state(button::UP)).nudge, [0, 0, 1]);
        assert_eq!(tracker.update(&state(button::DOWN)).nudge, [0, 0, -1]);
        assert_eq!(tracker.update(&state(button::LEFT)).nudge, [-1, 0, 0]);
        assert_eq!(tracker.update(&state(button::RIGHT_STICK)).nudge, [0, 1, 0]);
        assert_eq!(tracker.update(&state(button::LEFT_STICK)).nudge, [0, -1, 0]);
        assert_eq!(
            tracker.update(&state(button::LEFT | button::RIGHT)).nudge,
            [0, 0, 0],
            "opposite ones cancel"
        );
    }

    #[test]
    fn back_and_start_alone_and_together() {
        let mut tracker = PadTracker::new();
        let back = tracker.update(&state(button::BACK));
        assert!(back.next_speed && !back.save && !back.close);
        tracker.update(&state(0));
        let start = tracker.update(&state(button::START));
        assert!(start.save && !start.next_speed && !start.close);
        tracker.update(&state(0));
        // One then the other: the second press closes, and the first one did its own work.
        assert!(tracker.update(&state(button::BACK)).next_speed);
        let chord = tracker.update(&state(button::BACK | button::START));
        assert!(chord.close && !chord.save && !chord.next_speed);
        // Held on, nothing more.
        let held = tracker.update(&state(button::BACK | button::START));
        assert!(!held.close);
    }
}
