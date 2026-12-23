//! Each menu item names its four neighbours by number (which key goes with which is in
//! `Direction`). A link (`Link`) may lead nowhere, or mean "ask the item":
//! its callback for that direction is called instead. Every move plays the click,
//! `sound::play_menu_sound` with sound 1. The two vertical moves go on along the same link
//! until they reach an item that is not passed over, so items that cannot be chosen are stepped over.
//! The two horizontal ones take one step and, while
//! `flow.turning` is 1, first turn a counter: the object in front goes round the objects, and
//! the turn direction and the angle are left at 1 and 0 (right) or -1 and -1 (left). They click
//! only if `flow.quiet` is not 1.
//!
//! The click, the callbacks and the screenshot are called directly.

use crate::errors::Refused;
use crate::menu::item_at::item_at;
use crate::owners::Owners;
use rc2k_core::menu::tables_data::ItemFn;

/// The four moves. Which is up and which is down is a reading: the keys are the up and down arrows.
/// Left and right are the left and right arrows, the ones that step a value down and up in the
/// service area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Right,
    Left,
}

impl Direction {
    /// (the link's place in an item, the callback's)
    /// Which of the item's four links and four key functions this move reads.
    fn slot(self) -> usize {
        match self {
            Self::Up => 0,
            Self::Down => 1,
            Self::Left => 2,
            Self::Right => 3,
        }
    }
}

/// The click is `sound::play_menu_sound` with sound 1; the callback gets the item.
pub(super) fn move_highlight(o: Owners<'static>, direction: Direction) -> Result<(), Refused> {
    let menus = o.menus;
    let screens = &menus.screens;
    // The logic is in `rc2k_core::menu::navigation` (`turn`, `walk`), everything worked
    // out before it is written.
    use rc2k_core::menu::navigation::{Link, turn, walk};
    let way = direction.slot();
    let sideways = matches!(direction, Direction::Left | Direction::Right);
    {
        let highlighted: u32 = screens.loop_flags.read().item;
        let item = item_at(menus, highlighted)?;
        let turned = (sideways && screens.flow.read().turning).then(|| {
            let t = screens.carousel.read().turn();
            turn(t, direction == Direction::Right)
        });
        let next = item.fixed().links[way];
        let right = direction == Direction::Right;
        // The rally modes menu's entries of the mods' programs, and the arcade level choice's
        // levels of the mods, share one item: a sideways move from one entry to the next turns
        // the ring and stays on it.
        let action = item.fixed().action;
        let stays = sideways.then(|| step_on_item(action, right)).flatten();
        let to = match next {
            _ if stays.is_some() => Some(highlighted),
            // An item left out of its menu (`web_limits::hidden`) is passed over as well.
            Link::To(n) if !sideways => Some(walk(n, |n| {
                let it = item_at(menus, n).map_err(|e| rc2k_core::Invalid(e.0))?;
                let passed = it.state().passed_over || crate::menu::web_limits::hidden(it.fixed());
                Ok((it.fixed().links[way], passed))
            })?),
            Link::To(n) => passing_hidden(menus, n, way)?,
            _ => None,
        };
        if let Some(t) = turned {
            screens.carousel.write().keep_turn(t);
        }
        if next == Link::None {
            return Ok(());
        }
        if !sideways || !screens.flow.read().quiet {
            crate::sound::play_menu_sound::play_menu_sound(
                o.sound,
                o.audio,
                o.menus,
                &o.system.session.picture_clock,
                1,
            );
        }
        match to {
            Some(n) => {
                screens.loop_flags.write().item = n;
                match stays {
                    Some(entry) => stand_for(action, entry),
                    None if sideways => arrived(item_at(menus, n)?.fixed().action, right),
                    None => {}
                }
            }
            None => crate::menu::table_calls::call_key(o, item.fixed().on_key[way])?,
        }
    }
    Ok(())
}

/// A sideways move (`right`) from an item of action `action`: the entry the item that entries
/// share stands for after it, when the move stays on the item; none when it leaves the item, or
/// the item is not one that entries share.
fn step_on_item(action: ItemFn, right: bool) -> Option<usize> {
    match action {
        ItemFn::ModRallyMode => crate::menu::rally_modes::step_on_item(action, right),
        ItemFn::ModArcade => crate::menu::arcade_levels::step_on_item(action, right),
        _ => None,
    }
}

/// The move stayed on the item of action `action` that entries share, which stands for `entry` now.
fn stand_for(action: ItemFn, entry: usize) {
    match action {
        ItemFn::ModRallyMode => crate::menu::rally_modes::stand_for(entry),
        ItemFn::ModArcade => crate::mods::set_arcade_front(entry),
        _ => {}
    }
}

/// A sideways move (`right`) landed on an item of action `action`: on an item that entries share,
/// it stands for the first entry (from the left) or the last (from the right).
fn arrived(action: ItemFn, right: bool) {
    crate::menu::rally_modes::arrived(action, right);
    crate::menu::arcade_levels::arrived(action, right);
}

/// The item a sideways move lands on: the one its link names, but an item left out of its menu
/// (`web_limits::hidden`: the network item without network play, the arcade's mods' item with no
/// mod level) is passed by along the same link (`None`: nothing beyond it).
fn passing_hidden(
    menus: &crate::menu::owner::Menus,
    n: u32,
    way: usize,
) -> Result<Option<u32>, Refused> {
    use rc2k_core::menu::navigation::Link;
    /// More items than a menu has in a row: a ring of items left out ends here.
    const MOST_PASSED: usize = 16;
    let mut at = n;
    for _ in 0..MOST_PASSED {
        let it = item_at(menus, at)?;
        if !crate::menu::web_limits::hidden(it.fixed()) {
            return Ok(Some(at));
        }
        match it.fixed().links[way] {
            Link::To(over) => at = over,
            _ => return Ok(None),
        }
    }
    Ok(None)
}
