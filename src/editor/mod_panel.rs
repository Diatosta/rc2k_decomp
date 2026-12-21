//! The Item panel's part of a mod's mode: the sections of the mode's panels (the program's page of
//! widgets, drawn here) and the Entries section the editor builds itself from the kinds' fields
//! (choose, edit in place, go to, delete). What the player does becomes a `Request` for the next
//! frame's call of the program, or, for the Entries section, an op applied to the document.

use super::mod_ui::{carry_out, counts, focus};
use super::mode::{OpenMode, Request};
use super::program::FirstPhase;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{StyleColor, TreeNodeFlags, Ui};
use rc2k_core::programs::editor::ui::{section_header, section_shown};
use rc2k_core::stage_edit::document::view::{
    fields_of, first_place, title, value_text, with_value,
};
use rc2k_program::editor::entry::{FieldType, Value};
use rc2k_program::editor::ops::Op;
use rc2k_program::page::{Page, PageValue, Widget};
use std::collections::HashMap;

/// The colour of a line about what the mod could not do.
const WARNING: [f32; 4] = [1.0, 0.75, 0.25, 1.0];
/// The colour of an entry the build left out.
const SKIPPED: [f32; 4] = [1.0, 0.3, 0.3, 1.0];
/// The share of a section's width its labels take.
const LABEL_SHARE: f32 = 0.42;

/// The Item panel's sections of the open mode: the program's, and the document's entries.
pub(super) fn sections(ui: &Ui, editor: &mut Editor) {
    let Some(open) = editor.modes.open.as_ref() else {
        return;
    };
    ui.separator();
    let have = counts(editor);
    let mut order: Vec<usize> = (0..open.spec.panels.len()).collect();
    order.sort_by_key(|&n| open.spec.panels[n].order);
    let mut asks = Vec::new();
    for n in order {
        let Some(open) = editor.modes.open.as_ref() else {
            return;
        };
        let spec = &open.spec.panels[n];
        if !section_shown(spec.when, have) {
            continue;
        }
        let header = format!("{}###panel{n}", section_header(&open.mod_name, &spec.title));
        if !ui.collapsing_header(header, TreeNodeFlags::DEFAULT_OPEN) {
            continue;
        }
        let section = &open.sections[n];
        if let Some(why) = &section.failure {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text_colored(WARNING, format!("not shown: {why}"));
        }
        if let Some(page) = &section.page {
            let tips = tips_of(page);
            for (w, widget) in page.widgets.iter().enumerate() {
                let _id = ui.push_id(w as i32);
                if let Some((token, value)) = widget_ui(ui, widget, &tips) {
                    asks.push(Request::Panel {
                        section: n,
                        token,
                        value,
                    });
                }
            }
        }
    }
    editor.modes.requests.extend(asks);
    entries_section(ui, editor);
}

/// The tooltips of a page's rows by their tokens: what its `State` widgets give (an empty tip is
/// none).
type Tips<'a> = HashMap<u32, &'a str>;

/// The page's tooltips by the token of the row they belong to.
fn tips_of(page: &Page) -> Tips<'_> {
    page.widgets
        .iter()
        .filter_map(|widget| match widget {
            Widget::State { token, tip, .. } if !tip.is_empty() => Some((*token, tip.as_str())),
            _ => None,
        })
        .collect()
}

/// The tooltip of the row with `token`, while the last item drawn is hovered.
fn show_tip(ui: &Ui, tips: &Tips<'_>, token: u32) {
    if let Some(tip) = tips.get(&token)
        && ui.is_item_hovered()
    {
        super::hint::tip(ui, tip);
    }
}

/// A widget of a program's page drawn; the change the player made, if one: the token and value.
fn widget_ui(ui: &Ui, widget: &Widget, tips: &Tips<'_>) -> Option<(u32, PageValue)> {
    let wide = ui.content_region_avail()[0];
    match widget {
        Widget::Text(text) => {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text(text);
            None
        }
        Widget::Fact { label, value } => {
            ui.text_disabled(label);
            ui.same_line_with_pos(wide * LABEL_SHARE);
            ui.text(value);
            None
        }
        Widget::List(items) => {
            let mut change = None;
            for (n, item) in items.iter().enumerate() {
                let _id = ui.push_id(n as i32);
                let _off = ui.begin_disabled_with_cond(!item.enabled);
                if ui.selectable(&item.label) {
                    change = Some((item.token, PageValue::Index(n as u32)));
                }
                show_tip(ui, tips, item.token);
                if !item.value.is_empty() {
                    ui.same_line_with_pos(wide * LABEL_SHARE + 24.0);
                    ui.text_disabled(&item.value);
                }
            }
            change
        }
        Widget::Choice {
            token,
            label,
            options,
            selected,
        } => {
            let mut at = *selected as usize;
            ui.set_next_item_width(wide * 0.6);
            let changed = ui.combo_simple_string(format!("{label}##choice"), &mut at, options)
                && at != *selected as usize;
            show_tip(ui, tips, *token);
            changed.then_some((*token, PageValue::Index(at as u32)))
        }
        Widget::Toggle { token, label, on } => {
            let mut now = *on;
            let changed = ui.checkbox(label, &mut now);
            show_tip(ui, tips, *token);
            changed.then_some((*token, PageValue::Bool(now)))
        }
        Widget::Number {
            token,
            label,
            min,
            max,
            step: _,
            value,
            decimals,
        } => {
            let scale = 10f64.powi(i32::from(*decimals));
            let mut typed = f64::from(*value) / scale;
            ui.set_next_item_width(wide * 0.5);
            let format = format!("%.{decimals}f");
            if let Ok(field) = ui
                .input_double_config(format!("{label}##number"))
                .try_display_format(format)
            {
                field.build(&mut typed);
            }
            show_tip(ui, tips, *token);
            if ui.is_item_deactivated_after_edit() {
                let v = (typed * scale)
                    .round()
                    .clamp(f64::from(*min), f64::from(*max)) as i32;
                if v != *value {
                    return Some((*token, PageValue::Int(v)));
                }
            }
            None
        }
        Widget::Slider {
            token,
            label,
            min,
            max,
            step: _,
            value,
        } => {
            let mut now = *value;
            ui.set_next_item_width(wide * 0.5);
            let changed =
                ui.slider(format!("{label}##slider"), *min, *max, &mut now) && now != *value;
            show_tip(ui, tips, *token);
            changed.then_some((*token, PageValue::Int(now)))
        }
        Widget::Divider => None,
        Widget::Carousel {
            items, selected, ..
        } => {
            ui.text(format!("[carousel, {} of {}]", selected + 1, items.len()));
            None
        }
        Widget::Layout(layout) => {
            ui.text(format!("[layout {layout:?}]"));
            None
        }
        Widget::Backdrop(style) => {
            ui.text(format!("[backdrop {style:?}]"));
            None
        }
        Widget::Picture { source, .. } => {
            // The game's page lays the picture over its rows; the panel names it.
            ui.text(match source {
                rc2k_program::page::PictureSource::Own(file) => format!("[picture {file}]"),
                rc2k_program::page::PictureSource::Slide { car, number } => {
                    format!("[slideshow picture {car}/{number}]")
                }
                rc2k_program::page::PictureSource::Car(car) => format!("[car {car}]"),
                rc2k_program::page::PictureSource::Stage { place, country } => {
                    format!(
                        "[stage {place}'s {}]",
                        if *country {
                            "route on the map"
                        } else {
                            "route"
                        }
                    )
                }
            });
            None
        }
        Widget::Entry {
            token,
            label,
            text,
            max,
        } => {
            // The field keeps what is typed while it is active; what it holds when it is left is the text.
            let mut typed = text.clone();
            ui.input_text(label, &mut typed).build();
            show_tip(ui, tips, *token);
            if ui.is_item_deactivated_after_edit() {
                let kept: String = typed.chars().take(usize::from(*max)).collect();
                return (kept != *text).then_some((*token, PageValue::Text(kept)));
            }
            None
        }
        Widget::Ask {
            token,
            label,
            question,
        } => {
            // A button; a small popup asks the question.
            if ui.button(label) {
                ui.open_popup(question);
            }
            show_tip(ui, tips, *token);
            let mut answer = None;
            ui.popup(question, || {
                ui.text(question);
                if ui.button("Yes") {
                    answer = Some((*token, PageValue::Bool(true)));
                    ui.close_current_popup();
                }
                ui.same_line();
                if ui.button("No") {
                    answer = Some((*token, PageValue::Bool(false)));
                    ui.close_current_popup();
                }
            });
            answer
        }
        Widget::Button { token, label } => {
            let pressed = ui.button(label);
            show_tip(ui, tips, *token);
            pressed.then_some((*token, PageValue::None))
        }
        Widget::State { .. } => None,
        Widget::Heading(text) => {
            ui.separator();
            ui.text(text);
            None
        }
        Widget::Gauge { label, value, max } => {
            let percent = rc2k_core::programs::interface::page_rows::gauge_percent(*value, *max);
            ui.text_disabled(label);
            ui.same_line_with_pos(wide * LABEL_SHARE);
            ui.text(format!("{percent}%  ({value}/{max})"));
            None
        }
        Widget::Table { columns, rows } => {
            let weights: Vec<(u8, bool)> = columns.iter().map(|c| (c.weight, c.right)).collect();
            let spans = rc2k_core::programs::interface::page_rows::column_spans(
                &weights,
                0,
                wide as i32,
                8,
            );
            for (span, column) in spans.iter().zip(columns) {
                ui.same_line_with_pos(span.0 as f32);
                ui.text_disabled(&column.head);
            }
            ui.new_line();
            let mut change = None;
            for (n, row) in rows.iter().enumerate() {
                let _id = ui.push_id(n as i32);
                let _red = row
                    .highlight
                    .then(|| ui.push_style_color(StyleColor::Text, SKIPPED));
                let pickable = row.token != 0;
                let first = row.cells.first().map_or("", String::as_str);
                if pickable {
                    if ui.selectable(first) {
                        change = Some((row.token, PageValue::Index(n as u32)));
                    }
                    show_tip(ui, tips, row.token);
                } else {
                    ui.text(first);
                }
                for (span, cell) in spans.iter().zip(&row.cells).skip(1) {
                    ui.same_line_with_pos(span.0 as f32);
                    ui.text(cell);
                }
            }
            change
        }
    }
}

/// What the Entries section's widgets asked for.
enum Act {
    Delete(u32),
    /// The entries the last build left out, deleted in one step.
    DeleteLeftOut,
    /// The course built again from the entries it is built from, and that build stopped.
    BuildAgain,
    StopBuild,
    GoTo([i32; 3]),
    Set {
        id: u32,
        tag: u16,
        value: Option<Value>,
    },
}

/// The row of the course's own build, in a mode whose course a program builds: an entry the course
/// is built from (not one applied to the built course) shows once the course is built again, which
/// takes its time and so is asked for.
fn first_phase_row(ui: &Ui, first: Option<FirstPhase>, notice: Option<&str>, acts: &mut Vec<Act>) {
    let Some(first) = first else {
        return;
    };
    match first {
        FirstPhase::Building(percent) => {
            ui.text(format!("Building the course again: {percent}%"));
            if ui.button("Stop the build") {
                acts.push(Act::StopBuild);
            }
            if ui.is_item_hovered() {
                super::hint::tip(ui, "Stops the build: the course stays as it is shown.");
            }
        }
        FirstPhase::Changed(_) | FirstPhase::Current => {
            if let Some(notice) = notice {
                let warn = ui.push_style_color(StyleColor::Text, WARNING);
                ui.text_wrapped(format!(
                    "{notice}: the course shown is the one built before."
                ));
                drop(warn);
            } else if matches!(first, FirstPhase::Changed(_)) {
                let warn = ui.push_style_color(StyleColor::Text, WARNING);
                ui.text_wrapped(
                    "The course is to be built again: the course shown is the one built before.",
                );
                drop(warn);
            }
            if ui.button("Build the course again") {
                acts.push(Act::BuildAgain);
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "Builds the course from the document as it is now, with the entries the course is built from (the others are applied at once, as you edit). It can take a while; you can go on working, and what is picked is found again by its place.",
                );
            }
        }
    }
}

/// The document's entries, listed by the editor from the kinds' fields (no call of the program):
/// choose, edit the numbers in place, delete, go to.
fn entries_section(ui: &Ui, editor: &mut Editor) {
    let first = super::program::first_phase(editor);
    let notice = super::program::waiting_notice(editor);
    let Some(open) = editor.modes.open.as_mut() else {
        return;
    };
    let header = format!(
        "{}###entries",
        section_header(
            &open.mod_name,
            &format!("Entries ({})", open.document.len())
        )
    );
    if !ui.collapsing_header(header, TreeNodeFlags::DEFAULT_OPEN) {
        return;
    }
    let mut acts = Vec::new();
    let mut link = false;
    if open.document.is_empty() {
        ui.text_disabled("The document has no entries yet.");
    }
    // The list of the entries is the outliner's (grouped by the kind that made them, filtered,
    // clipped): here, how many there are, how many the build left out and the entry chosen.
    if ui.button(format!(
        "All {} entries in the outliner (F4)",
        open.document.len()
    )) {
        link = true;
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The outliner lists the entries by the kind that made them: a click chooses one and takes the camera to it.",
        );
    }
    first_phase_row(ui, first, notice.as_deref(), &mut acts);
    if !open.skipped.is_empty() {
        let red = ui.push_style_color(StyleColor::Text, SKIPPED);
        ui.text_wrapped(format!(
            "{} did not apply (red in the outliner)",
            open.skipped.len()
        ));
        drop(red);
        if ui.button("Remove the entries that did not apply") {
            acts.push(Act::DeleteLeftOut);
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Deletes from the document the entries the build left out (the red ones): they change nothing in the course. One step of undo; nothing is removed unless you press this.",
            );
        }
    }
    match open.chosen.as_slice() {
        [] => ui.text_disabled("No entry chosen."),
        [only] => {
            let name = open.document.entry(*only).and_then(|e| {
                let kind = open.spec.kinds.iter().find(|k| k.id == e.kind)?;
                Some(title(kind, &e.payload))
            });
            ui.text(format!("Chosen: {}", name.unwrap_or_default()));
        }
        many => ui.text(format!("{} entries chosen", many.len())),
    }
    if let Some(id) = open.chosen.first().copied()
        && let Some(entry) = open.document.entry(id).cloned()
        && let Some(kind) = open.spec.kinds.iter().find(|k| k.id == entry.kind).cloned()
    {
        ui.separator();
        if let Some(why) = open.skipped.get(&id) {
            let red = ui.push_style_color(StyleColor::Text, SKIPPED);
            ui.text_wrapped(format!("Did not apply, left out of the build: {why}"));
            drop(red);
        }
        match fields_of(&kind, &entry.payload) {
            Ok(fields) => {
                for f in fields {
                    field_ui(ui, open, id, &f.field, f.value, &mut acts);
                }
            }
            Err(why) => ui.text_colored(WARNING, why.0),
        }
        if let Some(place) = first_place(&kind, &entry.payload)
            && ui.button("Go to")
        {
            acts.push(Act::GoTo(place));
        }
        if first_place(&kind, &entry.payload).is_some() {
            ui.same_line();
        }
        if ui.button("Delete the entry") {
            acts.push(Act::Delete(id));
        }
    }
    ui.separator();
    let ask_revert = ui.button("Revert to the mod's file");
    for act in acts {
        entry_act(editor, act);
    }
    if link {
        editor.outliner.open = true;
    }
    if ask_revert {
        editor.confirm_revert = true;
    }
}

/// The question asked before the document goes back to the mod's file: Revert, or Cancel (Escape).
pub(super) fn revert_question(ui: &Ui, editor: &mut Editor) {
    const TITLE: &str = "Revert the document";
    if editor.confirm_revert && !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    let mut answer = None;
    let asked = editor.confirm_revert;
    let own_file = editor
        .modes
        .open
        .as_ref()
        .is_some_and(|open| crate::mods::is_archive(&open.mod_id));
    ui.modal_popup(TITLE, || {
        if !asked {
            ui.close_current_popup();
            return;
        }
        ui.text("Go back to the mod's own file?");
        ui.text(if own_file {
            "The copy you saved is deleted and every change you made here is lost."
        } else {
            "Every change you made here since the last save is lost."
        });
        if ui.button("Revert") {
            answer = Some(true);
        }
        ui.same_line();
        if ui.button("Cancel") || ui.is_key_pressed(crate::platform::ffi::imgui::ui::Key::Escape) {
            answer = Some(false);
        }
        if answer.is_some() {
            ui.close_current_popup();
        }
    });
    if editor.confirm_revert && answer.is_none() && !ui.is_popup_open(TITLE) {
        // Closed by the popup's own Escape.
        answer = Some(false);
    }
    let Some(yes) = answer else { return };
    editor.confirm_revert = false;
    editor.escape_eaten = !yes;
    if yes {
        match super::document_file::revert(editor) {
            Ok(done) => editor.message = done,
            Err(why) => editor.refuse(format!("not reverted: {why}")),
        }
    }
}

/// One field of the chosen entry: a control by its type; a change becomes an `Act::Set`.
fn field_ui(
    ui: &Ui,
    open: &mut OpenMode,
    id: u32,
    field: &rc2k_program::editor::entry::Field,
    value: Option<Value>,
    acts: &mut Vec<Act>,
) {
    let wide = ui.content_region_avail()[0];
    let label = format!("{}##f{id}_{}", field.label, field.tag);
    let Some(value) = value else {
        ui.text_disabled(format!("{}: not set", field.label));
        ui.same_line();
        let fresh = match &field.ty {
            FieldType::Metres { min, .. } => Some(Value::Milli(*min.max(&0))),
            FieldType::Int { min, .. } => Some(Value::Int(*min.max(&0))),
            FieldType::Bool => Some(Value::Bool(false)),
            FieldType::Text { .. } => Some(Value::Text(String::new())),
            FieldType::Enum { .. } => Some(Value::Choice(0)),
            _ => None,
        };
        if let Some(fresh) = fresh
            && ui.button(format!("Set##s{id}_{}", field.tag))
        {
            acts.push(Act::Set {
                id,
                tag: field.tag,
                value: Some(fresh),
            });
        }
        return;
    };
    ui.set_next_item_width(wide * 0.5);
    match (&field.ty, &value) {
        (FieldType::Metres { min, max, decimals }, Value::Milli(v)) => {
            let mut typed = f64::from(*v) / 1000.0;
            let format = format!("%.{decimals}f");
            if let Ok(f) = ui.input_double_config(label).try_display_format(format) {
                f.build(&mut typed);
            }
            if ui.is_item_deactivated_after_edit() {
                let new = (typed * 1000.0)
                    .round()
                    .clamp(f64::from(*min), f64::from(*max)) as i32;
                if new != *v {
                    acts.push(Act::Set {
                        id,
                        tag: field.tag,
                        value: Some(Value::Milli(new)),
                    });
                }
            }
        }
        (FieldType::Int { min, max }, Value::Int(v)) => {
            let mut typed = *v;
            ui.input_int(label, &mut typed);
            if ui.is_item_deactivated_after_edit() {
                let new = typed.clamp(*min, *max);
                if new != *v {
                    acts.push(Act::Set {
                        id,
                        tag: field.tag,
                        value: Some(Value::Int(new)),
                    });
                }
            }
        }
        (FieldType::Bool, Value::Bool(b)) => {
            let mut now = *b;
            if ui.checkbox(label, &mut now) {
                acts.push(Act::Set {
                    id,
                    tag: field.tag,
                    value: Some(Value::Bool(now)),
                });
            }
        }
        (FieldType::Text { max_chars }, Value::Text(t)) => {
            let begin = !matches!(&open.typing, Some((i, tag, _)) if *i == id && *tag == field.tag);
            if begin {
                open.typing = Some((id, field.tag, t.clone()));
            }
            if let Some((_, _, buffer)) = open.typing.as_mut() {
                ui.input_text(label, buffer).build();
                if ui.is_item_deactivated_after_edit() {
                    let new: String = buffer.chars().take(usize::from(*max_chars)).collect();
                    if new != *t {
                        acts.push(Act::Set {
                            id,
                            tag: field.tag,
                            value: Some(Value::Text(new)),
                        });
                    }
                    open.typing = None;
                }
            }
        }
        (FieldType::Enum { options }, Value::Choice(n)) => {
            let mut at = usize::from(*n);
            if ui.combo_simple_string(label, &mut at, options) && at != usize::from(*n) {
                acts.push(Act::Set {
                    id,
                    tag: field.tag,
                    value: Some(Value::Choice(at as u8)),
                });
            }
        }
        (ty, value) => {
            ui.text_disabled(&field.label);
            ui.same_line_with_pos(wide * LABEL_SHARE);
            ui.text(value_text(ty, value));
        }
    }
}

/// Entry `id` chosen (with `add`, added to the entries chosen, or taken from them when it is one).
pub(super) fn choose_entry(editor: &mut Editor, id: u32, add: bool) {
    if let Some(open) = editor.modes.open.as_mut() {
        if add {
            if let Some(at) = open.chosen.iter().position(|c| *c == id) {
                open.chosen.remove(at);
            } else {
                open.chosen.push(id);
            }
        } else {
            open.chosen = vec![id];
        }
        open.typing = None;
    }
}

/// The camera put to look at where entry `id` is, when it has a place.
pub(super) fn go_to_entry(editor: &mut Editor, id: u32) {
    let place = editor.modes.open.as_ref().and_then(|open| {
        let entry = open.document.entry(id)?;
        let kind = open.spec.kinds.iter().find(|k| k.id == entry.kind)?;
        first_place(kind, &entry.payload).or_else(|| {
            // An entry that names a face by where its middle is ("centre x y z") is there.
            let unit = f64::from(rc2k_core::stage_edit::image::UNIT);
            fields_of(kind, &entry.payload)
                .ok()?
                .into_iter()
                .filter_map(|f| match f.value {
                    Some(Value::Text(text)) => {
                        rc2k_core::stage_edit::outline::centre_in_text(&text)
                    }
                    _ => None,
                })
                .next()
                .map(|m| m.map(|c| (c * unit).round() as i32))
        })
    });
    if let Some(place) = place {
        focus(editor, place);
    }
}

/// One of the Entries section's acts done: a change is an op applied to the document (one undo
/// step), so the program is not asked.
fn entry_act(editor: &mut Editor, act: Act) {
    match act {
        Act::GoTo(place) => focus(editor, place),
        Act::Delete(id) => {
            carry_out_host(editor, vec![Op::Remove { id }]);
            if let Some(open) = editor.modes.open.as_mut() {
                open.chosen.retain(|c| *c != id);
            }
        }
        Act::BuildAgain => super::program::ask_first_phase(editor),
        Act::StopBuild => super::program::stop_first_phase(editor),
        Act::DeleteLeftOut => {
            let Some(open) = editor.modes.open.as_ref() else {
                return;
            };
            let ids = left_out_ids(open.skipped.keys().copied(), |id| {
                open.document.entry(id).is_some()
            });
            if ids.is_empty() {
                return;
            }
            carry_out(
                editor,
                vec![Op::Group {
                    label: "remove the entries that did not apply".to_owned(),
                    ops: ids.iter().map(|&id| Op::Remove { id }).collect(),
                }],
            );
            // A refused step leaves them in the document, and chosen.
            if let Some(open) = editor.modes.open.as_mut() {
                let document = &open.document;
                open.chosen.retain(|&c| document.entry(c).is_some());
            }
        }
        Act::Set { id, tag, value } => {
            let Some(open) = editor.modes.open.as_ref() else {
                return;
            };
            let Some(entry) = open.document.entry(id) else {
                return;
            };
            let Some(kind) = open.spec.kinds.iter().find(|k| k.id == entry.kind) else {
                return;
            };
            match with_value(kind, &entry.payload, tag, value) {
                Ok(payload) => carry_out_host(editor, vec![Op::Replace { id, payload }]),
                Err(why) => editor.refuse(why.0),
            }
        }
    }
}

/// The entries to remove of those the build left out: the ones the document still has, by their
/// numbers.
fn left_out_ids(skipped: impl Iterator<Item = u32>, in_document: impl Fn(u32) -> bool) -> Vec<u32> {
    let mut ids: Vec<u32> = skipped.filter(|&id| in_document(id)).collect();
    ids.sort_unstable();
    ids
}

/// Ops of the editor's own (the Entries section's edits), applied like a program's.
fn carry_out_host(editor: &mut Editor, ops: Vec<Op>) {
    let before = editor.message.clone();
    carry_out(editor, ops);
    if editor.message == before {
        editor.message = "the entry changed (Ctrl+Z takes it back)".to_owned();
    }
}
