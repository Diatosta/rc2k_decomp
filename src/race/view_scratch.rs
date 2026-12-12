//! A view's own working state: what a view's drawing writes and reads within itself, one
//! `ViewScratch` per view slot (each player's view and each one's mirror), set back to its first
//! values as each race view's scene begins (`ViewScratch::begin`; the front end's slot keeps its
//! values between the menus' draws), passed down the drawing in a `DrawCtx`. Never read by
//! another step.
//!
//! The slots are held by `scene::scratch_store::DrawingScratch`. The race's four (views 0 and 1, mirrors 0
//! and 1) are `PartCell`s: the parts of a drawing scope get theirs from `scene::workers::draw_parts`
//! (`scene::workers::PartRun::view`), the main thread reaches them by `main_view`, `mirror` and `slot`
//! outside the parts. The front end's slot belongs to the main thread alone (`front_end`).
//!
//! Every cell in a `ViewScratch` is a plain one (the sort lists, the view's car, the matrices
//! the effects and the listener read included): the scratch is reached by one thread at a time
//! and handed from one to the next, so it is `Send` (asserted below) and not `Sync`. What
//! stays atomic beside it is `DrawingScratch`'s last-drawn-view slot and the mutex of a part's
//! noted drawing (`scene::scratch_store::PartScratch::noted`).
//!
//! Holds the two sort lists the view's drawing fills, sorts and draws and their counts, the
//! view's fog (`scene::fog`), its object's placing (`scene::object_place`) and its object lighting
//! (`scene::object_light`), its face work (`race::face_work`), its cars' drawing state
//! (`race::car_draw_state`), its matrices (`scene::view_matrices`) and its polygon pipeline's work
//! (`scene::polygon_work_store`).

use crate::errors::BadInput;
use crate::race::plain_slot::PlainSlot;
use crate::scene::polygon_work_store::FilterSwitches;

/// The most entries in either list (`rc2k_core::race::faces::MOST_VIEW_ENTRIES`).
pub const ENTRIES: usize = rc2k_core::race::faces::MOST_VIEW_ENTRIES as usize;

/// The lists' cells: the depth entries, the sort entries, then the overrun.
const CELLS: usize = 4 * ENTRIES + 0x10;

/// A view's sort lists, 8-byte entries (+0 the key, +4 the second word): the depth entries (lamps,
/// flares, cars, faces drawn by depth) and the sort entries (the course faces); then 0x10 dwords
/// that a flare's entry is read on into as a description of 0x3C bytes
/// (`scene::draw_described_object`), past the last sort entry.
pub struct SortLists {
    cells: [std::cell::Cell<u32>; CELLS],
    pub depth_entry_count: std::cell::Cell<u32>,
    pub sort_entry_count: std::cell::Cell<u32>,
}

impl SortLists {
    const fn new() -> Self {
        Self {
            cells: [const { std::cell::Cell::new(0) }; CELLS],
            depth_entry_count: std::cell::Cell::new(0),
            sort_entry_count: std::cell::Cell::new(0),
        }
    }

    /// The depth entries' cells.
    pub fn depth_entries(&self) -> &[std::cell::Cell<u32>] {
        &self.cells[..2 * ENTRIES]
    }

    /// The sort entries' cells.
    pub fn sort_entries(&self) -> &[std::cell::Cell<u32>] {
        &self.cells[2 * ENTRIES..4 * ENTRIES]
    }

    /// Depth entry `n` (the key, the second word). One past the room refused.
    pub(super) fn depth_entry(&self, n: u32) -> Result<&[std::cell::Cell<u32>], BadInput> {
        let n = n as usize;
        self.depth_entries()
            .get(2 * n..2 * n + 2)
            .ok_or(BadInput("a depth entry past the table"))
    }

    /// Sort entry `n`. One past the room refused.
    pub fn sort_entry(&self, n: u32) -> Result<&[std::cell::Cell<u32>], BadInput> {
        let n = n as usize;
        self.sort_entries()
            .get(2 * n..2 * n + 2)
            .ok_or(BadInput("a sort entry past the table"))
    }

    /// The cells from depth entry `n` on to the end (the sort entries and the overrun after
    /// them): what a flare drawn the described way reads as its description.
    pub(super) fn depth_from(&self, n: usize) -> &[std::cell::Cell<u32>] {
        self.cells.get(2 * n..).unwrap_or(&[])
    }

    /// The same from sort entry `n` on.
    pub(super) fn sort_from(&self, n: usize) -> &[std::cell::Cell<u32>] {
        self.cells.get(2 * ENTRIES + 2 * n..).unwrap_or(&[])
    }
}

/// `$f` (`Cells::copy_from` or `merge_changes`) on each part of a view's state but the sort
/// lists (`copy_drawing_from`, `merge_drawing`).
macro_rules! for_each_part {
    ($f:ident, $to:expr, $from:expr $(, $start:expr)?) => {{
        let (to, from) = ($to, $from);
        to.fog.$f(&from.fog $(, &$start.fog)?);
        to.object.$f(&from.object $(, &$start.object)?);
        to.light.$f(&from.light $(, &$start.light)?);
        to.face.$f(&from.face $(, &$start.face)?);
        to.cars.$f(&from.cars $(, &$start.cars)?);
        to.matrices.$f(&from.matrices $(, &$start.matrices)?);
        to.polygon.$f(&from.polygon $(, &$start.polygon)?);
        to.grid.$f(&from.grid $(, &$start.grid)?);
        to.course.$f(&from.course $(, &$start.course)?);
        to.quad.$f(&from.quad $(, &$start.quad)?);
        to.lamps.$f(&from.lamps $(, &$start.lamps)?);
        to.state.$f(&from.state $(, &$start.state)?);
        to.hand_off.$f(&from.hand_off $(, &$start.hand_off)?);
        to.vars.$f(&from.vars $(, &$start.vars)?);
        to.vars_taken.$f(&from.vars_taken $(, &$start.vars_taken)?);
    }};
}

/// A view slot's working state.
pub struct ViewScratch {
    /// The slot's number (`number`); a copy keeps the slot it was copied from
    /// (`copy_drawing_from`).
    slot: std::cell::Cell<u8>,
    pub lists: SortLists,
    /// The view's fog, set up at the start of its drawing (`race::set_up_fog`).
    pub fog: crate::scene::fog::Fog,
    /// The placing, fading and reflecting of the object being drawn.
    pub object: crate::scene::object_place::ObjectPlace,
    /// The view's object lighting (`scene::object_light`).
    pub light: crate::scene::object_light::ObjectLight,
    /// The course face being drawn (`race::face_work`).
    pub face: crate::race::face_work::FaceWork,
    /// The cars' drawing state (`race::car_draw_state`).
    pub cars: crate::race::car_draw_state::CarDrawState,
    /// The view's matrices and turning work (`scene::view_matrices`).
    pub matrices: crate::scene::view_matrices::ViewMatrices,
    /// The polygon pipeline's working values (`scene::polygon_work_store`).
    pub polygon: crate::scene::polygon_work_store::PolygonWork,
    /// The view's course grid (`race::view_grid`).
    pub grid: crate::race::view_grid::GridSlot,
    /// The course working values (`race::view_course`).
    pub course: crate::race::view_course::ViewCourse,
    /// The screen quad's texture coordinates and corners (`race::quad_work`).
    pub quad: crate::race::quad_work::QuadSlot,
    /// The lamps and flares (`race::lamp_work`).
    pub lamps: crate::race::lamp_work::LampWork,
    /// The camera values and the drawn car (`race::view_state`).
    pub state: PlainSlot<crate::race::view_state::ViewState>,
    /// The view's car: a copy of its block that the view's camera, matrices, course and lights read
    /// (`race::frame::load_view_car`); the physics' work car and `current_car` are not touched.
    pub car: std::cell::RefCell<crate::physics::car_store::ViewCar>,
    /// What the view's scene left its overlays (`race::scene_hand_off`).
    pub hand_off: crate::race::scene_hand_off::SceneHandOff,
    /// The view variables as the view's drawing has them: taken from the shared ones
    /// (`race().frame.view_and_records.view_vars`) as the view's drawing begins (`take_vars`),
    /// what it changed handed back on the main thread in the views' order (`hand_on_vars`).
    pub vars: PlainSlot<crate::race::view_vars_store::ViewVarsCopy>,
    /// `vars` as taken.
    vars_taken: PlainSlot<crate::race::view_vars_store::ViewVarsCopy>,
}

impl ViewScratch {
    pub(crate) const fn new(slot: u8) -> Self {
        Self {
            slot: std::cell::Cell::new(slot),
            lists: SortLists::new(),
            fog: PlainSlot::new(crate::scene::fog::FogValues::new()),
            object: PlainSlot::new(crate::scene::object_place::ObjectPlaceValues::new()),
            light: PlainSlot::new(crate::scene::object_light::ObjectLightValues::new()),
            face: PlainSlot::new(crate::race::face_work::FaceValues::new()),
            cars: PlainSlot::new(crate::race::car_draw_state::CarDrawValues::new()),
            matrices: PlainSlot::new(crate::scene::view_matrices::MatrixValues::new()),
            polygon: crate::scene::polygon_work_store::PolygonWork::new(),
            grid: PlainSlot::new(crate::race::view_grid::ViewGrid::new()),
            course: PlainSlot::new(crate::race::view_course::CourseValues::new()),
            quad: PlainSlot::new(crate::race::quad_work::QuadWork::new()),
            lamps: PlainSlot::new(crate::race::lamp_work::LampValues::new()),
            state: PlainSlot::new(crate::race::view_state::ViewState::new()),
            car: std::cell::RefCell::new(crate::physics::car_store::ViewCar::new()),
            hand_off: crate::race::scene_hand_off::SceneHandOff::new(),
            vars: PlainSlot::new(crate::race::view_vars_store::ViewVarsCopy::new()),
            vars_taken: PlainSlot::new(crate::race::view_vars_store::ViewVarsCopy::new()),
        }
    }

    /// The shared view variables (`reads.view_and_records`) into the view's (`vars`), as its
    /// drawing begins.
    pub(super) fn take_vars(&self, reads: crate::scene::workers::DrawReads<'_>) {
        let shared = reads.view_and_records.read(|records| records.view_vars);
        self.vars.reset(shared);
        self.vars_taken.reset(shared);
    }

    /// Hands what the view's drawing changed in its view variables into the shared ones (on the
    /// main thread, once it is drawn).
    pub(super) fn hand_on_vars(&self, race: &crate::race::owner::Race) {
        let (now, start) = (*self.vars.borrow(), *self.vars_taken.borrow());
        crate::memory::plain_record::PlainRecord::merge_changes(
            &mut race.frame.view_and_records.borrow_mut().view_vars,
            &now,
            &start,
        );
    }

    /// What the view's drawing changed in its view variables forgotten: handed on, it would change
    /// nothing (a pass that is only a picture, `race::draw_inset_view`).
    pub(super) fn forget_var_changes(&self) {
        self.vars.reset(*self.vars_taken.borrow());
    }

    /// Every part but the lamps and the sort lists set back to its first values: a race view's
    /// drawing starts from nothing a frame or another view before it left (held races draw and
    /// sound the same as when each part kept its last values). The lamps are the view's own and
    /// keep what its last drawing left (its light and sky read them before `race::reset_lamps`);
    /// the sort lists' counts are set at each view's start (`race::reset_lamps`).
    pub fn begin(&self) {
        self.fog
            .copy_from(&PlainSlot::new(crate::scene::fog::FogValues::new()));
        self.object.copy_from(&PlainSlot::new(
            crate::scene::object_place::ObjectPlaceValues::new(),
        ));
        self.light.copy_from(&PlainSlot::new(
            crate::scene::object_light::ObjectLightValues::new(),
        ));
        self.face.reset(crate::race::face_work::FaceValues::new());
        self.cars
            .reset(crate::race::car_draw_state::CarDrawValues::new());
        self.matrices
            .reset(crate::scene::view_matrices::MatrixValues::new());
        // What the view's set-up gave before its scene is kept: the mirror's flag
        // (`race::mirror_view_window`), the view's value (`race::fetch_view_value`) and its
        // window (`scene::view_window`). The fresh copy is made beside and copied in whole, so the
        // window is never seen reset: the mirror's part reads its view's depth while the view
        // begins.
        let fresh = crate::scene::polygon_work_store::PolygonWork::new();
        fresh.window.copy_from(&self.polygon.window);
        let mirrored = self.polygon.scalars.borrow().view_mirrored;
        fresh.scalars.borrow_mut().view_mirrored = mirrored;
        fresh.sun.borrow_mut().view_out = self.polygon.sun.borrow().view_out;
        self.polygon.copy_from(&fresh);
        // The course grid is kept: it is made again only when the view's corner moves, and a
        // stage's start marks every corner unknown (`view_grid::reset_corners`).
        self.course
            .reset(crate::race::view_course::CourseValues::new());
        self.quad.reset(crate::race::quad_work::QuadWork::new());
        self.state.reset(crate::race::view_state::ViewState::new());
    }

    /// The slot's number.
    pub fn number(&self) -> usize {
        usize::from(self.slot.get())
    }

    /// Every part but the sort lists set from `other`'s, and its slot: a copy of the view as
    /// its drawing has it now, for a piece of its drawing on another thread
    /// (`race::car_part`), which reads no list.
    pub fn copy_drawing_from(&self, other: &ViewScratch) {
        self.slot.set(other.slot.get());
        for_each_part!(copy_from, self, other);
        *self.car.borrow_mut() = other.car.borrow().clone();
    }

    /// What `now` (a copy, `copy_drawing_from`) changed since it was `start` put into this
    /// view, part by part but the sort lists: the copy's drawing put after this view's own.
    pub(super) fn merge_drawing(&self, now: &ViewScratch, start: &ViewScratch) {
        for_each_part!(merge_changes, self, now, start);
        use crate::memory::plain_record::PlainRecord;
        self.car
            .borrow_mut()
            .merge_changes(&now.car.borrow(), &start.car.borrow());
    }

    /// The view drawn (`RaceView::drawn_view`): the player whose view or mirror the slot is; the
    /// front end's slot reads the store, which only the main thread writes (the race's views set
    /// it before each is drawn).
    pub fn drawn_view(&self, race: &crate::race::owner::Race) -> u32 {
        match self.number() {
            4 => race.shared.view().drawn_view,
            // With more than two players the four slots are the players' views (no mirrors).
            n if race
                .frame
                .many_views
                .load(std::sync::atomic::Ordering::Relaxed) =>
            {
                n as u32
            }
            n => (n % 2) as u32,
        }
    }
}

// A view's scratch is handed from one thread to the next (`PartCell`'s proof needs `Send`):
// no atomic is left in it, and no cell of it may be shared by reference between threads.
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<ViewScratch>();
};

/// The slots the parts of a drawing draw: the views and the mirrors.
pub(crate) const PART_SLOTS: usize = 4;

/// How many slots there are.
pub const SLOT_COUNT: usize = 5;

/// Whether `slots` can be drawn by one part each: at least one, each a view's or a mirror's,
/// no two the same.
pub fn drawable_slots(slots: &[usize]) -> bool {
    !slots.is_empty()
        && slots.iter().all(|&s| s < PART_SLOTS)
        && slots
            .iter()
            .enumerate()
            .all(|(n, s)| !slots[..n].contains(s))
}

/// What a view's drawing works with: the race, the scene, the network session and the keys (read
/// only, by the lamps' choice), the view's own state, and whether polygons are cut at the far
/// depth.
#[derive(Clone, Copy)]
pub struct DrawCtx<'a> {
    pub race: &'a crate::race::owner::Race,
    pub scene: &'a crate::scene::owner::Scene,
    /// Read only: the keys held (`scene::set_object_light`).
    pub input: &'a crate::input::owner::Input,
    pub view: &'a ViewScratch,
    /// The scene's clock as the frame took it (`restart_clock` in `race::draw_race_scene`,
    /// before any view is drawn), what the animated shapes step by.
    pub clock: u32,
    /// Off for the own car drawn over the view (`race::draw_view_overlays`):
    /// `scene::clip_polygon_by_depth`'s far pass.
    pub far_clip: bool,
    /// The marks the faces' kinds pick: the car's while one is drawn (`race::draw_car`), none
    /// between cars, the menus' outside a race (`scene::car_marks`).
    pub marks: &'a crate::scene::car_marks::CarMarks,
    /// The drawing part's scratch (`scene::scratch_store::PartScratch`): the vertex buffer, the polygon
    /// work and the point records it draws with.
    pub part: &'a crate::scene::scratch_store::PartScratch,
    /// The stores every drawing part reads (`scene::workers::DrawReads`): the part's own inside a
    /// drawing scope, the owners' on the game's thread outside one.
    pub reads: crate::scene::workers::DrawReads<'a>,
}

impl<'a> DrawCtx<'a> {
    /// A view's drawing on its drawing part's scratch (`part`) and reads (`reads`), cut at the
    /// far depth, with no car's marks.
    #[allow(
        clippy::too_many_arguments,
        reason = "the drawing's owners, its view, scratch and reads: what the context holds"
    )]
    pub fn new(
        race: &'a crate::race::owner::Race,
        scene: &'a crate::scene::owner::Scene,
        input: &'a crate::input::owner::Input,
        view: &'a ViewScratch,
        part: &'a crate::scene::scratch_store::PartScratch,
        reads: crate::scene::workers::DrawReads<'a>,
    ) -> Self {
        Self {
            race,
            scene,
            input,
            view,
            clock: reads.scene_clock,
            far_clip: true,
            marks: &crate::scene::car_marks::NONE,
            part,
            reads,
        }
    }
}

/// The texture filter's switches the view in slot `slot` starts from (`scene::polygon_work_store`'s
/// `smooth`, `plain_first`, `plain_second`): for the first view (slot 0) the front end's slot's,
/// where the HUD's overlay left them the frame before (1, 1) or the menus' passes; for the others
/// 0 (measured: the mirror and the second view always started from what the first view's last list
/// entry left). The first view's sky is drawn smooth, the others' not. Taken on the main thread,
/// before the parts (the front end's slot is not a part's); the view's drawing is handed the
/// values.
pub fn filter_input(
    scratch: &crate::scene::scratch_store::DrawingScratch,
    slot: usize,
) -> FilterSwitches {
    if slot == 0 {
        scratch.front_end().polygon.scalars.borrow().filter
    } else {
        FilterSwitches::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `body` on a thread with room for a few views' scratch (each holds the sort lists'
    /// 1 MB, more than a test thread's stack takes by value).
    fn with_room(body: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new()
            .stack_size(16 << 20)
            .spawn(body)
            .unwrap()
            .join()
            .unwrap();
    }

    /// A view's course grid outlives its frame, and a fresh one is not taken for made: at a
    /// corner of (0, 0) a grid of record 0 everywhere would be drawn (the course vanished
    /// where a stage's camera sat at that corner).
    #[test]
    fn the_course_grid_is_kept_between_frames_and_starts_unmade() {
        with_room(|| {
            let view = ViewScratch::new(0);
            let unknown = crate::race::view_grid::UNKNOWN_CORNER;
            assert_eq!(
                (view.grid.borrow().x, view.grid.borrow().z),
                (unknown, unknown)
            );
            {
                let mut grid = view.grid.borrow_mut();
                grid.x = 0;
                grid.z = 0;
                grid.cells[3] = 42;
            }
            view.begin();
            assert_eq!((view.grid.borrow().x, view.grid.borrow().z), (0, 0));
            assert_eq!(view.grid.borrow().cells[3], 42);
        });
    }

    /// A copy answers with its source's slot; merging it back puts what it changed since it
    /// was taken over what the view changed meanwhile, and leaves the rest as the view has it.
    #[test]
    fn a_copy_is_merged_over_the_view() {
        with_room(|| {
            let (view, copy, taken) = (
                ViewScratch::new(1),
                ViewScratch::new(0),
                ViewScratch::new(0),
            );
            view.cars.borrow_mut().car_depth = 5;
            view.light.borrow_mut().view_kind = 7;
            copy.copy_drawing_from(&view);
            taken.copy_drawing_from(&view);
            assert_eq!(copy.number(), 1);
            // The view draws on; the copy changes the depth and the object number.
            view.light.borrow_mut().view_kind = 2;
            view.cars.borrow_mut().object_number = 3;
            copy.cars.borrow_mut().car_depth = 9;
            copy.cars.borrow_mut().object_number = 4;
            view.merge_drawing(&copy, &taken);
            assert_eq!(view.cars.borrow().car_depth, 9);
            assert_eq!(view.cars.borrow().object_number, 4);
            assert_eq!(view.light.borrow().view_kind, 2);
            assert_eq!(view.number(), 1);
        });
    }
}
