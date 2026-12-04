//! The network settings screen: up and down move the highlight over seven items, Enter leaves
//! (item 5), chooses the connection (item 0) or starts editing the setting; Escape leaves. A
//! setting being edited gets the keys. Also ends when the game is closing.

use crate::errors::Refused;
use crate::menu::net_screens::screen_calls::{list_key, other_key};
use crate::net::lobby::run_frame;
use rc2k_core::input::scan_codes;
use rc2k_core::net::screens::LinkMode;
use std::sync::atomic::Ordering::Relaxed;
/// The last item, the one that leaves (the password is the item before it).
const LAST: u32 = 6;
/// The first item, the one that chooses the connection.
const CONNECTION_ITEM: u32 = 0;

pub fn settings_loop(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let (net, system) = (o.net, o.system);
    let list_state = &o.menus.list;
    net.lobby().mode.set(LinkMode::Settings);
    crate::menu::net_screens::show_background::show_background(o)?;
    crate::menu::net_screens::settings_done::settings_done(
        o,
        &crate::race::viewer_screen_store::NET_TEXTS,
    )?;
    let now = system.session.key_clock.ticks.load(Relaxed);
    list_state.write().move_clock = now;
    list_state.write().key_clock = now;
    net.settings().edit.vals_mut().edited = None;
    list_state.write().choice = Some(CONNECTION_ITEM);
    loop {
        run_frame(o, || {
            crate::menu::net_screens::settings_frame::settings_frame(o)
        })?;
        list_state.write().frame_clock = system.session.key_clock.ticks.load(Relaxed);
        let key = list_key(list_state, o.input)?;
        let mut moved = false;
        if net.settings().edit.vals().edited.is_some() {
            crate::menu::net_screens::setting_key::setting_key(
                o.strings, list_state, net, key, o.gfx,
            )?;
        } else {
            match key {
                scan_codes::UP => {
                    let item = list_state.item()?.saturating_sub(1);
                    list_state.write().choice = Some(item);
                    moved = true;
                }
                scan_codes::DOWN => {
                    let item = (list_state.item()? + 1).min(LAST);
                    list_state.write().choice = Some(item);
                    moved = true;
                }
                scan_codes::ENTER => {
                    let item = list_state.item()?;
                    if item == LAST {
                        break;
                    }
                    if item == CONNECTION_ITEM {
                        crate::menu::net_screens::settings_link::settings_link(
                            o,
                            &crate::race::viewer_screen_store::NET_TEXTS,
                        )?;
                        list_state.write().choice = Some(CONNECTION_ITEM);
                    } else {
                        crate::menu::net_screens::begin_setting_edit::begin_setting_edit(
                            net, list_state,
                        )?;
                    }
                    moved = true;
                }
                scan_codes::ESCAPE => break,
                key => other_key(o, key)?,
            }
        }
        if moved {
            let value = list_state.read().frame_clock;
            list_state.write().move_clock = value;
        }
        if system.session.flags.quitting.is_set() {
            break;
        }
    }
    list_state.write().choice = None;
    Ok(())
}
