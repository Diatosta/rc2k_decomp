//! How far each player's stage has loaded: this machine tells the others as its load goes
//! (`Message::Loading`, a percentage) and notes theirs as they arrive; the loading screen lists
//! them. Cleared when the lobby comes up, so a race's figures never show in the next one.

use crate::errors::Refused;
use crate::net::owner::Net;
use rc2k_core::net::ids::PlayerId;
use rc2k_core::net::message::Message;
use rc2k_core::net::shares::Shares;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The shares heard of (`rc2k_core::net::shares`).
static SHARES: Mutex<Shares> = Mutex::new(Shares::new());

fn shares() -> std::sync::MutexGuard<'static, Shares> {
    SHARES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A share moved since the list was last drawn.
static MOVED: AtomicBool = AtomicBool::new(false);

/// Forgets every player's share.
pub fn clear() {
    shares().clear();
    MOVED.store(false, Relaxed);
}

/// Notes the share of the player with id `id` (held to 100).
pub fn note(id: PlayerId, share: u8) {
    if shares().note(id, share) {
        MOVED.store(true, Relaxed);
    }
}

/// Whether a share moved since this was last asked: the list is to be drawn again.
pub fn take_moved() -> bool {
    MOVED.swap(false, Relaxed)
}

/// Whether a game with other players is going: what the loading screen is shown for.
pub fn in_game(net: &Net) -> bool {
    net.link.has_transport() && net.race_slot.players() > 1
}

/// This machine's load is `share` percent done: noted for its own player and sent to the others.
pub fn report(net: &Net, share: u32) {
    if !in_game(net) {
        return;
    }
    let share = share.min(100) as u8;
    if let Some(own) = net.link.own_player() {
        note(own, share);
    }
    crate::net::transport_send::transport_send(
        &net.link,
        net.link.send_target(),
        &Message::Loading { share }.encode(),
    );
}

/// The players that have a share, in the players' order: their names and shares.
pub fn listed(net: &Net) -> Result<Vec<(Vec<u8>, u8)>, Refused> {
    let mut list = Vec::new();
    for n in 0..net.race_slot.players() {
        let block = net.vars.player_block(n)?;
        if let Some(share) = block.id.get().and_then(|id| shares().of(id)) {
            list.push((block.name.text().to_vec(), share));
        }
    }
    Ok(list)
}

/// The list drawn on the loading picture (the surface locked), one line a player: the names in
/// a column and their percentages after it, right-aligned, in a framed box like the game's
/// message boxes. The box is filled afresh every frame (so the last frame's figures never show
/// through) and has the same size every frame (the percentages' column is as wide as "100%").
/// It lies inside the picture's 4:3 middle, at its left and half way down, clear of the car.
pub fn draw(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    use crate::gfx::rect::{Palette, fill_rect, frame_rect};
    use rc2k_core::screens::message_box::{FILL, FRAME};
    let net = o.net;
    if !in_game(net) {
        return Ok(());
    }
    let players = listed(net)?;
    if players.is_empty() {
        return Ok(());
    }
    let font = crate::gfx::typefaces::fonts::LIST;
    let height = font.object(&o.gfx.fonts.typefaces).line_height() as i32;
    let screen = o.system.session.screen.copied();
    let (width, tall) = (screen.width, screen.height);
    let (left, mut y) =
        rc2k_core::race::loading::list_origin(width, tall, players.len() as u32, height as u32);
    let mut canvas = crate::text::draw_text::GameCanvas::new(o.gfx);
    let named: Vec<(Vec<u8>, Vec<u8>)> = players
        .iter()
        .map(|(name, share)| {
            let name = name.split(|&b| b == 0).next().unwrap_or_default().to_vec();
            (name, crate::net::progress::text(*share))
        })
        .collect();
    let widest = |texts: &mut dyn Iterator<Item = &Vec<u8>>, canvas: &mut _| {
        texts
            .map(|t| crate::gfx::button_hints::width_of(font, t, canvas))
            .max()
            .unwrap_or(0)
    };
    let names_end = left + widest(&mut named.iter().map(|(n, _)| n), &mut canvas);
    let full = crate::net::progress::text(100);
    let shares_wide = widest(
        &mut named.iter().map(|(_, s)| s).chain([&full]),
        &mut canvas,
    );
    let shares_end = names_end + height + shares_wide;
    // The box: half a line round the text.
    let pad = height / 2;
    let rect = [
        left - pad,
        y - pad,
        shares_end - left + 2 * pad,
        height * named.len() as i32 + 2 * pad,
    ];
    let palettes = Palette::Held(o.gfx.fonts.font_block.palettes.get());
    fill_rect(rect, FILL, palettes, o.gfx)?;
    frame_rect(rect, 0, 0, FRAME, palettes, o.gfx);
    for (name, share) in &named {
        let mut name = name.clone();
        name.push(0);
        crate::text::draw_text::draw_text_at(font, &name, left, y, &mut canvas)?;
        let mut share = share.clone();
        let wide = crate::gfx::button_hints::width_of(font, &share, &mut canvas);
        share.push(0);
        crate::text::draw_text::draw_text_at(font, &share, shares_end - wide, y, &mut canvas)?;
        y += height;
    }
    Ok(())
}
