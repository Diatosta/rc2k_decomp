//! What the editor offers when the road builder refuses a road for its heights: a small window in
//! the view that says in plain words what is wrong and has two buttons, "Set it" (the reach of the
//! bump that causes it, set to what mends it) and "Level the road here" (the fixed heights that
//! reach the place let go). Both are one undo step. What is offered is worked out by
//! `rc2k_core::stage_edit::height_fix` on the road as it is now, and found again when it changes.

use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::{Condition, Ui, WindowFlags};
use rc2k_core::stage_edit::height_fix::{self, Offer, ReachFix, apply_level, apply_reach};
use rc2k_core::stage_edit::line_tool::ReachSide;
use rc2k_core::stage_edit::lines::{Line, LinePoint};
use rc2k_core::stage_edit::road_line::MOST_GRADE;
use rc2k_core::stage_edit::trouble::{HeightTrouble, Where};

/// What was offered for a refusal: the place and the line's points it was worked out from, so that
/// it is found again when either changes.
#[derive(Default)]
pub struct OfferCache {
    worked: Option<(Where, Vec<LinePoint>, Option<Offer>)>,
}

impl OfferCache {
    /// The offer for the refusal at `place` of `line`.
    fn of(&mut self, line: &Line, place: &Where) -> Option<Offer> {
        if let Some((was, points, offer)) = &self.worked
            && was == place
            && *points == line.points
        {
            return offer.clone();
        }
        let offer = height_fix::offer(line, place);
        self.worked = Some((*place, line.points.clone(), offer.clone()));
        offer
    }
}

/// The side of a bump in words.
fn side_name(side: ReachSide) -> &'static str {
    match side {
        ReachSide::Before => "before",
        ReachSide::After => "after",
    }
}

/// The points in words: "point 7", "points 7 and 8", "points 7, 8 and 9".
fn points_say(points: &[usize]) -> String {
    let numbers: Vec<String> = points.iter().map(|k| (k + 1).to_string()).collect();
    match numbers.as_slice() {
        [] => "no point".to_owned(),
        [one] => format!("point {one}"),
        [rest @ .., last] => format!("points {} and {last}", rest.join(", ")),
    }
}

/// The reaches in words: "62 m", or "62 m before and 70 m after" when the two differ.
fn reach_say(fixes: &[ReachFix]) -> String {
    let metres = |f: &ReachFix| format!("{:.0} m", f64::from(f.mm) / 1000.0);
    match fixes {
        [only] => metres(only),
        [a, b] if a.mm == b.mm => metres(a),
        [a, b] => {
            let (before, after) = if a.side == ReachSide::Before {
                (a, b)
            } else {
                (b, a)
            };
            format!("{} before and {} after", metres(before), metres(after))
        }
        _ => String::new(),
    }
}

/// The sides the reaches are of, in words: "before", "after", "before and after".
fn sides_say(fixes: &[ReachFix]) -> String {
    match fixes {
        [only] => side_name(only.side).to_owned(),
        _ => "before and after".to_owned(),
    }
}

/// The plain words of the refusal at `place`, with what the reach fix needs.
fn say(place: &Where, trouble: HeightTrouble, reach: &[ReachFix]) -> String {
    let (a, b) = place.between;
    let whereabouts = if a == b {
        format!("At point {}", a + 1)
    } else {
        format!("Between points {} and {}", a + 1, b + 1)
    };
    let mend = match (reach.first(), trouble) {
        (Some(fix), HeightTrouble::Steep { .. }) => format!(
            "Point {} needs a longer reach {} ({}), or the heights near it need to be level.",
            fix.point + 1,
            sides_say(reach),
            reach_say(reach)
        ),
        (Some(fix), HeightTrouble::Uneven { .. }) => format!(
            "Point {} needs a shorter reach {} ({}), or the heights near it need to be level.",
            fix.point + 1,
            sides_say(reach),
            reach_say(reach)
        ),
        (None, _) => "The heights near it need to be level.".to_owned(),
    };
    match trouble {
        HeightTrouble::Steep { grade } => format!(
            "{whereabouts} the road climbs or falls at {:.0}%: the most is {:.0}%. {mend}",
            f64::from(grade) / 10.0,
            MOST_GRADE * 100.0
        ),
        HeightTrouble::Uneven { zone_mm } => format!(
            "{whereabouts} the road is not level where another road meets it: it must be level for \
             {:.0} m each side. {mend}",
            f64::from(zone_mm) / 1000.0
        ),
    }
}

/// The window, while the refusal at the marked place is one about heights of the road line being
/// edited and there is something to offer.
pub(super) fn window(ui: &Ui, editor: &mut Editor) {
    if editor.tool != Tool::Line {
        return;
    }
    let Some(place) = editor.lines.preview.place() else {
        return;
    };
    let Some(trouble) = place.height else {
        return;
    };
    let Some(line) = super::lines::current(editor).cloned() else {
        return;
    };
    if place.line.is_some_and(|id| id != line.id) {
        return;
    }
    let Some(offer) = editor.lines.offers.of(&line, &place) else {
        return;
    };
    let size = ui.current_font_size();
    let display = ui.io().display_size();
    let mut chosen: Option<Action> = None;
    ui.window(format!("{} cannot be applied###height_offer", line.label()))
        .flags(
            WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::ALWAYS_AUTO_RESIZE
                | WindowFlags::NO_COLLAPSE,
        )
        .position(
            [display[0] * 0.5 - size * 14.0, display[1] * 0.25],
            Condition::Appearing,
        )
        .bg_alpha(0.95)
        .build(|| {
            {
                let _wrap = ui.push_text_wrap_pos(size * 28.0);
                ui.text(say(&place, trouble, &offer.reach));
            }
            if let Some(first) = offer.reach.first() {
                if ui.button(format!(
                    "Set it (reach {})##height_set",
                    reach_say(&offer.reach)
                )) {
                    chosen = Some(Action::Reach);
                }
                if ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        format!(
                            "Sets the reach {} of point {} to {}.",
                            sides_say(&offer.reach),
                            first.point + 1,
                            reach_say(&offer.reach)
                        ),
                    );
                }
                ui.same_line();
            }
            if !offer.level.is_empty() {
                if ui.button("Level the road here##height_level") {
                    chosen = Some(Action::Level);
                }
                if ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        format!(
                            "Lets go the fixed heights of {}: the road's height is worked out again \
                             there, so the road is level (undo brings them back).",
                            points_say(&offer.level)
                        ),
                    );
                }
            }
        });
    match chosen {
        Some(Action::Reach) => {
            super::lines::edit(editor, |l, _| apply_reach(l, &offer.reach));
            if let Some(first) = offer.reach.first() {
                editor.message = format!(
                    "reach {} of point {} set to {}",
                    sides_say(&offer.reach),
                    first.point + 1,
                    reach_say(&offer.reach)
                );
            }
        }
        Some(Action::Level) => {
            super::lines::edit(editor, |l, _| apply_level(l, &offer.level));
            editor.message = format!(
                "the heights of {} let go: the road is level there",
                points_say(&offer.level)
            );
        }
        None => {}
    }
}

enum Action {
    Reach,
    Level,
}
