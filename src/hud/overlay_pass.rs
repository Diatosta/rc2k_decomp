//! The race frame's 2D pass: the players (`split`); `scene::depth_buffer_off`;
//! `hud::overlay_states`; with `views` 2, a player whose car block's `view_covered` is set
//! keeps only bit 0x40 of its HUD flags (put back after) and its start lights' icon width 0;
//! `hud::draw_hud`; the mods' HUD (`programs::hud`); `scene::depth_buffer_on`; `scene::full_view_window`; render state 3 = 3;
//! `plain_first` and `plain_second` 1; `hud::draw_view_strips`; `scene::depth_buffer_off`;
//! `scene::set_filters`.

use crate::errors::Refused;
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::race::owner::Race;
use crate::race::owner_shared::RaceShared;

/// The HUD's layout: `split`, or 0 while one view is drawn (`views` 1).
/// `split` alone is 1 / 2 in a replay after a split-screen race while its one view fills the
/// screen (fixed: `wiki/playing/Fixed-bugs.md`, "Split-screen divider left in a replay").
pub(super) fn shown_layout(shared: &RaceShared) -> u32 {
    {
        let views = shared.view().views;
        if views == 1 {
            0
        } else if views > 2 {
            // Three or four players: the larger split screen's layout, by their count.
            views.min(4)
        } else {
            shared.vars().split
        }
    }
}

pub fn overlay_pass(
    hud: &mut Hud,
    race: &Race,
    system: &crate::system::owner::System,
    scene: &crate::scene::owner::Scene,
    gfx: &crate::gfx::owner::Gfx,
    net: &crate::net::owner::Net,
    o: crate::owners::Owners<'static>,
) -> Result<(), Refused> {
    use crate::scene::depth_buffer_on::depth_buffer;
    let players = shown_layout(&race.shared);
    let many_split = (players > 2)
        .then(|| crate::race::split_layout::shown_split(race, players))
        .flatten();
    {
        let mut panel = race.frame.panel.borrow_mut();
        panel.players = players;
        panel.many_split = many_split;
    }
    // What the mods' pieces replace of the game's HUD in this frame, by the players' own switches
    // as they stand before a covered view's are put aside below.
    crate::programs::hud::begin_frame(race);
    let part = scene.scratch.game_scratch();
    depth_buffer(part, false);
    crate::hud::overlay_states::overlay_states(part);
    let kept: [u32; 2] = [
        race.frame.panel.borrow().hud_flags[0],
        race.frame.panel.borrow().hud_flags[1],
    ];
    if race.shared.view().views == 2 {
        for n in 0..2 {
            if race.frame.cars.car(n)?.view_covered {
                let value =
                    race.frame.panel.borrow().hud_flags[n] & rc2k_core::hud::pieces::PROGRESS_BAR;
                race.frame.panel.borrow_mut().hud_flags[n] = value;
                race.frame.panel.borrow_mut().lights[n].width = 0;
            }
        }
    }
    let scratch = scene.scratch.front_end();
    let polygons = &scratch.polygon;
    let pen = Pen {
        polygons,
        vertices: &part.vertices,
        part,
        system,
        scene,
        engine_tables: race.engine_tables(),
        scope: crate::hud::pen::PartScope::default(),
    };
    // The mods' pieces come after the game's own HUD, before the views' notice strips: a notice of
    // the game is never under a mod's drawing. The clocks on the bar's caps are the exception: a
    // mod's bar that replaces the game's would cover them, so they come after it.
    let done = crate::hud::draw_hud::draw_hud(&race.frame, hud, pen)
        .and_then(|()| crate::programs::hud::draw(o, race, hud, pen))
        .and_then(|()| crate::hud::bar_clocks::draw_over_mods_bar(&race.frame, hud, pen));
    race.frame.panel.borrow_mut().hud_flags[1] = kept[1];
    race.frame.panel.borrow_mut().hud_flags[0] = kept[0];
    done?;
    depth_buffer(part, true);
    crate::scene::full_view_window::full_view_window(race, scene, system);
    crate::scene::set_render_state::set_render_state(part, 3, 3);
    // Read by the next frame's first view (`view_scratch::filter_input`) and the menus.
    {
        let mut scalars = polygons.scalars.borrow_mut();
        scalars.filter.first_plain = true;
        scalars.filter.second_plain = true;
    }
    crate::hud::draw_view_strips::draw_view_strips(&crate::hud::draw_view_strip::Overlay {
        race,
        scratch,
        part,
        system,
        scene,
        strips: &gfx.strips,
        net,
    })?;
    depth_buffer(part, false);
    crate::scene::set_filters::set_filters(race, part);
    Ok(())
}
