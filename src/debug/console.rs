//! The "Console" tab: what the mods did at start (each mod's result and the reason of a
//! refused one), later the messages mods send, and the program's own log lines as they were
//! written (the last few hundred).

use crate::mods::{Row, Status};
use crate::platform::ffi::imgui::ui::{TableFlags, Ui};

/// What a mod's state is called in the table.
fn state(row: &Row) -> &'static str {
    match row.status {
        Status::On if row.in_force => "in force",
        Status::On => "on when the game ends",
        Status::Off if row.in_force => "off when the game ends",
        Status::Off => "off",
        Status::Refused(_) => "refused",
        Status::Missing => "folder missing",
        Status::SafeMode => "off in safe mode",
    }
}

fn mods_table(ui: &Ui) {
    let rows = crate::mods::rows();
    if rows.is_empty() {
        ui.text_disabled("No mods: a mod is a folder in `mods` with a mod.toml");
        return;
    }
    let flags = TableFlags::BORDERS | TableFlags::ROW_BG;
    let Some(_table) = ui.begin_table_with_flags("mods", 6, flags) else {
        return;
    };
    for head in [
        "id",
        "version",
        "state",
        "holds",
        "program",
        "fingerprint of its behaviour files",
    ] {
        ui.table_next_column();
        ui.text_disabled(head);
    }
    for row in &rows {
        ui.table_next_row();
        ui.table_next_column();
        ui.text(&row.id);
        ui.table_next_column();
        ui.text(row.version.map_or(String::new(), |v| v.to_string()));
        ui.table_next_column();
        ui.text(state(row));
        ui.table_next_column();
        match &row.status {
            Status::Refused(why) => ui.text_wrapped(why),
            _ => ui.text(&row.holds),
        }
        ui.table_next_column();
        ui.text_wrapped(row.programs.join(", "));
        ui.table_next_column();
        ui.text(row.fingerprint.map_or(String::new(), |f| f.to_string()));
    }
}

/// The tab.
pub fn tab(ui: &Ui) {
    ui.text("Mods");
    mods_table(ui);
    ui.separator();
    ui.text("Program log");
    for line in crate::program_log::recent() {
        ui.text(line);
    }
}
