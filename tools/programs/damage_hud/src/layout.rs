//! Where the plate behind the labels goes: pure rules, tested on the host.
#![cfg_attr(
    not(target_arch = "wasm32"),
    allow(
        dead_code,
        reason = "the host build has tests only: the wasm program uses these"
    )
)]

/// The font the labels are drawn in (the draw list's number).
pub const FONT: u8 = 1;
/// The labels beside the car, as keys of the mod's texts (`lang/<code>.toml`): the part's short
/// name in the player's language. The figure follows the labels' column.
pub const LABELS: [&str; 3] = ["text:engine", "text:gearbox", "text:body"];
/// The most a figure is (a part's damage is 0 to 100): the widest a label can get, measured so
/// the plate holds it whatever the damage is.
pub const WIDEST_FIGURE: &str = "100";
/// Where the labels start, from the car's centre; the wheels' figures end at `WHEEL_FIGURE_END`
/// (left of the car).
pub const LABEL_X: f32 = 36.0;
pub const WHEEL_FIGURE_END: f32 = -41.0;
/// The plate's edge room beyond the widest text, each side, and the least it reaches left of the
/// car and right of it, so it never gets smaller than the car with its parts.
pub const MARGIN: f32 = 6.0;
pub const PLATE_LEAST_LEFT: f32 = -62.0;
pub const PLATE_LEAST_RIGHT: f32 = 88.0;
/// The plate's top and height, from the car's centre.
pub const PLATE_TOP: f32 = -92.0;
pub const PLATE_HEIGHT: f32 = 186.0;
/// The room between the labels' column and the figures after it.
pub const FIGURE_GAP: f32 = 6.0;
/// The widths of the texts the plate must hold, in HUD units, as the game draws them now.
pub struct Measured {
    /// Each label alone, as `LABELS` (in the player's language).
    pub labels: [f32; LABELS.len()],
    /// The widest figure.
    pub figure: f32,
}

/// Where the figures after the labels start, from the car's centre: past the widest label.
pub fn figure_x(measured: &Measured) -> f32 {
    LABEL_X + widest_label(measured) + FIGURE_GAP
}

fn widest_label(measured: &Measured) -> f32 {
    measured.labels.iter().copied().fold(0.0, f32::max)
}

/// The plate's left edge and width, from the car's centre: it holds the labels with their figures and the wheels'
/// figures with `MARGIN` on each side, and at least the car with its parts.
pub fn plate(measured: &Measured) -> (f32, f32) {
    let left = PLATE_LEAST_LEFT.min(WHEEL_FIGURE_END - measured.figure - MARGIN);
    let right = PLATE_LEAST_RIGHT.max(figure_x(measured) + measured.figure + MARGIN);
    (left, right - left)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(labels: [f32; 3], figure: f32) -> Measured {
        Measured { labels, figure }
    }

    #[test]
    fn the_plate_holds_the_widest_label_with_a_margin_on_each_side() {
        let (left, width) = plate(&measured([40.0, 40.0, 70.0], 10.0));
        assert_eq!(left, PLATE_LEAST_LEFT);
        // The figures follow the widest label: the plate reaches a margin past the last of them.
        assert_eq!(left + width, LABEL_X + 70.0 + FIGURE_GAP + 10.0 + MARGIN);
        assert_eq!(
            figure_x(&measured([40.0, 40.0, 70.0], 10.0)),
            LABEL_X + 70.0 + FIGURE_GAP
        );
    }

    #[test]
    fn a_wider_text_makes_a_wider_plate_and_a_short_one_leaves_the_car_inside() {
        let narrow = plate(&measured([10.0, 10.0, 10.0], 5.0));
        assert_eq!(
            narrow,
            (PLATE_LEAST_LEFT, PLATE_LEAST_RIGHT - PLATE_LEAST_LEFT)
        );
        let wide = plate(&measured([60.0, 80.0, 90.0], 60.0));
        assert!(wide.1 > narrow.1);
        // The wheels' figures reach left of the car: the plate follows them, with the margin.
        assert_eq!(wide.0, WHEEL_FIGURE_END - 60.0 - MARGIN);
        assert!(wide.0 < narrow.0);
    }
}
