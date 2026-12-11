//! The editor's one control for a number: a slider or a drag box that also takes a typed value
//! (Ctrl+click types, and so does a click on a drag box that does not move; Tab reaches it, Enter or Tab finishes). Every length, turn
//! and opacity the editor shows as a number uses it, so they look and behave the same: the value
//! with its unit ("3500.00 m"), the label beside it, a tooltip that says how to type.

use crate::platform::ffi::imgui::ui::Ui;
use std::cell::RefCell;

/// How the control is moved by the mouse.
#[derive(Clone, Copy)]
pub(super) enum Scale {
    /// A slider over a range (a typed value may lie beyond it).
    Slider { low: f64, high: f64 },
    /// A drag box with no range: `speed` per pixel (Shift finer, Alt faster).
    Drag { speed: f32 },
}

/// How the number is shown: its decimals and its unit, as in "3500.00 m".
#[derive(Clone, Copy)]
pub(super) struct Format {
    pub decimals: usize,
    pub unit: &'static str,
}

impl Format {
    /// Metres with `decimals` places.
    pub(super) const fn metres(decimals: usize) -> Self {
        Self {
            decimals,
            unit: "m",
        }
    }

    /// Degrees with `decimals` places.
    pub(super) const fn degrees(decimals: usize) -> Self {
        Self {
            decimals,
            unit: "deg",
        }
    }

    /// The printf format imgui shows the value with.
    fn printf(self) -> String {
        if self.unit.is_empty() {
            format!("%.{}f", self.decimals)
        } else {
            format!("%.{}f {}", self.decimals, self.unit)
        }
    }

    /// Whether `now` differs from `start` by what the control can show: going through a control with
    /// Tab (which turns it into a text box holding the rounded value) is not a change.
    fn differs(self, start: f64, now: f64) -> bool {
        let unit = 10f64.powi(-(self.decimals as i32));
        (now - start).abs() >= unit / 2.0
    }
}

/// One number control: build it, then ask for its change live or when it is finished.
pub(super) struct Field<'a> {
    label: &'a str,
    scale: Scale,
    format: Format,
    tip: &'a str,
    rest: Option<&'a dyn Fn(f64) -> f64>,
}

/// The control being changed: its label, the value it had and the value it has now.
type Held = Option<(String, f64, f64)>;

thread_local! {
    static HELD: RefCell<Held> = const { RefCell::new(None) };
}

impl<'a> Field<'a> {
    pub(super) fn new(label: &'a str, scale: Scale, format: Format) -> Self {
        Self {
            label,
            scale,
            format,
            tip: "",
            rest: None,
        }
    }

    /// What the tooltip says about the value (how to change it is added).
    pub(super) fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }

    /// The rule that settles a value moved with the mouse or typed (a radius below the least rests
    /// at the least, say).
    pub(super) fn rest(mut self, rest: &'a dyn Fn(f64) -> f64) -> Self {
        self.rest = Some(rest);
        self
    }

    /// Draws the control on `value`; true each frame the value changed (a live preview). For
    /// numbers whose every change is taken at once.
    pub(super) fn live(&self, ui: &Ui, value: &mut f64) -> bool {
        let moved = self.draw(ui, value);
        if moved && let Some(rest) = self.rest {
            *value = rest(*value);
        }
        self.tooltip(ui);
        moved
    }

    /// Draws the control on `shown`; the new value once the change is finished (the mouse let go, or
    /// the typed number left with Enter or Tab), so a change is one undo step. While it is being
    /// changed the control shows the changing value.
    pub(super) fn finished(&self, ui: &Ui, shown: f64) -> Option<f64> {
        let (start, mut value) = HELD.with_borrow(|held| match held {
            Some((label, start, now)) if label == self.label => (*start, *now),
            _ => (shown, shown),
        });
        if self.draw(ui, &mut value) {
            if let Some(rest) = self.rest {
                value = rest(value);
            }
            HELD.with_borrow_mut(|held| {
                *held = Some((self.label.to_owned(), start, value));
            });
        }
        self.tooltip(ui);
        let ours = HELD.with_borrow(|held| held.as_ref().is_some_and(|(l, ..)| l == self.label));
        if !ours {
            return None;
        }
        if ui.is_item_deactivated() {
            HELD.with_borrow_mut(|held| *held = None);
            return self.format.differs(start, value).then_some(value);
        }
        if !ui.is_item_active() {
            // Not changed any more (the window went away, say): the value is not kept.
            HELD.with_borrow_mut(|held| *held = None);
        }
        None
    }

    /// The imgui item. True when the value changed.
    fn draw(&self, ui: &Ui, value: &mut f64) -> bool {
        let format = self.format.printf();
        match self.scale {
            Scale::Slider { low, high } => ui
                .slider_config(self.label, low, high)
                .try_display_format(format)
                .is_ok_and(|slider| slider.build(value)),
            Scale::Drag { speed } => ui
                .drag_config::<_, f64>(self.label)
                .speed(speed)
                .try_display_format(format)
                .is_ok_and(|drag| drag.build(ui, value)),
        }
    }

    /// The tooltip: what the number is, then how it is changed.
    fn tooltip(&self, ui: &Ui) {
        if !ui.is_item_hovered() {
            return;
        }
        let how = match self.scale {
            Scale::Slider { .. } => {
                "Drag to change it, or Ctrl+click it (Tab reaches it too) and type a value."
            }
            Scale::Drag { .. } => {
                "Drag to change it (Shift finer, Alt faster), or click it without moving (Ctrl+click works too) and type a value."
            }
        };
        if self.tip.is_empty() {
            super::hint::tip(ui, how);
        } else {
            super::hint::tip(ui, format!("{}\n{how}", self.tip));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_format_has_its_unit_and_places() {
        assert_eq!(Format::metres(2).printf(), "%.2f m");
        assert_eq!(Format::degrees(1).printf(), "%.1f deg");
    }

    #[test]
    fn a_change_is_what_the_places_can_show() {
        let f = Format::metres(1);
        assert!(!f.differs(12.3, 12.3));
        assert!(!f.differs(12.3, 12.34));
        assert!(f.differs(12.3, 12.4));
        assert!(f.differs(0.0, -0.05));
    }
}
