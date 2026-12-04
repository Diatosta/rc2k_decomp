//! The texture browser's thumbnails, made once and kept: each is 64 x 64 pixels in a cell of a page
//! (a 1024 x 1024 texture of the debug UI's own, 256 thumbnails to a page). The browser asks for
//! the thumbnails it draws (`look`); the ones not made yet are made, a few every frame within a
//! time budget, before the next frame is begun (`feed`), so opening the panel does not wait for
//! any picture and a scroll makes only the rows it reaches. The pages outlive the editor: reopening
//! it finds its thumbnails made.

use crate::platform::ffi::imgui::ui::{
    Context, ManagedTextureId, OwnedTextureData, TextureFormat, TextureRegion, TextureSubresource,
};
use rc2k_core::gfx::big_picture::{BigPicture, decode};
use rc2k_core::stage_edit::texture_sets::TextureId;
use rc2k_core::stage_edit::thumbnail::{self, PAGE_SIDE, Region, SIDE};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The longest a frame's thumbnail-making takes before it leaves the rest for the next frames, and
/// the most thumbnails made in one.
/// How many thumbnails that could not be made are written to the log.
const MOST_FAILURES_LOGGED: usize = 8;
const BUDGET: Duration = Duration::from_millis(6);
const MOST_PER_FRAME: usize = 24;
/// The room for one picture file read.
const FILE_ROOM: usize = 8 << 20;
/// How many pictures (sheets of textures) are kept to make the next thumbnails from.
const SHEETS_KEPT: usize = 6;
/// A game picture's side, for asking an info record whether it names a part.
const SHEET: u32 = 256;
/// The size of an info record, and the texture numbers the first info file covers.
const RECORD: usize = 0x80;
const INFO_RECORDS: u32 = 16000;
/// Bytes a pixel of a page.
const PIXEL: usize = 4;

/// What a thumbnail is, for the frame that draws it.
#[derive(Clone, Copy, Debug)]
pub enum Look {
    /// Made: the page and the corners of its cell (texture coordinates).
    Ready {
        page: ManagedTextureId,
        top_left: [f32; 2],
        bottom_right: [f32; 2],
    },
    /// Asked for, to be made by a coming frame.
    Pending,
    /// The texture's picture could not be read or has no part for it.
    Failed,
}

enum Slot {
    Cell(usize),
    Failed,
}

#[derive(Default)]
struct Store {
    slots: HashMap<TextureId, Slot>,
    /// The cells given out, and the pages (a page for every `PER_PAGE` cells).
    cells: usize,
    pages: Vec<ManagedTextureId>,
    /// The thumbnails asked for since the last feed, once each.
    wanted: Vec<TextureId>,
    /// The game's info records, read when the first thumbnail of a game texture is made.
    infos: Option<Vec<u8>>,
    sheets: Vec<(String, Option<BigPicture>)>,
    room: Vec<u8>,
    failures: usize,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

/// The thumbnails forgotten, pages and cells: the debug UI's context they were made in is gone
/// (the 3D's renderer was swapped), and a page belongs to its context alone. The pictures read
/// stay; the next frames that draw the browser make the thumbnails again in the new context.
pub fn forget_pages() {
    STORE.with_borrow_mut(|store| {
        store.slots.clear();
        store.cells = 0;
        store.pages.clear();
        store.wanted.clear();
    });
}

/// The thumbnail of `id`, asking for it to be made when it has not been.
pub fn look(id: &TextureId) -> Look {
    STORE.with_borrow_mut(|store| match store.slots.get(id) {
        Some(Slot::Cell(index)) => {
            let (page, x, y) = thumbnail::cell(*index);
            let side = PAGE_SIDE as f32;
            Look::Ready {
                page: store.pages[page],
                top_left: [x as f32 / side, y as f32 / side],
                bottom_right: [(x + SIDE) as f32 / side, (y + SIDE) as f32 / side],
            }
        }
        Some(Slot::Failed) => Look::Failed,
        None => {
            if !store.wanted.contains(id) {
                store.wanted.push(id.clone());
            }
            Look::Pending
        }
    })
}

/// Whether the game's info names a part of a picture for texture `kind` (a place on a sheet that
/// no texture uses has an empty record).
pub fn names_a_part(kind: u32) -> bool {
    STORE.with_borrow_mut(|store| {
        store
            .record(kind)
            .is_ok_and(|record| thumbnail::region(&record, (SHEET, SHEET)).is_some())
    })
}

/// Thumbnails made for the textures asked for, as many as the frame's budget allows, into the
/// pages of `context` (called between frames).
pub fn feed(context: &mut Context) {
    let started = Instant::now();
    let mut made = 0;
    while made < MOST_PER_FRAME && started.elapsed() < BUDGET {
        let Some(id) = STORE
            .with_borrow_mut(|store| (!store.wanted.is_empty()).then(|| store.wanted.remove(0)))
        else {
            return;
        };
        made += 1;
        let pixels = STORE.with_borrow_mut(|store| store.make(&id));
        let slot = match pixels {
            Ok(pixels) => match put(context, &pixels) {
                Some(cell) => Slot::Cell(cell),
                None => Slot::Failed,
            },
            Err(why) => {
                // The first few say why; a stage of pictures all missing would fill the log.
                let count = STORE.with_borrow_mut(|store| {
                    store.failures += 1;
                    store.failures
                });
                if count <= MOST_FAILURES_LOGGED {
                    crate::program_log::log(&format!("editor: no thumbnail for {id}: {why}"));
                }
                Slot::Failed
            }
        };
        STORE.with_borrow_mut(|store| {
            store.slots.insert(id, slot);
        });
    }
}

/// `pixels` (a thumbnail's bytes) written into the next free cell, in a page made when the cells
/// of the pages before are used up; the cell's number.
fn put(context: &mut Context, pixels: &[u8]) -> Option<usize> {
    let (index, page) = STORE.with_borrow(|store| {
        let index = store.cells;
        (index, store.pages.get(index / thumbnail::PER_PAGE).copied())
    });
    let page = match page {
        Some(page) => page,
        None => {
            let blank = vec![0u8; (PAGE_SIDE * PAGE_SIDE) as usize * PIXEL];
            let texture =
                OwnedTextureData::from_pixels(TextureFormat::RGBA32, PAGE_SIDE, PAGE_SIDE, &blank)
                    .map_err(|e| crate::program_log::log(&format!("editor: a thumbnail page: {e}")))
                    .ok()?;
            let page = context.register_texture(texture);
            STORE.with_borrow_mut(|store| store.pages.push(page));
            page
        }
    };
    let (_, x, y) = thumbnail::cell(index);
    let region = TextureRegion::new(x, y, SIDE, SIDE).ok()?;
    let update = TextureSubresource::new(region, SIDE as usize * PIXEL, pixels);
    context
        .try_with_texture_mut(page, |mut texture| texture.update_subresource(update))
        .map_err(|e| crate::program_log::log(&format!("editor: a thumbnail not stored: {e}")))
        .ok()?;
    STORE.with_borrow_mut(|store| store.cells += 1);
    Some(index)
}

impl Store {
    /// The bytes of `id`'s thumbnail, or why it cannot be made (its picture cannot be read, or
    /// has no part for it).
    fn make(&mut self, id: &TextureId) -> Result<Vec<u8>, String> {
        match id {
            TextureId::Game(kind) => {
                let record = self.record(*kind)?;
                let picture = kind / 16;
                let sheet = self.sheet(&format!("a{picture}"), || {
                    vec![
                        format!("files\\a\\tx{picture:04}.png").into_bytes(),
                        format!("files\\a\\tx{picture:04}.pcx").into_bytes(),
                    ]
                })?;
                let region = thumbnail::region(&record, (sheet.width, sheet.height))
                    .ok_or("its info record names no part of the picture")?;
                Ok(thumbnail::thumbnail(sheet, region))
            }
            TextureId::Mod {
                mod_id,
                stage,
                picture,
            } => {
                let found = mod_stage(mod_id, stage).ok_or("its stage is not in force")?;
                let path = picture_path(&found, *picture);
                let sheet = self.sheet(&format!("m{mod_id}:{stage}:{picture}"), || vec![path])?;
                // A stage's own picture is the whole of one texture.
                let region = Region {
                    x: 0,
                    y: 0,
                    width: sheet.width,
                    height: sheet.height,
                };
                Ok(thumbnail::thumbnail(sheet, region))
            }
        }
    }

    /// The game's info record of texture `kind`.
    fn record(&mut self, kind: u32) -> Result<[u8; RECORD], String> {
        if kind >= INFO_RECORDS {
            return Err("it is not a texture of the first info file".to_owned());
        }
        if self.infos.is_none() {
            let mut bytes = vec![0u8; INFO_RECORDS as usize * RECORD];
            let read = crate::files::read_whole_file::read_whole_file_len(
                b"files\\a\\textinfo",
                &mut bytes,
            )
            .map_err(|e| format!("the texture info cannot be read: {}", e.0))?;
            bytes.truncate(read);
            self.infos = Some(bytes);
        }
        let at = kind as usize * RECORD;
        self.infos
            .as_deref()
            .and_then(|infos| infos.get(at..at + RECORD))
            .and_then(|record| record.try_into().ok())
            .ok_or_else(|| "the texture info has no record for it".to_owned())
    }

    /// The picture read from the first of `paths` that gives one, kept for the next thumbnails
    /// made from the same sheet.
    fn sheet(
        &mut self,
        key: &str,
        paths: impl FnOnce() -> Vec<Vec<u8>>,
    ) -> Result<&BigPicture, String> {
        let at = match self.sheets.iter().position(|(k, _)| k == key) {
            Some(at) => at,
            None => {
                let picture = self.read_picture(&paths());
                if self.sheets.len() >= SHEETS_KEPT {
                    self.sheets.remove(0);
                }
                self.sheets.push((key.to_owned(), picture));
                self.sheets.len() - 1
            }
        };
        self.sheets[at].1.as_ref().ok_or_else(|| {
            "its picture cannot be read (no file, or one that is not a PNG or a PCX)".to_owned()
        })
    }

    fn read_picture(&mut self, paths: &[Vec<u8>]) -> Option<BigPicture> {
        self.room.resize(FILE_ROOM, 0);
        for path in paths {
            if !crate::files::file_exists::file_exists(path).unwrap_or(false) {
                continue;
            }
            let Ok(read) = crate::files::read_whole_file::read_whole_file_len(path, &mut self.room)
            else {
                continue;
            };
            if let Ok(picture) = decode(&self.room[..read]) {
                return Some(picture);
            }
        }
        None
    }
}

/// The stage of a mod in force that `mod_id` and `stage` name.
pub fn mod_stage(mod_id: &str, stage: &str) -> Option<crate::mods::ModStage> {
    crate::mods::stages()
        .into_iter()
        .find(|s| s.content_id.mod_id.as_str() == mod_id && s.def.id == stage)
}

/// The game's path of a picture of a stage of a mod (`mods\<mod>\stages\<stage>\txNNNN.pcx`).
pub fn picture_path(stage: &crate::mods::ModStage, picture: u32) -> Vec<u8> {
    let home = rc2k_core::mods::overlay::mod_path(
        &stage.under,
        stage.content_id.mod_id.as_str(),
        stage.archive,
    );
    format!(
        "{home}stages\\{}\\{}",
        stage.def.id,
        rc2k_core::mods::stage::picture_file(picture)
    )
    .into_bytes()
}
