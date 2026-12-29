//! What the game needs of a mod's pictures, sounds and models, so a file it could not use is
//! found when the mod is looked at, with the file named, and not as a missing picture, a
//! silence or the program ending later with no word of which file it was.
//!
//! Only the kinds of file the game decodes by a fixed format are looked at; the head or the
//! whole file is given by `wanted`, and `check` says what is wrong with it.

use crate::gfx::{pcx, png};
use crate::scene::object_shape::{MOST_FACE_CORNERS, Parsed, ShapeRequest, parse_shape};

/// How much of a file `check` needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// The first this many bytes (or all of a shorter file).
    Head(usize),
    Whole,
}

/// How far into a sound file the `fmt ` chunk is looked for.
const SOUND_HEAD: usize = 0x1000;
/// The most an object file may hold: the game's room for one.
const MODEL_ROOM: usize = 0x40000;
/// The game's picture buffer in bytes: a PNG whose pixels need more is refused.
const PICTURE_ROOM: usize = 0x75300 * 4;
/// The game's room for the pixels of a PNG screen: the biggest it takes.
const MOST_SCREEN: (u32, u32) = (800, 600);

/// The file's ending in lower case (a path is given here as the mod's own spelling or as a key).
fn extension(path: &str) -> String {
    path.rsplit_once('.')
        .map_or("", |(_, e)| e)
        .to_ascii_lowercase()
}

/// What `check` wants of the file with this path or key (`overlay::key`); none for a kind it
/// does not look at.
pub fn wanted(key: &str) -> Option<Wanted> {
    match extension(key).as_str() {
        "pcx" => Some(Wanted::Head(pcx::HEADER_LEN)),
        // A texture's picture is big (a PNG of 2048 x 2048 takes 65 ms to inflate): its header
        // is looked at, and the data when the picture is loaded.
        "png" if !is_screen(key) => Some(Wanted::Head(crate::gfx::big_picture::PNG_HEADER_BYTES)),
        "png" | "ro3" => Some(Wanted::Whole),
        "wav" => Some(Wanted::Head(SOUND_HEAD)),
        _ => None,
    }
}

/// Why the game could not use this file, or nothing if it can (or it is a kind not looked at).
/// `bytes` are what `wanted` asked for.
pub fn check(key: &str, bytes: &[u8]) -> Result<(), String> {
    match extension(key).as_str() {
        "pcx" => picture_pcx(bytes),
        "png" if !is_screen(key) => texture_png(bytes),
        "png" => picture_png(bytes),
        "wav" => sound(bytes),
        "ro3" => model(bytes),
        _ => Ok(()),
    }
    .map_err(|why| format!("the file {key} cannot be used: {why}"))
}

/// Whether the PNG is one of the game's screens, which its own reader takes whole.
fn is_screen(key: &str) -> bool {
    !(is_texture(key) || is_added_picture(key) || is_menu_picture(key) || is_program_picture(key))
}

/// Whether the file is a texture's picture (`tx0900.png`): those are read by the replacement
/// pictures' reader, any size and with alpha, and not by the game's own walk, which is for screens.
fn is_texture(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.get(..2)
        .is_some_and(|start| start.eq_ignore_ascii_case("tx"))
        && name[2..].split_once('.').is_some_and(|(digits, _)| {
            !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Whether the file is a picture `assets.toml` lists: its big PNG is a texture's too, whatever its name.
fn is_added_picture(key: &str) -> bool {
    key.starts_with(super::added::PICTURES_FOLDER)
}

/// Whether the file is a stage's own menu picture (`stages/<id>/menu.png`): a PNG with alpha that the
/// stage page reads itself, checked when it is shown.
fn is_menu_picture(key: &str) -> bool {
    super::stage::split_key(key).is_some_and(|(_, file)| file == super::stage::MENU_PICTURE)
}

/// Whether the file is a picture of a mod's own `programs/` folder: a program's page draws it
/// itself (with alpha, any size within the page's limit), so it is not one of the game's screens.
fn is_program_picture(key: &str) -> bool {
    key.starts_with(crate::programs::reads::OWN_FOLDER)
}

/// A texture's PNG: the header of what the replacement pictures' reader takes, of any size.
fn texture_png(head: &[u8]) -> Result<(), String> {
    crate::gfx::big_picture::check_png_header(head).map_err(|e| e.0.to_owned())
}

fn picture_pcx(head: &[u8]) -> Result<(), String> {
    let Some(head) = head.get(..pcx::HEADER_LEN) else {
        return Err("a PCX picture needs a head of 128 bytes".into());
    };
    let word = |at: usize| u16::from_le_bytes([head[at], head[at + 1]]);
    if head[0] != 0x0A {
        return Err("it is not a PCX picture (the first byte is not 10)".into());
    }
    if head[3] != 8 {
        return Err(format!(
            "a PCX picture has {} bits a pixel and the game reads 8 (a palette) or 8 in each of 3 planes",
            head[3]
        ));
    }
    if !matches!(head[0x41], 1 | 3) {
        return Err(format!(
            "a PCX picture has {} planes and the game reads 1 (a palette) or 3 (full colour)",
            head[0x41]
        ));
    }
    if word(8) < word(4) || word(10) < word(6) {
        return Err("a PCX picture whose right or bottom edge is before its left or top".into());
    }
    Ok(())
}

fn picture_png(file: &[u8]) -> Result<(), String> {
    let found = png::chunks(file)
        .map_err(|e| e.0.to_owned())?
        .ok_or("it is not a PNG picture (no PNG signature)")?;
    let header = found.header.ok_or("a PNG picture with no header")?;
    if found.data.is_empty() {
        return Err("a PNG picture with no data".into());
    }
    if header.width > MOST_SCREEN.0 || header.height > MOST_SCREEN.1 {
        return Err(format!(
            "a PNG picture of {} x {} pixels, and the game takes at most {} x {}",
            header.width, header.height, MOST_SCREEN.0, MOST_SCREEN.1
        ));
    }
    if file.get(0x1C).is_some_and(|&interlace| interlace != 0) {
        return Err("an interlaced PNG picture".into());
    }
    if matches!(header.colour_type, 4 | 6) {
        return Err("a PNG picture with an alpha channel; save it as plain 24 bit colour".into());
    }
    png::area_for(&header, PICTURE_ROOM).map_err(|e| e.0.to_owned())?;
    Ok(())
}

/// A WAVE file is what the game plays; any other bytes it would play as raw samples, which is
/// never what a mod means.
fn sound(head: &[u8]) -> Result<(), String> {
    let dword = |at: usize| {
        head.get(at..at.checked_add(4)?)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    };
    let word = |at: usize| {
        head.get(at..at.checked_add(2)?)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    if head.len() < 12 || head.get(..4) != Some(b"RIFF") || head.get(8..12) != Some(b"WAVE") {
        return Err("it is not a WAVE sound (the game would play it as raw samples)".into());
    }
    let mut at: usize = 12;
    loop {
        // `at` is a file's chunk length added up: it may be anywhere in the address space.
        let (Some(id), Some(length), Some(body)) = (
            at.checked_add(4).and_then(|end| head.get(at..end)),
            at.checked_add(4).and_then(dword),
            at.checked_add(8),
        ) else {
            return Err("no `fmt ` chunk in the first 4 KB".into());
        };
        match id {
            b"fmt " => {
                let (Some(tag), Some(channels), Some(bits)) =
                    (word(body), word(body + 2), word(body + 14))
                else {
                    return Err("a `fmt ` chunk cut short".into());
                };
                if tag != 1 {
                    return Err(format!(
                        "a sound with format tag {tag}: the game plays PCM (tag 1) only"
                    ));
                }
                if !matches!(channels, 1 | 2) || !matches!(bits, 8 | 16) {
                    return Err(format!(
                        "a sound of {channels} channels and {bits} bits: the game plays 1 or 2 \
                         channels of 8 or 16 bits"
                    ));
                }
                return Ok(());
            }
            b"data" => return Err("a `data` chunk before the `fmt ` chunk".into()),
            _ => at = body.saturating_add(length as usize),
        }
    }
}

fn model(file: &[u8]) -> Result<(), String> {
    if file.len() > MODEL_ROOM {
        return Err(format!(
            "an object file of {} bytes, and the game's room for one is {MODEL_ROOM}",
            file.len()
        ));
    }
    // Walked on the file alone, so a file shorter than its counts say is found (in the game's
    // room the rest would be whatever the last file left there).
    let parsed = parse_shape(
        file,
        ShapeRequest {
            group_mask: u32::MAX,
            all_points: true,
            turned: false,
            ground_drop: 0,
        },
    )
    .map_err(|e| e.0.to_owned())?;
    // A face of more corners is read, and ends the game when it is first drawn.
    if let Parsed::Shape(shape) = &parsed
        && let Some((n, face)) = shape
            .faces
            .iter()
            .enumerate()
            .find(|(_, face)| face.corners.len() > MOST_FACE_CORNERS)
    {
        return Err(format!(
            "face {} of the object has {} corners, and the game draws at most              {MOST_FACE_CORNERS} a face",
            n + 1,
            face.corners.len()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcx_head(bits: u8, planes: u8) -> Vec<u8> {
        let mut head = vec![0u8; 0x80];
        head[0] = 0x0A;
        head[3] = bits;
        head[8] = 255;
        head[0xA] = 255;
        head[0x41] = planes;
        head
    }

    /// A PNG of `width` x 2 pixels, RGBA, all one pixel.
    fn rgba_png(width: u32) -> Vec<u8> {
        let chunk = |kind: &[u8; 4], body: &[u8]| {
            let mut c = (body.len() as u32).to_be_bytes().to_vec();
            c.extend_from_slice(kind);
            c.extend_from_slice(body);
            c.extend_from_slice(&[0; 4]);
            c
        };
        let mut head = width.to_be_bytes().to_vec();
        head.extend_from_slice(&2u32.to_be_bytes());
        head.extend_from_slice(&[8, 6, 0, 0, 0]);
        let row = std::iter::once(0u8)
            .chain(std::iter::repeat_n(7u8, width as usize * 4))
            .collect::<Vec<_>>();
        let rows = [row.clone(), row].concat();
        let mut file = png::SIGNATURE.to_vec();
        file.extend(chunk(b"IHDR", &head));
        file.extend(chunk(
            b"IDAT",
            &miniz_oxide::deflate::compress_to_vec_zlib(&rows, 6),
        ));
        file.extend(chunk(b"IEND", &[]));
        file
    }

    #[test]
    fn a_textures_png_is_read_as_any_size_with_alpha_and_a_screens_is_not() {
        let big = rgba_png(2048);
        assert!(check("files/a/tx0900.png", &big).is_ok());
        assert!(check("files\\a\\TX0900.PNG", &big).is_ok());
        assert!(check("files/g/graphics/screens/a.png", &big).is_err());
        assert!(check("files/a/tx0900.png", b"not a png").is_err());
        assert!(!is_texture("files/g/tx.png"));
        // So is one a mod's list of pictures names, whatever its name.
        assert!(check("pictures/car_paint.png", &big).is_ok());
        // Only the header of a texture's PNG is looked at.
        let head = Wanted::Head(crate::gfx::big_picture::PNG_HEADER_BYTES);
        assert_eq!(wanted("files/a/tx0900.png"), Some(head));
        assert_eq!(wanted("files/g/screens/a.png"), Some(Wanted::Whole));
        assert!(
            check(
                "files/a/tx0900.png",
                &big[..crate::gfx::big_picture::PNG_HEADER_BYTES]
            )
            .is_ok()
        );
        let mut depth16 = big[..crate::gfx::big_picture::PNG_HEADER_BYTES].to_vec();
        depth16[24] = 16;
        assert!(check("files/a/tx0900.png", &depth16).is_err());
        assert!(!is_texture("files/g/text0.png"));
        // A stage's menu picture is looked at as a texture's PNG is, not as a screen.
        assert!(is_menu_picture("stages/flat/menu.png") && !is_menu_picture("files/g/menu.png"));
        assert_eq!(wanted("stages/flat/menu.png"), Some(head));
    }

    #[test]
    fn a_programs_own_png_may_have_alpha_and_is_looked_at_by_its_header() {
        let rgba = rgba_png(64);
        let head = Wanted::Head(crate::gfx::big_picture::PNG_HEADER_BYTES);
        assert_eq!(wanted("programs/gallery.png"), Some(head));
        assert!(check("programs/gallery.png", &rgba).is_ok());
        assert!(check("programs/gallery.png", b"not a png").is_err());
        // Beside a program it is no screen: a screen of the game's still takes no alpha.
        assert!(check("files/g/screens/gallery.png", &rgba).is_err());
        assert!(!is_program_picture("files/g/programs/a.png"));
    }

    #[test]
    fn a_pcx_is_an_eight_bit_picture_of_one_or_three_planes() {
        assert!(check("files/a/tx1.pcx", &pcx_head(8, 1)).is_ok());
        assert!(check("files/a/tx1.pcx", &pcx_head(8, 3)).is_ok());
        for bad in [pcx_head(4, 1), pcx_head(8, 2)] {
            assert!(check("files/a/tx1.pcx", &bad).is_err());
        }
        let mut wrong = pcx_head(8, 1);
        wrong[0] = b'P';
        let why = check("files/a/tx1.pcx", &wrong).unwrap_err();
        assert!(why.starts_with("the file files/a/tx1.pcx cannot be used: it is not a PCX"));
        assert!(check("files/a/tx1.pcx", &[10; 20]).is_err());
    }

    fn wave(tag: u16, channels: u16, bits: u16) -> Vec<u8> {
        let mut file = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        file.extend_from_slice(&16u32.to_le_bytes());
        file.extend_from_slice(&tag.to_le_bytes());
        file.extend_from_slice(&channels.to_le_bytes());
        file.extend_from_slice(&22050u32.to_le_bytes());
        file.extend_from_slice(&44100u32.to_le_bytes());
        file.extend_from_slice(&2u16.to_le_bytes());
        file.extend_from_slice(&bits.to_le_bytes());
        file.extend_from_slice(b"data\x04\0\0\0abcd");
        file
    }

    #[test]
    fn a_sound_is_a_pcm_wave_of_one_or_two_channels_and_eight_or_sixteen_bits() {
        assert!(check("files/d/snd/x.wav", &wave(1, 1, 16)).is_ok());
        assert!(check("files/d/snd/x.wav", &wave(1, 2, 8)).is_ok());
        assert!(check("files/d/snd/x.wav", &wave(3, 1, 16)).is_err());
        assert!(check("files/d/snd/x.wav", &wave(1, 6, 16)).is_err());
        assert!(check("files/d/snd/x.wav", &wave(1, 1, 24)).is_err());
        assert!(check("files/d/snd/x.wav", b"ID3 an mp3").is_err());
        assert!(check("files/d/snd/x.wav", b"").is_err());
    }

    #[test]
    fn a_chunk_before_fmt_is_stepped_over() {
        let mut file = b"RIFF\0\0\0\0WAVELIST\x04\0\0\0abcd".to_vec();
        file.extend_from_slice(&wave(1, 1, 16)[12..]);
        assert!(check("files/d/snd/x.wav", &file).is_ok());
    }

    fn png_of(width: u32, height: u32, colour: u8) -> Vec<u8> {
        let chunk = |kind: &[u8], data: &[u8]| {
            let mut out = (data.len() as u32).to_be_bytes().to_vec();
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out.extend_from_slice(&[0; 4]);
            out
        };
        let mut header = width.to_be_bytes().to_vec();
        header.extend_from_slice(&height.to_be_bytes());
        header.extend_from_slice(&[8, colour, 0, 0, 0]);
        let mut file = png::SIGNATURE.to_vec();
        file.extend(chunk(b"IHDR", &header));
        file.extend(chunk(b"IDAT", &[0; 4]));
        file.extend(chunk(b"IEND", &[]));
        file
    }

    #[test]
    fn a_png_is_a_screen_sized_picture_without_alpha() {
        assert!(check("files/g/x.png", &png_of(800, 600, 2)).is_ok());
        assert!(check("files/g/x.png", &png_of(64, 64, 3)).is_ok());
        let alpha = check("files/g/x.png", &png_of(64, 64, 6)).unwrap_err();
        assert!(alpha.contains("alpha channel"), "{alpha}");
        let big = check("files/g/x.png", &png_of(1024, 768, 2)).unwrap_err();
        assert!(big.contains("at most 800 x 600"), "{big}");
        assert!(check("files/g/x.png", b"GIF89a and more bytes").is_err());
    }

    /// A model of one triangle: three points, a face of three vertices, no normals.
    fn triangle() -> Vec<u8> {
        let mut file = Vec::new();
        for n in [1u32, 3, 1, 0] {
            file.extend_from_slice(&n.to_le_bytes());
        }
        file.resize(0x2C, 0);
        for point in [[0i32, 0, 0], [10, 0, 0], [0, 10, 0]] {
            for c in point {
                file.extend_from_slice(&c.to_le_bytes());
            }
        }
        let mut face = [0u8; 0x10];
        face[0] = 3;
        file.extend_from_slice(&face);
        for point in 0u32..3 {
            let mut vertex = [0u8; 0x10];
            vertex[..4].copy_from_slice(&point.to_le_bytes());
            file.extend_from_slice(&vertex);
        }
        file
    }

    #[test]
    fn a_model_is_an_object_file_the_game_can_walk() {
        assert!(check("files/a/obj0001.ro3", &triangle()).is_ok());
        let mut cut = triangle();
        cut.truncate(cut.len() - 20);
        assert!(check("files/a/obj0001.ro3", &cut).is_err());
        assert!(check("files/a/obj0001.ro3", &[1; 100]).is_err());
        assert!(check("files/a/obj0001.ro3", &vec![0; MODEL_ROOM + 1]).is_err());
    }

    /// One face over `corners` corners, all on the first of three points.
    fn fan(corners: u32) -> Vec<u8> {
        let mut file = triangle();
        file.truncate(0x2C + 3 * 12);
        let mut face = [0u8; 0x10];
        face[..4].copy_from_slice(&corners.to_le_bytes());
        file.extend_from_slice(&face);
        file.resize(file.len() + corners as usize * 0x10, 0);
        file
    }

    #[test]
    fn a_face_of_more_corners_than_the_game_draws_is_refused() {
        assert!(check("files/a/obj0001.ro3", &fan(MOST_FACE_CORNERS as u32)).is_ok());
        let why = check("files/a/obj0001.ro3", &fan(MOST_FACE_CORNERS as u32 + 1)).unwrap_err();
        assert!(why.contains("65 corners"), "{why}");
    }

    #[test]
    fn other_kinds_are_not_looked_at() {
        assert_eq!(wanted("files/a/textinfo"), None);
        assert_eq!(wanted("files/a/obj1.lwo"), None);
        assert_eq!(wanted("files/a/tx1.pcx"), Some(Wanted::Head(0x80)));
        assert!(check("files/a/textinfo", b"anything").is_ok());
        // The mod's own spelling counts as the key does.
        assert!(check("Files/A/TX1.PCX", b"short").is_err());
        assert_eq!(wanted("Files/A/TX1.PCX"), Some(Wanted::Head(0x80)));
    }
}
