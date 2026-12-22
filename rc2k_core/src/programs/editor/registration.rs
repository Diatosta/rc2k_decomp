//! The editor modes a program registers in its answer to `rc2k_init`.

use crate::programs::Refusal;
use crate::programs::interface::text::{check_id, check_name, check_text};
use crate::programs::interface::{open_block, read_record, too_many};
use rc2k_program::editor::entry::{EntryKind, FieldType, Phase};
use rc2k_program::editor::keys::{Key, reserved_by};
use rc2k_program::editor::mode::{
    CHANGE_COURSE, CHANGE_DOCUMENT, CHANGE_SELECTION, ModeCourse, ModeSpec, OverlayValidity,
    ToolSpec,
};
use rc2k_program::limits::*;
use rc2k_program::tags::interface as tag;
use std::collections::HashSet;

/// The extension of a document's file: the game writes every document as TOML.
const EXTENSION: &str = ".toml";
/// Every change an overlay's drawing may wait for.
const CHANGE_ALL: u8 = CHANGE_DOCUMENT | CHANGE_SELECTION | CHANGE_COURSE;
/// The place in a template the target's key goes.
const TARGET_MARK: &str = "{target}";

/// Checks a program's answer to `rc2k_init` for its editor modes (the other records are the
/// registrations' and are read by `interface::registration`). `mod_id` is the registering mod's id:
/// every mode's id is `mod_id:name`.
pub fn decode_modes(bytes: &[u8], mod_id: &str) -> Result<Vec<ModeSpec>, Refusal> {
    let block = open_block(bytes, MAX_INTERFACE_OUTPUT_BYTES, tag::REGISTRATION_TAGS)?;
    let mut modes: Vec<ModeSpec> = Vec::new();
    for data in block.all(tag::OUT_EDITOR_MODE) {
        if modes.len() == MAX_EDITOR_MODES {
            return Err(too_many("editor modes", MAX_EDITOR_MODES));
        }
        let mode = read_record(tag::OUT_EDITOR_MODE, data, 1, ModeSpec::read)?;
        check_mode(&mode, mod_id)?;
        if modes.iter().any(|m| m.id == mode.id) {
            return Err(Refusal::new(format!(
                "registers the editor mode {} twice",
                mode.id
            )));
        }
        modes.push(mode);
    }
    Ok(modes)
}

/// Checks one mode: its names, counts, documents, kinds, tools, commands, panels and overlays.
pub fn check_mode(mode: &ModeSpec, mod_id: &str) -> Result<(), Refusal> {
    let id = &mode.id;
    check_id("an editor mode's id", id, MAX_ID_BYTES)?;
    let own = id
        .strip_prefix(mod_id)
        .and_then(|rest| rest.strip_prefix(':'));
    if own.is_none_or(str::is_empty) {
        return Err(Refusal::new(format!(
            "registers the editor mode {id}, whose id does not start with its mod's id {mod_id}:"
        )));
    }
    let within = |what: &str, r: Result<(), Refusal>| {
        r.map_err(|e| Refusal::new(format!("{} (editor mode {id}, {what})", e.0)))
    };
    within(
        "label",
        check_text("label", &mode.label, MAX_LABEL_CHARS, false, false),
    )?;
    if mode.help.len() > MAX_EDITOR_HELP_BYTES {
        return Err(Refusal::new(format!(
            "has an editor mode {id} with a help text of {} bytes, more than the {MAX_EDITOR_HELP_BYTES} allowed",
            mode.help.len()
        )));
    }
    within(
        "help",
        check_text("help text", &mode.help, MAX_EDITOR_HELP_BYTES, true, true),
    )?;
    // On a stage of the mod's own the editor's tools change the stage itself: nothing is taken
    // over there.
    if mode.course == ModeCourse::OwnStage && mode.host_edits.0 != 0 {
        return Err(Refusal::new(format!(
            "has an editor mode {id} on a stage of its own (ModeCourse::OwnStage) that takes over the editor's own edits, which only a course a builder makes has"
        )));
    }
    check_documents(mode, id)?;
    check_kinds(mode, id)?;
    check_tools_and_commands(mode, id)?;
    check_panels_and_overlays(mode, id)
}

fn limit(id: &str, what: &str, n: usize, most: usize) -> Result<(), Refusal> {
    if n > most {
        return Err(Refusal::new(format!(
            "has an editor mode {id} with {n} {what}, more than the {most} allowed"
        )));
    }
    Ok(())
}

fn unique<'a>(id: &str, what: &str, names: impl Iterator<Item = &'a str>) -> Result<(), Refusal> {
    let mut seen = HashSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(Refusal::new(format!(
                "has an editor mode {id} with two {what} named {name:?}"
            )));
        }
    }
    Ok(())
}

fn check_documents(mode: &ModeSpec, id: &str) -> Result<(), Refusal> {
    limit(id, "documents", mode.documents.len(), MAX_EDITOR_DOCUMENTS)?;
    for d in &mode.documents {
        check_name("a document's name", &d.name)?;
        check_template(&d.template)?;
        if d.max_bytes == 0 || d.max_bytes > MAX_EDITOR_DOCUMENT_BYTES {
            return Err(Refusal::new(format!(
                "has the document {} of {id} with a size limit of {} bytes, not 1 to {MAX_EDITOR_DOCUMENT_BYTES}",
                d.name, d.max_bytes
            )));
        }
    }
    unique(
        id,
        "documents",
        mode.documents.iter().map(|d| d.name.as_str()),
    )?;
    unique(
        id,
        "documents with the file",
        mode.documents.iter().map(|d| d.template.as_str()),
    )
}

fn check_kinds(mode: &ModeSpec, id: &str) -> Result<(), Refusal> {
    limit(id, "entry kinds", mode.kinds.len(), MAX_EDITOR_KINDS)?;
    let mut ids = HashSet::new();
    for kind in &mode.kinds {
        if !ids.insert(kind.id) {
            return Err(Refusal::new(format!(
                "has an editor mode {id} with the kind {} twice",
                kind.id
            )));
        }
        check_kind(kind, id)?;
        if !mode.documents.iter().any(|d| d.name == kind.document) {
            return Err(Refusal::new(format!(
                "has the entry kind {} of {id}, which names the document {:?}, which the mode has not",
                kind.name, kind.document
            )));
        }
        // A course built in one call has no second phase to apply such an entry: every change of
        // one would be refused in the editor.
        if mode.course == ModeCourse::Built && kind.phase == Phase::AfterBuild {
            return Err(Refusal::new(format!(
                "has the entry kind {} of {id}, applied after the build, but the mode's course is built in one phase (ModeCourse::Built)",
                kind.name
            )));
        }
    }
    Ok(())
}

fn check_kind(kind: &EntryKind, id: &str) -> Result<(), Refusal> {
    let name = &kind.name;
    check_text("entry kind name", name, MAX_LABEL_CHARS, false, false)?;
    let bad = |why: String| Refusal::new(format!("has the entry kind {name} of {id} {why}"));
    if kind.max_entries == 0 || kind.max_entries as usize > MAX_DOCUMENT_ENTRIES {
        return Err(bad(format!(
            "allowing {} entries, not 1 to {MAX_DOCUMENT_ENTRIES}",
            kind.max_entries
        )));
    }
    if kind.fields.len() > MAX_EDITOR_FIELDS {
        return Err(bad(format!(
            "with {} fields, more than the {MAX_EDITOR_FIELDS} allowed",
            kind.fields.len()
        )));
    }
    let mut tags = HashSet::new();
    let mut keys = HashSet::new();
    for field in &kind.fields {
        if field.tag == 0 || !tags.insert(field.tag) {
            return Err(bad(format!(
                "with the field tag {} used twice or not allowed",
                field.tag
            )));
        }
        check_name("a field's key", &field.key)?;
        if !keys.insert(field.key.as_str()) {
            return Err(bad(format!("with the field {} twice", field.key)));
        }
        check_text("field label", &field.label, MAX_LABEL_CHARS, false, false)?;
        check_field_type(&field.ty)
            .map_err(|why| bad(format!("with the field {}: {why}", field.key)))?;
    }
    Ok(())
}

fn check_field_type(ty: &FieldType) -> Result<(), String> {
    match ty {
        FieldType::Metres { min, max, decimals } => {
            if min > max || *decimals > MAX_EDITOR_DECIMALS {
                return Err("a length with an empty range or too many decimals".into());
            }
        }
        FieldType::Int { min, max } => {
            if min > max {
                return Err("a number with an empty range".into());
            }
        }
        FieldType::Text { max_chars } => {
            if *max_chars == 0 || *max_chars > MAX_EDITOR_TEXT_FIELD_CHARS {
                return Err(format!(
                    "a text of 1 to {MAX_EDITOR_TEXT_FIELD_CHARS} characters is allowed"
                ));
            }
        }
        FieldType::Enum { options } => {
            if options.is_empty() || options.len() > MAX_EDITOR_ENUM_OPTIONS {
                return Err(format!(
                    "a choice of 1 to {MAX_EDITOR_ENUM_OPTIONS} options is allowed"
                ));
            }
            let mut seen = HashSet::new();
            for option in options {
                check_text("option", option, MAX_LABEL_CHARS, false, false).map_err(|e| e.0)?;
                if !seen.insert(option.as_str()) {
                    return Err(format!("the option {option:?} twice"));
                }
            }
        }
        FieldType::Bool
        | FieldType::FaceRef
        | FieldType::CornerRef
        | FieldType::Place
        | FieldType::Model
        | FieldType::Pictures => {}
    }
    Ok(())
}

fn check_key(id: &str, what: &str, key: &Key) -> Result<(), Refusal> {
    if let Some(owner) = reserved_by(key) {
        return Err(Refusal::new(format!(
            "has the {what} of {id} on {}, which is kept by {owner}",
            key.name()
        )));
    }
    Ok(())
}

fn check_tools_and_commands(mode: &ModeSpec, id: &str) -> Result<(), Refusal> {
    limit(id, "tools", mode.tools.len(), MAX_EDITOR_TOOLS)?;
    limit(id, "commands", mode.commands.len(), MAX_EDITOR_COMMANDS)?;
    let mut owners: Vec<(Key, String)> = Vec::new();
    let mut claim = |key: &Option<Key>, owner: String| -> Result<(), Refusal> {
        let Some(key) = key else { return Ok(()) };
        check_key(id, &owner, key)?;
        if let Some((_, first)) = owners.iter().find(|(k, _)| k == key) {
            return Err(Refusal::new(format!(
                "has the {first} and the {owner} of {id} both on {}",
                key.name()
            )));
        }
        owners.push((*key, owner));
        Ok(())
    };
    for ToolSpec {
        id: tool,
        label,
        key,
        hint,
        tip,
        ..
    } in &mode.tools
    {
        check_name("a tool's id", tool)?;
        check_text("tool label", label, MAX_LABEL_CHARS, false, false)?;
        check_text("tool hint", hint, MAX_EDITOR_HINT_CHARS, false, true)?;
        check_text("tool tooltip", tip, MAX_TIP_CHARS, false, true)?;
        claim(key, format!("tool {tool}"))?;
    }
    for c in &mode.commands {
        check_name("a command's id", &c.id)?;
        check_text("command label", &c.label, MAX_LABEL_CHARS, false, false)?;
        check_text("command tooltip", &c.tip, MAX_TIP_CHARS, false, true)?;
        claim(&c.key, format!("command {}", c.id))?;
    }
    unique(id, "tools", mode.tools.iter().map(|t| t.id.as_str()))?;
    unique(id, "commands", mode.commands.iter().map(|c| c.id.as_str()))
}

fn check_panels_and_overlays(mode: &ModeSpec, id: &str) -> Result<(), Refusal> {
    limit(id, "panel sections", mode.panels.len(), MAX_EDITOR_PANELS)?;
    limit(id, "overlays", mode.overlays.len(), MAX_EDITOR_OVERLAYS)?;
    for p in &mode.panels {
        check_name("a panel section's id", &p.id)?;
        check_text("panel title", &p.title, MAX_LABEL_CHARS, false, false)?;
    }
    for o in &mode.overlays {
        check_name("an overlay's id", &o.id)?;
        check_text("overlay label", &o.label, MAX_LABEL_CHARS, false, false)?;
        check_text("overlay tooltip", &o.tip, MAX_TIP_CHARS, false, true)?;
        if let OverlayValidity::UntilChange(mask) = o.valid_for
            && mask & !CHANGE_ALL != 0
        {
            return Err(Refusal::new(format!(
                "has the overlay {} of {id} good until a change of {mask:#04x}, which names changes the editor has not (CHANGE_DOCUMENT, CHANGE_SELECTION, CHANGE_COURSE)",
                o.id
            )));
        }
    }
    unique(
        id,
        "panel sections",
        mode.panels.iter().map(|p| p.id.as_str()),
    )?;
    unique(id, "overlays", mode.overlays.iter().map(|o| o.id.as_str()))?;
    if let Some(places) = &mode.places {
        check_text("places title", &places.title, MAX_LABEL_CHARS, false, false)?;
    }
    Ok(())
}

/// Checks a document's file name template: a relative path in the mod's data area, lower case,
/// with one `{target}`, a known extension, and nothing that climbs out.
pub fn check_template(template: &str) -> Result<(), Refusal> {
    let bad = |why: &str| Refusal::new(format!("has the document file {template:?}, which {why}"));
    if template.is_empty() || template.len() > MAX_EDITOR_TEMPLATE_BYTES {
        return Err(bad(&format!(
            "is not 1 to {MAX_EDITOR_TEMPLATE_BYTES} bytes"
        )));
    }
    if template.matches(TARGET_MARK).count() != 1 {
        return Err(bad("does not have {target} once"));
    }
    let plain = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-' | '.' | '/' | '{' | '}');
    if !template.chars().all(plain) {
        return Err(bad("has more than lower-case letters, digits and _ - . /"));
    }
    if !template.ends_with(EXTENSION) {
        return Err(bad("does not end in .toml"));
    }
    if template
        .split('/')
        .any(|part| part.is_empty() || part.starts_with('.'))
    {
        return Err(bad("is not a plain relative path"));
    }
    Ok(())
}

/// Checks a target's key: 1 to 48 of `a-z 0-9 _ -`.
pub fn check_target(target: &str) -> Result<(), Refusal> {
    let plain = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-');
    if target.is_empty() || target.len() > MAX_EDITOR_TARGET_BYTES || !target.chars().all(plain) {
        return Err(Refusal::new(format!(
            "names the target {target:?}, which is not 1 to {MAX_EDITOR_TARGET_BYTES} of a-z 0-9 _ -"
        )));
    }
    Ok(())
}

/// The document's file for a target, relative to the mod's data area (or the mod's own folder).
pub fn document_path(template: &str, target: &str) -> Result<String, Refusal> {
    check_template(template)?;
    check_target(target)?;
    Ok(template.replace(TARGET_MARK, target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::block::BlockWriter;
    use rc2k_program::editor::entry::{Field, Phase};
    use rc2k_program::editor::keys::{CTRL, KeyCode};
    use rc2k_program::editor::mode::*;
    use rc2k_program::editor::places::PlacesSpec;
    use rc2k_program::wire::Out;

    fn mode() -> ModeSpec {
        ModeSpec {
            id: "joins:edit".into(),
            label: "Edit the joins".into(),
            help: "Help.\nMore.".into(),
            course: ModeCourse::BuiltInTwoPhases,
            handler: 3,
            documents: vec![DocumentSpec {
                name: "joins".into(),
                template: "joins/{target}.toml".into(),
                max_bytes: 1 << 20,
            }],
            kinds: vec![EntryKind {
                id: 1,
                name: "hide".into(),
                phase: Phase::AfterBuild,
                document: "joins".into(),
                fields: vec![Field {
                    tag: 1,
                    key: "face".into(),
                    label: "Face".into(),
                    ty: FieldType::FaceRef,
                    required: true,
                }],
                max_entries: 100,
            }],
            tools: vec![ToolSpec {
                id: "pick".into(),
                label: "Pick".into(),
                key: Some(Key::plain(b'J')),
                pick: PickMode::Face,
                hint: "Click".into(),
                tip: "Picks a face.".into(),
            }],
            commands: vec![CommandSpec {
                id: "merge".into(),
                label: "Merge".into(),
                key: Some(Key::with(KeyCode::Char(b'J'), CTRL)),
                enabled_when: SelectionRule::Faces(2),
                tip: String::new(),
            }],
            panels: vec![],
            overlays: vec![],
            places: Some(PlacesSpec::new("Go to a join")),
            host_edits: HostEdits(0),
        }
    }

    fn bytes(modes: &[ModeSpec]) -> Vec<u8> {
        let mut block = BlockWriter::new();
        for m in modes {
            let mut out = Out::new(1);
            m.write(&mut out);
            block.record_out(tag::OUT_EDITOR_MODE, out).unwrap();
        }
        block.finish()
    }

    fn refused(mut m: ModeSpec, change: impl FnOnce(&mut ModeSpec)) -> String {
        change(&mut m);
        decode_modes(&bytes(&[m]), "joins").unwrap_err().0
    }

    #[test]
    fn a_good_mode_passes_and_a_program_without_modes_has_none() {
        assert_eq!(
            decode_modes(&bytes(&[mode()]), "joins").unwrap(),
            vec![mode()]
        );
        assert!(decode_modes(&bytes(&[]), "joins").unwrap().is_empty());
        assert!(decode_modes(&[1, 2, 3], "joins").is_err());
    }

    #[test]
    fn a_tooltip_over_the_limit_or_on_two_lines_is_refused() {
        let long = "x".repeat(MAX_TIP_CHARS + 1);
        let why = refused(mode(), |m| m.tools[0].tip = long.clone());
        assert!(why.contains("tool tooltip"), "{why}");
        let why = refused(mode(), |m| m.commands[0].tip = long.clone());
        assert!(why.contains("command tooltip"), "{why}");
        let why = refused(mode(), |m| m.commands[0].tip = "a\nb".into());
        assert!(why.contains("command tooltip"), "{why}");
        let why = refused(mode(), |m| {
            m.overlays
                .push(OverlaySpec::new("o", "O", OverlayValidity::Static));
            m.overlays[0].tip = long.clone();
        });
        assert!(why.contains("overlay tooltip"), "{why}");
    }

    #[test]
    fn an_empty_or_two_line_places_title_is_refused() {
        let why = refused(mode(), |m| m.places = Some(PlacesSpec::new("")));
        assert!(why.contains("places title"), "{why}");
        let why = refused(mode(), |m| m.places = Some(PlacesSpec::new("a\nb")));
        assert!(why.contains("places title"), "{why}");
        let why = refused(mode(), |m| {
            m.places = Some(PlacesSpec::new("x".repeat(MAX_LABEL_CHARS + 1)));
        });
        assert!(why.contains("places title"), "{why}");
    }

    #[test]
    fn a_mode_of_another_mod_or_twice_is_refused() {
        assert!(decode_modes(&bytes(&[mode()]), "other").is_err());
        assert!(decode_modes(&bytes(&[mode()]), "join").is_err());
        let mut bare = mode();
        bare.id = "joins:".into();
        assert!(decode_modes(&bytes(&[bare]), "joins").is_err());
        assert!(decode_modes(&bytes(&[mode(), mode()]), "joins").is_err());
        let many: Vec<ModeSpec> = (0..5)
            .map(|n| {
                let mut m = mode();
                m.id = format!("joins:m{n}");
                m
            })
            .collect();
        assert!(decode_modes(&bytes(&many), "joins").is_err());
        assert!(decode_modes(&bytes(&many[..4]), "joins").is_ok());
    }

    #[test]
    fn reserved_keys_and_key_clashes_are_refused_naming_both() {
        let why = refused(mode(), |m| m.tools[0].key = Some(Key::plain(b'G')));
        assert!(why.contains("tool pick") && why.contains("G"), "{why}");
        let why = refused(mode(), |m| {
            m.commands[0].key = Some(Key::with(KeyCode::Char(b'S'), CTRL));
        });
        assert!(why.contains("Ctrl+S"), "{why}");
        let why = refused(mode(), |m| m.commands[0].key = m.tools[0].key);
        assert!(
            why.contains("tool pick") && why.contains("command merge"),
            "{why}"
        );
        let why = refused(mode(), |m| {
            m.tools[0].key = Some(Key::with(KeyCode::Function(1), 0));
        });
        assert!(why.contains("F1"), "{why}");
        // L, F, K and Alt+A are the editor's: the picture from above, frame, the texture
        // browser, select nothing.
        for key in [
            Key::plain(b'L'),
            Key::plain(b'F'),
            Key::plain(b'K'),
            Key::with(KeyCode::Char(b'A'), rc2k_program::editor::keys::ALT),
        ] {
            let why = refused(mode(), |m| m.tools[0].key = Some(key));
            assert!(why.contains(&key.name()), "{why}");
        }
    }

    #[test]
    fn an_entry_applied_after_the_build_needs_a_course_built_in_two_phases() {
        // The sample mode's kind is applied after the build.
        assert_eq!(mode().kinds[0].phase, Phase::AfterBuild);
        let why = refused(mode(), |m| m.course = ModeCourse::Built);
        assert!(why.contains("built in one phase"), "{why}");
        for course in [ModeCourse::BuiltInTwoPhases, ModeCourse::OwnStage] {
            let mut m = mode();
            m.course = course;
            assert!(decode_modes(&bytes(&[m]), "joins").is_ok(), "{course:?}");
        }
        let mut before = mode();
        before.course = ModeCourse::Built;
        before.kinds[0].phase = Phase::BeforeBuild;
        assert!(decode_modes(&bytes(&[before]), "joins").is_ok());
    }

    #[test]
    fn only_a_mode_on_a_built_course_takes_the_editors_edits_over() {
        let mut built = mode();
        built.host_edits = HostEdits(HostEdits::HIDE);
        assert!(decode_modes(&bytes(&[built]), "joins").is_ok());
        let why = refused(mode(), |m| {
            m.course = ModeCourse::OwnStage;
            m.host_edits = HostEdits(HostEdits::HIDE);
        });
        assert!(why.contains("OwnStage"), "{why}");
        let mut plain = mode();
        plain.course = ModeCourse::OwnStage;
        assert!(decode_modes(&bytes(&[plain]), "joins").is_ok());
    }

    #[test]
    fn an_overlay_waits_only_for_changes_the_editor_has() {
        let waits_for = |mask: u8| {
            let mut m = mode();
            m.overlays = vec![OverlaySpec::new(
                "marks",
                "Marks",
                OverlayValidity::UntilChange(mask),
            )];
            decode_modes(&bytes(&[m]), "joins")
        };
        for mask in [0, CHANGE_DOCUMENT, CHANGE_ALL] {
            assert!(waits_for(mask).is_ok(), "{mask}");
        }
        for mask in [8, CHANGE_COURSE | 0x10, 0x80] {
            let why = waits_for(mask).unwrap_err().0;
            assert!(why.contains("changes the editor has not"), "{why}");
        }
    }

    #[test]
    fn counts_names_and_files_are_held_to_their_limits() {
        for change in [
            (|m: &mut ModeSpec| m.label = String::new()) as fn(&mut ModeSpec),
            |m| m.label = "a\u{202E}b".into(),
            |m| m.help = "x".repeat(MAX_EDITOR_HELP_BYTES + 1),
            |m| {
                let d = m.documents[0].clone();
                m.documents.push(d);
            },
            |m| m.documents[0].template = "../x/{target}.toml".into(),
            |m| m.documents[0].template = "x/{target}.exe".into(),
            |m| m.documents[0].template = "x/{target}{target}.toml".into(),
            |m| m.documents[0].max_bytes = 0,
            |m| m.documents[0].max_bytes = MAX_EDITOR_DOCUMENT_BYTES + 1,
            |m| m.kinds[0].document = "nothing".into(),
            |m| {
                let k = m.kinds[0].clone();
                m.kinds.push(k);
            },
            |m| m.kinds[0].max_entries = 0,
            |m| m.kinds[0].fields[0].tag = 0,
            |m| {
                let f = m.kinds[0].fields[0].clone();
                m.kinds[0].fields.push(f);
            },
            |m| {
                m.kinds[0].fields[0].ty = FieldType::Metres {
                    min: 2,
                    max: 1,
                    decimals: 0,
                }
            },
            |m| {
                m.kinds[0].fields[0].ty = FieldType::Metres {
                    min: 0,
                    max: 1,
                    decimals: 4,
                }
            },
            |m| m.kinds[0].fields[0].ty = FieldType::Enum { options: vec![] },
            |m| {
                m.kinds[0].fields[0].ty = FieldType::Enum {
                    options: vec!["a".into(), "a".into()],
                }
            },
            |m| m.kinds[0].fields[0].ty = FieldType::Text { max_chars: 257 },
            |m| m.tools[0].id = "Bad Id".into(),
            |m| m.tools[0].hint = "x".repeat(129),
            |m| {
                let t = m.tools[0].clone();
                m.tools.extend((0..16).map(|n| ToolSpec {
                    id: format!("t{n}"),
                    key: None,
                    ..t.clone()
                }));
            },
            |m| m.commands[0].label = String::new(),
            |m| {
                m.panels = vec![
                    PanelSpec {
                        id: "a".into(),
                        title: "A".into(),
                        when: PanelWhen::Always,
                        order: 0
                    };
                    2
                ];
            },
            |m| {
                m.overlays = vec![
                    OverlaySpec {
                        id: "a".into(),
                        label: "A".into(),
                        default_on: false,
                        valid_for: OverlayValidity::Static,
                        tip: String::new(),
                    };
                    2
                ];
            },
        ] {
            let mut m = mode();
            change(&mut m);
            assert!(
                decode_modes(&bytes(&[m.clone()]), "joins").is_err(),
                "{m:?}"
            );
        }
    }

    #[test]
    fn a_kind_may_have_no_fields_and_an_output_past_the_limit_is_refused() {
        let mut m = mode();
        m.kinds[0].fields.clear();
        assert!(decode_modes(&bytes(&[m]), "joins").is_ok());
        // The counts alone allow more than the output limit does: the output limit binds.
        let mut m = mode();
        let field = |tag: u16| Field {
            tag,
            key: format!("k{tag}"),
            label: "x".repeat(MAX_LABEL_CHARS),
            ty: FieldType::Enum {
                options: (0..MAX_EDITOR_ENUM_OPTIONS)
                    .map(|n| format!("{n:0>60}"))
                    .collect(),
            },
            required: false,
        };
        let kind = |id: u16| EntryKind {
            id,
            name: format!("kind {id}"),
            fields: (1..=MAX_EDITOR_FIELDS as u16).map(field).collect(),
            ..m.kinds[0].clone()
        };
        m.kinds = (0..MAX_EDITOR_KINDS as u16).map(kind).collect();
        let big = bytes(&[m]);
        assert!(big.len() > MAX_INTERFACE_OUTPUT_BYTES);
        assert!(decode_modes(&big, "joins").unwrap_err().0.contains("bytes"));
    }

    #[test]
    fn templates_and_targets() {
        assert_eq!(
            document_path("joins/{target}.toml", "gb-2").unwrap(),
            "joins/gb-2.toml"
        );
        assert!(document_path("joins/{target}.toml", "../x").is_err());
        assert!(document_path("joins/{target}.toml", "").is_err());
        assert!(document_path("joins/{target}.toml", &"a".repeat(49)).is_err());
        assert!(document_path("/joins/{target}.toml", "a").is_err());
        assert!(document_path("joins\\{target}.toml", "a").is_err());
        assert!(document_path("joins//{target}.toml", "a").is_err());
        assert!(document_path(".hidden/{target}.toml", "a").is_err());
        assert!(document_path("C:/{target}.toml", "a").is_err());
        assert!(document_path("a/{target}.toml", "a").is_ok());
        assert!(document_path("a/b.toml", "a").is_err());
        // The game writes every document as TOML: a file of another kind would not be what its
        // name says.
        for other in ["a/{target}.json", "a/{target}.txt"] {
            assert!(document_path(other, "a").is_err(), "{other}");
        }
    }
}
