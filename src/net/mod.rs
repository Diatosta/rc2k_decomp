//! Network play. The game's side (the lobby screens, set-up at the start, the receiving thread,
//! the race's messages, the host's computer drivers (`net::bots`) and the way out) sits on the project's own session layer (`dp_session`),
//! reached through the typed calls of `transport`.
//!
//! The network's `NetRaceSlot` (`Net::race_slot`) says whether a link is open, this machine's player (its car's number) and the players' count. Each race step
//! of the player's own car (`net::race_step`) sends its inputs ('JGSM', every fourth step), its place and motion
//! ('PGSM', step 2 of 32), nine more dwords ('XGSM', step 1 of 256) and its wear and damage
//! ('DGSM', step 0x12 of 128), and applies what the other players sent; a remote car's steps correct its place toward the one received (`net::smoothing`).
//!
//! `net::send_message` puts a sequence byte (top bit set) before the bytes and
//! sends them to everyone through the session layer. The receiving thread (`net::receive_thread`) keeps
//! each player's messages in its inbox (`Net::inboxes`); `net::copy_received` copies them under
//! the lock for `net::apply_received`. `net::shut_down` ends the network at the game's end.

use crate::race::owner::Race;

pub(crate) mod add_address_element;
pub(crate) mod add_chat_line;
pub(crate) mod allocate_lists;
pub(crate) mod apply_message;
pub(crate) mod apply_received;
pub(crate) mod bad_peer;
pub(crate) mod bonjour;
pub(crate) mod bot_authority;
pub(crate) mod bots;
pub(crate) mod build_address;
pub(crate) mod car_list;
pub(crate) mod car_names;
pub(crate) mod clear_car_state;
pub(crate) mod clear_chat;
pub(crate) mod close_if_host;
pub(crate) mod close_session;
pub(crate) mod connection_found;
pub(crate) mod copy_received;
pub(crate) mod course;
pub(crate) mod create_group;
pub(crate) mod create_player;
pub(crate) mod destroy_connection;
pub(crate) mod diagnostics;
pub(crate) mod disable_new_players;
pub(crate) mod dp_session;
pub(crate) mod drain_chat;
pub(crate) mod fill_own_player;
pub(crate) mod find_connections;
pub(crate) mod find_saved_connection;
pub(crate) mod find_sessions;
pub(crate) mod follow_remote;
pub(crate) mod free_messages;
#[cfg(test)]
pub(crate) mod frozen_formats;
pub(crate) mod group_found;
pub(crate) mod health;
pub(crate) mod host_session;
pub(crate) mod init_connection;
pub(crate) mod invite;
pub(crate) mod join_group;
pub(crate) mod join_session;
pub(crate) mod keep_connection;
pub(crate) mod keep_hud_options;
pub(crate) mod kick_command;
pub(crate) mod last_host;
pub(crate) mod left;
pub(crate) mod lets_race;
pub(crate) mod lets_rally;
pub(crate) mod link;
pub(crate) mod list_players;
pub(crate) mod loading;
pub(crate) mod lobby;
pub(crate) mod make_transport;
pub(crate) mod mods_online;
pub(crate) mod owner;
pub(crate) mod password;
pub(crate) mod player_found;
pub(crate) mod player_sync;
pub(crate) mod post_call;
pub(crate) mod progress;
pub(crate) mod race_over;
pub(crate) mod race_step;
pub(crate) mod race_wait;
pub(crate) mod receive_message;
pub(crate) mod receive_thread;
pub(crate) mod relay_chat;
pub(crate) mod release_transport;
pub(crate) mod reset_cars;
pub(crate) mod send_bot_turn;
pub(crate) mod send_chat;
pub(crate) mod send_damage;
pub(crate) mod send_extra;
pub(crate) mod send_inputs;
pub(crate) mod send_message;
pub(crate) mod send_position;
pub(crate) mod send_turn;
pub(crate) mod session_found;
pub(crate) mod set_hud_options;
pub(crate) mod set_up;
pub(crate) mod set_up_race;
pub(crate) mod shared_bytes;
pub(crate) mod shared_event;
pub(crate) mod shared_id;
pub(crate) mod shut_down;
pub(crate) mod smoothing;
pub(crate) mod sort_players;
pub(crate) mod steam;
pub(crate) mod stop;
pub(crate) mod store;
pub(crate) mod store_received;
pub(crate) mod system_message;
pub(crate) mod tables;
pub(crate) mod take_messages;
pub(crate) mod take_player_settings;
pub(crate) mod transport;
pub(crate) mod transport_send;
pub(crate) mod types;

/// Logs as the send functions do: "send x", the player, the step.
fn log_send(race: &Race, net: &owner::Net, text: &std::ffi::CStr) {
    use crate::logfile::log_int::log_int;
    crate::logfile::log_write::log_nul(&text, false, 1);
    log_int(net.race_slot.player() as i32, false, 1);
    log_int(race.shared.view().local_car as i32, true, 1);
}
