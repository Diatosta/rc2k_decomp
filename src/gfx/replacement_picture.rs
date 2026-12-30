//! A texture's big picture: the file the game loads for it is a picture of any size, or a PNG
//! (`TX0900.png`, with its own alpha) stands beside or instead of the PCX (`TX0900.pcx`); the PNG
//! wins when both are there. With mods, the file of the upper layer wins: a mod's PCX is above the
//! game's PNG, a mod's PNG above the game's PCX, an earlier mod's file above a later one's, and a
//! PNG above the PCX of its own layer (`big_picture::png_wins`). A mod's files may be in its
//! archive; they are read from there.
//!
//! A file bigger than the texture is the big picture: the GPU renderer draws it as it is
//! (`render::hires`) and the game keeps a copy shrunk to the texture's own size. A PCX of the
//! texture's size or less, or any PCX in the game's own folders, is the game's usual load, byte
//! for byte as before (some of the game's pictures are bigger than their texture); only a mod's
//! bigger PCX is a replacement. A PNG of any size is
//! read here (the game's own PNG reader takes no alpha), its copy at the texture's size. A
//! replacement's transparency is its own alpha, or, with none, the keying of the game's own
//! pictures (magenta) or the texture's second picture. A file
//! that cannot be read is shown as missing, with a notice for the player, as the game's own
//! pictures are.

use crate::errors::{BadInput, Refused};
use crate::gfx::load_picture_to_texture::TexturePicture;
use crate::gfx::texture_upload::Record;
use crate::render::hires::Replacement;
use rc2k_core::gfx::big_picture::{
    AlphaMask, Layer, decode, finish_game_copy, has_alpha, is_bigger, png_name, png_wins, size_of,
};
use rc2k_core::gfx::picture_cache::{Identity, Key};
use rc2k_core::gfx::pixels::KEPT;
use std::sync::Arc;

/// What a texture's load takes from a file the game's own reader does not take.
pub struct Replaced {
    /// The game's copy, at the texture's size.
    pub game: TexturePicture,
    /// The big picture the GPU draws, when the file is bigger than the texture and the renderer
    /// draws big pictures.
    pub big: Option<Arc<Replacement>>,
}

/// The picture for `texture` from the PNG beside `original`, or from `original` when it is a
/// PCX bigger than the texture; `None` when the game's usual load is to be made.
///
/// `second` is the texture's second picture's name. A replacement with alpha of its own uses it;
/// one without is keyed by colour as the game's PCX are (magenta transparent), or, for a texture
/// whose transparency is a second picture, takes that picture's alpha stretched to its size.
/// The game's copy is read from the cache of copies (`gfx::hires_cache`) when it is there.
pub fn replacement_for(
    original: &[u8],
    second: &[u8],
    texture: u32,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<Option<Replaced>, Refused> {
    crate::gfx::hires_cache::start_warming();
    let record = Record::of(texture, gfx)?;
    let needs = TextureNeeds::of(&record);
    let planned = match plan(original, second, needs)? {
        None => return Ok(None),
        Some(Ok(planned)) => planned,
        Some(Err((path, why))) => return damaged(&path, &why),
    };
    let replacement = planned.replacement;
    let bigger = is_bigger(replacement.width, replacement.height, needs.size);
    if bigger {
        crate::program_log::log(&format!(
            "gfx: texture {texture:#x} has a big picture {} x {}",
            replacement.width, replacement.height
        ));
    }
    let game = put_game_copy(planned.copy.pixels, planned.picture_size, texture, gfx)?;
    Ok(Some(Replaced {
        game,
        big: (bigger && crate::render::hires::wanted())
            .then(|| Arc::new(replacement.graded(gfx.grading.in_use()))),
    }))
}

/// The picture `file` (a PNG or PCX as it is on the disk) for `texture`, whatever the game's own file
/// for it is; `label` names it in a notice.
pub fn replacement_from(
    file: Arc<[u8]>,
    label: &str,
    texture: u32,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<Replaced, Refused> {
    let needs = TextureNeeds::of(&Record::of(texture, gfx)?);
    let refused = |why: rc2k_core::Invalid| BadInput(why.0);
    let copy = crate::gfx::hires_cache::make_copy(&file, needs.size, None).map_err(refused)?;
    let bigger = is_bigger(copy.size.0, copy.size.1, needs.size);
    let replacement = Replacement::in_memory(file, copy.size, needs.size, needs.size, None)
        .map_err(refused)?
        .named(Some(label.to_owned()));
    Ok(Replaced {
        game: put_game_copy(copy.pixels, needs.size, texture, gfx)?,
        big: (bigger && crate::render::hires::wanted())
            .then(|| Arc::new(replacement.graded(gfx.grading.in_use()))),
    })
}

/// What a replacement is made for: the texture's size, and whether its transparency is a second
/// picture's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureNeeds {
    pub size: (u32, u32),
    pub keeps_alpha: bool,
}

impl TextureNeeds {
    pub fn of(record: &Record) -> Self {
        TextureNeeds {
            size: (record.get().width, record.get().height),
            keeps_alpha: record.keeps_alpha(),
        }
    }
}

/// A replacement found and its game's copy made, not yet put into the texture.
struct Planned {
    copy: rc2k_core::gfx::picture_cache::Copy,
    picture_size: (u32, u32),
    replacement: Replacement,
}

/// The replacement picture of the files `original` and `second` made ready ahead of the game's
/// load (on any thread): its copy at the texture's size is made and kept in the cache of copies, so
/// `replacement_for` finds it there. Nothing is said of a file that cannot be used: the game's own load
/// says it.
pub fn make_ready(original: &[u8], second: &[u8], needs: TextureNeeds) {
    let _ = plan(original, second, needs);
}

/// The replacement for a texture of `needs` and its copy, with nothing of the game's drawing touched;
/// `None` when the game's usual load is to be made; the file's path and the reason when the file
/// cannot be used.
#[allow(
    clippy::type_complexity,
    reason = "three outcomes of one look at a file, read by the two callers beside it"
)]
fn plan(
    original: &[u8],
    second: &[u8],
    needs: TextureNeeds,
) -> Result<Option<Result<Planned, (Vec<u8>, String)>>, Refused> {
    let texture_size = needs.size;
    // The game's own picture: the original file's size when it is smaller than the texture (it
    // sits in the texture's corner, as the HUD's dials do), else the texture's.
    let original_size = original_picture_size(original)?;
    let picture_size = match original_size {
        Some((width, height)) if width <= texture_size.0 && height <= texture_size.1 => {
            (width, height)
        }
        _ => texture_size,
    };
    let path = match winning_png(original)? {
        Some(png) => png,
        None => match original_size {
            // A bigger PCX is a replacement only in a mod: some of the game's own pictures are
            // bigger than their texture and are loaded as the game always has.
            Some((width, height))
                if is_bigger(width, height, texture_size)
                    && matches!(layer_of(original)?, Layer::Mod(_)) =>
            {
                original.to_vec()
            }
            _ => return Ok(None),
        },
    };
    let Some(located) = locate(&path)? else {
        return Ok(Some(Err((path, "the file cannot be read".to_owned()))));
    };
    // The alpha a second picture gives, for a file with none of its own.
    let (mask, mask_file) = if needs.keeps_alpha && !has_own_alpha(&located) {
        second_picture_mask(second)?
    } else {
        (None, None)
    };
    let key = Key {
        file: located.identity.clone(),
        mask: mask_file,
        target: picture_size,
    };
    let copy = crate::gfx::hires_cache::copy_for(&key, || {
        let bytes = located
            .bytes()
            .map_err(|_| rc2k_core::Invalid("a picture file that cannot be read"))?;
        crate::gfx::hires_cache::make_copy(&bytes, picture_size, mask.as_deref())
    });
    let copy = match copy {
        Ok(copy) => copy,
        Err(why) => return Ok(Some(Err((path, why.0.to_owned())))),
    };
    let replacement = match located.place {
        Place::Disk(host) => {
            Replacement::on_disk(host, copy.size, picture_size, texture_size, mask)
        }
        Place::Archived(bytes) => {
            Replacement::in_memory(bytes, copy.size, picture_size, texture_size, mask)
        }
    };
    Ok(Some(match replacement {
        Ok(replacement) => Ok(Planned {
            copy,
            picture_size,
            replacement: replacement.named(mod_label(&path)),
        }),
        Err(why) => Err((path, why.0.to_owned())),
    }))
}

/// The picture the game shows for the file `original`, whole and in the size of its file: the PNG
/// beside it where that wins, else the file itself; its alpha its own, or that of the second
/// picture `second`, if it has one. None for a file that cannot be used, which the player is told of.
pub fn whole_picture(
    original: &[u8],
    second: Option<&[u8]>,
) -> Result<Option<rc2k_core::gfx::big_picture::BigPicture>, Refused> {
    let path = winning_png(original)?.unwrap_or_else(|| original.to_vec());
    let told = |why: &str| damaged(&path, why).map(|_| None);
    let Some(located) = locate(&path)? else {
        return told("the file cannot be read");
    };
    let mask = match second {
        Some(second) if !has_own_alpha(&located) => second_picture_mask(second)?.0,
        _ => None,
    };
    let Ok(bytes) = located.bytes() else {
        return told("the file cannot be read");
    };
    match rc2k_core::gfx::big_picture::decode_masked(&bytes, mask.as_deref()) {
        Ok(picture) => Ok(Some(picture)),
        Err(why) => told(why.0),
    }
}

/// The PNG beside the picture file `original`, when it is the one the game shows.
fn winning_png(original: &[u8]) -> Result<Option<Vec<u8>>, Refused> {
    Ok(match png_name(original) {
        Some(name) if png_wins(layer_of(&name)?, layer_of(original)?) => Some(name),
        _ => None,
    })
}

/// Where a picture file is: a file on the disk, or the bytes of one read out of a mod's archive.
enum Place {
    Disk(std::path::PathBuf),
    Archived(Arc<[u8]>),
}

/// A picture file the game would open for a path, and what makes it that file (for the cache).
struct Located {
    place: Place,
    identity: Identity,
}

impl Located {
    /// The file's bytes.
    fn bytes(&self) -> std::io::Result<Vec<u8>> {
        match &self.place {
            Place::Disk(host) => crate::gfx::hires_cache::read_picture(host)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.0)),
            Place::Archived(bytes) => Ok(bytes.to_vec()),
        }
    }

    /// The file's first bytes.
    fn head(&self) -> Option<Vec<u8>> {
        match &self.place {
            Place::Disk(host) => crate::gfx::hires_cache::head_of(host),
            Place::Archived(bytes) => {
                Some(bytes[..bytes.len().min(crate::gfx::hires_cache::HEAD_BYTES)].to_vec())
            }
        }
    }
}

/// The file the game opens for `path` (as a mod holds it, or the game's own): on the disk, or
/// out of the archive of the mod that holds it. `None` when it cannot be read.
fn locate(path: &[u8]) -> Result<Option<Located>, Refused> {
    let resolved = crate::files::resolve_path::resolve(path)?;
    if !crate::mods::read_archived_is(&resolved) {
        let host = crate::files::host_path(&resolved);
        return Ok(
            crate::gfx::hires_cache::identity(&host).map(|identity| Located {
                place: Place::Disk(host),
                identity,
            }),
        );
    }
    let Some(Ok(bytes)) = crate::files::read_ahead::archived(&resolved) else {
        return Ok(None);
    };
    // The archive's own time of last change stands for its files'.
    let Some(mut identity) = archive_of(&resolved)
        .and_then(|archive| crate::gfx::hires_cache::identity(&crate::files::host_path(archive)))
    else {
        return Ok(None);
    };
    identity.path = crate::files::shown_path(&resolved);
    identity.bytes = bytes.len() as u64;
    Ok(Some(Located {
        place: Place::Archived(bytes.into()),
        identity,
    }))
}

/// The path of the archive that holds the file at `resolved`.
fn archive_of(resolved: &[u8]) -> Option<&[u8]> {
    let base = crate::files::resolve_path::resolve_unmodded(b"").ok()?;
    let (_, entry) =
        rc2k_core::mods::overlay::archive_entry(resolved.strip_prefix(base.as_slice())?)?;
    resolved.get(..resolved.len().checked_sub(entry.len() + 1)?)
}

/// Which layer holds the picture file `path`.
fn layer_of(path: &[u8]) -> Result<Layer, Refused> {
    if !crate::files::file_exists::file_exists(path)? {
        return Ok(Layer::Missing);
    }
    Ok(crate::files::mod_overlay::get()
        .and_then(|overlay| overlay.rank(unprefixed(path)))
        .map_or(Layer::Game, Layer::Mod))
}

/// `path` without the prefix that marks a picture of the second kind.
fn unprefixed(path: &[u8]) -> &[u8] {
    path.strip_prefix(b";3")
        .or_else(|| path.strip_prefix(b";4"))
        .unwrap_or(path)
}

/// The mod that holds the picture file `path` and the file's name, as a notice names them; none
/// for a picture of the game's own folders.
fn mod_label(path: &[u8]) -> Option<String> {
    let overlay = crate::files::mod_overlay::get()?;
    let holder = overlay.holder(unprefixed(path))?;
    Some(rc2k_core::gfx::picture_loss::label(
        holder.as_str(),
        &rc2k_core::files::paths::shown_file_name(path),
    ))
}

/// Whether the picture file has an alpha of its own.
fn has_own_alpha(file: &Located) -> bool {
    file.head().is_some_and(|head| has_alpha(&head))
}

/// The alpha of the second picture named `second`, and its file's identity (for the cache's
/// key); none when the picture is not there or cannot be read.
fn second_picture_mask(
    second: &[u8],
) -> Result<(Option<Arc<AlphaMask>>, Option<Identity>), Refused> {
    if !crate::files::file_exists::file_exists(second)? {
        return Ok((None, None));
    }
    let Some(file) = locate(second)? else {
        return Ok((None, None));
    };
    let Ok(bytes) = file.bytes() else {
        return Ok((None, None));
    };
    Ok(match decode(&bytes) {
        Ok(picture) => (
            Some(Arc::new(AlphaMask::from_second_picture(&picture))),
            Some(file.identity),
        ),
        Err(_) => (None, None),
    })
}

/// The size of the original picture file `original`, when it is there and its head is readable.
fn original_picture_size(original: &[u8]) -> Result<Option<(u32, u32)>, Refused> {
    if !crate::files::file_exists::file_exists(original)? {
        return Ok(None);
    }
    // A PCX is looked at in its head only: most are the texture's size.
    let mut head = [0u8; 0x100];
    let read = crate::files::read_file::read_file_into(original, &mut head, 0)?;
    let got = read.bytes_read.unwrap_or(0).min(0x100) as usize;
    Ok(size_of(&head[..got]).ok())
}

fn damaged(path: &[u8], why: &str) -> Result<Option<Replaced>, Refused> {
    let name = rc2k_core::files::paths::shown_file_name(path);
    crate::program_log::log(&format!("gfx: the picture {name} cannot be used: {why}"));
    match mod_label(path) {
        // A mod's picture: the notice names the mod, so that the player can switch it off.
        Some(label) => crate::notices::notice_picture_lost(&label, why),
        None => crate::notices::notice_once(
            &name,
            &crate::notices::text_with(rc2k_core::strings::own::id::BAD_PICTURE, &name),
        ),
    }
    Ok(None)
}

/// The replacement made into the game's picture of `texture`, in the picture buffer.
fn put_game_copy(
    shrunk: Vec<u32>,
    (width, height): (u32, u32),
    texture: u32,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<TexturePicture, Refused> {
    let record = Record::of(texture, gfx)?;
    let copy = finish_game_copy(shrunk, record.keeps_alpha());
    let pictures = &gfx.pictures;
    if !crate::gfx::picture::has_picture(pictures) {
        return Err(BadInput("no picture buffer").into());
    }
    crate::gfx::picture::set_size(
        pictures,
        rc2k_core::gfx::picture_size::rows_following(width, height),
    );
    let bytes =
        |pixels: &[u32]| -> Vec<u8> { pixels.iter().flat_map(|p| p.to_le_bytes()).collect() };
    let colours = bytes(&copy.colours);
    let second = copy.second.as_deref().map(bytes);
    crate::gfx::picture::with_picture(pictures, |buffer| {
        let placed = crate::gfx::picture::put(buffer, 0, &colours)
            && second
                .as_deref()
                .is_none_or(|second| crate::gfx::picture::put(buffer, KEPT, second));
        placed.then_some(())
    })?
    .ok_or(BadInput("a texture bigger than the picture buffer's room"))?;
    Ok(TexturePicture {
        texture,
        pixels: pictures.picture.buffer.get(),
        width,
        height,
        ready: false,
    })
}
