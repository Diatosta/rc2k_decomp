//! The vans of the service area's picture (`--service-picture`): the game's own teams', by name, and
//! the plain one, whose picture is a team's with the team painted out.
//!
//! The pictures and the shapes are the player's own files; only their numbers are here.

use crate::Invalid;
use crate::gfx::big_picture::BigPicture;
use std::path::PathBuf;

/// What a team brought to the service area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Van,
    Camper,
    Lorry,
    Estate,
}

impl Shape {
    fn word(self) -> &'static str {
        match self {
            Self::Van => "van",
            Self::Camper => "camper",
            Self::Lorry => "lorry",
            Self::Estate => "estate car",
        }
    }
}

/// A van of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Van {
    /// What `--van` calls it.
    pub name: &'static str,
    pub shape: Shape,
    /// The number of its object in the game's files.
    pub object: u32,
    /// The number of its picture there.
    pub picture: u32,
}

const fn van(name: &'static str, shape: Shape, object: u32, picture: u32) -> Van {
    Van {
        name,
        shape,
        object,
        picture,
    }
}

/// The game's vans, in the order of its files; `--van` takes their places here from 1 too. The van of
/// object 487 is not among them: the game has no picture for it.
pub const VANS: [Van; 18] = [
    van("ford", Shape::Van, 480, 1200),
    van("vauxhall", Shape::Van, 481, 1201),
    van("honda", Shape::Van, 482, 1202),
    van("renault", Shape::Camper, 483, 1203),
    van("subaru-estate", Shape::Estate, 484, 1204),
    van("subaru", Shape::Lorry, 485, 1204),
    van("proton", Shape::Van, 486, 1205),
    van("mitsubishi", Shape::Van, 488, 1207),
    van("peugeot-ultron", Shape::Van, 489, 1208),
    van("hyundai", Shape::Lorry, 490, 1209),
    van("skoda", Shape::Van, PLAIN_OBJECT, PLAIN_PICTURE),
    van("volkswagen", Shape::Van, 492, 1211),
    van("citroen", Shape::Van, 493, 1212),
    van("peugeot", Shape::Van, 494, 1213),
    van("seat", Shape::Van, 495, 1214),
    van("nissan-micra", Shape::Van, 496, 1215),
    van("nissan-almera", Shape::Van, 497, 1216),
    van("seat-ibiza", Shape::Van, 498, 1223),
];

/// The object of the plain van, and of one with a picture of the player's own.
pub const PLAIN_OBJECT: u32 = 491;
/// The picture the plain van's is made from (`paint_plain`).
pub const PLAIN_PICTURE: u32 = 1210;

/// The van a service picture is asked with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VanChoice {
    /// No team's.
    Plain,
    /// One of the game's.
    Game(Van),
    /// The plain van's shape with the picture in this file.
    Own(PathBuf),
}

/// The word for the plain van.
const PLAIN: &str = "plain";

/// The endings of the pictures `--van` takes.
const PICTURE_ENDINGS: [&str; 2] = ["png", "pcx"];

impl VanChoice {
    /// The van `text` names: `plain`, one of the game's by name or number, or a picture file. Refused,
    /// with the choices: anything else.
    pub fn read(text: &str) -> Result<Self, String> {
        let asked = text.trim();
        if asked.eq_ignore_ascii_case(PLAIN) {
            return Ok(Self::Plain);
        }
        let by_number = || {
            let place: usize = asked.parse().ok()?;
            VANS.get(place.checked_sub(1)?)
        };
        let by_name = VANS.iter().find(|v| v.name.eq_ignore_ascii_case(asked));
        if let Some(van) = by_name.or_else(by_number) {
            return Ok(Self::Game(*van));
        }
        let path = PathBuf::from(text);
        let is_picture = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| PICTURE_ENDINGS.iter().any(|p| p.eq_ignore_ascii_case(e)));
        if is_picture {
            return Ok(Self::Own(path));
        }
        Err(format!(
            "--van {text}: a picture file (.png or .pcx), {PLAIN} or one of the game's vans is wanted:\n{}",
            list()
        ))
    }

    /// The object the van is drawn with and the picture on it, by their numbers in the game's files.
    pub fn numbers(&self) -> (u32, u32) {
        match self {
            Self::Game(van) => (van.object, van.picture),
            Self::Plain | Self::Own(_) => (PLAIN_OBJECT, PLAIN_PICTURE),
        }
    }
}

/// The game's vans as `--list-vans` prints them: a line each with its number, name and shape.
pub fn list() -> String {
    VANS.iter()
        .enumerate()
        .map(|(n, v)| format!("{:>4}  {:<15} {}\n", n + 1, v.name, v.shape.word()))
        .collect()
}

/// Which pixels beside a part of a row the part is painted from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum From {
    /// From one side's to the other's.
    Both,
    Left,
    Right,
}

/// A part of the picture that holds the team's badge: left, top, right and bottom (the last two past
/// the end), in pixels of a picture of `SHEET` squared.
struct Badge {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
    from: From,
}

/// The side of the game's van pictures.
const SHEET: u32 = 256;

const fn badge(left: u32, top: u32, right: u32, bottom: u32, from: From) -> Badge {
    Badge {
        left,
        top,
        right,
        bottom,
        from,
    }
}

/// The badges of the plain van's picture: on the rear doors, on one side (its foot reaches down
/// beside the wheel's arch, so that part is painted from the other side alone) and on the other.
const BADGES: [Badge; 5] = [
    badge(88, 14, 114, 42, From::Both),
    badge(192, 99, 251, 155, From::Both),
    badge(206, 155, 251, 159, From::Right),
    badge(4, 184, 63, 239, From::Both),
    badge(4, 239, 49, 244, From::Left),
];

/// The badges of the plain van's picture painted out, each row from the pixels beside it: the van's
/// panels are shaded in rows, which go on through. Refused: a picture that is not square or smaller
/// than the game's (a mod's may be larger).
pub fn paint_plain(picture: &mut BigPicture) -> Result<(), Invalid> {
    let side = picture.width;
    if side != picture.height || side < SHEET {
        return Err(Invalid("the van's picture is not a square of 256 or more"));
    }
    let scaled = |v: u32| (u64::from(v) * u64::from(side) / u64::from(SHEET)) as usize;
    for b in &BADGES {
        let (left, right) = (scaled(b.left), scaled(b.right));
        for y in scaled(b.top)..scaled(b.bottom) {
            let row = &mut picture.pixels[y * side as usize..][..side as usize];
            let (mut first, mut last) = (row[left - 1], row[right]);
            match b.from {
                From::Both => {}
                From::Left => last = first,
                From::Right => first = last,
            }
            let steps = (right - left) as u32;
            for (n, pixel) in row[left..right].iter_mut().enumerate() {
                *pixel = mixed(first, last, n as u32 * 2 + 1, steps * 2);
            }
        }
    }
    Ok(())
}

/// The colour `part` of `whole` of the way from `a` to `b` (0xAARRGGBB).
fn mixed(a: u32, b: u32, part: u32, whole: u32) -> u32 {
    let byte = |shift: u32| {
        let (a, b) = (a >> shift & 0xFF, b >> shift & 0xFF);
        ((a * (whole - part) + b * part + whole / 2) / whole) << shift
    };
    byte(0) | byte(8) | byte(16) | byte(24)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Blender add-on's list of the vans is this one.
    #[test]
    fn the_blender_add_on_names_the_same_vans() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tools/blender/rc2k_service.py"
        );
        let text = std::fs::read_to_string(path).unwrap();
        let (_, list) = text.split_once("\nVANS = (").unwrap();
        let (list, _) = list.split_once("))").unwrap();
        let words: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
        let vans: Vec<&str> = VANS.iter().flat_map(|v| [v.name, v.shape.word()]).collect();
        assert_eq!(words, vans);
    }

    #[test]
    fn a_van_is_chosen_by_name_number_or_picture() {
        assert_eq!(VanChoice::read("plain"), Ok(VanChoice::Plain));
        assert_eq!(VanChoice::read("Ford"), Ok(VanChoice::Game(VANS[0])));
        assert_eq!(VanChoice::read("4"), VanChoice::read("renault"));
        assert_eq!(
            VanChoice::read("my van.PNG"),
            Ok(VanChoice::Own("my van.PNG".into()))
        );
        assert_eq!(VanChoice::read("renault").unwrap().numbers(), (483, 1203));
        assert_eq!(
            VanChoice::Plain.numbers(),
            VanChoice::Own("a.png".into()).numbers()
        );
    }

    #[test]
    fn an_unknown_van_is_refused_with_the_choices() {
        for text in ["", "lada", "0", "19", "van.jpg"] {
            let why = VanChoice::read(text).unwrap_err();
            assert!(why.contains("ford") && why.contains("seat-ibiza"), "{why}");
        }
    }

    #[test]
    fn the_vans_have_names_and_objects_of_their_own() {
        for (n, van) in VANS.iter().enumerate() {
            assert!(
                VANS[..n]
                    .iter()
                    .all(|v| v.name != van.name && v.object != van.object)
            );
            assert!(van.name.parse::<usize>().is_err(), "a number names a place");
        }
        assert_eq!(list().lines().count(), VANS.len());
    }

    /// Rows of one colour each with badges on them come out as the rows alone.
    #[test]
    fn the_badges_are_painted_out_of_the_rows() {
        for side in [SHEET, 2 * SHEET] {
            let row_colour = |y: u32| 0xFF00_0000 | ((y / (side / SHEET)) * 0x01_0101);
            let mut picture = BigPicture::white(side);
            for y in 0..side {
                for x in 0..side {
                    let at = |v: u32| v * side / SHEET;
                    let in_badge = BADGES.iter().any(|b| {
                        (at(b.left)..at(b.right)).contains(&x)
                            && (at(b.top)..at(b.bottom)).contains(&y)
                    });
                    picture.pixels[(y * side + x) as usize] =
                        if in_badge { 0xFF12_AB34 } else { row_colour(y) };
                }
            }
            paint_plain(&mut picture).unwrap();
            for (n, &pixel) in picture.pixels.iter().enumerate() {
                assert_eq!(pixel, row_colour(n as u32 / side), "{n} of {side}");
            }
        }
    }

    #[test]
    fn a_picture_of_another_shape_is_refused() {
        assert!(paint_plain(&mut BigPicture::white(128)).is_err());
        let mut wide = BigPicture::white(SHEET);
        wide.width *= 2;
        assert!(paint_plain(&mut wide).is_err());
    }
}
