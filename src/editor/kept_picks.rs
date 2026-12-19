//! The picks kept through an edit that numbers the course's faces anew (a mod's program building
//! the course again, the stage made again from its file, faces added or deleted): named before the
//! edit as the editor shows them, found again after it (`rc2k_core::stage_edit::refind`).

use super::state::Editor;
use rc2k_core::stage_edit::corner_picks;
use rc2k_core::stage_edit::image::dword;
use rc2k_core::stage_edit::look::is_object;
use rc2k_core::stage_edit::pick::Hit;
use rc2k_core::stage_edit::refind::{self, After, CornerName, FaceName, Shape};

/// What is picked, named so that a course numbered anew finds it again.
#[derive(Clone, Debug, Default)]
pub struct PickNames {
    /// The selected faces.
    faces: Vec<FaceName>,
    /// The face under the cursor (the details' face).
    picked: Option<FaceName>,
    /// The picked corners, in the order they were picked.
    corners: Vec<CornerName>,
    /// The faces from this number on are ones the edit made (`u32::MAX`: the edit made none the
    /// names are to look for).
    fresh_from: u32,
}

impl PickNames {
    /// The names with the faces from `count` on counted as the edit's own.
    pub fn made_from(mut self, count: usize) -> Self {
        self.fresh_from = u32::try_from(count).unwrap_or(u32::MAX);
        self
    }

    /// Names of faces alone (what an edit will make, to be picked when the course is made).
    pub fn of_faces(faces: Vec<FaceName>) -> Self {
        Self {
            faces,
            picked: None,
            corners: Vec::new(),
            fresh_from: u32::MAX,
        }
    }

    /// The numbers the faces named had (a face may come more than once).
    pub fn numbers(&self) -> impl Iterator<Item = u32> + '_ {
        self.faces
            .iter()
            .chain(&self.picked)
            .map(|name| name.number)
            .chain(self.corners.iter().map(|corner| corner.face))
    }
}

/// The corner points of face `n` as picking names them: a drawn face's corners, a marker's one
/// point (an object's, a lamp's, a camera's, a sound's: every marker can be picked); `None` for no
/// such face.
fn corner_points(editor: &Editor, n: u32) -> Option<Vec<u32>> {
    let face = editor.image.faces.get(n as usize)?;
    if rc2k_core::stage_edit::image::is_drawn(face) {
        return Some(editor.image.corner_numbers(face));
    }
    let point = dword(face, 4);
    ((point as usize) < editor.image.points.len()).then(|| vec![point])
}

impl Editor {
    /// The picks named as the course shows them now (a move not shown yet at its place).
    pub fn pick_names(&self) -> PickNames {
        let name = |n: u32| {
            let object = self.image.faces.get(n as usize).is_some_and(is_object);
            let corners = corner_points(self, n)?
                .into_iter()
                .filter_map(|p| self.shown(p))
                // An object a mode is moving stands where the move puts it.
                .map(|at| {
                    if !object {
                        return at;
                    }
                    self.moving
                        .iter()
                        .find(|(from, _)| *from == at)
                        .map_or(at, |&(_, to)| to)
                })
                .collect();
            Some(FaceName {
                number: n,
                corners,
                away: self.session.is_removed(n),
            })
        };
        let corners = self
            .merge_picks
            .iter()
            .filter_map(|c| {
                Some(CornerName {
                    face: c.face,
                    corner: corner_points(self, c.face)
                        .and_then(|points| points.iter().position(|&p| p == c.point)),
                    place: self.shown(c.point)?,
                })
            })
            .collect();
        PickNames {
            faces: self.selected.iter().filter_map(|&n| name(n)).collect(),
            picked: self.picked_face().and_then(name),
            corners,
            fresh_from: u32::MAX,
        }
    }

    /// The picks of `names` found in the course as it is now. `follow` gives the number a face has
    /// now when the edit kept its number (`None`: the edit numbered it anew, or the edit does not
    /// say). Returns what to say when picked faces were not found again (they are let go: the edit
    /// took them away, or they stand nowhere they can be found), for the status line.
    #[must_use]
    pub fn refind_picks(
        &mut self,
        names: &PickNames,
        follow: &dyn Fn(u32) -> Option<u32>,
    ) -> Option<String> {
        let shape = |n: u32| {
            Some(Shape {
                corners: corner_points(self, n)?,
                away: self.session.is_removed(n),
            })
        };
        let fresh = |n: u32| n >= names.fresh_from;
        let after = After {
            points: &self.image.points,
            count: u32::try_from(self.image.faces.len()).unwrap_or(u32::MAX),
            shape: &shape,
            fresh: &fresh,
        };
        let faces = refind::found(&names.faces, follow, &after);
        let picked = names.picked.as_ref().and_then(|name| {
            refind::faces(std::slice::from_ref(name), follow, &after)
                .first()
                .copied()
        });
        let found = refind::corners(&names.corners, follow, &after);
        self.selected = faces.faces.into_iter().collect();
        self.hits = picked
            .map(|face| {
                vec![Hit {
                    face,
                    distance: 0.0,
                }]
            })
            .unwrap_or_default();
        self.picked = 0;
        self.facts = None;
        let mut picks = Vec::new();
        corner_picks::add_new(&self.image.points, &mut picks, &found);
        self.merge_picks = picks;
        self.sync_corners();
        (faces.lost > 0).then(|| {
            let what = super::words::count(faces.lost, "picked face");
            crate::program_log::log(&format!(
                "editor: {what} not found again after the course was made again (let go)"
            ));
            format!("{what} not found again (taken away or moved off) and let go")
        })
    }

    /// The picks after a step of the session that added or deleted faces: each face follows its
    /// number to the one it has now (the session's step says), a face the step deleted is let go,
    /// and the corners stay picked through their faces while they are still used.
    pub fn follow_renumbered(&mut self) {
        let count = self.image.faces.len();
        let follow = |face: u32| {
            self.session
                .follow_face(face)
                .filter(|&n| (n as usize) < count)
        };
        let selected = self.selected.iter().filter_map(|&f| follow(f)).collect();
        let picked = self.picked_face().and_then(follow);
        let picks: Vec<_> = self
            .merge_picks
            .iter()
            .filter_map(|c| {
                Some(rc2k_core::stage_edit::weld::Corner {
                    face: follow(c.face)?,
                    point: c.point,
                })
            })
            .collect();
        self.selected = selected;
        self.hits = picked
            .map(|face| {
                vec![Hit {
                    face,
                    distance: 0.0,
                }]
            })
            .unwrap_or_default();
        self.picked = 0;
        self.facts = None;
        self.merge_picks = picks;
        self.keep_corner_picks();
    }
}
