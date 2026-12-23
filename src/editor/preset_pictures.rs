//! The pictures the wall presets and the road presets name, in the stage being edited: which of the
//! stage's textures is which (`slot_table`), what a texture is when a preset is saved
//! (`picture_of`), and finding or adding the textures a preset needs (`add_missing`).
//!
//! A preset names a picture by the game's texture number or, for a picture a mod adds
//! (`rc2k_core::mods::added`), by its id (`mod/picture`): the game's numbers for added assets are
//! not stable, the ids are. A stage of a mod holds an added picture as a picture file of its own
//! (the copy the texture browser makes), so the stage's copy of an id is found by comparing the
//! files. A stage of the game (an edit list) cannot hold one, and a preset that needs one is
//! refused with the mod's name; no other picture is ever put in its place.

use super::state::{Editor, Target};
use rc2k_core::race::extended_course::{ExtraTexture, Traits};
use rc2k_core::race::faces::MOST_TEXTURES;
use rc2k_core::stage_edit::placement::Record;
use rc2k_core::stage_edit::texture_sets::TextureId;
use rc2k_core::stage_edit::wall_preset::{Picture, Slot};
use std::sync::Mutex;

/// The stage's pictures of its own that are copies of added pictures, as (picture number, id).
type Copies = Vec<(u32, String)>;

/// What `copies` last found, and the stage's picture files (number and size) it was found for.
static FOUND: Mutex<Option<Found>> = Mutex::new(None);

/// The stage and its pictures (number and size of each file) the copies were found for, and the copies.
type Found = (String, Vec<(u32, u64)>, Copies);

/// The mods folder's path of the added picture `id`'s file, or why it cannot be had.
fn asset_path(id: &str) -> Result<std::path::PathBuf, String> {
    let assets = crate::mods::assets();
    let Some(asset) = assets.pictures.iter().find(|p| p.id == id) else {
        let mod_id = id.split('/').next().unwrap_or(id);
        return Err(format!(
            "the picture {id} is not there: the mod {mod_id} is not in force (switch it on in the Mods page of the menu)"
        ));
    };
    if crate::mods::is_archive(asset.mod_id.as_str()) {
        return Err(format!(
            "the picture {id} is in the mod {}, which is kept in an archive: its pictures cannot be copied from there (unpack the mod into the mods folder)",
            asset.mod_id
        ));
    }
    let root = super::save::mods_root()?;
    Ok(asset
        .file
        .split('/')
        .fold(root.join(asset.mod_id.as_str()), |p, part| p.join(part)))
}

/// The stage's own pictures (picture files of the stage in the mod) and the added pictures they are
/// copies of: a picture file that is the PCX an added picture makes is that picture.
fn copies(editor: &Editor) -> Copies {
    let Target::Stage(stage) = &editor.target else {
        return Vec::new();
    };
    let mods_root = super::save::mods_root();
    let Ok(root) = mods_root else {
        return Vec::new();
    };
    let folder = root.join(&editor.mod_id).join("stages").join(&stage.name);
    let used: Vec<u32> = editor
        .extras
        .pictures_of_kinds()
        .into_iter()
        .filter(|n| rc2k_core::mods::stage::PICTURES.contains(n))
        .collect();
    let files: Vec<(u32, Option<Vec<u8>>)> = used
        .iter()
        .map(|&n| {
            let path = folder.join(rc2k_core::mods::stage::picture_file(n));
            (n, super::save::read_limited(&path, 1 << 20).ok())
        })
        .collect();
    let key: Vec<(u32, u64)> = files
        .iter()
        .map(|(n, b)| (*n, b.as_ref().map_or(0, |b| b.len() as u64)))
        .collect();
    let assets = crate::mods::assets();
    let stamp = format!("{}/{}:{}", editor.mod_id, stage.name, assets.pictures.len());
    {
        let found = FOUND
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((was, was_key, was_found)) = found.as_ref()
            && *was == stamp
            && *was_key == key
        {
            return was_found.clone();
        }
    }
    let mut out = Copies::new();
    for asset in &assets.pictures {
        let Ok(path) = asset_path(&asset.id) else {
            continue;
        };
        let Ok(bytes) = super::save::read_limited(&path, super::save::MOST_FILE_BYTES) else {
            continue;
        };
        let Ok(pcx) = rc2k_core::stage_edit::picture::to_pcx(&bytes) else {
            continue;
        };
        if let Some((n, _)) = files
            .iter()
            .find(|(_, b)| b.as_deref() == Some(pcx.as_slice()))
        {
            out.push((*n, asset.id.clone()));
        }
    }
    *FOUND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((stamp, key, out.clone()));
    out
}

/// The stage's textures as a preset's pictures are looked for in them.
pub(super) fn slot_table(editor: &Editor) -> Vec<Slot> {
    let copies = copies(editor);
    let mut table: Vec<Slot> = editor.base_table.iter().map(|&k| Slot::game(k)).collect();
    let own = |t: &ExtraTexture| Slot {
        kind: t.kind,
        record: t.record.as_deref().copied(),
        added: copies
            .iter()
            .find(|(n, _)| *n == t.kind >> 4 && t.kind & 15 == 0)
            .map(|(_, id)| id.clone()),
    };
    table.extend(editor.extras.textures.iter().map(own));
    if matches!(editor.target, Target::Edits) {
        table.extend(editor.session.list().textures.iter().map(own));
    }
    table
}

/// What texture `texture` of the stage is, to keep in a preset: the game's kind (with the record the
/// stage gave it, if it did), or the id of the added picture it is the copy of. Refused, with the
/// reason and the way out, for a picture file of the stage's own that no mod adds.
pub(super) fn picture_of(
    editor: &Editor,
    texture: u16,
) -> Result<(TextureId, Option<Record>), String> {
    let table = slot_table(editor);
    let slot = table
        .get(usize::from(texture))
        .filter(|s| s.kind != 0)
        .ok_or_else(|| format!("texture {texture} is not in the stage's table"))?;
    if let Some(id) = &slot.added {
        return Ok((TextureId::Added(id.clone()), None));
    }
    if rc2k_core::mods::stage::PICTURES.contains(&(slot.kind >> 4)) {
        return Err(format!(
            "texture {texture} is a picture file of this stage's own (a PCX in its folder), which no other stage has. \
             Make it a picture of the mod: put the file in the mod's pictures/ folder and list it as a [[picture]] \
             in the mod's assets.toml (the Pictures notes in the wiki), switch the mod on, then put that picture on the \
             stage from the Textures window (the Mod's pictures list) and save the preset again"
        ));
    }
    if slot.kind & rc2k_core::race::extended_course::ASSET_FLAG != 0 {
        return Err(format!(
            "texture {texture} is a picture a mod adds that the stage names by a number, which a preset cannot keep"
        ));
    }
    Ok((TextureId::Game(slot.kind), slot.record))
}

/// What adding the textures a preset needs came to.
pub(super) enum Added {
    /// Added to the stage's table at once (how many).
    Now(usize),
    /// Asked: the course is built again (a mod's mode adds a game texture) or a picture file is
    /// copied into the stage, and the preset is laid once they are there.
    Asked(usize),
}

/// Refuses, naming the mod, an added picture the stage cannot take: a game stage's edit list carries
/// the game's textures only, and the mod must be in force.
fn check_added(editor: &Editor, id: &str) -> Result<(), String> {
    let mod_id = id.split('/').next().unwrap_or(id);
    if !matches!(editor.target, Target::Stage(_)) {
        return Err(format!(
            "the picture {id} (of the mod {mod_id}) cannot be put on a game stage: its edit list carries the game's \
             textures only. Lay it in a stage of a mod (a copy of the stage)"
        ));
    }
    asset_path(id).map(|_| ())
}

/// The textures `missing` (what `Preset::missing` and `RoadPreset::missing` list) added to the stage;
/// the pictures a mod adds are copied in with the stage's texture `template` as the surface they are
/// made like. Refused (nothing added) when the stage cannot take them.
pub(super) fn add_missing(
    editor: &mut Editor,
    missing: Vec<Picture>,
    template: u16,
) -> Result<Added, String> {
    if missing.is_empty() {
        return Ok(Added::Now(0));
    }
    let (game, added): (Vec<Picture>, Vec<Picture>) =
        missing.into_iter().partition(|p| p.kind().is_some());
    for picture in &added {
        if let TextureId::Added(id) = &picture.texture {
            check_added(editor, id)?;
        }
    }
    let names = |list: &[Picture]| {
        list.iter()
            .map(|p| p.texture.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut asked = 0;
    if !game.is_empty() {
        asked = add_game(editor, &game, &names)?;
    }
    if !added.is_empty() {
        // One picture file is copied in at a time: the next when the course has the last.
        ask_next_added(editor, &added, template)?;
        return Ok(Added::Asked(added.len() + asked));
    }
    Ok(
        if matches!(editor.target, Target::Stage(_)) && editor.program.is_none() {
            Added::Now(game.len())
        } else {
            Added::Asked(asked)
        },
    )
}

/// The stage's texture a copied-in picture is made like: `wanted` when the stage has it, else the one
/// chosen for new faces or in the list, else the stage's first.
fn template_texture(editor: &Editor, wanted: u16) -> Option<u16> {
    let table = editor.texture_table();
    let has = |t: u16| t != 0 && table.get(usize::from(t)).is_some_and(|&k| k != 0);
    [
        Some(wanted),
        Some(editor.new_look.texture),
        editor.chosen_texture,
    ]
    .into_iter()
    .flatten()
    .find(|&t| has(t))
    .or_else(|| (1..table.len()).map(|t| t as u16).find(|&t| has(t)))
}

/// The next picture of `added` that the stage has no copy of is copied in (when no copy is on its way).
pub(super) fn ask_next_added(
    editor: &mut Editor,
    added: &[Picture],
    template: u16,
) -> Result<(), String> {
    if editor.add_picture.is_some() {
        return Ok(());
    }
    let table = slot_table(editor);
    let Some(TextureId::Added(id)) = added.iter().map(|p| &p.texture).find(|t| {
        rc2k_core::stage_edit::wall_preset::find_slot(
            &table,
            &Picture {
                texture: (*t).clone(),
                record: None,
                order: 0,
            },
        )
        .is_none()
    }) else {
        return Ok(());
    };
    let path = asset_path(id)?;
    // The new texture is made like the template (its surface and look).
    let template = template_texture(editor, template)
        .ok_or("the stage has no texture to make the picture's texture like")?;
    editor.chosen_texture = Some(template);
    editor.add_picture = Some(path.to_string_lossy().into_owned());
    Ok(())
}

/// The game's textures `game` added to the stage: at once in a stage of a mod, by the mod's mode
/// when its program makes the table. How many are asked of the mode (0 when added at once).
fn add_game(
    editor: &mut Editor,
    game: &[Picture],
    names: &dyn Fn(&[Picture]) -> String,
) -> Result<usize, String> {
    if editor.program.is_some() {
        // The table is the program's: its mode adds a game texture (with a record of its own, if the
        // picture has one) by an entry of its document, and the course is built again with it.
        if !editor.mode_takes(rc2k_program::editor::mode::HostEdits::TEXTURE) {
            return Err(format!(
                "this course's table of textures is made by a mod's program, which has no texture for \
                 {} picture(s) of the preset ({}), and this mode does not take textures into its document",
                game.len(),
                names(game)
            ));
        }
        if slot_table(editor).len() + game.len() > MOST_TEXTURES {
            return Err(format!(
                "the course has room for {MOST_TEXTURES} textures, the preset needs {} more",
                game.len()
            ));
        }
        for picture in game {
            editor.ask_mode(rc2k_program::editor::calls::HostEditIn::TextureAdd {
                kind: picture.kind().unwrap_or(0),
                record: picture
                    .record
                    .as_ref()
                    .map(rc2k_core::stage_edit::placement::record_hex),
            });
        }
        return Ok(game.len());
    }
    if !matches!(editor.target, Target::Stage(_)) {
        return Err(format!(
            "this stage has no texture for {} picture(s) of the preset ({}), and only a stage of a mod \
             can have textures added: add them to its table first, or lay the preset in a stage of a mod",
            game.len(),
            names(game)
        ));
    }
    if slot_table(editor).len() + game.len() > MOST_TEXTURES {
        return Err(format!(
            "the stage has room for {MOST_TEXTURES} textures, the preset needs {} more",
            game.len()
        ));
    }
    for picture in game {
        editor.extras.textures.push(ExtraTexture {
            kind: picture.kind().unwrap_or(0),
            record: picture.record.map(Box::new),
            traits: Traits::default(),
        });
    }
    // The scene is made again with the table: the new textures' records are made when it loads.
    editor.reload = true;
    Ok(0)
}
