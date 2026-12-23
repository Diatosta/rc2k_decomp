//! The texture browser's thumbnails, made once and kept: each is 64 x 64 pixels in a cell of a page
//! (a 1024 x 1024 texture of the debug UI's own, 256 thumbnails to a page). The browser asks for
//! the thumbnails it draws (`look`); the ones not made yet are made, a few every frame within a
//! time budget, before the next frame is begun (`feed`), so opening the panel does not wait for
//! any picture and a scroll makes only the rows it reaches. The pages outlive the editor: reopening
//! it finds its thumbnails made.

use super::objects::ThumbSource;
use crate::platform::ffi::imgui::ui::{
    Context, ManagedTextureId, OwnedTextureData, TextureFormat, TextureRegion, TextureSubresource,
};
use rc2k_core::gfx::big_picture::{BigPicture, decode};
use rc2k_core::programs::sheets::{CANVAS, Image, render, sources};
use rc2k_core::race::extended_course::PAGE;
use rc2k_core::stage_edit::drawn_edges::{self, DrawnEdges};
use rc2k_core::stage_edit::face_pictures::tile_corners;
use rc2k_core::stage_edit::texture_sets::TextureId;
use rc2k_core::stage_edit::thumbnail::{self, PAGE_SIDE, Region, SIDE, TILE};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How many thumbnails that could not be made are written to the log.
const MOST_FAILURES_LOGGED: usize = 8;
/// The longest a frame's thumbnail-making takes before it leaves the rest for the next frames.
const BUDGET: Duration = Duration::from_millis(6);
/// The most thumbnails made in one frame.
const MOST_PER_FRAME: usize = 24;
/// The room for one picture file read.
const FILE_ROOM: usize = 8 << 20;
/// How many pictures (sheets of textures) are kept to make the next thumbnails from.
const SHEETS_KEPT: usize = 12;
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

/// A wall tile: the texture, and its record when it is not its kind's own.
type TileKey = (TextureId, Option<[u8; RECORD]>);

/// What is made of a texture's picture, each form with pages of its own.
#[derive(Clone, Copy)]
enum Form {
    /// The part of the picture in its shape, as the picture file has it.
    Thumbnail,
    /// The part as a face shows it, over the whole of a square.
    Tile,
}

impl Form {
    /// The bytes of the form, of the part of `picture` that the info record of a texture of a kind
    /// names; without a record the texture is the whole picture.
    fn draw(self, picture: &BigPicture, record: Option<(&[u8], u32)>) -> Result<Vec<u8>, String> {
        match (self, record) {
            (Form::Thumbnail, Some((record, _))) => {
                let region = thumbnail::region(record, (picture.width, picture.height))
                    .ok_or("its info record names no part of the picture")?;
                Ok(thumbnail::thumbnail(picture, region))
            }
            (Form::Thumbnail, None) => {
                let (width, height) = (picture.width, picture.height);
                let whole = Region {
                    x: 0,
                    y: 0,
                    width,
                    height,
                };
                Ok(thumbnail::thumbnail(picture, whole))
            }
            (Form::Tile, record) => {
                let corners = match record {
                    Some((record, kind)) => tile_corners(record, 0, kind).map_err(|e| e.0)?,
                    None => [[0, 0], [PAGE, 0], [0, PAGE], [PAGE, PAGE]],
                };
                Ok(thumbnail::tile(picture, corners))
            }
        }
    }
}

enum Slot {
    Cell(usize),
    Failed,
}

#[derive(Default)]
struct Store {
    slots: HashMap<TextureId, Slot>,
    /// The thumbnails of the objects (by kind), and the ones asked for since the last feed.
    objects: HashMap<u32, Slot>,
    wanted_objects: Vec<(u32, Arc<ThumbSource>)>,
    /// The cells given out, and the pages (a page for every `PER_PAGE` cells).
    cells: usize,
    pages: Vec<ManagedTextureId>,
    /// The thumbnails asked for since the last feed, once each.
    wanted: Vec<TextureId>,
    /// The wall tiles made (each a texture's picture over a whole face), the cells of theirs given
    /// out and their pages, and the ones asked for since the last feed.
    tiles: HashMap<TileKey, Slot>,
    tile_cells: usize,
    tile_pages: Vec<ManagedTextureId>,
    wanted_tiles: Vec<TileKey>,
    /// The game's info records, read when the first thumbnail of a game texture is made.
    infos: Option<Vec<u8>>,
    sheets: Vec<(String, Option<BigPicture>)>,
    room: Vec<u8>,
    failures: usize,
    /// The edges drawn in the pictures asked for as roads (`road_edges`).
    edges: HashMap<EdgesOf, Result<DrawnEdges, String>>,
    /// The built course the fade textures' thumbnails were made for (its address): a course built
    /// again makes other fades, so theirs are made again.
    fades_for: usize,
}

/// What the drawn edges of a road's picture are found by: the texture, its record's picture corners
/// and the order a road lays it in.
type EdgesOf = (TextureId, [u8; EDGES_RECORD], u8);
/// The bytes of a texture's record its picture's corners are in.
const EDGES_RECORD: usize = 16;

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

/// The thumbnails forgotten, pages and cells: the debug UI's context they were made in is gone
/// (the 3D's renderer was swapped), and a page belongs to its context alone. The pictures read
/// stay; the next frames that draw the browser make the thumbnails again in the new context.
pub fn forget_pages() {
    STORE.with_borrow_mut(|store| {
        store.slots.clear();
        store.objects.clear();
        store.wanted_objects.clear();
        store.cells = 0;
        store.pages.clear();
        store.wanted.clear();
        store.tiles.clear();
        store.tile_cells = 0;
        store.tile_pages.clear();
        store.wanted_tiles.clear();
    });
}

/// Whether the texture is one a built course's fade sheet makes (the game's own info does not have
/// it).
fn is_fade(id: &TextureId) -> bool {
    matches!(id, TextureId::Game(kind) if *kind >= INFO_RECORDS)
}

/// The thumbnail of `id`, asking for it to be made when it has not been.
pub fn look(id: &TextureId) -> Look {
    STORE.with_borrow_mut(|store| {
        if is_fade(id) {
            store.forget_fades_of_other_courses();
        }
        store.look(id)
    })
}

/// What a face laid as it comes shows of the texture `id` (with `record`, when the texture has one
/// of its own): the whole of the cell given, stretched to a square, where a thumbnail keeps the
/// picture's shape and lies as the picture file has it.
pub fn tile(id: &TextureId, record: Option<[u8; RECORD]>) -> Look {
    STORE.with_borrow_mut(|store| {
        if is_fade(id) {
            store.forget_fades_of_other_courses();
        }
        let key = (id.clone(), record);
        match store.tiles.get(&key) {
            Some(Slot::Cell(index)) => {
                let (page, x, y) = thumbnail::cell_of(*index, TILE);
                look_inside(store.tile_pages[page], x, y, TILE)
            }
            Some(Slot::Failed) => Look::Failed,
            None => {
                if !store.wanted_tiles.contains(&key) {
                    store.wanted_tiles.push(key);
                }
                Look::Pending
            }
        }
    })
}

/// The cell `side` pixels wide at (`x`, `y`) of `page`.
fn look_of_cell(page: ManagedTextureId, x: u32, y: u32, side: u32) -> Look {
    let of = |v: u32| v as f32 / PAGE_SIDE as f32;
    Look::Ready {
        page,
        top_left: [of(x), of(y)],
        bottom_right: [of(x + side), of(y + side)],
    }
}

/// The cell to the middles of its outer pixels: tiles are drawn edge to edge, and a picture's edge
/// blended with the next cell's would be a line across the wall.
fn look_inside(page: ManagedTextureId, x: u32, y: u32, side: u32) -> Look {
    let of = |v: f32| v / PAGE_SIDE as f32;
    let (first, last) = (|v: u32| v as f32 + 0.5, |v: u32| (v + side) as f32 - 0.5);
    Look::Ready {
        page,
        top_left: [of(first(x)), of(first(y))],
        bottom_right: [of(last(x)), of(last(y))],
    }
}

/// The thumbnail of the object of kind `kind`, asking for it to be made when it has not been.
pub fn look_object(kind: u32, source: &Arc<ThumbSource>) -> Look {
    STORE.with_borrow_mut(|store| match store.objects.get(&kind) {
        Some(Slot::Cell(index)) => {
            let (page, x, y) = thumbnail::cell(*index);
            look_of_cell(store.pages[page], x, y, SIDE)
        }
        Some(Slot::Failed) => Look::Failed,
        None => {
            if !store.wanted_objects.iter().any(|(k, _)| *k == kind) {
                store.wanted_objects.push((kind, Arc::clone(source)));
            }
            Look::Pending
        }
    })
}

impl Store {
    /// The thumbnails of the fades dropped when the course built is not the one they were made for.
    fn forget_fades_of_other_courses(&mut self) {
        let now = crate::race::program_course::built()
            .map_or(0, |built| std::sync::Arc::as_ptr(&built) as usize);
        if now != self.fades_for {
            self.fades_for = now;
            self.slots.retain(|id, _| !is_fade(id));
            self.tiles.retain(|(id, _), _| !is_fade(id));
        }
    }

    fn look(&mut self, id: &TextureId) -> Look {
        match self.slots.get(id) {
            Some(Slot::Cell(index)) => {
                let (page, x, y) = thumbnail::cell(*index);
                look_of_cell(self.pages[page], x, y, SIDE)
            }
            Some(Slot::Failed) => Look::Failed,
            None => {
                if !self.wanted.contains(id) {
                    self.wanted.push(id.clone());
                }
                Look::Pending
            }
        }
    }
}

/// The edges drawn in the picture of texture `id`, of kind `kind` with the info record `record`, as
/// a road that lays it in the corner order `order` shows it (`drawn_edges::measure`), or why the
/// picture cannot be read.
pub fn road_edges(
    id: &TextureId,
    kind: u32,
    record: &[u8],
    order: u8,
) -> Result<DrawnEdges, String> {
    let corners: [u8; EDGES_RECORD] = record
        .get(..EDGES_RECORD)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or("its record is cut short")?;
    STORE.with_borrow_mut(|store| {
        let key = (id.clone(), corners, order);
        if let Some(found) = store.edges.get(&key) {
            return found.clone();
        }
        let found = store
            .sheet_of(id)
            .and_then(|sheet| drawn_edges::measure(sheet, record, kind, order).map_err(|e| e.0));
        if let Err(why) = &found {
            crate::program_log::log(&format!("editor: the drawn edges of {id} not found: {why}"));
        }
        store.edges.insert(key, found.clone());
        found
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
    let mut made = feed_tiles(context, started);
    while made < MOST_PER_FRAME && started.elapsed() < BUDGET {
        let Some(id) = STORE
            .with_borrow_mut(|store| (!store.wanted.is_empty()).then(|| store.wanted.remove(0)))
        else {
            feed_objects(context, started, made);
            return;
        };
        made += 1;
        let pixels = STORE.with_borrow_mut(|store| store.make(&id, None, Form::Thumbnail));
        let slot = match pixels {
            Ok(pixels) => put(context, Form::Thumbnail, &pixels).map_or(Slot::Failed, Slot::Cell),
            Err(why) => not_made(&id, &why),
        };
        STORE.with_borrow_mut(|store| {
            store.slots.insert(id, slot);
        });
    }
}

/// A picture that could not be made. The first few say why; a stage of pictures all missing would
/// fill the log.
fn not_made(id: &TextureId, why: &str) -> Slot {
    let count = STORE.with_borrow_mut(|store| {
        store.failures += 1;
        store.failures
    });
    if count <= MOST_FAILURES_LOGGED {
        crate::program_log::log(&format!("editor: no thumbnail for {id}: {why}"));
    }
    Slot::Failed
}

/// The wall tiles asked for, as far as the frame's budget goes; how many were made.
fn feed_tiles(context: &mut Context, started: Instant) -> usize {
    let mut made = 0;
    while made < MOST_PER_FRAME && started.elapsed() < BUDGET {
        let Some(key) = STORE.with_borrow_mut(|store| {
            (!store.wanted_tiles.is_empty()).then(|| store.wanted_tiles.remove(0))
        }) else {
            break;
        };
        made += 1;
        let pixels = STORE.with_borrow_mut(|store| store.make(&key.0, key.1, Form::Tile));
        let slot = match pixels {
            Ok(pixels) => put(context, Form::Tile, &pixels).map_or(Slot::Failed, Slot::Cell),
            Err(why) => not_made(&key.0, &why),
        };
        STORE.with_borrow_mut(|store| {
            store.tiles.insert(key, slot);
        });
    }
    made
}

/// The thumbnails of the objects asked for, as far as the frame's budget goes.
fn feed_objects(context: &mut Context, started: Instant, mut made: usize) {
    while made < MOST_PER_FRAME && started.elapsed() < BUDGET {
        let Some((kind, source)) = STORE.with_borrow_mut(|store| {
            (!store.wanted_objects.is_empty()).then(|| store.wanted_objects.remove(0))
        }) else {
            return;
        };
        made += 1;
        let pixels = STORE.with_borrow_mut(|store| store.make_object(&source));
        if pixels.as_chunks::<PIXEL>().0.iter().all(|p| p[3] == 0) {
            crate::program_log::log(&format!(
                "editor: object {kind}: its model draws nothing (no face the picture can show)"
            ));
        }
        let slot = put(context, Form::Thumbnail, &pixels).map_or(Slot::Failed, Slot::Cell);
        STORE.with_borrow_mut(|store| {
            store.objects.insert(kind, slot);
        });
    }
}

/// `pixels` (the bytes of a `form`) written into the next free cell of the form's pages, in a page
/// made when the cells of the pages before are used up; the cell's number.
fn put(context: &mut Context, form: Form, pixels: &[u8]) -> Option<usize> {
    let side = match form {
        Form::Thumbnail => SIDE,
        Form::Tile => TILE,
    };
    let index = STORE.with_borrow(|store| match form {
        Form::Thumbnail => store.cells,
        Form::Tile => store.tile_cells,
    });
    let (number, x, y) = thumbnail::cell_of(index, side);
    let page = match STORE.with_borrow_mut(|store| store.pages_of(form).get(number).copied()) {
        Some(page) => page,
        None => {
            let blank = vec![0u8; (PAGE_SIDE * PAGE_SIDE) as usize * PIXEL];
            let texture =
                OwnedTextureData::from_pixels(TextureFormat::RGBA32, PAGE_SIDE, PAGE_SIDE, &blank)
                    .map_err(|e| crate::program_log::log(&format!("editor: a thumbnail page: {e}")))
                    .ok()?;
            let page = context.register_texture(texture);
            STORE.with_borrow_mut(|store| store.pages_of(form).push(page));
            page
        }
    };
    let region = TextureRegion::new(x, y, side, side).ok()?;
    let update = TextureSubresource::new(region, side as usize * PIXEL, pixels);
    context
        .try_with_texture_mut(page, |mut texture| texture.update_subresource(update))
        .map_err(|e| crate::program_log::log(&format!("editor: a thumbnail not stored: {e}")))
        .ok()?;
    STORE.with_borrow_mut(|store| match form {
        Form::Thumbnail => store.cells += 1,
        Form::Tile => store.tile_cells += 1,
    });
    Some(index)
}

impl Store {
    /// The whole picture texture `id` is a part of.
    fn sheet_of(&mut self, id: &TextureId) -> Result<&BigPicture, String> {
        match id {
            TextureId::Game(kind) => {
                let picture = kind / 16;
                self.sheet(&format!("p{picture}"), || picture_paths(picture))
            }
            TextureId::Mod {
                mod_id,
                stage,
                picture,
            } => {
                let found = mod_stage(mod_id, stage).ok_or("its stage is not in force")?;
                let path = picture_path(&found, *picture);
                self.sheet(&format!("m{mod_id}:{stage}:{picture}"), || vec![path])
            }
            TextureId::Added(id) => {
                let number = crate::mods::assets()
                    .picture_number(id)
                    .ok_or("its mod is not in force")?;
                self.sheet(&format!("p{number}"), || picture_paths(number))
            }
        }
    }

    /// The pages the pictures of `form` are in.
    fn pages_of(&mut self, form: Form) -> &mut Vec<ManagedTextureId> {
        match form {
            Form::Thumbnail => &mut self.pages,
            Form::Tile => &mut self.tile_pages,
        }
    }

    /// The bytes of `id`'s picture in `form` (`own` its record when it is not its kind's), or why it
    /// cannot be made (its picture cannot be read, or has no part for it).
    fn make(
        &mut self,
        id: &TextureId,
        own: Option<[u8; RECORD]>,
        form: Form,
    ) -> Result<Vec<u8>, String> {
        match id {
            TextureId::Game(kind) if *kind >= INFO_RECORDS => self.make_fade(*kind, form),
            TextureId::Game(kind) => {
                let record = match own {
                    Some(record) => record,
                    None => self.record(*kind)?,
                };
                let picture = kind / 16;
                let sheet = self.sheet(&format!("a{picture}"), || {
                    vec![
                        format!("files\\a\\tx{picture:04}.png").into_bytes(),
                        format!("files\\a\\tx{picture:04}.pcx").into_bytes(),
                    ]
                })?;
                form.draw(sheet, Some((&record, *kind)))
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
                form.draw(sheet, None)
            }
            TextureId::Added(id) => {
                let number = crate::mods::assets()
                    .picture_number(id)
                    .ok_or("its mod is not in force")?;
                let sheet = self.sheet(&format!("p{number}"), || picture_paths(number))?;
                form.draw(sheet, None)
            }
        }
    }

    /// The picture of an object's model: the pictures its faces name, drawn as the game draws it.
    fn make_object(&mut self, source: &ThumbSource) -> Vec<u8> {
        let mut pictures: HashMap<u32, BigPicture> = HashMap::new();
        for &(word, number) in &source.pictures {
            match self.sheet(&format!("p{number}"), || picture_paths(number)) {
                Ok(sheet) => {
                    pictures.insert(word, sheet.clone());
                }
                Err(e) => {
                    // The game draws a texture whose picture it cannot read white (the texture
                    // starts as white pixels): so does the thumbnail.
                    crate::program_log::log(&format!(
                        "editor: picture {number} of texture kind {word} is drawn white: {e}"
                    ));
                    pictures.insert(word, BigPicture::white(SHEET));
                }
            }
        }
        rc2k_core::stage_edit::objects::render(&source.model, |word| pictures.get(&word))
    }

    /// The thumbnail of a texture of a built course's fade sheet: the sheet is mixed from the
    /// pictures it names (as the loader does), and the place the course's own info record names is
    /// cut from it.
    fn make_fade(&mut self, kind: u32, form: Form) -> Result<Vec<u8>, String> {
        let built = crate::race::program_course::built()
            .ok_or("the course has no fade pictures (it is not built by a program)")?;
        let parts = &built.result.parts;
        let record = parts
            .info_records
            .iter()
            .find(|r| r.texture == kind)
            .ok_or("the course's info has no record for it")?
            .record;
        let picture = kind / 16;
        let sheet = parts
            .sheets
            .iter()
            .find(|s| s.picture == picture)
            .ok_or("the course has no fade sheet of its picture")?;
        let mut images: HashMap<u32, Image> = HashMap::new();
        for source in sources(sheet) {
            let big = self.sheet(&format!("a{source}"), || {
                vec![
                    format!("files\\a\\tx{source:04}.png").into_bytes(),
                    format!("files\\a\\tx{source:04}.pcx").into_bytes(),
                ]
            })?;
            images.insert(source, canvas_image(big)?);
        }
        let pixels = render(sheet, |p| images.get(&p)).map_err(|e| e.0)?;
        let mixed = BigPicture {
            width: CANVAS as u32,
            height: CANVAS as u32,
            pixels: pixels
                .as_chunks::<PIXEL>()
                .0
                .iter()
                .map(|p| u32::from_le_bytes(*p))
                .collect(),
        };
        form.draw(&mixed, Some((&record, kind)))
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

/// The files a picture of the game may be in, as the game finds them by the picture's number (a
/// replacement PNG first).
pub(super) fn picture_paths(number: u32) -> Vec<Vec<u8>> {
    use rc2k_core::scene::textures::{PictureFolder, picture_folder};
    let folder = match picture_folder(number) {
        PictureFolder::A => "files\\a\\",
        PictureFolder::M => "files\\m\\",
        PictureFolder::B => "files\\b\\",
        PictureFolder::Front => "files\\g\\frnt\\",
        PictureFolder::Extra => "files\\s\\extr\\",
    };
    ["png", "pcx"]
        .iter()
        .map(|ending| format!("{folder}tx{number:04}.{ending}").into_bytes())
        .collect()
}

/// A picture as the sheets' mixing takes it: a square no larger than a sheet's side (a larger
/// replacement picture is sampled down to it), the bytes of each pixel as the picture's number
/// holds them (the mixing treats the colour bytes alike).
fn canvas_image(big: &BigPicture) -> Result<Image, String> {
    let side = big.width as usize;
    if side == 0 || big.height as usize != side {
        return Err("a picture of its fade is not square".to_owned());
    }
    let size = side.min(CANVAS);
    let pixels = (0..size * size)
        .flat_map(|n| {
            let (x, y) = (n % size * side / size, n / size * side / size);
            big.pixels[y * side + x].to_le_bytes()
        })
        .collect();
    Ok(Image {
        width: size,
        height: size,
        pixels,
    })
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
