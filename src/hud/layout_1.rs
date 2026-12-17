//! The HUD of layout 1, two players side by side (by `Panel::hud_flags`, the first's and the
//! second's): the dials, a black divider, the stage bars, the icons, each player's scaled
//! sprites, markers, signs, needles, speed with its leading digits left out, the four clocks and
//! each player's lap panel. Textures, alpha and colour set between.

use crate::errors::Refused;
use crate::hud::block_store::texture;
use crate::hud::draw_signs::row;
use crate::hud::layout_common::{
    Keep, begin_dials, black_divider, clock_panel, gear_rect, keep, keep_layout, lap_panel,
    leading_time, needle_sign, scaled, sign, sprite, time_digits, white_opaque,
};
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::hud::replaced::{Replaceable as Piece, shows};
use crate::race::owner_frame::Frame;
use rc2k_core::hud::pieces::{
    CAR_INFO, DRIVER_INFO, MAP_AREA, PACE_NOTES, PROGRESS_BAR, REV_COUNTER, has,
};

/// The HUD of two players side by side.
pub(super) fn layout_1(frame: &Frame, hud: &mut Hud, pen: Pen) -> Result<(), Refused> {
    use crate::hud::*;
    let panel = *frame.panel.borrow();
    let [f1, f2] = [panel.hud_flags[0], panel.hud_flags[1]];
    begin_dials(hud);
    if shows(f1, MAP_AREA, Piece::Minimap, 0) {
        dials::disc(frame, hud, pen, &dials::DISC_1A)?;
    }
    hud.block.texture = texture::DIAL_SECOND;
    if shows(f2, MAP_AREA, Piece::Minimap, 1) {
        dials::disc(frame, hud, pen, &dials::DISC_1B)?;
    }
    keep(hud, Keep::Middle);
    black_divider(frame, hud, pen, [0x18F, 0, 0x191, 0x258])?;
    // The one progress bar runs over the HUD's box, as one player's does.
    keep(hud, Keep::Bar);
    if has(f1, PROGRESS_BAR) {
        draw_stage_bars::draw_stage_bars(frame, hud, pen, 0)?;
    }
    keep_layout(hud);
    white_opaque(hud, texture::ICONS);
    // Each player's start lights are centred on their own half: a light at the very middle of its
    // half (width odd or even) must not fall to the half's right edge or left one.
    keep(hud, Keep::PartMiddle);
    icons::icons(frame, hud, pen, &icons::LAYOUT_1, |view| {
        crate::hud::replaced::is(Piece::StartLights, view)
    })?;
    keep_layout(hud);
    white_opaque(hud, texture::NEEDLES_AND_DIGITS);
    if shows(f1, CAR_INFO, Piece::Gear, 0) {
        scaled(frame, hud, pen, 0x49, 7, 0x223)?;
        let gear = gear_rect(hud, panel.view_a.gear);
        scaled(frame, hud, pen, gear, 0xD, 0x22A)?;
    }
    if shows(f2, CAR_INFO, Piece::Gear, 1) {
        scaled(frame, hud, pen, 0x49, 0x198, 0x223)?;
        let gear = gear_rect(hud, panel.view_b.gear);
        scaled(frame, hud, pen, gear, 0x19E, 0x22A)?;
    }
    let p = needle_sign(hud, panel.start_values[0]);
    if shows(f1, REV_COUNTER, Piece::RevCounter, 0) {
        scaled(frame, hud, pen, p, 0x19, 0x1DE)?;
    }
    hud.block.texture = texture::SPRITES;
    if shows(f1, MAP_AREA, Piece::Minimap, 0) {
        dials::map_cars(frame, hud, pen, &dials::DISC_1A, 0)?;
        scaled(frame, hud, pen, 0x5F, 0x116, 0x1DE)?;
    }
    let p = needle_sign(hud, panel.start_values[1]);
    if shows(f2, REV_COUNTER, Piece::RevCounter, 1) {
        scaled(frame, hud, pen, p, 0x1AA, 0x1DE)?;
    }
    hud.block.texture = texture::SPRITES;
    if shows(f2, MAP_AREA, Piece::Minimap, 1) {
        dials::map_cars(frame, hud, pen, &dials::DISC_1B, 1)?;
        scaled(frame, hud, pen, 0x5F, 0x2A7, 0x1DE)?;
    }
    if has(f1, PROGRESS_BAR) {
        keep(hud, Keep::BarMarker);
        draw_markers::draw_markers(frame, hud, pen, draw_markers::MARKER_ROWS_1)?;
        keep_layout(hud);
    }
    hud.block.quad.colour = rc2k_core::hud::quads::WHITE;
    // Each player's signs lie across the middle of their own half, whole.
    keep(hud, Keep::PartMiddle);
    if shows(f1, PACE_NOTES, Piece::PaceNotes, 0) {
        draw_signs::draw_signs(frame, hud, pen, &draw_signs::LAYOUT_1A)?;
    }
    if shows(f2, PACE_NOTES, Piece::PaceNotes, 1) {
        draw_signs::draw_signs(frame, hud, pen, &draw_signs::LAYOUT_1B)?;
    }
    keep_layout(hud);
    hud.block.texture = texture::NEEDLES_AND_DIGITS;
    if shows(f1, REV_COUNTER, Piece::RevCounter, 0) {
        dials::needle(frame, hud, pen, &dials::NEEDLE_1A)?;
    }
    if shows(f2, REV_COUNTER, Piece::RevCounter, 1) {
        dials::needle(frame, hud, pen, &dials::NEEDLE_1B)?;
    }
    for (view, (flags, field, xs)) in [
        (f1, panel.view_a.speed, [0x43, 0x57, 0x6B]),
        (f2, panel.view_b.speed, [0x1D4, 0x1E8, 0x1FC]),
    ]
    .into_iter()
    .enumerate()
    {
        if shows(flags, CAR_INFO, Piece::Speed, view) {
            leading_time(frame, hud, pen, field, xs, 0x245)?;
        }
    }
    if !crate::hud::replaced::progress_bar() {
        bar_clocks(frame, hud, pen)?;
    }
    let laps = [
        (
            f1,
            panel.view_a.place,
            [0x55, 0x81],
            0u32,
            [3, 0x21, 4, 0x46],
            hud.block.times[2],
            [0x23, 0x37, 0x4B, 0x53, 0x67, 0x7B, 0x83, 0x97],
        ),
        (
            f2,
            panel.view_b.place,
            [0x1E6, 0x212],
            1,
            [0x194, 0x21, 0x195, 0x46],
            hud.block.times[5],
            [0x1B4, 0x1C8, 0x1DC, 0x1E4, 0x1F8, 0x20C, 0x214, 0x228],
        ),
    ];
    for (view, (flags, field, last, mark, sprites, time, xs)) in laps.into_iter().enumerate() {
        if shows(flags, DRIVER_INFO, Piece::DriverPanel, view) {
            if let Some(v) = field {
                let d = time_digits(hud, v, 2);
                sign(hud, v, 0, 1);
                sprite(frame, hud, pen, d[4], last[0], row(frame, 0x24))?;
                sprite(frame, hud, pen, d[5], last[1], row(frame, 0x24))?;
            }
            sprite(frame, hud, pen, mark, sprites[0], row(frame, sprites[1]))?;
        }
        if shows(flags, DRIVER_INFO, Piece::StageClock, view) {
            sprite(frame, hud, pen, 0x4A, sprites[2], row(frame, sprites[3]))?;
            let t = time;
            lap_panel(frame, hud, pen, t, xs, row(frame, 0x51))?;
        }
    }
    Ok(())
}

/// The four clocks on the progress bar's end caps. A mod's bar that replaces the game's is drawn
/// over them, so they are drawn again after it (`hud::bar_clocks`).
pub(super) fn bar_clocks(frame: &Frame, hud: &mut Hud, pen: Pen) -> Result<(), Refused> {
    let panel = *frame.panel.borrow();
    if crate::hud::replaced::splits() {
        return Ok(());
    }
    let f1 = panel.hud_flags[0];
    let left = [8, 0x16, 0x23, 0x2A, 0x38, 0x45, 0x4C, 0x5A];
    let right = [0x2B7, 0x2C5, 0x2D2, 0x2D9, 0x2E7, 0x2F4, 0x2FB, 0x309];
    keep(hud, Keep::Bar);
    for (times, y) in [
        ([hud.block.times[0], hud.block.times[1]], 2u32),
        ([hud.block.times[3], hud.block.times[4]], 0x11),
    ] {
        if has(f1, PROGRESS_BAR) && panel.view_a.back.is_some() {
            for (time, xs) in [(times[0], left), (times[1], right)] {
                let t = time;
                clock_panel(frame, hud, pen, t, xs, y)?;
            }
        }
    }
    keep_layout(hud);
    Ok(())
}
