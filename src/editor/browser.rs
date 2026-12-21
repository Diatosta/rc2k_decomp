//! The texture browser: the picked face's pictures (in the Item panel), and in a window of its own a grid
//! of thumbnails of every texture the game has and the enabled mods' stages bring (a filter, a size,
//! where each comes from), a click that puts a texture on the selected faces, and the user's
//! favourites and collections (`rc2k_core::stage_edit::texture_sets`, kept in
//! `var/rc2k_texture_sets.toml`). The thumbnails are made by `thumbs`.

use super::flow::Flow;
use super::panel::{looks_to_change, retexture_selected};
use super::state::{Editor, Target};
use super::thumbs::{self, Look};
use super::{load, save};
use crate::platform::ffi::imgui::ui::{Condition, Ui, WindowFlags};
use rc2k_core::math::portable;
use rc2k_core::mods::stage::PICTURES;
use rc2k_core::race::faces::{second_texture_of, texture_of};
use rc2k_core::race::stage_files::KIND_RECORD;
use rc2k_core::stage_edit::default_lists::{DefaultList, Facts, surfaces_of};
use rc2k_core::stage_edit::describe::surface_name;
use rc2k_core::stage_edit::light_shaft::DrawKind;
use rc2k_core::stage_edit::texture_catalogue::{Catalogue, Entry, Scope, rally_of};
use rc2k_core::stage_edit::texture_sets::{TextureId, TextureSets};
use rc2k_program::editor::calls::HostEditIn;
use rc2k_program::editor::mode::HostEdits;
use std::path::PathBuf;

/// The file the lists are kept in, in the game's own path form.
const SETS_FILE: &[u8] = b"var\\rc2k_texture_sets.toml";
/// The stages looked for the game's textures: every course number a stage can have.
const COURSE_NUMBERS: std::ops::RangeInclusive<u32> = 1..=76;
/// A thumbnail's side in the grid, at the font size the layout is made for (13 pixels): the least,
/// the most and the first.
const LEAST_SIDE: f32 = 32.0;
const MOST_SIDE: f32 = 96.0;
const FIRST_SIDE: f32 = 56.0;
/// The picked face's thumbnails.
const FACE_SIDE: f32 = 64.0;
/// The grid's height, in thumbnail sides.
/// The space between two thumbnails, in pixels at the layout's font size.
const GAP: f32 = 4.0;
/// Colours: a texture chosen, one the stage has, a missing one, the star.
const CHOSEN: [f32; 4] = [1.0, 0.8, 0.2, 1.0];
const HOVERED: [f32; 4] = [0.9, 0.9, 1.0, 0.9];
const BACK: [f32; 4] = [0.1, 0.1, 0.12, 1.0];
const MISSING: [f32; 4] = [0.45, 0.12, 0.12, 1.0];
/// The mark on a thumbnail of a texture drawn by adding light or as a shadow.
const BADGE_BACK: [f32; 4] = [0.0, 0.0, 0.0, 0.7];
const BADGE_TEXT: [f32; 4] = [1.0, 0.95, 0.6, 1.0];
const MISSING_TEXT: [f32; 4] = [1.0, 0.55, 0.5, 1.0];
const STAR: [f32; 4] = [1.0, 0.85, 0.2, 1.0];
const STAR_FAINT: [f32; 4] = [1.0, 1.0, 1.0, 0.55];
const NOTICE: [f32; 4] = [1.0, 0.55, 0.45, 1.0];
/// The widths of the filter row's fields, in font heights.
const FIELD_EMS: f32 = 11.0;
const SIZE_EMS: f32 = 7.0;
const ARMED: [f32; 4] = [1.0, 0.8, 0.2, 1.0];

/// The browser's state (it lives with the editor).
#[derive(Default)]
pub struct Browser {
    /// The textures listed, made when the section is first drawn.
    catalogue: Option<Catalogue>,
    /// The places the choice "Show" offers beside the lists.
    rallies: Vec<u32>,
    stages: Vec<u32>,
    mods: Vec<String>,
    sets: TextureSets,
    sets_read: bool,
    /// Why the lists' file was not read: it is left as it is, and nothing is written over it.
    refused: Option<String>,
    scope: Scope,
    text: String,
    side: f32,
    new_name: String,
    rename: String,
    /// What the last thing done with the lists said.
    note: String,
    /// The textures shown (with their entries) for the filter they were made for.
    shown: Vec<(TextureId, Option<Entry>)>,
    shown_for: Option<(Scope, String, u64)>,
    /// Changes whenever the lists change.
    revision: u64,
}

/// The path of the lists' file.
fn sets_path() -> PathBuf {
    crate::files::host_path(SETS_FILE)
}

/// The lists as the file holds them, and why it was not read if it was not.
fn read_sets() -> (TextureSets, Option<String>) {
    let text = match crate::files::capped_read::read_text_capped(
        &sets_path(),
        crate::files::capped_read::MOST_SETTINGS_BYTES,
    ) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (TextureSets::default(), None);
        }
        Err(e) => {
            return (
                TextureSets::default(),
                Some(format!("var/rc2k_texture_sets.toml cannot be read: {e}")),
            );
        }
    };
    match TextureSets::parse(&text) {
        Ok(sets) => (sets, None),
        Err(why) => (
            TextureSets::default(),
            Some(format!("var/rc2k_texture_sets.toml is not read: {}", why.0)),
        ),
    }
}

/// The game's textures from the stages' settings, and the pictures of the stages of the mods in
/// force.
fn build_catalogue() -> Catalogue {
    let mut tables = Vec::new();
    for course in COURSE_NUMBERS {
        let path = format!("files\\levels\\level{course:02}\\localdat").into_bytes();
        if !crate::files::file_exists::file_exists(&path).unwrap_or(false) {
            continue;
        }
        if let Ok(kinds) = load::texture_table(course) {
            tables.push((course, kinds.to_vec()));
        }
    }
    let mut catalogue = Catalogue::of_game(&tables);
    let info = crate::mods::road_surfaces::texture_info();
    for entry in &mut catalogue.entries {
        if let TextureId::Game(kind) = entry.id {
            let record = info.as_ref().and_then(|info| {
                let at = kind as usize * KIND_RECORD;
                info.get(at..at + KIND_RECORD)
            });
            entry.facts = Facts {
                draw: record.and_then(DrawKind::of_record),
                surfaces: info
                    .as_ref()
                    .and_then(|info| {
                        let at = kind as usize * KIND_RECORD;
                        info.get(at..at + KIND_RECORD)
                    })
                    .map(surfaces_of)
                    .unwrap_or_default(),
            };
        }
    }
    // A texture whose picture the game has no file for (the first sixteen kinds are drawn by the
    // engine itself), or whose place on the sheet no info names, has nothing to show.
    let mut has_picture: std::collections::HashMap<u32, bool> = std::collections::HashMap::new();
    catalogue.entries.retain(|e| {
        let TextureId::Game(kind) = e.id else {
            return true;
        };
        thumbs::names_a_part(kind)
            && *has_picture.entry(kind / 16).or_insert_with(|| {
                ["pcx", "png"].iter().any(|ending| {
                    let path = format!("files\\a\\tx{:04}.{ending}", kind / 16).into_bytes();
                    crate::files::file_exists::file_exists(&path).unwrap_or(false)
                })
            })
    });
    for stage in crate::mods::stages() {
        for picture in PICTURES.step_by(2) {
            let path = thumbs::picture_path(&stage, picture);
            if crate::files::file_exists::file_exists(&path).unwrap_or(false) {
                catalogue.add_mod(TextureId::Mod {
                    mod_id: stage.content_id.mod_id.as_str().to_owned(),
                    stage: stage.def.id.clone(),
                    picture,
                });
            }
        }
    }
    for picture in &crate::mods::assets().pictures {
        catalogue.add_mod(TextureId::Added(picture.id.clone()));
    }
    catalogue
}

impl Browser {
    /// Lists the game's water pictures (for a ford's or a stream's water to be picked from).
    pub fn show_water(&mut self) {
        self.scope = Scope::Default(DefaultList::Water);
    }

    /// A browser with its lists read and its catalogue made (as the editor opens, which takes a
    /// moment already, rather than in the frame the panel is first drawn).
    pub fn made() -> Self {
        let mut browser = Self::default();
        browser.ensure();
        browser
    }

    /// The lists read and the catalogue made, once.
    fn ensure(&mut self) {
        if !self.sets_read {
            (self.sets, self.refused) = read_sets();
            self.sets_read = true;
            if let Some(why) = &self.refused {
                crate::program_log::log(&format!("editor: {why}"));
            }
        }
        if self.catalogue.is_none() {
            let started = std::time::Instant::now();
            let catalogue = build_catalogue();
            for entry in &catalogue.entries {
                match &entry.id {
                    TextureId::Game(_) => {
                        for p in &entry.places {
                            if !self.stages.contains(&p.course) {
                                self.stages.push(p.course);
                            }
                            if !self.rallies.contains(&rally_of(p.course)) {
                                self.rallies.push(rally_of(p.course));
                            }
                        }
                    }
                    TextureId::Mod { mod_id, .. } => {
                        if !self.mods.contains(mod_id) {
                            self.mods.push(mod_id.clone());
                        }
                    }
                    TextureId::Added(id) => {
                        let mod_id = id.split('/').next().unwrap_or(id).to_owned();
                        if !self.mods.contains(&mod_id) {
                            self.mods.push(mod_id);
                        }
                    }
                }
            }
            self.stages.sort_unstable();
            self.rallies.sort_unstable();
            crate::program_log::log(&format!(
                "editor: the texture browser lists {} textures ({} ms)",
                catalogue.entries.len(),
                started.elapsed().as_millis()
            ));
            self.catalogue = Some(catalogue);
        }
        if self.side == 0.0 {
            self.side = FIRST_SIDE;
        }
    }

    /// The lists written, unless the file was refused when it was read.
    fn save(&mut self) {
        self.revision += 1;
        if self.refused.is_some() {
            self.note = "the lists are not saved: their file is not one this program reads \
                         (fix or delete it)"
                .to_owned();
            return;
        }
        let written = self.sets.to_text().map_err(|e| e.0).and_then(|text| {
            crate::files::write_file::write_whole_atomic(&sets_path(), text.as_bytes())
                .map_err(|e| e.to_string())
        });
        if let Err(why) = written {
            crate::program_log::log(&format!("editor: var/rc2k_texture_sets.toml: {why}"));
            self.note = format!("the lists were not written: {why}");
        }
    }

    /// A change to the lists (or its reason for being refused) made and kept.
    fn change(&mut self, did: Result<String, rc2k_core::stage_edit::EditError>) {
        match did {
            Ok(note) => {
                self.note = note;
                self.save();
            }
            Err(why) => self.note = why.0,
        }
    }

    /// The textures to show for the filter, made again only when the filter or the lists changed.
    fn refresh_shown(&mut self) {
        let key = (self.scope.clone(), self.text.clone(), self.revision);
        if self.shown_for.as_ref() == Some(&key) {
            return;
        }
        let Some(catalogue) = &self.catalogue else {
            return;
        };
        self.shown = catalogue
            .shown(&self.scope, &self.text, &self.sets)
            .into_iter()
            .map(|s| (s.id, s.entry.cloned()))
            .collect();
        self.shown_for = Some(key);
    }
}

/// The surfaces as words.
pub(super) fn surface_words(kinds: &[u8]) -> String {
    if kinds.is_empty() {
        "unknown".to_owned()
    } else {
        kinds
            .iter()
            .map(|&k| surface_name(k))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The first texture of the stage's table that is water (a surface of kind 5), for a ford's water to
/// start from, if the stage has one.
pub(super) fn water_texture(editor: &Editor) -> Option<u16> {
    let catalogue = editor.browser.catalogue.as_ref()?;
    let table = editor.texture_table();
    (1..table.len()).find_map(|t| {
        let texture = u16::try_from(t).ok()?;
        let id = id_of_texture(editor, &table, texture)?;
        catalogue
            .entries
            .iter()
            .find(|e| e.id == id)
            .filter(|e| e.facts.surfaces.contains(&5))
            .map(|_| texture)
    })
}

/// What the texture's record says of how it is drawn over another picture, when it is worth a word
/// ("adds light when laid over", "darkens when laid over").
fn drawn_mark(editor: &Editor, id: Option<TextureId>) -> Option<&'static str> {
    draw_of(editor, &id?).and_then(DrawKind::mark)
}

/// How the texture `id` is drawn over another picture, as the game's texture info says.
pub(super) fn draw_of(editor: &Editor, id: &TextureId) -> Option<DrawKind> {
    let catalogue = editor.browser.catalogue.as_ref()?;
    catalogue.entries.iter().find(|e| e.id == *id)?.facts.draw
}

/// A stage of the game that has the texture of `kind`, and its number in that stage's table.
pub(super) fn game_place_of(
    editor: &Editor,
    kind: u32,
) -> Option<rc2k_core::stage_edit::texture_catalogue::Place> {
    let catalogue = editor.browser.catalogue.as_ref()?;
    let entry = catalogue
        .entries
        .iter()
        .find(|e| e.id == TextureId::Game(kind))?;
    entry.places.first().copied()
}

/// The texture of the stage's table `texture` as the browser names it.
pub(super) fn id_of_texture(editor: &Editor, table: &[u32], texture: u16) -> Option<TextureId> {
    let kind = *table.get(usize::from(texture)).filter(|&&k| k != 0)?;
    Some(match &editor.target {
        Target::Stage(s) if PICTURES.contains(&(kind / 16)) => TextureId::Mod {
            mod_id: editor.mod_id.clone(),
            stage: s.name.clone(),
            picture: kind / 16,
        },
        _ => TextureId::Game(kind),
    })
}

/// The Item panel's part: the picked face's pictures, the controls of a picture laid over it, and the
/// button that opens the browser's window.
pub(super) fn face_textures(ui: &Ui, editor: &mut Editor) {
    let mut browser = std::mem::take(&mut editor.browser);
    browser.ensure();
    editor.browser = browser;
    let table = editor.texture_table();
    picked_face(ui, editor, &table);
    super::over_ui::over_controls(ui, editor);
    let label = if editor.panels.browser {
        "Close the texture browser (K)"
    } else {
        "Open the texture browser (K)"
    };
    if ui.button(label) {
        editor.panels.browser = !editor.panels.browser;
    }
}

/// Whether the browser's window is of use with the tool that is up: faces take textures, and a line's
/// pictures are picked in it.
pub(super) fn wanted(editor: &Editor) -> bool {
    use super::state::Tool;
    match editor.tool {
        Tool::Object | Tool::Sculpt => false,
        // A line of poles has no pictures: its objects are chosen in the Objects window.
        Tool::Line => !super::lines::poles_up(editor),
        Tool::Move | Tool::Face | Tool::Mod => {
            let objects = super::panel::selected_objects(editor).len();
            !(objects > 0 && objects == editor.selected.len())
        }
    }
}

/// The texture browser's window, docked under the view by default: the grid of thumbnails with its
/// controls in two rows above it.
pub(super) fn window(ui: &Ui, editor: &mut Editor, frame: &super::layout::Frame, refit: bool) {
    if !editor.panels.browser || !wanted(editor) {
        return;
    }
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    let (dock_at, dock_size) = frame.browser_place(editor.panels.shelf, editor.panels.item);
    let (first_at, first_size) = frame.first_of("browser", dock_at, dock_size);
    let (at, put) = frame.place(&editor.panels.browser_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.browser_at, first_size, when);
    let flags = editor.panels.browser_at.flags()
        | WindowFlags::NO_SCROLLBAR
        | WindowFlags::NO_SCROLL_WITH_MOUSE;
    let mut open = true;
    let drawn = ui
        .window("Textures##edit_textures")
        .opened(&mut open)
        .flags(flags)
        .size(size, grown)
        .position(at, put)
        .bg_alpha(1.0)
        .build(|| {
            editor.panels.browser_at.track(ui);
            body(ui, editor);
        });
    editor.panels.browser_at.collapsed = drawn.is_none();
    editor.panels.browser = open;
}

/// The window's contents: the filter row, what a click does and the buttons, the grid.
fn body(ui: &Ui, editor: &mut Editor) {
    let mut browser = std::mem::take(&mut editor.browser);
    browser.ensure();
    let table = editor.texture_table();
    controls(ui, editor, &mut browser);
    grid(ui, editor, &mut browser, &table);
    editor.browser = browser;
}

/// The picked face's texture (and the second one over it) as pictures, with what each is.
fn picked_face(ui: &Ui, editor: &Editor, table: &[u32]) {
    let scale = ui.current_font_size() / 13.0;
    let Some(face) = editor
        .picked_face()
        .and_then(|f| editor.image.faces.get(f as usize))
        .filter(|f| f[0] < 0x10)
    else {
        ui.text_disabled("Click a drawn face to see its textures.");
        return;
    };
    let face_number = editor.picked_face().unwrap_or_default();
    let second = second_texture_of(face);
    let textures = [("texture", texture_of(face)), ("over it", second)];
    // The two pictures' boxes side by side (crossed when a picture is not there), then the words.
    let side = FACE_SIDE * scale;
    for (n, (what, texture)) in textures.into_iter().enumerate() {
        if n > 0 {
            ui.same_line();
        }
        let _id = ui.push_id(what);
        ui.group(|| {
            face_box(ui, editor, table, texture, side);
            ui.text_disabled(what);
        });
    }
    for (what, texture) in textures {
        let _id = ui.push_id(what);
        if texture == 0 {
            ui.text(format!("Face's {what}: none"));
            let _wrap = ui.push_text_wrap_pos(0.0);
            if what == "texture" {
                ui.text_disabled("Only the picture over it is drawn (as the game's water faces).");
            }
            continue;
        }
        ui.text(format!("Face's {what}: number {texture}"));
        match id_of_texture(editor, table, texture) {
            Some(id) => {
                let kind = table[usize::from(texture)];
                ui.text(format!("{} (kind {kind})", id_name(&id)));
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text_disabled(source_words(editor, face_number, kind));
                let surfaces = editor
                    .textures
                    .iter()
                    .find(|e| e.texture == texture)
                    .map(|e| surface_words(&e.surfaces));
                ui.text(format!("Surface: {}", surfaces.unwrap_or_default()));
                if let Some(mark) = drawn_mark(editor, Some(id)) {
                    ui.text(mark);
                }
            }
            None => ui.text_disabled("Not in the stage's table."),
        }
    }
}

/// The picked face's picture over its own: `None` when no drawn face is picked, else whether it has one.
pub(super) fn picked_has_over(editor: &Editor) -> Option<bool> {
    let face = editor
        .image
        .faces
        .get(editor.picked_face()? as usize)
        .filter(|f| f[0] < 0x10)?;
    Some(second_texture_of(face) != 0)
}

/// A square with the texture's picture, or a grey one (crossed when the texture is none or not in
/// the table).
fn face_box(ui: &Ui, editor: &Editor, table: &[u32], texture: u16, side: f32) {
    let id = if texture == 0 {
        None
    } else {
        id_of_texture(editor, table, texture)
    };
    match id.as_ref().map(thumbs::look) {
        Some(Look::Ready {
            page,
            top_left,
            bottom_right,
        }) => ui
            .image_config(page, [side, side])
            .uv0(top_left)
            .uv1(bottom_right)
            .build(),
        _ => placeholder(ui, [side, side], id.is_none()),
    }
}

/// The "None" button: the picture the list is put on (the face's own or the one over it) taken off
/// the selected faces. A face with no picture of its own shows only the picture over it, as the
/// game's water faces do.
fn none_button(ui: &Ui, editor: &mut Editor, flow: &mut Flow) {
    let over = editor.texture_target == super::over_ui::TextureTarget::Over;
    let label = if over {
        "None: no picture over it"
    } else {
        "None: no picture of its own"
    };
    flow.next_label(ui, label);
    if ui.button(label) {
        if over {
            super::over_ui::remove(editor);
        } else {
            super::panel::retexture_selected(editor, 0);
        }
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            if over {
                "Takes the picture over the face's own off the selected faces (one undo step)."
            } else {
                "Takes the face's own picture off the selected faces: only the picture over it is drawn, as the game's water faces are (one undo step)."
            },
        );
    }
}

/// Where a texture of the picked face comes from, in words: the stage that holds the picture, or
/// what the builder made of the pictures it mixed.
fn source_words(editor: &Editor, face: u32, kind: u32) -> String {
    let picture = kind / 16;
    let Some(program) = &editor.program else {
        return match &editor.target {
            Target::Stage(s) if PICTURES.contains(&picture) => {
                format!("Source: the picture of this stage ({}) of the mod", s.name)
            }
            _ => format!(
                "Source: the table of stage {}",
                super::words::stage(editor.stage)
            ),
        };
    };
    // A fade's picture is made when the race loads, from the pictures of the two textures it mixes.
    let made = crate::race::program_course::built().and_then(|built| {
        built
            .result
            .parts
            .sheets
            .iter()
            .find(|s| s.picture == picture)
            .map(|sheet| {
                let mut pairs: Vec<(u32, u32)> = sheet
                    .parts
                    .iter()
                    .map(|p| (p.first.picture, p.second.picture))
                    .collect();
                pairs.dedup();
                let named: Vec<String> = pairs
                    .iter()
                    .take(3)
                    .map(|(a, b)| format!("{a:04} into {b:04}"))
                    .collect();
                format!(
                    "Source: made by the builder, a fade of pictures ({}{})",
                    named.join(", "),
                    if pairs.len() > 3 { ", ..." } else { "" }
                )
            })
    });
    if let Some(words) = made {
        return words;
    }
    match program.origin_of(face) {
        Some((label, number)) => {
            format!("Source: picture {picture:04}; {label} (its face {number})")
        }
        None => {
            format!("Source: picture {picture:04}, a game picture (the face's source is not known)")
        }
    }
}

/// A grey square where a picture is not (yet) shown: crossed when the texture has none.
fn placeholder(ui: &Ui, size: [f32; 2], none: bool) {
    ui.dummy(size);
    let (a, b) = (ui.item_rect_min(), ui.item_rect_max());
    let list = ui.get_window_draw_list();
    list.add_rect(a, b, BACK).filled(true).build();
    if none {
        list.add_line(a, b, MISSING).build();
        list.add_line([a[0], b[1]], [b[0], a[1]], MISSING).build();
    }
}

/// The words for a texture in the browser.
fn id_name(id: &TextureId) -> String {
    match id {
        TextureId::Game(kind) => format!("picture {:04}, place {}", kind / 16, kind % 16),
        TextureId::Mod {
            mod_id,
            stage,
            picture,
        } => format!("picture {picture:04} of stage {stage} of mod {mod_id}"),
        TextureId::Added(id) => format!("picture {id}"),
    }
}

/// The filter, the size, the lists' controls and the notices.
fn controls(ui: &Ui, editor: &mut Editor, b: &mut Browser) {
    let width = ui.current_font_size();
    // What the "Show" choice offers: the lists, then the places the textures are from.
    let mut offered: Vec<(String, Scope)> = vec![
        ("All textures".to_owned(), Scope::All),
        (
            format!("Favourites ({})", b.sets.favourites.len()),
            Scope::Favourites,
        ),
        (
            format!("This stage ({})", super::words::stage(editor.stage)),
            Scope::Stage(editor.stage),
        ),
    ];
    for (at, c) in b.sets.collections.iter().enumerate() {
        offered.push((
            format!("Collection: {} ({})", c.name, c.textures.len()),
            Scope::Collection(at),
        ));
    }
    offered.extend(
        DefaultList::ALL
            .iter()
            .map(|&l| (format!("Default: {}", l.name()), Scope::Default(l))),
    );
    offered.extend(
        b.rallies
            .iter()
            .map(|&r| (format!("Rally {r}"), Scope::Rally(r))),
    );
    offered.extend(
        b.stages
            .iter()
            .map(|&s| (format!("Stage {}", super::words::stage(s)), Scope::Stage(s))),
    );
    offered.extend(
        b.mods
            .iter()
            .map(|m| (format!("Mod {m}"), Scope::Mod(m.clone()))),
    );
    let names: Vec<String> = offered.iter().map(|(n, _)| n.clone()).collect();
    // The first match is the one the label says ("This stage" before "Stage 41").
    let mut at = offered.iter().position(|(_, s)| *s == b.scope).unwrap_or(0);
    let mut flow = Flow::of_window(ui);
    let field = |label: &str, ems: f32| ems * width + width * 0.6 + ui.calc_text_size(label)[0];
    flow.next(ui, field("Show", FIELD_EMS));
    ui.set_next_item_width(width * FIELD_EMS);
    if ui.combo_simple_string("Show", &mut at, &names) {
        b.scope = offered[at].1.clone();
        b.rename.clear();
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Which textures the list shows: this stage's, another stage's, a mod's, your favourites or a collection.",
        );
    }
    flow.next(ui, field("Filter", FIELD_EMS));
    ui.set_next_item_width(width * FIELD_EMS);
    ui.input_text("Filter", &mut b.text).build();
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Shows only the textures that have every word typed here in their name, origin or number.",
        );
    }
    flow.next(ui, field("Size", SIZE_EMS));
    ui.set_next_item_width(width * SIZE_EMS);
    if let Ok(slider) = ui
        .slider_config("Size", LEAST_SIDE, MOST_SIDE)
        .try_display_format("%.0f")
    {
        slider.build(&mut b.side);
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "How big the pictures are drawn in the list.");
    }
    b.refresh_shown();
    let count = format!(
        "{} of {}",
        b.shown.len(),
        super::words::count(
            b.catalogue.as_ref().map_or(0, |c| c.entries.len()),
            "texture"
        )
    );
    flow.next(ui, ui.calc_text_size(&count)[0]);
    ui.text(count);
    // What a click does: the Pick... button waiting, or the picture it puts the texture on.
    match editor.texture_pick.armed() {
        Some(target) => {
            let words = format!("Click a texture for {} (Escape gives up)", target.label());
            flow.next(ui, ui.calc_text_size(&words)[0]);
            ui.text_colored(ARMED, words);
        }
        None => {
            flow.next(ui, super::over_ui::target_width(ui));
            super::over_ui::target_choice(ui, editor);
        }
    }
    none_button(ui, editor, &mut flow);
    chosen_buttons(ui, editor, &mut flow);
    flow.next_label(ui, "Collections...");
    if ui.button("Collections...") {
        ui.open_popup("texture collections");
    }
    ui.popup("texture collections", || collection_controls(ui, b));
    flow.next_label(ui, "By number or file...");
    if ui.button("By number or file...") {
        ui.open_popup("texture by number");
    }
    ui.popup("texture by number", || by_number(ui, editor));
    if let Some(why) = &b.refused {
        ui.text_colored(NOTICE, why);
    }
    if !b.note.is_empty() {
        ui.text_disabled(&b.note);
    }
}

/// Making, renaming and deleting collections.
fn collection_controls(ui: &Ui, b: &mut Browser) {
    let width = ui.current_font_size();
    ui.set_next_item_width(width * 10.0);
    ui.input_text("##new collection", &mut b.new_name).build();
    if ui.is_item_hovered() {
        super::hint::tip(ui, "The name of a new collection of textures.");
    }
    ui.same_line();
    if ui.button("Make collection") {
        let made = b.sets.make_collection(b.new_name.trim()).map(|at| {
            b.scope = Scope::Collection(at);
            b.rename.clear();
            format!("collection \"{}\" made", b.new_name.trim())
        });
        if made.is_ok() {
            b.new_name.clear();
        }
        b.change(made);
    }
    if let Scope::Default(list) = b.scope {
        ui.text_disabled("The browser's own list: it cannot be changed.");
        if ui.button("Copy to a collection of mine") {
            let ids: Vec<TextureId> = b.shown.iter().map(|(id, _)| id.clone()).collect();
            let did = copy_to_collection(&mut b.sets, list.name(), &ids);
            if let Ok((at, _)) = &did {
                b.scope = Scope::Collection(*at);
                b.rename.clear();
            }
            b.change(did.map(|(_, words)| words));
        }
        return;
    }
    let Scope::Collection(at) = b.scope else {
        return;
    };
    let Some(name) = b.sets.collections.get(at).map(|c| c.name.clone()) else {
        b.scope = Scope::All;
        return;
    };
    if b.rename.is_empty() {
        b.rename.clone_from(&name);
    }
    ui.set_next_item_width(width * 10.0);
    ui.input_text("##rename collection", &mut b.rename).build();
    ui.same_line();
    if ui.button("Rename") {
        let did = b
            .sets
            .rename_collection(at, b.rename.trim())
            .map(|()| format!("collection renamed \"{}\"", b.rename.trim()));
        b.change(did);
    }
    ui.same_line();
    if ui.button("Delete") {
        ui.open_popup("Delete collection");
    }
    let mut deleted = false;
    ui.popup("Delete collection", || {
        ui.text(format!(
            "Delete the collection \"{name}\"? Its textures stay."
        ));
        if ui.button("Delete it") {
            deleted = true;
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Keep it") {
            ui.close_current_popup();
        }
    });
    if deleted {
        let did = b
            .sets
            .delete_collection(at)
            .map(|()| format!("collection \"{name}\" deleted"));
        b.scope = Scope::All;
        b.rename.clear();
        b.change(did);
    }
}

/// A collection of the player's made from `ids`, named after `name` (and a number when the name is
/// taken): its place and what was done, in words.
fn copy_to_collection(
    sets: &mut TextureSets,
    name: &str,
    ids: &[TextureId],
) -> Result<(usize, String), rc2k_core::stage_edit::EditError> {
    let mut named = name.to_owned();
    let mut n = 1;
    while sets.collections.iter().any(|c| c.name == named) {
        n += 1;
        named = format!("{name} {n}");
    }
    let at = sets.make_collection(&named)?;
    for id in ids {
        sets.add_to_collection(at, id)?;
    }
    Ok((
        at,
        format!("collection \"{named}\" made with {} textures", ids.len()),
    ))
}

/// What a click on a thumbnail does.
enum Click {
    Apply(TextureId, Option<Entry>),
    Star(TextureId),
}

/// The grid of thumbnails, only the rows in view drawn (and asked for).
fn grid(ui: &Ui, editor: &mut Editor, b: &mut Browser, table: &[u32]) {
    b.refresh_shown();
    let scale = ui.current_font_size() / 13.0;
    let side = b.side * scale;
    let cell = side + GAP * scale;
    let chosen = editor
        .chosen_texture
        .and_then(|t| id_of_texture(editor, table, t));
    let mut clicks: Vec<Click> = Vec::new();
    // The list is taken out while the grid is drawn: a menu in it changes the lists, not the list.
    let shown = std::mem::take(&mut b.shown);
    ui.child_window("texture grid")
        .size([0.0, ui.content_region_avail()[1].max(cell)])
        .border(true)
        .build(ui, || {
            if shown.is_empty() {
                ui.text_disabled(match b.scope {
                    Scope::Collection(_) => {
                        "Empty: right-click a texture of \"All textures\" to add it."
                    }
                    Scope::Favourites => "No favourites: click the star on a texture.",
                    _ => "No texture matches.",
                });
            }
            let origin = ui.cursor_screen_pos();
            let columns =
                (((ui.content_region_avail_width() + GAP * scale) / cell) as usize).max(1);
            let rows = shown.len().div_ceil(columns);
            let view = ui.window_size()[1];
            let first_row = (ui.scroll_y() / cell) as usize;
            let last_row = (((ui.scroll_y() + view) / cell) as usize + 1).min(rows);
            for row in first_row..last_row {
                for column in 0..columns {
                    let at = row * columns + column;
                    let Some((id, entry)) = shown.get(at) else {
                        break;
                    };
                    let pos = [
                        origin[0] + column as f32 * cell,
                        origin[1] + row as f32 * cell,
                    ];
                    let _id = ui.push_id(at);
                    let marked = Some(id) == chosen.as_ref();
                    if let Some(click) = thumbnail(ui, b, id, entry.as_ref(), pos, side, marked) {
                        clicks.push(click);
                    }
                    if let Some(_popup) = ui.begin_popup_context_item() {
                        item_menu(ui, editor, b, id, entry.as_ref(), table);
                    }
                }
            }
            // The rows past the ones drawn are the grid's room, for the scrollbar.
            ui.set_cursor_screen_pos([origin[0], origin[1] + rows as f32 * cell - 1.0]);
            ui.dummy([1.0, 1.0]);
        });
    b.shown = shown;
    for click in clicks {
        match click {
            Click::Apply(id, entry) => apply(editor, table, &id, entry.as_ref()),
            Click::Star(id) => {
                let on = !b.sets.is_favourite(&id);
                let did = if b.sets.set_favourite(&id, on) {
                    Ok(format!(
                        "{} {}",
                        id_name(&id),
                        if on {
                            "is a favourite now"
                        } else {
                            "is not a favourite any more"
                        }
                    ))
                } else {
                    Err(rc2k_core::stage_edit::EditError(
                        "the favourites are full".to_owned(),
                        None,
                    ))
                };
                b.change(did);
            }
        }
    }
}

/// One thumbnail at `pos`: drawn, with its star and its tooltip, and what a click on it was.
fn thumbnail(
    ui: &Ui,
    b: &Browser,
    id: &TextureId,
    entry: Option<&Entry>,
    pos: [f32; 2],
    side: f32,
    marked: bool,
) -> Option<Click> {
    ui.set_cursor_screen_pos(pos);
    match thumbs::look(id) {
        Look::Ready {
            page,
            top_left,
            bottom_right,
        } if entry.is_some() => {
            ui.image_config(page, [side, side])
                .uv0(top_left)
                .uv1(bottom_right)
                .build();
        }
        look => {
            placeholder(
                ui,
                [side, side],
                entry.is_none() || matches!(look, Look::Failed),
            );
        }
    }
    // The star's button is made before the thumbnail's: of two buttons over each other the first
    // made is the one the mouse is on, and the star is on the thumbnail's corner.
    let star = (side * 0.34).clamp(11.0, 22.0);
    let corner = [pos[0] + side - star - 2.0, pos[1] + 2.0];
    ui.set_cursor_screen_pos(corner);
    let star_pressed = ui.invisible_button("##star", [star, star]);
    let star_hovered = ui.is_item_hovered();
    ui.set_cursor_screen_pos(pos);
    let pressed = ui.invisible_button("##texture", [side, side]);
    let picture_hovered = ui.is_item_hovered();
    let hovered = picture_hovered || star_hovered;
    let (a, z) = (pos, [pos[0] + side, pos[1] + side]);
    {
        let list = ui.get_window_draw_list();
        if entry.is_none() {
            list.add_rect(a, z, MISSING).thickness(2.0).build();
            list.add_text(
                [a[0] + side * 0.12, a[1] + side * 0.42],
                MISSING_TEXT,
                "missing",
            );
        }
        let badge = entry.and_then(|e| e.facts.draw).and_then(|draw| {
            draw.badges()
                .iter()
                .copied()
                .find(|b| ui.calc_text_size(b)[0] + 4.0 <= side)
                .or(draw.badges().last().copied())
        });
        if let Some(mark) = badge {
            let size = ui.calc_text_size(mark);
            let at = [a[0] + 2.0, z[1] - size[1] - 2.0];
            list.add_rect(
                [at[0] - 1.0, at[1] - 1.0],
                [at[0] + size[0] + 1.0, at[1] + size[1] + 1.0],
                BADGE_BACK,
            )
            .filled(true)
            .build();
            list.add_text(at, BADGE_TEXT, mark);
        }
        if marked || hovered {
            list.add_rect(a, z, if marked { CHOSEN } else { HOVERED })
                .thickness(2.0)
                .build();
        }
    }
    if picture_hovered {
        ui.tooltip(|| {
            ui.text(id_name(id));
            match entry {
                Some(entry) => {
                    ui.text(format!("From {}", entry.origin()));
                    if let TextureId::Game(kind) = id {
                        ui.text_disabled(format!("Kind {kind}"));
                    }
                    if let Some(mark) = entry.facts.draw.and_then(DrawKind::mark) {
                        ui.text(mark);
                    }
                }
                None => ui.text_colored(
                    NOTICE,
                    "Missing: nothing in the game or the enabled mods has it now",
                ),
            }
        });
    }
    // The star: always there for a favourite, and on any thumbnail the mouse is over.
    let favourite = b.sets.is_favourite(id);
    if favourite || hovered {
        draw_star(
            ui,
            [corner[0] + star / 2.0, corner[1] + star / 2.0],
            star / 2.0,
            favourite,
            star_hovered,
        );
    }
    if star_hovered {
        ui.tooltip(|| {
            ui.text(if favourite {
                "Not a favourite"
            } else {
                "Favourite"
            });
        });
    }
    if star_pressed {
        return Some(Click::Star(id.clone()));
    }
    (pressed && entry.is_some()).then(|| Click::Apply(id.clone(), entry.cloned()))
}

/// A five-pointed star of radius `r` at `at`: filled for a favourite, an outline otherwise.
pub(super) fn draw_star(ui: &Ui, at: [f32; 2], r: f32, filled: bool, bright: bool) {
    let list = ui.get_window_draw_list();
    let points: Vec<[f32; 2]> = (0..10)
        .map(|k| {
            let angle = std::f32::consts::PI * (k as f32 / 5.0 - 0.5);
            let radius = if k % 2 == 0 { r } else { r * 0.42 };
            [
                at[0] + radius * portable::cosf(angle),
                at[1] + radius * portable::sinf(angle),
            ]
        })
        .collect();
    let colour = if filled || bright { STAR } else { STAR_FAINT };
    if filled {
        for k in 0..10 {
            list.add_triangle(at, points[k], points[(k + 1) % 10], colour)
                .filled(true)
                .build();
        }
    }
    for k in 0..10 {
        list.add_line(points[k], points[(k + 1) % 10], colour)
            .thickness(1.5)
            .build();
    }
}

/// The menu of a thumbnail (right-click): the star, the collections, using the texture.
fn item_menu(
    ui: &Ui,
    editor: &mut Editor,
    b: &mut Browser,
    id: &TextureId,
    entry: Option<&Entry>,
    table: &[u32],
) {
    ui.text_disabled(id_name(id));
    let favourite = b.sets.is_favourite(id);
    if ui.selectable(if favourite {
        "Take away from the favourites"
    } else {
        "Add to the favourites"
    }) {
        let on = !favourite;
        let did = if b.sets.set_favourite(id, on) {
            Ok(format!("{} favourite: {on}", id_name(id)))
        } else {
            Err(rc2k_core::stage_edit::EditError(
                "the favourites are full".to_owned(),
                None,
            ))
        };
        b.change(did);
    }
    ui.separator();
    if b.sets.collections.is_empty() {
        ui.text_disabled("No collections yet: make one above.");
    }
    for at in 0..b.sets.collections.len() {
        let has = b.sets.in_collection(at, id);
        let name = b.sets.collections[at].name.clone();
        let label = if has {
            format!("Take out of \"{name}\"##c{at}")
        } else {
            format!("Add to \"{name}\"##c{at}")
        };
        if ui.selectable(label) {
            let did = if has {
                b.sets.take_from_collection(at, id);
                Ok(format!("taken out of \"{name}\""))
            } else {
                b.sets
                    .add_to_collection(at, id)
                    .map(|_| format!("added to \"{name}\""))
            };
            b.change(did);
        }
    }
    if let Some(entry) = entry {
        ui.separator();
        if ui.selectable("Put on the selected faces") {
            apply(editor, table, &entry.id, Some(entry));
        }
    }
}

/// A texture of the browser put on the selected faces: the stage's own number for it, or, when the
/// stage's table lacks it, the texture added to the table first (as the "by number" form does).
fn apply(editor: &mut Editor, table: &[u32], id: &TextureId, entry: Option<&Entry>) {
    let own_picture = match (&editor.target, id) {
        (
            Target::Stage(s),
            TextureId::Mod {
                mod_id,
                stage,
                picture,
            },
        ) if *mod_id == editor.mod_id && *stage == s.name => Some(*picture),
        _ => None,
    };
    let wanted = match id {
        TextureId::Game(kind) => Some(*kind),
        TextureId::Mod { .. } => own_picture.map(|p| p * 16),
        TextureId::Added(_) => None,
    };
    let number = wanted.and_then(|kind| table.iter().skip(1).position(|&k| k == kind));
    let faces = looks_to_change(editor);
    if let Some(at) = number {
        let texture = (at + 1) as u16;
        // A "Pick..." button waiting for a texture takes it, and nothing else changes.
        if editor.texture_pick.give(texture) {
            editor.message = format!("texture {texture} picked");
            return;
        }
        // A texture clicked is the one new faces are made with, too.
        editor.chosen_texture = Some(texture);
        editor.new_look.texture = texture;
        if super::lines::put_texture_on_fence(editor, texture) {
            return;
        }
        if faces.is_empty() {
            editor.message = format!(
                "texture {texture} chosen (new faces get it): select faces to put it on them"
            );
        } else {
            retexture_selected(editor, texture);
        }
        return;
    }
    if editor.program.is_some() {
        // The table is the program's: a mod's mode that takes textures adds a game texture to it by an
        // entry of its document, and the course is built again with it.
        if let (true, TextureId::Game(kind)) = (editor.mode_takes(HostEdits::TEXTURE), id) {
            editor.ask_mode(HostEditIn::TextureAdd {
                kind: *kind,
                record: None,
            });
            editor.choose_after_build = Some((*kind, !faces.is_empty()));
            editor.message = format!(
                "texture of kind {kind} added to the course's table (the course is built again; it is then chosen)"
            );
            return;
        }
        editor.refuse(
            "not changed: this course's table of textures is made by a mod's program and has none \
             of that texture (a mode that takes textures adds a game texture to it; this one does not, \
             or the texture is a mod's own)",
        );
        return;
    }
    // With no face selected the texture is still added: it becomes the one new faces and walls get.
    let template = template_texture(editor, faces.first().copied());
    match id {
        TextureId::Game(_) => {
            let Some(place) = entry.and_then(|e| e.places.first()) else {
                editor.message = "that texture is in no stage of the game".to_owned();
                return;
            };
            editor.add_texture = Some((place.course, place.texture));
            editor.put_after_add = true;
        }
        TextureId::Mod {
            mod_id,
            stage,
            picture,
        } => match template {
            Some(template) => add_mod_picture(editor, mod_id, stage, *picture, template),
            None => editor.message = NO_TEMPLATE.to_owned(),
        },
        TextureId::Added(added) => match template {
            Some(template) => add_added_picture(editor, added, template),
            None => editor.message = NO_TEMPLATE.to_owned(),
        },
    }
    // What is put on after the add: the selected faces, or the fence being edited.
    editor.put_after_add &= !faces.is_empty()
        || super::lines::fence_is_edited(editor)
        || editor.texture_pick.armed().is_some();
}

/// Said when a picture has no texture to be made like.
const NO_TEMPLATE: &str =
    "choose a texture of the list first, or select a face: the picture is made like it";

/// The texture a new picture is made like (its surface and look): the first selected face's, else
/// the one chosen for new faces, else the one clicked last.
fn template_texture(editor: &Editor, face: Option<u32>) -> Option<u16> {
    face.and_then(|f| editor.image.faces.get(f as usize))
        .map(texture_of)
        .filter(|&t| t != 0)
        .or((editor.new_look.texture != 0).then_some(editor.new_look.texture))
        .or(editor.chosen_texture)
}

/// The picture a mod adds (`mods::added`) copied into this stage of a mod as a texture, like the first
/// selected face's texture (but with the surface and draw the mod names for the picture, when it names them),
/// then put on the selected faces. A game stage's edits cannot add textures:
/// there the picture is used as an object's skin instead (the objects of the mod's models carry it).
pub(super) fn add_added_picture(editor: &mut Editor, id: &str, template: u16) {
    if !matches!(editor.target, Target::Stage(_)) {
        editor.message =
            "a game stage's edits cannot add a texture: put this picture on a stage of a \
                          mod (a copy of the stage), or use a model of the mod, which carries it"
                .to_owned();
        return;
    }
    let assets = crate::mods::assets();
    let Some(asset) = assets.pictures.iter().find(|p| p.id == id) else {
        editor.message = format!("the picture {id} is not in a mod in force");
        return;
    };
    if crate::mods::is_archive(asset.mod_id.as_str()) {
        editor.message =
            "a mod kept in an archive: its pictures cannot be copied from there".to_owned();
        return;
    }
    let Ok(root) = save::mods_root() else {
        editor.message = "the mods folder is not known".to_owned();
        return;
    };
    let path = asset
        .file
        .split('/')
        .fold(root.join(asset.mod_id.as_str()), |p, part| p.join(part));
    editor.chosen_texture = Some(template);
    editor.add_picture = Some(path.to_string_lossy().into_owned());
    editor.add_says = asset.says;
    editor.put_after_add = true;
}

/// The picture of a stage of another mod copied into this stage of a mod as a texture, like the first
/// selected face's texture, then put on the selected faces.
fn add_mod_picture(editor: &mut Editor, mod_id: &str, stage: &str, picture: u32, template: u16) {
    let Some(found) = thumbs::mod_stage(mod_id, stage) else {
        editor.message = format!("the stage {stage} of mod {mod_id} is not in force");
        return;
    };
    if found.archive {
        editor.message =
            "a mod kept in an archive: its pictures cannot be copied from there".to_owned();
        return;
    }
    let Ok(root) = save::mods_root() else {
        editor.message = "the mods folder is not known".to_owned();
        return;
    };
    let mut path = root;
    if !found.under.is_empty() {
        path.push(&found.under);
    }
    path.push(mod_id);
    path.push("stages");
    path.push(stage);
    path.push(rc2k_core::mods::stage::picture_file(picture));
    // The new texture is made like the face's own (its surface and look).
    editor.chosen_texture = Some(template);
    editor.add_picture = Some(path.to_string_lossy().into_owned());
    editor.put_after_add = true;
}

/// "Use for new faces" and "Show a face with it" for the texture chosen.
fn chosen_buttons(ui: &Ui, editor: &mut Editor, flow: &mut Flow) {
    let chosen = editor.chosen_texture;
    let words = match chosen {
        Some(t) if t == editor.new_look.texture => {
            format!("Chosen texture: {t} (new faces get it)")
        }
        Some(t) => format!("Chosen texture: {t}"),
        None => "No texture chosen yet: click one for new faces".to_owned(),
    };
    flow.next(ui, ui.calc_text_size(&words)[0]);
    ui.text(words);
    let _off = ui.begin_disabled_with_cond(chosen.is_none());
    flow.next_label(ui, "Use for new faces");
    if ui.button("Use for new faces")
        && let Some(t) = chosen
    {
        editor.new_look.texture = t;
    }
    flow.next_label(ui, "Show a face with it");
    if ui.button("Show a face with it") {
        editor.look_at = chosen
            .and_then(|t| editor.textures.iter().find(|e| e.texture == t))
            .map(|e| e.example);
    }
}

/// Adding a texture by its number in a stage of the game, or a picture file of one's own.
fn by_number(ui: &Ui, editor: &mut Editor) {
    ui.text(format!(
        "{} in the stage's table ({} past the first {})",
        super::words::count(
            editor.texture_table().iter().filter(|&&k| k != 0).count(),
            "texture"
        ),
        editor.extras.textures.len(),
        rc2k_core::race::faces::BYTE_TEXTURES
    ));
    ui.set_next_item_width(ui.current_font_size() * 5.0);
    ui.input_int("Add: stage", &mut editor.add_from.0);
    if ui.is_item_hovered() {
        super::hint::tip(ui, "The game stage to take a texture from.");
    }
    ui.set_next_item_width(ui.current_font_size() * 5.0);
    ui.input_int("texture", &mut editor.add_from.1);
    if ui.is_item_hovered() {
        super::hint::tip(ui, "The number of that texture in the stage.");
    }
    if ui.button("Add to the stage") {
        let (stage, texture) = editor.add_from;
        editor.add_texture = Some((stage.max(0) as u32, texture.max(0) as u32));
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "Adds that texture of that stage to this stage's list.");
    }
    ui.set_next_item_width(ui.current_font_size() * 14.0);
    ui.input_text("Picture file", &mut editor.picture_path)
        .hint("picture file (PNG, JPEG or PCX)")
        .build();
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "A PNG, JPEG or PCX file to add as a texture of its own.",
        );
    }
    super::file_choice::button(
        ui,
        super::file_choice::Asker::TexturePicture,
        &mut editor.picture_path,
    );
    let add_off = if !matches!(editor.target, Target::Stage(_)) {
        Some("only a stage of a mod can have pictures of its own: make a new stage first")
    } else if editor.chosen_texture.is_none() {
        Some("choose the texture in the list that the new one is to be like first")
    } else {
        None
    };
    if super::greyed::unless(ui, add_off, || ui.button("Add it as a texture")) {
        editor.add_picture = Some(editor.picture_path.clone());
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "Your own picture becomes a texture of a stage of the mod.",
        "Your own picture (a PCX or PNG, at most 256 x 256, named as given or inside the mod's folder) \
         becomes a texture of a stage of the mod, with the surface of the texture chosen above. \
         A stage of a mod may have more than 256 textures (it is then saved in the extended course \
         format): a texture of another stage is added to the table when it is put on faces.",
    );
}

/// A texture a mod's mode was asked to add is chosen (as a click on it chooses one) once the course
/// built again has it in its table, and put on the faces selected when they were.
pub(super) fn choose_added(editor: &mut Editor) {
    let Some((kind, put)) = editor.choose_after_build else {
        return;
    };
    let Some(at) = editor
        .texture_table()
        .iter()
        .skip(1)
        .position(|&k| k == kind)
    else {
        return;
    };
    editor.choose_after_build = None;
    let texture = (at + 1) as u16;
    editor.chosen_texture = Some(texture);
    editor.new_look.texture = texture;
    if put && !looks_to_change(editor).is_empty() {
        retexture_selected(editor, texture);
    } else {
        editor.message = format!("texture {texture} chosen: new faces and walls get it");
    }
}

/// A texture of the game chosen by its kind as a click on it in the list does (for the test driver):
/// with the catalogue's entry for it, so that a texture the course's table lacks is added.
#[cfg(feature = "remote")]
pub(super) fn choose_game_texture(editor: &mut Editor, kind: u32) {
    let table = editor.texture_table();
    editor.browser.ensure();
    let entry = editor.browser.catalogue.as_ref().and_then(|catalogue| {
        catalogue
            .entries
            .iter()
            .find(|e| e.id == TextureId::Game(kind))
            .cloned()
    });
    apply(editor, &table, &TextureId::Game(kind), entry.as_ref());
}
