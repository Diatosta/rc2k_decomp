//! A press of the right mouse button in the view is the camera's turn when the mouse moves with
//! it, and a click, which opens the menu of the selection's commands, when it does not. This is the
//! rule that tells them apart.

/// How far the mouse may travel from where the button went down, in window pixels at the usual
/// 13-pixel text (it scales with the text), and still be a click.
pub const CLICK_REACH: f32 = 4.0;

/// A right button held in the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    start: [f32; 2],
    dragged: bool,
}

impl Press {
    pub fn begin(at: [f32; 2]) -> Press {
        Press {
            start: at,
            dragged: false,
        }
    }

    /// The mouse is at `at` (`reach`: the click's reach in pixels, for the text's size). Returns
    /// whether it is a drag now; a drag stays one, however near the mouse comes back.
    pub fn follow(&mut self, at: [f32; 2], reach: f32) -> bool {
        let across = at[0] - self.start[0];
        let down = at[1] - self.start[1];
        if across * across + down * down > reach * reach {
            self.dragged = true;
        }
        self.dragged
    }

    /// Whether the button let go now was a click: the mouse never went farther than the reach.
    pub fn is_click(&self) -> bool {
        !self.dragged
    }

    /// Where the button went down.
    pub fn start(&self) -> [f32; 2] {
        self.start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_press_is_a_click() {
        let mut press = Press::begin([100.0, 100.0]);
        assert!(!press.follow([102.0, 101.0], CLICK_REACH));
        assert!(press.is_click());
    }

    #[test]
    fn a_press_moved_past_the_reach_is_a_drag_for_good() {
        let mut press = Press::begin([100.0, 100.0]);
        assert!(press.follow([100.0, 105.0], CLICK_REACH));
        assert!(press.follow([100.0, 100.0], CLICK_REACH));
        assert!(!press.is_click());
    }

    #[test]
    fn the_reach_is_a_round_one_and_scales() {
        let mut press = Press::begin([0.0, 0.0]);
        // 3 and 3 is about 4.24 away.
        assert!(press.follow([3.0, 3.0], CLICK_REACH));
        let mut larger = Press::begin([0.0, 0.0]);
        assert!(!larger.follow([3.0, 3.0], CLICK_REACH * 2.0));
    }
}
