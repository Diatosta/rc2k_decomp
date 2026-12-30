//! A gamepad in the menus (the game's menus otherwise take only the keyboard): any pad SDL knows,
//! on every system. The menus read one pending key (`input::take_key`), so a button gives them the
//! key of what it means; the race's own controls are the game's devices (`platform::input`), and the
//! held-key table is left alone, so driving with the pad steers nothing through the keyboard's
//! controls.

use crate::input::owner::Input;
use std::sync::atomic::Ordering::Relaxed;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Back,
    /// START in a race: Escape held long enough for a frame to see it (the race reads the
    /// held keys, at its frame rate), then let go.
    LeaveRace,
    LeaveRaceEnd,
    /// The third answer of a question.
    Third,
    /// A shoulder button: Tab, which the network lobby takes to show or hide the gaps.
    Tab,
}

// ---- answers to the game's yes / no questions ----

/// Not an answer yet.
pub(super) const NO_ANSWER: u32 = 0;

/// Notes the answer the last button gave (`input::yes_no_key`'s values), for a question to
/// take. The race's question (`drive::quit_question`) reads a typed character, the first of the
/// language's word, and shows nothing to choose from: the pad's buttons answer it directly, in
/// any language. The menus' question has items to choose from: there only Back answers
/// (`handle_yes_no`).
pub fn note_answer(input: &Input, answer: u32) {
    input.menu_answer.store(answer, Relaxed);
}

/// The noted answer, once.
pub fn take_answer(input: &Input) -> Option<u32> {
    match input.menu_answer.swap(NO_ANSWER, Relaxed) {
        NO_ANSWER => None,
        answer => Some(answer),
    }
}

/// How long START's Escape stays down in a race (ms): longer than a slow frame.
const LEAVE_HOLD: u64 = 400;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadButton {
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    South,
    East,
    West,
    Start,
    LeftShoulder,
    RightShoulder,
}

/// What a pad button did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadEdge {
    Pressed,
    Released,
}

impl PadEdge {
    /// `Pressed` for a button that went down.
    pub fn of(down: bool) -> PadEdge {
        if down {
            PadEdge::Pressed
        } else {
            PadEdge::Released
        }
    }
}

/// Where the game is when a pad button acts: START means different things.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadContext {
    /// In a menu: START enters.
    Menu,
    /// In a race: START is the pause (the keyboard's Escape).
    Race,
}

impl PadContext {
    /// `Race` while a race is being driven.
    pub fn of(in_race: bool) -> PadContext {
        if in_race {
            PadContext::Race
        } else {
            PadContext::Menu
        }
    }
}

/// The time a held direction waits before it repeats, and between repeats (ms).
const REPEAT_AFTER: u64 = 400;
const REPEAT_EVERY: u64 = 120;

/// How far the left stick must lean (of 32767) to count as a direction, and how far back it
/// must come to let go of it: the gap keeps a stick held near the line from chattering.
const STICK_PRESS: i32 = 16000;
const STICK_RELEASE: i32 = 10000;

/// One of the left stick's two axes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StickAxis {
    X,
    Y,
}

#[derive(Default)]
pub struct MenuPad {
    /// The buttons held that repeat (a direction, Enter or Tab), the latest pressed last: that
    /// one repeats, and when it is let go the one pressed before it takes over.
    held: Vec<PadButton>,
    /// When the repeating button next repeats (ms).
    repeat_due: u64,
    /// Buttons given up on as held (they never came up): ignored, and not repeating, until
    /// their release is seen once.
    ignored: Vec<PadButton>,
    /// Whether the hold in force has told the log that it repeats.
    repeat_logged: bool,
    /// When START's Escape is let go.
    leave_until: Option<u64>,
    /// The direction each stick axis (x, y) is leaning past the press line, if any.
    stick: [Option<PadButton>; 2],
    /// A joystick's hat's bits as last seen (1 up, 2 right, 4 down, 8 left).
    hat: u8,
    /// Each hat's bits as last seen by the menu controls bound to hat directions.
    bound_hats: [u8; 4],
}

impl MenuPad {
    /// Hat `hat` moved to `bits`: the bits newly set and the bits newly let go (for the menu
    /// controls bound to the hat's directions).
    pub fn bound_hat_changes(&mut self, hat: u8, bits: u8) -> (u8, u8) {
        let Some(was) = self.bound_hats.get_mut(hat as usize) else {
            return (0, 0);
        };
        let old = std::mem::replace(was, bits);
        (bits & !old, old & !bits)
    }

    /// Every held or ignored button forgotten, as after a window focus change or a screen that
    /// ran its own loops: a release the pad's events never delivered must not leave a
    /// button repeating (or the pad waiting on it).
    pub fn reset(&mut self) {
        self.held.clear();
        self.ignored.clear();
        self.stick = [None; 2];
        self.hat = 0;
        self.bound_hats = [0; 4];
        self.leave_until = None;
    }

    /// The buttons held and given up on, for the log.
    pub fn describe(&self) -> String {
        format!("held {:?}, ignored {:?}", self.held, self.ignored)
    }

    /// Whether a button that enters (the south one, START) is held down now.
    pub fn confirm_held(&self) -> bool {
        self.held
            .iter()
            .any(|&b| matches!(b, PadButton::South | PadButton::Start))
    }

    /// The confirming buttons held now are given up on: a button that reports held for ever
    /// (a phantom press) would repeat Enter for ever. They are ignored until each one is seen
    /// released; the rest of the pad goes on working. Returns whether there was one.
    pub fn give_up_confirm(&mut self) -> bool {
        let before = self.held.len();
        let (confirms, rest): (Vec<_>, Vec<_>) = self
            .held
            .iter()
            .copied()
            .partition(|b| matches!(b, PadButton::South | PadButton::Start));
        self.held = rest;
        self.ignored.extend(confirms);
        self.held.len() != before
    }

    /// Every button held now is given up on until it is seen let go: it was pressed for the screen
    /// before, and is not to repeat in the one that opens.
    pub fn give_up_held(&mut self) {
        self.ignored.append(&mut self.held);
    }

    /// A button went down or up at `now` (ms); in a race START is the pause (the keyboard's
    /// Escape), and in a menu it enters.
    pub fn button(
        &mut self,
        button: PadButton,
        edge: PadEdge,
        context: PadContext,
        now: u64,
    ) -> Option<MenuAction> {
        if edge == PadEdge::Released {
            self.ignored.retain(|&b| b != button);
            self.let_go(button, now);
            return None;
        }
        // A new press of a button given up on: it was let go unseen.
        self.ignored.retain(|&b| b != button);
        Some(match button {
            PadButton::South => {
                self.hold(button, now);
                MenuAction::Enter
            }
            PadButton::East => MenuAction::Back,
            PadButton::West => MenuAction::Third,
            PadButton::LeftShoulder | PadButton::RightShoulder => {
                self.hold(button, now);
                MenuAction::Tab
            }
            PadButton::Start if context == PadContext::Race => {
                self.leave_until = Some(now + LEAVE_HOLD);
                MenuAction::LeaveRace
            }
            PadButton::Start => {
                self.hold(button, now);
                MenuAction::Enter
            }
            direction => {
                self.hold(direction, now);
                direction_of(direction)?
            }
        })
    }

    /// `button` went down at `now`: it is the one that repeats, after the first wait.
    fn hold(&mut self, button: PadButton, now: u64) {
        self.repeat_logged = false;
        self.held.retain(|&held| held != button);
        self.held.push(button);
        self.repeat_due = now + REPEAT_AFTER;
    }

    /// `button` went up at `now`: when it was the one repeating, the button pressed before it
    /// (if still held) repeats again after the first wait.
    fn let_go(&mut self, button: PadButton, now: u64) {
        let repeating = self.held.last() == Some(&button);
        self.held.retain(|&held| held != button);
        if repeating {
            self.repeat_due = now + REPEAT_AFTER;
        }
    }

    /// The left stick's axis moved to `value` (an SDL axis, down and right positive) at
    /// `now`: leaning past the press line is that direction of the pad's cross pressed (with
    /// its repeat), coming back inside the release line lets go of it.
    pub fn stick(&mut self, axis: StickAxis, value: i16, now: u64) -> Option<MenuAction> {
        let (slot, negative, positive) = match axis {
            StickAxis::X => (0, PadButton::DpadLeft, PadButton::DpadRight),
            StickAxis::Y => (1, PadButton::DpadUp, PadButton::DpadDown),
        };
        let value = i32::from(value);
        let (press, release) = (STICK_PRESS, STICK_RELEASE);
        let leaning = if value <= -press {
            Some(negative)
        } else if value >= press {
            Some(positive)
        } else if value.unsigned_abs() > release.unsigned_abs() {
            // between the lines: as it was
            self.stick[slot]
        } else {
            None
        };
        if leaning == self.stick[slot] {
            return None;
        }
        if let Some(old) = self.stick[slot].take() {
            self.button(old, PadEdge::Released, PadContext::Menu, now);
        }
        self.stick[slot] = leaning;
        self.button(leaning?, PadEdge::Pressed, PadContext::Menu, now)
    }

    /// A joystick's hat moved to `bits` (1 up, 2 right, 4 down, 8 left) at `now`: each direction
    /// let go is let go, a direction newly pressed is that direction of the pad's cross pressed.
    pub fn hat(&mut self, bits: u8, now: u64) -> Option<MenuAction> {
        const DIRECTIONS: [(u8, PadButton); 4] = [
            (1, PadButton::DpadUp),
            (2, PadButton::DpadRight),
            (4, PadButton::DpadDown),
            (8, PadButton::DpadLeft),
        ];
        let was = std::mem::replace(&mut self.hat, bits);
        let mut action = None;
        for (bit, button) in DIRECTIONS {
            if was & bit != 0 && bits & bit == 0 {
                self.button(button, PadEdge::Released, PadContext::Menu, now);
            }
        }
        for (bit, button) in DIRECTIONS {
            if was & bit == 0 && bits & bit != 0 {
                action = action.or(self.button(button, PadEdge::Pressed, PadContext::Menu, now));
            }
        }
        action
    }

    /// The held direction's repeat, if it is due at `now`.
    pub fn tick(&mut self, now: u64) -> Option<MenuAction> {
        if self.leave_until.is_some_and(|until| now >= until) {
            self.leave_until = None;
            return Some(MenuAction::LeaveRaceEnd);
        }
        let button = *self.held.last()?;
        if now < self.repeat_due {
            return None;
        }
        self.repeat_due = now + REPEAT_EVERY;
        if !self.repeat_logged {
            self.repeat_logged = true;
            crate::program_log::log(&format!(
                "platform: the pad's {button:?} is held and repeats as a key does"
            ));
        }
        repeat_of(button)
    }
}

/// What a held button repeats: the directions, Enter (the south button and Start in a menu,
/// as a held Enter key repeats) and Tab; Back and the third answer do not.
fn repeat_of(button: PadButton) -> Option<MenuAction> {
    match button {
        PadButton::South | PadButton::Start => Some(MenuAction::Enter),
        PadButton::LeftShoulder | PadButton::RightShoulder => Some(MenuAction::Tab),
        _ => direction_of(button),
    }
}

fn direction_of(button: PadButton) -> Option<MenuAction> {
    match button {
        PadButton::DpadUp => Some(MenuAction::Up),
        PadButton::DpadDown => Some(MenuAction::Down),
        PadButton::DpadLeft => Some(MenuAction::Left),
        PadButton::DpadRight => Some(MenuAction::Right),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_mean_what_they_should() {
        let mut p = MenuPad::default();
        assert_eq!(
            p.button(PadButton::South, PadEdge::Pressed, PadContext::Menu, 0),
            Some(MenuAction::Enter)
        );
        assert_eq!(
            p.button(PadButton::East, PadEdge::Pressed, PadContext::Menu, 0),
            Some(MenuAction::Back)
        );
        assert_eq!(
            p.button(PadButton::Start, PadEdge::Pressed, PadContext::Menu, 0),
            Some(MenuAction::Enter)
        );
        assert_eq!(
            p.button(PadButton::South, PadEdge::Released, PadContext::Menu, 0),
            None
        );
    }

    #[test]
    fn a_held_enter_repeats_as_the_key_does() {
        let mut p = MenuPad::default();
        assert_eq!(
            p.button(PadButton::South, PadEdge::Pressed, PadContext::Menu, 0),
            Some(MenuAction::Enter)
        );
        assert_eq!(p.tick(399), None);
        assert_eq!(p.tick(400), Some(MenuAction::Enter));
        assert_eq!(p.tick(520), Some(MenuAction::Enter));
        assert_eq!(
            p.button(PadButton::South, PadEdge::Released, PadContext::Menu, 530),
            None
        );
        assert_eq!(p.tick(5000), None);
        // Back does not repeat.
        p.button(PadButton::East, PadEdge::Pressed, PadContext::Menu, 6000);
        assert_eq!(p.tick(7000), None);
    }

    #[test]
    fn a_second_held_button_repeats_and_gives_back_the_first() {
        let mut p = MenuPad::default();
        p.button(PadButton::South, PadEdge::Pressed, PadContext::Menu, 0);
        // A direction pressed while Enter is held is the one that repeats.
        assert_eq!(
            p.button(PadButton::DpadUp, PadEdge::Pressed, PadContext::Menu, 100),
            Some(MenuAction::Up)
        );
        assert_eq!(p.tick(499), None);
        assert_eq!(p.tick(500), Some(MenuAction::Up));
        // Let go of it: Enter, still held, repeats again after the first wait.
        p.button(PadButton::DpadUp, PadEdge::Released, PadContext::Menu, 510);
        assert_eq!(p.tick(909), None);
        assert_eq!(p.tick(910), Some(MenuAction::Enter));
        // Letting go of the first while the second is held leaves the second repeating.
        p.button(
            PadButton::DpadDown,
            PadEdge::Pressed,
            PadContext::Menu,
            1000,
        );
        p.button(PadButton::South, PadEdge::Released, PadContext::Menu, 1010);
        assert_eq!(p.tick(1400), Some(MenuAction::Down));
        p.button(
            PadButton::DpadDown,
            PadEdge::Released,
            PadContext::Menu,
            1410,
        );
        assert_eq!(p.tick(5000), None);
    }

    #[test]
    fn a_shoulder_button_is_tab() {
        let mut p = MenuPad::default();
        assert_eq!(
            p.button(
                PadButton::LeftShoulder,
                PadEdge::Pressed,
                PadContext::Menu,
                0
            ),
            Some(MenuAction::Tab)
        );
        assert_eq!(
            p.button(
                PadButton::RightShoulder,
                PadEdge::Pressed,
                PadContext::Menu,
                0
            ),
            Some(MenuAction::Tab)
        );
        assert_eq!(
            p.button(
                PadButton::RightShoulder,
                PadEdge::Released,
                PadContext::Menu,
                0
            ),
            None
        );
        assert_eq!(
            p.button(
                PadButton::LeftShoulder,
                PadEdge::Released,
                PadContext::Menu,
                0
            ),
            None
        );
        assert_eq!(p.tick(5000), None);
    }

    #[test]
    fn start_in_a_race_holds_escape_for_a_while() {
        let mut p = MenuPad::default();
        assert_eq!(
            p.button(PadButton::Start, PadEdge::Pressed, PadContext::Race, 100),
            Some(MenuAction::LeaveRace)
        );
        // Let go at once: Escape stays until a slow frame has seen it.
        assert_eq!(
            p.button(PadButton::Start, PadEdge::Released, PadContext::Race, 110),
            None
        );
        assert_eq!(p.tick(499), None);
        assert_eq!(p.tick(500), Some(MenuAction::LeaveRaceEnd));
        assert_eq!(p.tick(501), None);
    }

    #[test]
    fn an_answer_is_taken_once() {
        let input = Input::new();
        note_answer(&input, 7);
        assert_eq!(take_answer(&input), Some(7));
        assert_eq!(take_answer(&input), None);
    }

    #[test]
    fn the_left_stick_is_the_cross() {
        let mut p = MenuPad::default();
        assert_eq!(p.stick(StickAxis::Y, -5000, 0), None);
        assert_eq!(p.stick(StickAxis::Y, -20000, 10), Some(MenuAction::Up));
        // held: no new press while it stays leaning, the repeat comes from `tick`
        assert_eq!(p.stick(StickAxis::Y, -30000, 20), None);
        assert_eq!(p.tick(410), Some(MenuAction::Up));
        // back between the lines: still held
        assert_eq!(p.stick(StickAxis::Y, -12000, 420), None);
        assert_eq!(p.tick(530), Some(MenuAction::Up));
        // back to the middle: let go
        assert_eq!(p.stick(StickAxis::Y, -2000, 540), None);
        assert_eq!(p.tick(5000), None);
        // straight across to the other side
        assert_eq!(p.stick(StickAxis::X, 20000, 6000), Some(MenuAction::Right));
        assert_eq!(p.stick(StickAxis::X, -20000, 6010), Some(MenuAction::Left));
        assert_eq!(p.tick(6410), Some(MenuAction::Left));
        assert_eq!(p.stick(StickAxis::X, 0, 6420), None);
        assert_eq!(p.tick(9000), None);
    }

    #[test]
    fn a_bound_hat_reports_its_changes() {
        let mut p = MenuPad::default();
        assert_eq!(p.bound_hat_changes(1, 4), (4, 0));
        assert_eq!(p.bound_hat_changes(1, 4), (0, 0));
        assert_eq!(p.bound_hat_changes(1, 2), (2, 4));
        assert_eq!(p.bound_hat_changes(0, 1), (1, 0));
        assert_eq!(p.bound_hat_changes(9, 1), (0, 0));
    }

    #[test]
    fn a_hat_is_the_cross() {
        let mut p = MenuPad::default();
        assert_eq!(p.hat(4, 0), Some(MenuAction::Down));
        assert_eq!(p.tick(400), Some(MenuAction::Down));
        assert_eq!(p.hat(0, 410), None);
        assert_eq!(p.tick(5000), None);
        assert_eq!(p.hat(1, 6000), Some(MenuAction::Up));
    }

    #[test]
    fn a_confirm_given_up_on_stops_repeating_and_the_pad_goes_on() {
        let mut p = MenuPad::default();
        p.button(PadButton::South, PadEdge::Pressed, PadContext::Menu, 0);
        assert!(p.give_up_confirm());
        assert!(!p.confirm_held());
        assert_eq!(p.tick(5000), None);
        // The rest of the pad works.
        assert_eq!(
            p.button(
                PadButton::DpadDown,
                PadEdge::Pressed,
                PadContext::Menu,
                5100
            ),
            Some(MenuAction::Down)
        );
        assert_eq!(p.tick(5600), Some(MenuAction::Down));
        p.button(
            PadButton::DpadDown,
            PadEdge::Released,
            PadContext::Menu,
            5700,
        );
        assert_eq!(p.tick(9000), None);
        // Its release seen, it presses as usual.
        p.button(PadButton::South, PadEdge::Released, PadContext::Menu, 9100);
        assert_eq!(
            p.button(PadButton::South, PadEdge::Pressed, PadContext::Menu, 9200),
            Some(MenuAction::Enter)
        );
        assert!(p.confirm_held());
    }

    #[test]
    fn a_button_held_from_the_screen_before_does_nothing_until_pressed_anew() {
        let mut p = MenuPad::default();
        p.button(PadButton::DpadDown, PadEdge::Pressed, PadContext::Race, 0);
        p.button(PadButton::South, PadEdge::Pressed, PadContext::Race, 10);
        p.give_up_held();
        assert_eq!(p.tick(5000), None);
        p.button(PadButton::South, PadEdge::Released, PadContext::Menu, 5100);
        assert_eq!(p.tick(9000), None);
        assert_eq!(
            p.button(PadButton::South, PadEdge::Pressed, PadContext::Menu, 9100),
            Some(MenuAction::Enter)
        );
        assert_eq!(p.tick(9500), Some(MenuAction::Enter));
    }

    #[test]
    fn a_reset_forgets_every_held_button() {
        let mut p = MenuPad::default();
        p.button(PadButton::South, PadEdge::Pressed, PadContext::Menu, 0);
        p.button(PadButton::DpadRight, PadEdge::Pressed, PadContext::Menu, 10);
        p.stick(StickAxis::X, 30000, 20);
        p.reset();
        assert!(!p.confirm_held());
        assert_eq!(p.tick(9000), None);
        assert_eq!(
            p.button(
                PadButton::DpadLeft,
                PadEdge::Pressed,
                PadContext::Menu,
                9100
            ),
            Some(MenuAction::Left)
        );
    }

    #[test]
    fn a_held_confirm_is_known_until_let_go() {
        let mut p = MenuPad::default();
        assert!(!p.confirm_held());
        p.button(PadButton::South, PadEdge::Pressed, PadContext::Menu, 0);
        assert!(p.confirm_held());
        p.button(PadButton::South, PadEdge::Released, PadContext::Menu, 50);
        assert!(!p.confirm_held());
        p.button(PadButton::DpadUp, PadEdge::Pressed, PadContext::Menu, 60);
        assert!(!p.confirm_held());
    }

    #[test]
    fn a_held_direction_repeats_until_let_go() {
        let mut p = MenuPad::default();
        assert_eq!(
            p.button(PadButton::DpadUp, PadEdge::Pressed, PadContext::Menu, 1000),
            Some(MenuAction::Up)
        );
        assert_eq!(p.tick(1399), None);
        assert_eq!(p.tick(1400), Some(MenuAction::Up));
        assert_eq!(p.tick(1500), None);
        assert_eq!(p.tick(1520), Some(MenuAction::Up));
        // Another button going up changes nothing.
        p.button(PadButton::South, PadEdge::Released, PadContext::Menu, 1530);
        assert_eq!(p.tick(1640), Some(MenuAction::Up));
        p.button(PadButton::DpadUp, PadEdge::Released, PadContext::Menu, 1650);
        assert_eq!(p.tick(5000), None);
    }
}
