//! The network game's screens: the settings, the connection and session lists, the lobby with
//! its chat and buttons, and the messages between them. The transport and the session they drive
//! are in `net`.

pub(crate) mod address_prompt;
pub(crate) mod begin_chat;
pub(crate) mod begin_edit;
pub(crate) mod begin_setting_edit;
pub(crate) mod chat_input_line;
pub(crate) mod chat_key;
pub(crate) mod choose_car;
pub(crate) mod choose_connection;
pub(crate) mod choose_session;
pub(crate) mod choose_stage;
pub(crate) mod connecting;
pub(crate) mod connections_frame;
pub(crate) mod draw_button;
pub(crate) mod draw_centred_item;
pub(crate) mod draw_number_value;
pub(crate) mod draw_setting_value;
pub(crate) mod edit_key;
pub(crate) mod hosting;
pub(crate) mod joining;
pub(crate) mod lobby_button;
pub(crate) mod lobby_frame;
pub(crate) mod lobby_loop;
pub(crate) mod message_frame;
pub(crate) mod mods_join;
pub(crate) mod password_prompt;
pub(crate) mod screen_calls;
pub(crate) mod sessions_frame;
pub(crate) mod setting_key;
pub(crate) mod setting_label;
pub(crate) mod settings_done;
pub(crate) mod settings_frame;
pub(crate) mod settings_link;
pub(crate) mod settings_loop;
pub(crate) mod show_background;
pub(crate) mod show_message;
pub(crate) mod start_link;
pub(crate) mod stopping;
