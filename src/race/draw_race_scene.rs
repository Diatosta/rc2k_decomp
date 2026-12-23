//! Draws the race frame, between the scene's begin and end. In turn: the cars shown are chosen
//! (`drive::choose_shown_cars`), `view_cleared` cleared and the two view blocks' option bits
//! `option_bits` copied into `hud_flags` and the next dword (each 0 while its `view_on` flag is 0);
//! the batches' counts, `cars_drawn` and `cars_culled` are set
//! to 0; bit 1 of `refresh_flags_a` goes into `marks_mask`, bit 0 of `refresh_flags_b` into
//! `lamps_mask`, bit 6 of the first view's flags into `flat`; `mirror_wanted` is the first view
//! block's `camera_mode_is_2_or_3` flag when `precipitation_range` is not 0, else 0;
//! `d3d_drawing_on` is 1. Then the sound tick 0xA, `shine` from `shine_from`, the filters and five
//! render states (0x15 = 4, 0x1C = 1, 0x13 = 5, 0x14 = 6, 0x1B = 1). Then the sound tick 0xB, the
//! clock restarted into `clock_base`, the full view's window, the cars'
//! parts readied, the maps scrolled; `texture_changes` 0, the views' textures forgotten, the mud's
//! frame; the kinds' textures assigned (`kind_textures_done` 0), the two textures of the panel's
//! `lights` entries (unless -1) wanted in kind 0xDC's first slot and the next; the places mapped,
//! the slots' textures loaded; the sound tick 0xC; the panel set up unless `no_place`. Then the
//! views: one (`views` 1: car A's, the scene, ticks 0xD and 0xE around
//! `draw_calls::texture_store::copy_screen_to_texture`, the overlays, tick 0xF, the mirror if the view's flags have bit
//! 3), or two halves (`split` 1 side by side, else one above the other; with three or four players
//! each player's part of the layout chosen with the split key, `race::split_layout`, and no
//! mirrors), each with its window (`view_size`, `view_zoom`, `scene::set_view_window`), its car,
//! the scene, tick 0xD, the overlays, tick 0xF and its mirror. Last: the first car loaded, both
//! batches flushed, the sound spots found and shared, the parts' sounds woken, the sound tick 0x10,
//! render states 0x11 and 0x12 = 2; the HUD's pass unless `in_credits` or `no_place`; the sound
//! tick 0x11, the skidmarks laid, the name plates; the tyre change screen unless `replay_mode` is
//! 2.
//!
//! Refused (before anything): a null view block, and a wanted texture's slot past
//! the 0x400 slots; then what its steps refuse.

use crate::errors::{BadInput, Refused};
use crate::race::owner::Race;
use crate::race::owner_shared::RaceShared;
use crate::race::view_scratch::{ViewScratch, filter_input};
use crate::scene::owner::Scene;
use crate::system::owner::System;
use smallvec::SmallVec;
const SLOTS: u32 = 0x400;

/// The two view blocks, or the refusal.
fn view_blocks(shared: &RaceShared) -> Result<[usize; 2], Refused> {
    let (Ok(first), Ok(second)) = (shared.view().view_number(0), shared.view().view_number(1))
    else {
        return Err(BadInput("a null view block").into());
    };
    Ok([first, second])
}

/// The frame's owners a view's drawing takes.
#[derive(Clone, Copy)]
struct Owners<'a> {
    race: &'a Race,
    scene: &'a crate::scene::owner::Scene,
    system: &'a crate::system::owner::System,
    net: &'a crate::net::owner::Net,
    sound: &'static crate::sound::owner::Sound,
    input: &'static crate::input::owner::Input,
}

impl<'a> Owners<'a> {
    /// The owners whose drawing stores a view reads (`scene::workers::LentOwners`).
    fn lent(self) -> crate::scene::workers::LentOwners<'a> {
        crate::scene::workers::LentOwners {
            race: self.race,
            scene: self.scene,
            system: self.system,
            net: self.net,
        }
    }
}

/// Whether the view with `flags` has its mirror (the flags' bit 3).
fn mirrored(race: &Race, flags: usize) -> bool {
    // A split screen of more than two players has no mirrors: their slots are the players' views.
    if race
        .frame
        .many_views
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        return false;
    }
    race.frame.panel.borrow().hud_flags[flags] & 8 != 0 || crate::race::draw_mirror_view::always()
}

/// View `car`'s car loaded into its own state (`frame::load_view_car`).
fn load_car(
    race: &Race,
    scratch: &crate::scene::scratch_store::DrawingScratch,
    car: usize,
) -> Result<(), Refused> {
    crate::race::frame::load_view_car(
        &race.shared.work(),
        crate::memory::drawn_table::DrawnTable::Store(&race.shared.car_blocks),
        race.shared.view_cell().into(),
        car,
        scratch.main_view(car),
    )
}

/// A view's value fetched (`race().frame.frame_work.view_out`, the drawn view's): into the polygon
/// work of `view`, a player's scene's slot or its mirror's.
/// `cars`: the frame's car snapshot as the calling thread holds it (the game's own, or a drawing
/// part's lent copy).
fn fetch_value(
    race: &Race,
    cars: crate::race::frame_view::FrameCarsRef<'_>,
    race_view: crate::race::view_store::DrawnViewRef<'_>,
    view: &ViewScratch,
) -> Result<(), Refused> {
    crate::race::frame_draw::fetch_view_value(
        cars,
        race_view,
        &view.polygon.sun,
        view.drawn_view(race),
    )
}

/// A player's scene on `run`'s view (its slot's state) and part, with the texture filter's switches
/// it starts from (`filter_input`, taken before the parts), and what it leaves its overlays kept
/// (`race::scene_hand_off`).
fn view_scene(
    o: Owners<'_>,
    run: crate::scene::workers::PartRun<'_>,
    filter: crate::scene::polygon_work_store::FilterSwitches,
    reads: crate::scene::workers::DrawReads<'_>,
) -> Result<(), Refused> {
    let crate::scene::workers::PartRun {
        part, view, helper, ..
    } = run;
    view.take_vars(reads);
    let output = crate::race::draw_view_scene::draw_view_scene(
        o.race, o.scene, o.input, view, filter, part, reads, helper,
    )?;
    view.hand_off.keep_output(output);
    view.hand_off.keep(reads.matrices, part);
    Ok(())
}

/// What follows view `car`'s scene: the platform's blit (`blit`, the full view only), the overlays;
/// for the first view its sound spots, from its own camera and grid, and its turn for the race's
/// placed sounds.
fn view_rest(
    o: Owners<'_>,
    gfx: &crate::gfx::owner::Gfx,
    effects: &crate::effects::owner::Effects,
    cheats: &crate::game_data::cheats_store::Cheats,
    car: usize,
    blit: bool,
) -> Result<(), Refused> {
    let view = o.scene.scratch.main_view(car);
    // The overlays (the effects, the HUD's quads) draw in the front end's window: the view's.
    o.scene
        .scratch
        .front_end_polygon()
        .window
        .copy_from(&view.polygon.window);
    // The debug UI's probe points need this view.
    if car == 0 {
        crate::debug::imgui_sdl::view_drawn(&o.race.frame, o.scene);
    }
    if blit {
        crate::draw_calls::texture_store::copy_screen_to_texture::copy_screen_to_texture(
            &o.race.frame,
            o.scene,
            &o.system.session.screen.copied(),
        );
    }
    let ctx = crate::race::view_scratch::DrawCtx::new(
        o.race,
        o.scene,
        o.input,
        view,
        o.scene.scratch.game_scratch(),
        crate::scene::workers::DrawReads::on_game_thread(o.lent()),
    );
    crate::race::draw_view_overlays::draw_view_overlays(
        &ctx, o.system, o.sound, gfx, cheats, effects,
    )?;
    if car == 0 {
        crate::race::sound_spots::find_sound_spots(o.race, view)?;
        o.race.shared.heard_turn.get().keep(&view.matrices);
    }
    Ok(())
}

/// View `car`'s mirror, on `run`'s view (the mirror's slot) and part.
fn view_mirror(
    o: Owners<'_>,
    car: usize,
    run: crate::scene::workers::PartRun<'_>,
    reads: crate::scene::workers::DrawReads<'_>,
) -> Result<(), Refused> {
    let crate::scene::workers::PartRun {
        part, view: mirror, ..
    } = run;
    crate::race::frame::load_view_car(
        &reads.work.borrow(),
        reads.car_blocks,
        reads.view,
        car,
        mirror,
    )?;
    let begun = crate::debug::timing::start();
    let output = crate::race::draw_mirror_view::draw_mirror_view(
        o.race, o.scene, o.input, mirror, part, reads,
    )?;
    mirror.hand_off.keep_mirror_drawn(output.is_some());
    mirror.hand_off.keep_output(output.unwrap_or_default());
    crate::debug::timing::stop(crate::debug::timing::Stage::Mirror, begun);
    Ok(())
}

/// The editor's second view, drawn on `run`'s view (the mirror's slot) and part from the camera of
/// `pass`: a picture only, handing nothing on but that the front end's window is to be set again.
fn view_inset(
    o: Owners<'_>,
    run: crate::scene::workers::PartRun<'_>,
    reads: crate::scene::workers::DrawReads<'_>,
    pass: &rc2k_core::stage_edit::inset::Pass,
) -> Result<(), Refused> {
    let crate::scene::workers::PartRun {
        part, view: slot, ..
    } = run;
    crate::race::frame::load_view_car(&reads.work.borrow(), reads.car_blocks, reads.view, 0, slot)?;
    let drawn = crate::race::draw_inset_view::draw_inset_view(
        o.race, o.scene, o.input, slot, part, reads, pass,
    )?;
    slot.hand_off.keep_mirror_drawn(drawn);
    slot.hand_off.keep_output(Default::default());
    Ok(())
}

/// What view `car`'s scene (or with `mirror` its mirror) hands on, applied on the game's thread
/// once it is drawn, in the views' order: its value into its block.
fn view_drawn(
    race: &Race,
    scene: &Scene,
    system: &System,
    car: usize,
    mirror: bool,
) -> Result<(), Refused> {
    let view = if mirror {
        scene.scratch.mirror(car)
    } else {
        scene.scratch.main_view(car)
    };
    view.hand_on_vars(race);
    let output = view.hand_off.output();
    if output.view_matrices {
        crate::race::frame_draw::hand_on_view_matrices(race, &view.matrices);
    }
    // After a mirror that was drawn the front end's window (what the HUD, the effects and the
    // loading bar draw in) is the full screen again.
    if mirror && view.hand_off.mirror_drawn() {
        crate::race::frame_views::full_view_window(
            race,
            scene,
            system,
            &scene.scratch.front_end_polygon().window,
        );
    }
    output.store_view_value(race)?;
    Ok(())
}

/// One view drawn: `car` (0 or 1: `frame::load_view_car`), its value fetched, its scene, the
/// sound tick (0xD), the platform's blit (the full view only), the tick (0xE, the full view only),
/// the overlays, the tick (0xF), and with the view's flags' bit 3 its mirror.
fn draw_view(
    o: Owners<'_>,
    gfx: &crate::gfx::owner::Gfx,
    effects: &crate::effects::owner::Effects,
    cheats: &crate::game_data::cheats_store::Cheats,
    car: usize,
    flags: usize,
    blit: bool,
) -> Result<(), Refused> {
    load_car(o.race, &o.scene.scratch, car)?;
    fetch_value(
        o.race,
        (&o.race.frame.cars).into(),
        o.race.shared.view_cell().into(),
        o.scene.scratch.main_view(car),
    )?;
    // Only the first two players have mirrors (a third's and fourth's slots hold their views).
    let has_mirror = car < 2;
    if has_mirror {
        fetch_value(
            o.race,
            (&o.race.frame.cars).into(),
            o.race.shared.view_cell().into(),
            o.scene.scratch.mirror(car),
        )?;
    }
    // One after another on the game's thread: on its part's scratch, the stores read from their
    // owners.
    let part = o.scene.scratch.game_scratch();
    let reads = || crate::scene::workers::DrawReads::on_game_thread(o.lent());
    let run = |view| crate::scene::workers::PartRun {
        n: 0,
        part,
        view,
        helper: None,
    };
    let view = || -> Result<(), Refused> {
        view_scene(
            o,
            run(o.scene.scratch.main_view(car)),
            filter_input(&o.scene.scratch, car),
            reads(),
        )?;
        view_drawn(o.race, o.scene, o.system, car, false)?;
        view_rest(o, gfx, effects, cheats, car, blit)
    };
    let mirror = || view_mirror(o, car, run(o.scene.scratch.mirror(car)), reads());
    // The editor's second view takes the first view's mirror slot, drawn after the view.
    if car == 0
        && let Some(pass) = crate::editor::inset_pass()
    {
        view()?;
        // The pictures that go among the faces are laid over the main view before the second one
        // is drawn: over its rectangle they would be seen against the second view's depths.
        let part = o.scene.scratch.game_scratch();
        crate::race::frame_flush::flush_batch(o.scene, part, false);
        crate::race::frame_flush::flush_batch(o.scene, part, true);
        crate::editor::draw_pictures_among(part, o.scene, o.race);
        view_inset(o, run(o.scene.scratch.mirror(0)), reads(), &pass)?;
        return view_drawn(o.race, o.scene, o.system, 0, true);
    }
    if !has_mirror || !mirrored(o.race, flags) {
        if crate::scene::workers::car_part_wanted() {
            // The view as a part of its own, for its car to be drawn aside (`race::car_part`).
            let filter = filter_input(&o.scene.scratch, car);
            return crate::scene::workers::draw_side_by_side(
                o.lent(),
                &[car],
                |run, reads| view_scene(o, run, filter, reads),
                |_| {
                    view_drawn(o.race, o.scene, o.system, car, false)?;
                    view_rest(o, gfx, effects, cheats, car, blit)
                },
            );
        }
        return view();
    }
    // The mirror drawn beside its view's scene (`scene::workers::draw_beside`,
    // `scene::workers::mirror_beside`), each on its own state (`race::view_scratch`), the view's
    // overlays once both have ended (they crumple the cars' points, which the mirror reads), the
    // mirror's changes to the stores they share put over theirs as when drawn after them.
    if crate::scene::workers::mirror_beside() {
        // (The front end's filter switches are read before the parts, on the game's thread.)
        let filter = filter_input(&o.scene.scratch, car);
        return crate::scene::workers::draw_beside(
            o.lent(),
            [car, 2 + car],
            |run, reads| view_scene(o, run, filter, reads),
            |run, reads| view_mirror(o, car, run, reads),
            || {
                view_drawn(o.race, o.scene, o.system, car, false)?;
                view_rest(o, gfx, effects, cheats, car, blit)
            },
            || view_drawn(o.race, o.scene, o.system, car, true),
        );
    }
    view()?;
    mirror()?;
    view_drawn(o.race, o.scene, o.system, car, true)
}

/// A piece of the players' views drawn beside each other: a player's scene or its mirror.
#[derive(Clone, Copy)]
enum Piece {
    Scene(usize),
    Mirror(usize),
}

/// The `players` players' views and their mirrors beside each other
/// (`scene::workers::draw_side_by_side`): the first player's scene on the game's thread, its mirror
/// and every other player's scene and mirror each on a drawing thread, every part from the frame's
/// state with its player's part of the screen set up (`player`). Then, once all have ended, in the
/// order the views are drawn in, the parts' changes put back and each player's overlays drawn
/// between its scene and its mirror, on its scene's window and what the scene left
/// (`race::scene_hand_off`): no overlays while a scene draws (they crumple the cars' points). So
/// every view's scene starts from the frame's state, not from what the views before it left (the
/// wake counts, the cars' crumpling and the sun the overlays work out reach the other views a frame
/// later, however many threads draw).
fn draw_players_beside(
    o: Owners<'_>,
    gfx: &crate::gfx::owner::Gfx,
    effects: &crate::effects::owner::Effects,
    cheats: &crate::game_data::cheats_store::Cheats,
    players: usize,
    player: &(dyn Fn(u32, &ViewScratch, Option<crate::scene::workers::DrawReads<'_>>) + Sync),
) -> Result<(), Refused> {
    for p in 0..players {
        load_car(o.race, &o.scene.scratch, p)?;
    }
    let own = |p: usize,
               view: &ViewScratch,
               window: Option<crate::scene::workers::DrawReads<'_>>,
               cars: crate::race::frame_view::FrameCarsRef<'_>,
               race_view: crate::race::view_store::DrawnViewRef<'_>| {
        player(p as u32, view, window);
        fetch_value(o.race, cars, race_view, view)
    };
    // A view and its mirror for each of up to four players: no heap in the usual race.
    let mut pieces: SmallVec<[Piece; 8]> = SmallVec::new();
    for p in 0..players {
        pieces.push(Piece::Scene(p));
        if mirrored(o.race, p) {
            pieces.push(Piece::Mirror(p));
        }
    }
    // The view slot each piece draws, and the filter switches each scene starts from (the front
    // end's, read here on the game's thread, before the parts).
    let slots: SmallVec<[usize; 8]> = pieces
        .iter()
        .map(|piece| match *piece {
            Piece::Scene(p) => p,
            Piece::Mirror(p) => 2 + p,
        })
        .collect();
    let filters: SmallVec<[crate::scene::polygon_work_store::FilterSwitches; 8]> = slots
        .iter()
        .map(|&slot| filter_input(&o.scene.scratch, slot))
        .collect();
    let part = |run: crate::scene::workers::PartRun<'_>,
                reads: crate::scene::workers::DrawReads<'_>|
     -> Result<(), Refused> {
        match pieces[run.n] {
            Piece::Scene(p) => {
                own(p, run.view, Some(reads), reads.frame_cars, reads.view)?;
                view_scene(o, run, filters[run.n], reads)
            }
            Piece::Mirror(p) => {
                own(p, run.view, None, reads.frame_cars, reads.view)?;
                view_mirror(o, p, run, reads)
            }
        }
    };
    crate::scene::workers::draw_side_by_side(o.lent(), &slots, part, |n| match pieces[n] {
        Piece::Scene(p) => {
            o.race.shared.view_mut().drawn_view = p as u32;
            own(
                p,
                o.scene.scratch.main_view(p),
                None,
                (&o.race.frame.cars).into(),
                o.race.shared.view_cell().into(),
            )?;
            o.scene.scratch.main_view(p).hand_off.put(o.race);
            view_drawn(o.race, o.scene, o.system, p, false)?;
            view_rest(o, gfx, effects, cheats, p, false)
        }
        Piece::Mirror(p) => view_drawn(o.race, o.scene, o.system, p, true),
    })
}

/// The slots the panel's extra light textures are wanted in must exist.
fn check_light_texture_slots(race: &Race, scene: &Scene) -> Result<(), Refused> {
    let lights = race.frame.panel.borrow().lights;
    for (k, extra) in lights.iter().map(|l| l.lit).enumerate() {
        if extra.is_some() && scene.textures.kinds.borrow().kind_first_slots[220 + k] >= SLOTS {
            return Err(BadInput("a wanted texture's slot past g_slotWantedTextures").into());
        }
    }
    Ok(())
}

/// The hud flags of the views: the first views take their car's option bits (`blocks`), the
/// further views of a split screen their own player's car's (none past the views shown), and a
/// view whose HUD switch is off (`view::hud_switch_of`) has none.
fn set_hud_flags(race: &Race, blocks: &[usize], views: u32) -> Result<(), Refused> {
    for (n, block) in blocks.iter().copied().enumerate().take(4) {
        take_hud_flags(race, n, block)?;
    }
    for n in 2..4 {
        if (n as u32) < views {
            let block = race.shared.view().view_number(n)?;
            take_hud_flags(race, n, block)?;
        } else {
            race.frame.panel.borrow_mut().hud_flags[n] = 0;
        }
    }
    // A view whose HUD switch is off shows no HUD; a split's further parts follow a switch of the
    // first two (a replay's still frame turns both off).
    for n in 0..4 {
        let switch = rc2k_core::race::view::hud_switch_of(n);
        if race.shared.view().view_on[switch] == 0 {
            race.frame.panel.borrow_mut().hud_flags[n] = 0;
        }
    }
    Ok(())
}

/// View `n`'s hud flags set to the option bits of the car in `block`.
fn take_hud_flags(race: &Race, n: usize, block: usize) -> Result<(), Refused> {
    let bits = race.frame.cars.car(block)?.option_bits;
    race.frame.panel.borrow_mut().hud_flags[n] = bits;
    Ok(())
}

/// Each panel light's texture put in its wanted slot.
fn assign_light_textures(race: &Race, scene: &Scene) -> Result<(), Refused> {
    let lights = race.frame.panel.borrow().lights;
    for (k, extra) in lights.iter().map(|l| l.lit).enumerate() {
        if let Some(texture) = extra {
            let slot = scene.textures.kinds.borrow().kind_first_slots[220 + k];
            *scene
                .texture_places_mut()
                .slot_wanted
                .get_mut(slot as usize)
                .ok_or(BadInput("a slot past the texture places' slots"))? =
                texture.wrapping_add(scene.textures.first_textures()[220]);
        }
    }
    Ok(())
}

/// Draws the race frame (see the header).
pub fn draw_race_scene(race: &Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let owners = Owners {
        race,
        scene: o.scene,
        system: o.system,
        net: o.net,
        sound: o.sound,
        input: o.input,
    };
    // Declared before the snapshot: the blend is in the blocks while the snapshot is taken and
    // until the drawing is over.
    let blended = crate::race::blend::Blended::new(race);
    let _cars = crate::race::frame_view::Held::take(race);
    let blocks = view_blocks(&race.shared)?;
    check_light_texture_slots(race, o.scene)?;
    crate::drive::choose_shown_cars::choose_shown_cars_in(race, o.net)?;
    let views = race.shared.view().views;
    prepare_view_state(race, o, &blocks, views)?;
    prepare_render_state(race, o)?;
    set_full_windows(race, o, views);
    prepare_textures(race, o, &blended)?;
    draw_views(owners, o, views)?;
    finish_scene(race, o)?;
    blended.finish(o.scene)
}

/// The views' state for the frame: the split screen's flag, the hud flags, the cars drawn
/// counts, the light masks, the panel's flat flag and the mirror wanted.
fn prepare_view_state(
    race: &Race,
    o: crate::owners::Owners<'static>,
    blocks: &[usize; 2],
    views: u32,
) -> Result<(), Refused> {
    let scene = o.scene;
    // The split screen's further views show their own player's car; each is on.
    race.frame
        .many_views
        .store(views > 2, std::sync::atomic::Ordering::Relaxed);
    if views > 2 {
        // A view slot that was a mirror in an earlier race keeps its mirror flag: the players'
        // views are never mirrors, or the camera looks back from the car.
        for view in 0..views as usize {
            scene
                .scratch
                .main_view(view)
                .polygon
                .scalars
                .borrow_mut()
                .view_mirrored = false;
        }
    }
    set_hud_flags(race, blocks, views)?;
    // `cars_drawn` is counted in each view's own state.
    for slot in [
        scene.scratch.main_view(0),
        scene.scratch.main_view(1),
        scene.scratch.mirror(0),
        scene.scratch.mirror(1),
    ] {
        slot.cars.borrow_mut().cars_drawn = 0;
    }
    scene.light_work_mut().marks_mask = (race.course.stage_prefs.borrow().refresh_flags_a & 2) >> 1;
    scene.light_work_mut().lamps_mask = race.course.stage_prefs.borrow().refresh_flags_b & 1;
    let value = race.frame.panel.borrow().hud_flags[0] & 0x40;
    race.frame.panel.borrow_mut().flat = value;
    race.frame.frame_work.borrow_mut().mirror_wanted = false;
    if race.course.stage_prefs.borrow().precipitation_range[0]
        | race.course.stage_prefs.borrow().precipitation_range[1]
        != 0
    {
        let wanted = race.frame.cars.car(blocks[0])?.camera_mode_is_2_or_3;
        race.frame.frame_work.borrow_mut().mirror_wanted = wanted;
    }
    scene.objects.tables.borrow_mut().d3d_drawing_on = 1;
    Ok(())
}

/// The frame's sound turn, the filters, the render states every view starts from and the clock.
fn prepare_render_state(race: &Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    use crate::scene::set_render_state::set_render_state;
    // Drawn outside the views' parts: on the game thread's part.
    let part = o.scene.scratch.game_scratch();
    // The frame's one sound turn (`sound::race_turn`, when 20 ms of the scene clock have passed
    // since the last): the clock moves only here (`restart_clock` below and in `show_frame` after
    // the present), so it is due at most once a frame. It hears the previous frame's sound spots.
    let begun = crate::debug::timing::start();
    // The stage editor's car is there to show a size, and makes no sound.
    if !crate::editor::active() {
        crate::sound::race_sound_tick::race_sound_tick(&race.frame, o)?;
    }
    crate::debug::timing::stop(crate::debug::timing::Stage::SoundTick, begun);
    // `shine` from `shine_from`: each view's from it (`race::draw_view_scene`).
    crate::scene::set_filters::set_filters(race, part);
    for (value, state) in [(4, 0x15), (1, 0x1C), (5, 0x13), (6, 0x14), (1, 0x1B)] {
        set_render_state(part, value, state);
    }
    let clock_base = crate::scene::restart_clock::restart_clock(
        &race.shared,
        crate::clock::tick_count::tick_count(&o.system.session.picture_clock).get(),
    );
    race.shared.view_mut().clock_base = clock_base;
    Ok(())
}

/// The window of the whole screen: the front end's (the loading bar, the HUD, the effects) and
/// the views' (a view's own is set again before it is drawn).
fn set_full_windows(race: &Race, o: crate::owners::Owners<'static>, views: u32) {
    let scratch = &o.scene.scratch;
    let windows = [
        &scratch.front_end_polygon().window,
        &scratch.main_view(0).polygon.window,
        &scratch.main_view(1).polygon.window,
    ];
    for window in windows {
        crate::race::frame_views::full_view_window(race, o.scene, o.system, window);
    }
    for view in 2..views as usize {
        crate::race::frame_views::full_view_window(
            race,
            o.scene,
            o.system,
            &scratch.main_view(view).polygon.window,
        );
    }
}

/// The level's draw settings, the cars' parts, the maps and the textures the views draw with
/// made ready, and the panel set up.
fn prepare_textures(
    race: &Race,
    o: crate::owners::Owners<'static>,
    blended: &crate::race::blend::Blended,
) -> Result<(), Refused> {
    let (scene, system) = (o.scene, o.system);
    // The level's draw distance and fog settings, once for the frame: the views and the mirrors
    // only read them.
    crate::race::frame_draw::draw_distance_settings(&race.course);
    crate::race::car_parts::ready_car_parts(race, scene)?;
    blended.at_the_tick(|| {
        crate::race::map_scroll::scroll_maps(race, scene, o.gfx, &o.net.race_slot)
    })?;
    race.frame.panel.borrow_mut().texture_changes = 0;
    crate::race::frame_views::forget_view_textures(race, scene, system, o.gfx)?;
    crate::race::mud_frame::mud_frame(race, scene, o.gfx, system)?;
    race.frame.frame_work.borrow_mut().kind_textures_done = 0;
    crate::scene::assign_kind_textures::assign_kind_textures(scene)?;
    assign_light_textures(race, scene)?;
    crate::scene::map_texture_places::map_texture_places(scene);
    crate::scene::load_slot_textures::load_slot_textures(&race.frame, scene)?;
    if !race.replay.no_place() {
        crate::race::frame_draw::set_up_panel(race)?;
    }
    Ok(())
}

/// The views drawn: the one whole view, or the split screen's parts.
fn draw_views(
    owners: Owners<'_>,
    o: crate::owners::Owners<'static>,
    views: u32,
) -> Result<(), Refused> {
    let race = owners.race;
    if race.shared.view().views == 1 {
        race.shared.view_mut().drawn_view = 0;
        return draw_view(
            owners,
            o.gfx,
            o.race.effects.get(),
            &o.data.cheats,
            0,
            0,
            true,
        );
    }
    let side_by_side = race.shared.vars().split == 1;
    // The views' parts of the screen: the two players' split, or for more the layout shown
    // (`split_layout::shown_split`).
    let split = if views > 2 {
        crate::race::split_layout::shown_split(race, views)
    } else {
        rc2k_core::race::view::Split::of(2, side_by_side)
    };
    // A player's half of the screen. (The store's drawn view is set on the game thread only: the
    // parts read their slot's, `ViewScratch::drawn_view`.) With `reads` (the drawing stores as
    // the caller reads them) the view's window set; without, nothing.
    let player =
        |view: u32, scratch: &ViewScratch, reads: Option<crate::scene::workers::DrawReads<'_>>| {
            // Only the view's own scene sets its window: its mirror and its overlays only read it.
            let Some(reads) = reads else {
                return;
            };
            let own = &scratch.polygon.window;
            let (w, h) = (reads.screen.width, reads.screen.height);
            // (width, x, height, y).
            let Some(part) = split.and_then(|split| split.part_of(views, view, (w, h))) else {
                return;
            };
            {
                let mut own = own.borrow_mut();
                own.view_size = [part.width, part.height];
                own.view_offset = [part.x, part.y];
                own.view_zoom = 0x100;
            }
            crate::scene::set_view_window::set_view_window_plain(
                reads.course(),
                &reads.scene_draw,
                // The projection's scale follows the part's own shape when the screen holds more
                // than two (a wide part keeps the vertical field of view of a 4:3 one).
                if views > 2 {
                    (part.width, part.height)
                } else {
                    (w, h)
                },
                own,
                &reads.view_and_records.read(|records| records.view_vars),
                &crate::race::vars_store::SCALE_FACTOR,
            );
        };
    if crate::scene::workers::players_beside() {
        return draw_players_beside(
            owners,
            o.gfx,
            o.race.effects.get(),
            &o.data.cheats,
            views.clamp(2, 4) as usize,
            &player,
        );
    }
    for view in 0..views.clamp(2, 4) {
        race.shared.view_mut().drawn_view = view;
        player(
            view,
            o.scene.scratch.main_view(view as usize),
            Some(crate::scene::workers::DrawReads::on_game_thread(
                owners.lent(),
            )),
        );
        draw_view(
            owners,
            o.gfx,
            o.race.effects.get(),
            &o.data.cheats,
            view as usize,
            view as usize,
            false,
        )?;
    }
    Ok(())
}

/// What follows the views: the batches flushed, the sounds shared, the HUD, the skidmarks, the
/// name plates and the tyre change screen.
fn finish_scene(race: &Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    use crate::race::frame_flush::flush_batch;
    use crate::scene::set_render_state::set_render_state;
    let part = o.scene.scratch.game_scratch();
    crate::race::frame_views::load_first_car(&race.shared)?;
    flush_batch(o.scene, part, false);
    flush_batch(o.scene, part, true);
    // (With the editor's second view they were laid before it was drawn.)
    if crate::editor::inset_pass().is_none() {
        crate::editor::draw_pictures_among(part, o.scene, race);
    }
    crate::race::frame_draw::share_sound_spots(race, o.sound)?;
    crate::race::frame_draw::wake_part_sounds(race, o.sound)?;
    for state in [0x11, 0x12] {
        set_render_state(part, 2, state);
    }
    if race.shared.work().in_credits == 0 && !race.replay.no_place() {
        crate::hud::overlay_pass::overlay_pass(
            &mut race.hud.get().borrow_mut(),
            race,
            o.system,
            o.scene,
            o.gfx,
            o.net,
            o,
        )?;
    }
    crate::race::skid_laying::lay_skidmarks_if_on(race)?;
    crate::race::name_plates::update_name_plates(
        o.string_owners(),
        race,
        o.scene,
        o.gfx,
        o.strings,
    )?;
    crate::race::part_notices::take_asked(race);
    if race.course.replay_mode() != 2 {
        crate::drive::tyre_change_screen::tyre_change_screen(race, o.input, o.system, o.scene)?;
    }
    Ok(())
}
