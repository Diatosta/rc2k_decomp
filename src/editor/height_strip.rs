//! The road's height along it, side-on: a small strip in the Item panel's point block with the
//! road's height profile from its start to its end, the points that fix a height as handles (a
//! square each, a bump's reach as a bar under the strip) and a drag of a handle up or down that
//! fixes that point's height (one undo step, when the button is let go). The profile is
//! `rc2k_core::stage_edit::height_fix::strip`.

use super::state::Editor;
use crate::platform::ffi::imgui::ui::{MouseButton, Ui};
use rc2k_core::stage_edit::height_fix::{self, Follower, Handle, Strip};
use rc2k_core::stage_edit::line_tool;
use rc2k_core::stage_edit::lines::Line;
use std::collections::BTreeSet;

/// The strip's height in font heights, and how many places along the road the profile is sampled.
const HEIGHT: f32 = 7.0;
const SAMPLES: usize = 240;
/// The room the height labels take at the left, and the padding round the plot, in font heights.
const LABELS: f32 = 3.2;
const PAD: f32 = 0.6;
/// The size of a handle's square, in font heights, and how near the mouse must be to take it.
const HANDLE: f32 = 0.45;
const TAKE: f32 = 1.0;
/// How far the scale reaches beyond the heights the road has, as a share of their range (at the
/// least `LEAST_MARGIN` metres), so that a handle can be dragged beyond them.
const MARGIN: f64 = 0.25;
const LEAST_MARGIN: f64 = 1.0;
/// The colours: the profile, a handle, the chosen point's, the bump reaches, the axis.
const CURVE: [f32; 4] = [1.0, 0.75, 0.25, 1.0];
const FIXED: [f32; 4] = [0.95, 0.95, 0.95, 1.0];
const CHOSEN: [f32; 4] = [1.0, 0.35, 0.3, 1.0];
const FOLLOWER: [f32; 4] = [0.7, 0.75, 0.85, 0.75];
const REACH: [f32; 4] = [0.4, 0.8, 1.0, 0.8];
const AXIS: [f32; 4] = [0.55, 0.6, 0.7, 0.8];
const BACK: [f32; 4] = [0.05, 0.06, 0.09, 0.9];

/// What the strip keeps between frames: the handle being dragged.
#[derive(Default)]
pub struct StripState {
    held: Option<Held>,
}

/// A handle taken: its line and point, the height it is dragged to (metres) and the scale the
/// strip had when it was taken (kept while it is held, so that the drawing does not jump).
#[derive(Clone, Copy, Debug)]
struct Held {
    line: u32,
    point: usize,
    height: f64,
    range: (f64, f64),
}

/// The scale of the strip: the lowest and highest height shown, widened.
fn scale_of(strip: &Strip) -> (f64, f64) {
    let (low, high) = strip.range();
    let margin = ((high - low) * MARGIN).max(LEAST_MARGIN);
    (low - margin, high + margin)
}

/// Where the strip's plot is in the window: its top left and its size.
struct Plot {
    at: [f32; 2],
    size: [f32; 2],
    length: f64,
    range: (f64, f64),
}

impl Plot {
    fn x(&self, way: f64) -> f32 {
        self.at[0] + (way / self.length.max(1e-9)) as f32 * self.size[0]
    }

    fn y(&self, height: f64) -> f32 {
        let share = (height - self.range.0) / (self.range.1 - self.range.0);
        self.at[1] + self.size[1] * (1.0 - share as f32)
    }

    /// The height at window height `y`.
    fn height_at(&self, y: f32) -> f64 {
        let share = 1.0 - f64::from((y - self.at[1]) / self.size[1]);
        self.range.0 + share * (self.range.1 - self.range.0)
    }

    fn place(&self, h: &Handle) -> [f32; 2] {
        [self.x(h.way), self.y(h.height)]
    }

    fn place_follower(&self, f: &Follower) -> [f32; 2] {
        [self.x(f.way), self.y(f.height)]
    }
}

/// The strip of the road line being edited, in the panel where the cursor is.
pub(super) fn strip(ui: &Ui, editor: &mut Editor, line: &Line) {
    let size = ui.current_font_size();
    // What the road is now; a handle being dragged is shown where it is dragged to.
    let held = editor.lines.strip.held.filter(|h| h.line == line.id);
    let mut shown = line.clone();
    if let Some(h) = held {
        line_tool::set_height(
            &mut shown,
            &BTreeSet::from([h.point]),
            Some(line_tool::typed_millimetres(h.height)),
        );
    }
    let Some(strip) = height_fix::strip(&shown, SAMPLES) else {
        return;
    };
    ui.text("Height along the road (side-on)");
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The road's height from its start (left) to its end (right). The squares are the points \
             that fix a height: drag one up or down to fix its height. A small circle is a point \
             that fixes none, at the height the road works out for it (click it to choose it). A \
             bar under the strip is a bump's reach.",
        );
    }
    let width = ui.content_region_avail()[0].max(size * 8.0);
    let origin = ui.cursor_screen_pos();
    ui.invisible_button("##heightstrip", [width, size * HEIGHT]);
    let hovered = ui.is_item_hovered();
    let range = held.map_or_else(|| scale_of(&strip), |h| h.range);
    let plot = Plot {
        at: [origin[0] + size * LABELS, origin[1] + size * PAD],
        size: [
            (width - size * (LABELS + PAD)).max(1.0),
            (size * (HEIGHT - 2.0 * PAD)).max(1.0),
        ],
        length: strip.length,
        range,
    };
    let mouse = ui.mouse_pos();
    let chosen = &editor.lines.selected;
    let list = ui.get_window_draw_list();
    list.add_rect(origin, [origin[0] + width, origin[1] + size * HEIGHT], BACK)
        .filled(true)
        .build();
    for height in [range.0, range.1] {
        let y = plot.y(height);
        list.add_line([plot.at[0], y], [plot.at[0] + plot.size[0], y], AXIS)
            .build();
        list.add_text(
            [origin[0] + size * 0.2, y - size * 0.5],
            AXIS,
            format!("{height:.0} m"),
        );
    }
    let curve: Vec<[f32; 2]> = strip
        .samples
        .iter()
        .map(|&(way, height)| [plot.x(way), plot.y(height)])
        .collect();
    list.add_polyline(curve, CURVE).thickness(2.0).build();
    for handle in &strip.handles {
        let at = plot.place(handle);
        if handle.bump {
            // The reach, as a bar under the strip.
            let from = plot.x((handle.way - handle.reach[0]).max(0.0));
            let to = plot.x((handle.way + handle.reach[1]).min(strip.length));
            let y = plot.at[1] + plot.size[1] + size * 0.15;
            list.add_line([from, y], [to, y], REACH)
                .thickness(3.0)
                .build();
        }
        let half = size * HANDLE / 2.0;
        let tone = if chosen.contains(&handle.point) {
            CHOSEN
        } else {
            FIXED
        };
        list.add_rect(
            [at[0] - half, at[1] - half],
            [at[0] + half, at[1] + half],
            tone,
        )
        .filled(held.is_some_and(|h| h.point == handle.point))
        .thickness(1.5)
        .build();
    }
    for f in &strip.followers {
        let at = plot.place_follower(f);
        let tone = if chosen.contains(&f.point) {
            CHOSEN
        } else {
            FOLLOWER
        };
        list.add_circle(at, size * HANDLE / 2.0, tone)
            .thickness(1.5)
            .build();
    }
    drop(list);
    // A point that fixes no height: chosen by a click, with what the road gives it said.
    let follower = strip
        .followers
        .iter()
        .map(|f| {
            let at = plot.place_follower(f);
            let (dx, dy) = (at[0] - mouse[0], at[1] - mouse[1]);
            (f, dx * dx + dy * dy)
        })
        .filter(|(_, d2)| *d2 <= size * TAKE * size * TAKE)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(f, _)| *f);
    // The handle nearest the mouse, within reach.
    let near = strip
        .handles
        .iter()
        .map(|h| {
            let at = plot.place(h);
            let (dx, dy) = (at[0] - mouse[0], at[1] - mouse[1]);
            (h, dx * dx + dy * dy)
        })
        .filter(|(_, d2)| *d2 <= size * TAKE * size * TAKE)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(h, _)| *h);
    if hovered
        && near.is_none()
        && let Some(f) = follower
    {
        super::hint::tip(
            ui,
            format!(
                "Point {}: {:.2} m, {:.0} m along the road (follows the slope: it fixes no height)",
                f.point + 1,
                f.height,
                f.way
            ),
        );
        if ui.is_mouse_clicked(MouseButton::Left) && held.is_none() {
            editor.lines.selected = BTreeSet::from([f.point]);
        }
    }
    if hovered && let Some(h) = near {
        super::hint::tip(
            ui,
            format!(
                "Point {}: {:.2} m, {:.0} m along the road{}",
                h.point + 1,
                h.height,
                h.way,
                if h.bump {
                    format!(
                        " (a bump: reach {:.0} m before, {:.0} m after)",
                        h.reach[0], h.reach[1]
                    )
                } else {
                    " (part of the long slope)".to_owned()
                }
            ),
        );
    }
    if held.is_none() {
        if hovered
            && ui.is_mouse_clicked(MouseButton::Left)
            && let Some(h) = near
        {
            editor.lines.selected = BTreeSet::from([h.point]);
            editor.lines.strip.held = Some(Held {
                line: line.id,
                point: h.point,
                height: h.height,
                range,
            });
        }
        return;
    }
    let Some(mut now) = held else {
        return;
    };
    if ui.is_mouse_down(MouseButton::Left) {
        now.height = plot.height_at(mouse[1]).clamp(range.0, range.1);
        editor.lines.strip.held = Some(now);
        return;
    }
    // Let go: the point's height is fixed there, one step.
    editor.lines.strip.held = None;
    let mm = line_tool::typed_millimetres(now.height);
    if line.points.get(now.point).and_then(|p| p.height) != Some(mm) {
        super::lines::edit(editor, |l, _| {
            line_tool::set_height(l, &BTreeSet::from([now.point]), Some(mm));
        });
        editor.message = format!(
            "point {} fixed at {:.2} m",
            now.point + 1,
            f64::from(mm) / 1000.0
        );
    }
}
