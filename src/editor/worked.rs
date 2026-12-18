//! The heights of a road line's points as the build works them out, kept for the views.
//!
//! A road point that fixes no height follows the road's slope; the editor shows it at that height
//! (and the line's curve with it), worked out live from the points as they are shown, so that a
//! drag or a typed height moves the others in step. The rule is `road_line::worked`, the one the
//! build uses.

use rc2k_core::stage_edit::lines::{Line, LinePoint, Spec};
use rc2k_core::stage_edit::road_line::{self, Worked};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// A line's points and settings and the heights worked out for them (none for a line with no road).
type Kept = (Vec<LinePoint>, Spec, Option<Arc<Worked>>);

/// The heights (and a main road's start and finish) worked out for each line, found again when its
/// points or settings change.
#[derive(Default)]
pub struct WorkedCache {
    by_line: RefCell<HashMap<u32, Kept>>,
}

impl WorkedCache {
    /// The heights of road line `line` as its points stand; none for a line that is not a road
    /// or has no road yet.
    pub fn of(&self, line: &Line) -> Option<Arc<Worked>> {
        if !matches!(line.spec, Spec::Road(_)) || line.points.len() < 2 {
            return None;
        }
        let mut cache = self.by_line.borrow_mut();
        if let Some((points, spec, worked)) = cache.get(&line.id)
            && *points == line.points
            && *spec == line.spec
        {
            return worked.clone();
        }
        let worked = road_line::worked(line).map(Arc::new);
        cache.insert(line.id, (line.points.clone(), line.spec, worked.clone()));
        worked
    }

    /// `line` with the height of every point it leaves unfixed filled in as the road works it out
    /// (millimetres), for placing the points where they are drawn. A line with no worked heights
    /// is as it was.
    pub fn lifted(&self, line: &Line) -> Line {
        let mut out = line.clone();
        if let Some(worked) = self.of(line) {
            for (p, &metres) in out.points.iter_mut().zip(&worked.heights) {
                p.height.get_or_insert((metres * 1000.0).round() as i32);
            }
        }
        out
    }
}
