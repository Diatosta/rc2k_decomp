//! `menu::replay_viewer::frame`: one frame of the replay viewer (`screens::run_frame`'s function). At the
//! replay's end (`replay_at_end`) the screen is cleared (`gfx::clear_back_surface`); the scene
//! begins; unless at the end, the block's cameras are put into it (`drive::replay_frame_marks`)
//! and the frame is drawn (`race::show_replay_still`), with the names over the cars. When a picture is asked
//! (`snapshot_asked`), the request is cleared, the scene ends (`draw_calls::states::scene_layer::end_layer`), the picture is
//! saved (`snapshot`) and shown. Else, when stopped (`viewer_stopped` 1), the list's
//! texture (`viewer_list_texture`, `draw_calls::states::set_texture`), eight render states, each item, the bar's
//! quads (`drive::tyre_quad`: the frame, with blocks the bar, the two marks and the place shown
//! along it, the four buttons) and the panel (`menu::replay_viewer::panel`) are drawn; the scene
//! ends and the frame is shown (`gfx::show_frame`).
//!
//! The marks' and the place's positions are `mark * w / blocks`: a quotient past 32 bits is
//! refused, before the bar is drawn.

use crate::errors::Refused;
use crate::owners::Owners;
use crate::race::owner::Race;
use crate::race::viewer_screen_store::ViewerPanel;

/// Draws one viewer frame; returns whether the frame was lost.
pub(super) fn viewer_frame(o: Owners<'static>) -> Result<bool, Refused> {
    let (system, gfx, race) = (o.system, o.gfx, o.race);
    let replay = &race.replay;
    if race.shared.replay_file().replay_at_end {
        crate::gfx::clear_back_surface::clear_back_surface(gfx, system)?;
    }
    // Beginning the scene cannot fail.
    crate::draw_calls::states::scene_layer::begin_layer(
        &o.gfx.draw_calls,
        o.scene.scratch.game_scratch(),
    );
    if !race.shared.replay_file().replay_at_end {
        crate::drive::replay_frame_marks::replay_frame_marks(race)?;
        crate::race::show_replay_still::show_replay_still(race, o)?;
        draw_names(o);
    }
    if replay.replay_view().snapshot_asked.get() {
        replay.replay_view().snapshot_asked.set(false);
        // Nor can ending it.
        crate::draw_calls::states::scene_layer::end_layer(&o.gfx.draw_calls);
        crate::menu::replay_viewer::snapshot::viewer_snapshot(gfx, o.system)?;
    } else {
        let stopped_now = race.shared.replay_file().viewer_stopped;
        if stopped_now {
            stopped(race, o)?;
        }
        crate::draw_calls::states::scene_layer::end_layer(&o.gfx.draw_calls);
        // The highlighted button's name goes over the finished frame; a render has none.
        if stopped_now && !crate::video::active() {
            crate::menu::replay_viewer::render_row::draw_mods_label(o)?;
            crate::menu::replay_viewer::tip::draw(o)?;
            crate::menu::replay_viewer::item::draw_numbers(
                o,
                &race.replay.replay_view().viewer_list,
            )?;
        }
    }
    // Not shown: the frame is lost.
    Ok(!crate::shell::frame::show_frame_now(o))
}

/// The names over the cars, on the picture as drawn so far and so under the panel. The scene stays
/// open: the panel draws with the states the picture leaves (no depth test between its pieces).
fn draw_names(o: Owners<'static>) {
    crate::draw_calls::fans::noted::flush();
    if let Some(_locked) = crate::gfx::with_locked_surface::lock_or_join(o.gfx, o.system) {
        crate::net::car_names::draw(o);
    }
}

/// The list, the bar and the panel (stopped).
fn stopped(race: &Race, o: Owners<'static>) -> Result<(), Refused> {
    let (list_state, system) = (&o.menus.list, o.system);
    let replay = &race.replay;
    let shared = &race.shared;
    use rc2k_core::race::viewer_flow::{LIST_STATES, bar_places, mark_x, place_x};
    let part = o.scene.scratch.game_scratch();
    crate::draw_calls::states::set_texture::set_texture(
        part,
        shared.replay_file().viewer_list_texture,
    );
    for (value, state) in LIST_STATES {
        crate::draw_calls::states::set_render_state::set_render_state(part, value, state);
    }
    let list = &replay.replay_view().viewer_list;
    for (index, item) in (0..).zip(&list.items) {
        crate::menu::replay_viewer::item::draw_viewer_item(
            race, list_state, item, index, system, o.scene,
        )?;
    }
    crate::menu::replay_viewer::render_row::draw_button(race, list_state, system, o.scene)?;
    // The dark strip and the view-name row span the screen; the time bar's middle stretches
    // between its two ends, which keep the 4:3 spacing from the time pieces at the screen's
    // edges; the marks and the place on it move with it but keep their shape.
    use rc2k_core::hud::anchor::{Edge, Spread};
    let (from, to, frame_uv, body_uv, mark_uv, place_uv, button_uv) = {
        let v = race.viewer_panel();
        let [a, b, c, d, _] = v.frame_picture_rect;
        (
            v.bar_rect[0],
            v.bar_rect[0].wrapping_add(v.bar_rect[2]),
            [a, b, c, d],
            v.button_body_rect,
            v.mark_picture_rect,
            v.place_picture_rect,
            v.button_picture_rect,
        )
    };
    let quad = |uv: [u32; 4], piece: Piece, colour: u32| {
        let (rect, scales) = {
            let v = race.viewer_panel();
            (piece.rect(&v), v.quad_scales())
        };
        let span = |from: u32, from_edge, to: u32, to_edge, keep_shape| Spread::Span {
            from,
            from_edge,
            to,
            to_edge,
            keep_shape,
        };
        let end = |r: [u32; 4]| r[0].wrapping_add(r[2]);
        let spread = match piece {
            Piece::Bar => span(from, Edge::Left, to, Edge::Right, false),
            Piece::Mark | Piece::Place => span(from, Edge::Left, to, Edge::Right, true),
            // The view-name row: player 1's light at the left edge, player 2's in the middle,
            // each name's strip stretched from its light to the next piece.
            Piece::ButtonA => Spread::Left,
            Piece::ButtonC => Spread::Centred,
            Piece::ButtonB => span(rect[0], Edge::Left, end(rect), Edge::Centre, false),
            Piece::ButtonD => span(rect[0], Edge::Centre, end(rect), Edge::Right, false),
            Piece::BarFrame => Spread::Fill,
        };
        crate::drive::tyre_quad::quad_of(
            uv,
            rect,
            colour,
            scales,
            system,
            o.scene.scratch.game_scratch(),
            spread,
        )
    };
    quad(frame_uv, Piece::BarFrame, 0xFF_FFFF)?;
    let blocks = shared.replay_file().index.block_count;
    if blocks != 0 {
        let (w, x) = {
            let v = race.viewer_panel();
            (v.bar_rect[2], v.bar_rect[0])
        };
        let [first, second, here] = bar_places(
            (
                race.viewer_buffers().mark_in,
                race.viewer_buffers().mark_out,
            ),
            replay.replay_view().replay_block.get(),
            replay.replay_view().replay_frame.get(),
            w,
            blocks,
        )?;
        quad(body_uv, Piece::Bar, 0xFF00)?;
        race.viewer_panel_mut().mark_rect[0] = mark_x(first.0, x);
        quad(mark_uv, Piece::Mark, 0xFF_FFFF)?;
        race.viewer_panel_mut().mark_rect[0] = mark_x(second.0, x);
        quad(mark_uv, Piece::Mark, 0xFF_FFFF)?;
        race.viewer_panel_mut().place_rect[0] = place_x(here.0, x);
        quad(place_uv, Piece::Place, 0xFF_FFFF)?;
        quad(button_uv, Piece::ButtonA, 0xFF_FFFF)?;
        quad(button_uv, Piece::ButtonC, 0xFF_FFFF)?;
        quad(body_uv, Piece::ButtonB, 0xFF_FFFF)?;
        quad(body_uv, Piece::ButtonD, 0xFF_FFFF)?;
        crate::menu::replay_viewer::panel::draw_viewer_panel(
            o.string_owners(),
            race,
            o.gfx,
            o.strings,
            o.system,
            o.scene,
        )?;
    }
    Ok(())
}

/// The panel's rectangles the bar's quads are drawn at.
#[derive(Clone, Copy)]
enum Piece {
    /// The dark strip of the whole bar.
    BarFrame,
    /// The time bar.
    Bar,
    /// A mark on the bar.
    Mark,
    /// The place marker on the bar.
    Place,
    /// The four buttons' ends and bodies, left to right.
    ButtonA,
    ButtonB,
    ButtonC,
    ButtonD,
}

impl Piece {
    /// Where the piece is now.
    fn rect(self, panel: &ViewerPanel) -> [u32; 4] {
        match self {
            Piece::BarFrame => panel.bar_frame_rect,
            Piece::Bar => panel.bar_rect,
            Piece::Mark => panel.mark_rect,
            Piece::Place => panel.place_rect,
            Piece::ButtonA => panel.button_rect_a,
            Piece::ButtonB => panel.button_rect_b,
            Piece::ButtonC => panel.button_rect_c,
            Piece::ButtonD => panel.button_rect_d,
        }
    }
}
