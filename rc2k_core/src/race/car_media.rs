//! The sounds and menu pictures a car's file gives it (`[sounds]`, `[pictures]`): files of the
//! mod, named by their place in its folder, that stand in for what the car would take from its base
//! car (a patched car: for its own). A name left out is the base car's.
//!
//! ```toml
//! [sounds]                          # each a PCM WAV of the mod
//! revs = "media/box_revs.wav"       # the engine's loop, pitch follows the revs
//! throttle = "media/box_throttle.wav"  # the loop whose volume follows the throttle
//! announcer = "media/box_name.wav"  # said in the car choice when the car is shown
//!
//! [pictures]
//! service = "media/box_service.png"   # the service area's background (800 x 600)
//! pages = ["media/a.png", "media/b.png", "media/c.png", "media/d.png"]  # the car choice's four pages (800 x 600)
//! slides = ["media/e.png", "media/f.png"]  # the car choice's slideshow, 1 to 100 pictures (640 x 480)
//! results = "media/box_small.pcx"     # the small picture in the results and standings rows (a 24 bit PCX)
//! mud = "media/box_mud.pcx"           # where the car gathers mud (`mud::strength_maps`)
//! ```
//!
//! The game reads each file by a name of its own (`game_key`), which the mods' files stand in for.

use serde::Deserialize;

/// What a file of a car is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    /// The engine's revs sound.
    Revs,
    /// The engine's throttle sound.
    Throttle,
    /// The announcer's line in the car choice.
    Announcer,
    /// The service area's background.
    Service,
    /// One of the car choice's four pages (0 to 3).
    Page(u8),
    /// One of the car choice's slideshow pictures (0 to 99).
    Slide(u8),
    /// The small picture in the results rows.
    Results,
    /// Where the car gathers mud: how strongly each place of its first four pictures does.
    Mud,
}

/// The pages of the car choice.
pub const PAGES: usize = 4;
/// The size of a background picture.
pub const BACKGROUND_SIZE: [u32; 2] = [800, 600];
/// The most slideshow pictures of a car: the slideshow numbers them 0 to 99.
pub const MOST_SLIDES: usize = crate::menu::slides::PICTURES as usize;
/// The size of a slideshow picture.
pub const SLIDE_SIZE: [u32; 2] = [640, 480];
/// The most pixels a results picture has on a side (the game's are about 52 x 23).
pub const RESULTS_SIDE: [u32; 2] = [64, 32];
/// The most bytes of an engine sound (the game reads a sound into a buffer of 1 MB).
pub const MOST_ENGINE_BYTES: u64 = 1 << 20;
/// The most bytes of an announcer's line (it is played from the disk).
pub const MOST_ANNOUNCER_BYTES: u64 = 8 << 20;
/// The shortest engine sound, in sample frames: a loop of less is a click.
pub const LEAST_ENGINE_FRAMES: u32 = 2000;

impl Slot {
    /// Every slot of a car.
    pub fn all() -> impl Iterator<Item = Slot> {
        [Slot::Revs, Slot::Throttle, Slot::Announcer, Slot::Service]
            .into_iter()
            .chain((0..PAGES as u8).map(Slot::Page))
            .chain((0..MOST_SLIDES as u8).map(Slot::Slide))
            .chain([Slot::Results, Slot::Mud])
    }

    /// The word the car's file calls it by.
    pub fn word(self) -> String {
        match self {
            Slot::Revs => "sounds.revs".into(),
            Slot::Throttle => "sounds.throttle".into(),
            Slot::Announcer => "sounds.announcer".into(),
            Slot::Service => "pictures.service".into(),
            Slot::Page(n) => format!("pictures.pages[{n}]"),
            Slot::Slide(n) => format!("pictures.slides[{n}]"),
            Slot::Results => "pictures.results".into(),
            Slot::Mud => "pictures.mud".into(),
        }
    }

    /// Whether the slot is a sound (else a picture).
    pub fn is_sound(self) -> bool {
        matches!(self, Slot::Revs | Slot::Throttle | Slot::Announcer)
    }

    fn name(self) -> String {
        match self {
            Slot::Revs => "revs".into(),
            Slot::Throttle => "throttle".into(),
            Slot::Announcer => "announcer".into(),
            Slot::Service => "service".into(),
            Slot::Page(n) => format!("page{}", n + 1),
            Slot::Slide(n) => format!("slide{}", n + 1),
            Slot::Results => "results".into(),
            Slot::Mud => "mud".into(),
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct RawSounds {
    revs: Option<String>,
    throttle: Option<String>,
    announcer: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct RawPictures {
    service: Option<String>,
    pages: Option<Vec<String>>,
    slides: Option<Vec<String>>,
    results: Option<String>,
    mud: Option<String>,
}

/// The files a car's file names, by slot: keys of the mod's files (`mods::overlay::key`).
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct CarMedia {
    files: Vec<(Slot, String)>,
}

impl CarMedia {
    /// The media of the file's two tables; or the reason one is not usable.
    pub(super) fn from_raw(sounds: RawSounds, pictures: RawPictures) -> Result<CarMedia, String> {
        let mut files = Vec::new();
        let mut put = |slot: Slot, path: Option<String>| -> Result<(), String> {
            let Some(path) = path else { return Ok(()) };
            let key = crate::mods::overlay::key(path.as_bytes()).ok_or_else(|| {
                format!(
                    "{}: {} is not a path of the mod's folder (letters, digits, _ - . and /)",
                    slot.word(),
                    crate::mods::clip(&path)
                )
            })?;
            let wanted: &[&str] = match slot {
                Slot::Revs | Slot::Throttle | Slot::Announcer => &["wav"],
                // A glyph sheet the sprite builder reads: only a PCX of full colour.
                Slot::Results => &["pcx"],
                _ => &["png", "pcx"],
            };
            let ext = key.rsplit_once('.').map_or("", |(_, e)| e);
            if !wanted.contains(&ext) {
                return Err(format!(
                    "{}: {} must be a {} file",
                    slot.word(),
                    crate::mods::clip(&path),
                    wanted.join(" or ")
                ));
            }
            files.push((slot, key));
            Ok(())
        };
        put(Slot::Revs, sounds.revs)?;
        put(Slot::Throttle, sounds.throttle)?;
        put(Slot::Announcer, sounds.announcer)?;
        put(Slot::Service, pictures.service)?;
        if let Some(pages) = pictures.pages {
            if pages.len() != PAGES {
                return Err(format!(
                    "pictures.pages: {} pictures, and the car choice has {PAGES} pages",
                    pages.len()
                ));
            }
            for (n, page) in pages.into_iter().enumerate() {
                put(Slot::Page(n as u8), Some(page))?;
            }
        }
        if let Some(slides) = pictures.slides {
            if !(1..=MOST_SLIDES).contains(&slides.len()) {
                return Err(format!(
                    "pictures.slides: {} pictures, and a slideshow has 1 to {MOST_SLIDES}",
                    slides.len()
                ));
            }
            for (n, slide) in slides.into_iter().enumerate() {
                put(Slot::Slide(n as u8), Some(slide))?;
            }
        }
        put(Slot::Results, pictures.results)?;
        put(Slot::Mud, pictures.mud)?;
        Ok(CarMedia { files })
    }

    /// The mod's file for `slot`, when the car names one.
    pub fn file(&self, slot: Slot) -> Option<&str> {
        self.files
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, key)| key.as_str())
    }

    /// Every file named, by slot.
    pub fn files(&self) -> &[(Slot, String)] {
        &self.files
    }

    /// The mod's files named.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(_, key)| key.as_str())
    }

    /// Whether the car names nothing.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The name the game reads `slot`'s file by (the mods' files stand in for it), when the car
    /// names one: the folder of the added files, then `home` (the mod's id and the car file's stem)
    /// and the slot, with the file's ending.
    pub fn game_key(&self, home: &str, slot: Slot) -> Option<String> {
        let file = self.file(slot)?;
        let ext = file.rsplit_once('.').map_or("", |(_, e)| e);
        Some(format!("files/s/extr/car/{home}/{}.{ext}", slot.name()))
    }

    /// The names the game asks for and the mod's files read for them.
    pub fn aliases(&self, home: &str) -> Vec<(String, String)> {
        self.files
            .iter()
            .filter_map(|(slot, file)| Some((self.game_key(home, *slot)?, file.clone())))
            .collect()
    }
}

/// What a sound file is, read from its head: the first reason the car's sound cannot be used.
/// `bytes` is the file's size in bytes; `slot` says how long and how big it may be.
pub fn check_sound(slot: Slot, head: &[u8], bytes: u64) -> Result<(), String> {
    let (frames, rate, channels, bits) = wave_facts(head)?;
    if channels != 1 || bits != 16 {
        return Err(format!(
            "it has {channels} channel(s) of {bits} bits; a car's sound is mono, 16 bits"
        ));
    }
    if !(8_000..=48_000).contains(&rate) {
        return Err(format!(
            "its rate is {rate} Hz; a car's sound is 8000 to 48000 Hz"
        ));
    }
    let most = if slot == Slot::Announcer {
        MOST_ANNOUNCER_BYTES
    } else {
        MOST_ENGINE_BYTES
    };
    if bytes > most {
        return Err(format!(
            "it is {bytes} bytes; at most {most} for this sound"
        ));
    }
    if slot != Slot::Announcer && frames < LEAST_ENGINE_FRAMES {
        return Err(format!(
            "it holds {frames} samples; an engine loop needs at least {LEAST_ENGINE_FRAMES}"
        ));
    }
    if frames == 0 {
        return Err("it holds no samples".into());
    }
    Ok(())
}

/// A WAVE head's facts: the frames, the rate, the channels and the bits of a sample; or why it is
/// not a PCM WAVE the game plays.
pub(crate) fn wave_facts(head: &[u8]) -> Result<(u32, u32, u16, u16), String> {
    if head.len() < 12 || &head[..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return Err("it is not a WAVE sound".into());
    }
    let word16 = |at: usize| u16::from_le_bytes([head[at], head[at + 1]]);
    let word32 =
        |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    let mut at = 12;
    let mut format = None;
    // The game steps by the chunk's length without the padding byte.
    while at + 8 <= head.len() {
        let length = word32(at + 4) as usize;
        match &head[at..at + 4] {
            b"fmt " => {
                if at + 8 + 16 > head.len() {
                    return Err("its fmt chunk is cut short".into());
                }
                if word16(at + 8) != 1 {
                    return Err("it is not PCM (format tag 1)".into());
                }
                format = Some((word16(at + 10), word32(at + 12), word16(at + 22)));
            }
            b"data" => {
                let (channels, rate, bits) = format.ok_or("its data comes before its fmt chunk")?;
                if channels == 0 {
                    return Err("its fmt chunk says it has no channel".into());
                }
                let frame = usize::from(channels) * usize::from(bits / 8).max(1);
                return Ok(((length / frame) as u32, rate, channels, bits));
            }
            _ => {}
        }
        // A length that would pass the end of what a size can hold ends the search, as one past
        // the head does.
        let Some(next) = at.checked_add(8).and_then(|next| next.checked_add(length)) else {
            break;
        };
        at = next;
    }
    Err("no data chunk in its first bytes".into())
}

/// Why a picture whose width and height are `size` cannot be `slot`'s; none when it can.
pub fn check_picture_size(slot: Slot, size: [u32; 2]) -> Result<(), String> {
    if slot == Slot::Results {
        if size[0] == 0 || size[1] == 0 || size[0] > RESULTS_SIDE[0] || size[1] > RESULTS_SIDE[1] {
            return Err(format!(
                "it is {} x {} pixels; the results picture is at most {} x {}",
                size[0], size[1], RESULTS_SIDE[0], RESULTS_SIDE[1]
            ));
        }
        return Ok(());
    }
    let (what, wanted) = match slot {
        Slot::Slide(_) => ("slideshow picture", SLIDE_SIZE),
        _ => ("background", BACKGROUND_SIZE),
    };
    if size != wanted {
        return Err(format!(
            "it is {} x {} pixels; a {what} is {} x {}",
            size[0], size[1], wanted[0], wanted[1]
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(channels: u16, rate: u32, bits: u16, frames: u32) -> Vec<u8> {
        let mut f = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0".to_vec();
        f.extend(channels.to_le_bytes());
        f.extend(rate.to_le_bytes());
        f.extend((rate * u32::from(channels) * u32::from(bits) / 8).to_le_bytes());
        f.extend((channels * bits / 8).to_le_bytes());
        f.extend(bits.to_le_bytes());
        f.extend(b"data");
        f.extend((frames * u32::from(channels) * u32::from(bits) / 8).to_le_bytes());
        f
    }

    /// A head that says it has no channel, or whose chunk is as long as a size can hold, is
    /// refused: neither stops the program.
    #[test]
    fn a_wave_of_no_channel_or_of_an_endless_chunk_is_refused() {
        let why = wave_facts(&wave(0, 22_050, 16, 100)).unwrap_err();
        assert!(why.contains("no channel"), "{why}");
        let mut endless = b"RIFF\0\0\0\0WAVEjunk".to_vec();
        endless.extend((u32::MAX - 7).to_le_bytes());
        endless.extend([0; 32]);
        let why = wave_facts(&endless).unwrap_err();
        assert!(why.contains("no data chunk"), "{why}");
    }

    fn media(sounds: &str, pictures: &str) -> Result<CarMedia, String> {
        CarMedia::from_raw(
            toml::from_str(sounds).unwrap(),
            toml::from_str(pictures).unwrap(),
        )
    }

    #[test]
    fn a_car_names_its_files_and_the_game_reads_them_by_names_of_its_own() {
        let m = media(
            "revs = \"media/Rev.wav\"",
            "pages = [\"a.png\", \"b.png\", \"c.pcx\", \"d.png\"]\nresults = \"s.pcx\"",
        )
        .unwrap();
        assert_eq!(m.file(Slot::Revs), Some("media/rev.wav"));
        assert_eq!(m.file(Slot::Page(2)), Some("c.pcx"));
        assert_eq!(m.file(Slot::Service), None);
        assert_eq!(
            m.game_key("box/racer", Slot::Page(2)).unwrap(),
            "files/s/extr/car/box/racer/page3.pcx"
        );
        assert_eq!(m.aliases("box/racer").len(), 6);
        assert!(media("", "").unwrap().is_empty());
    }

    #[test]
    fn a_wrong_kind_of_file_or_count_is_refused_with_its_reason() {
        let why = media("revs = \"a.png\"", "").unwrap_err();
        assert!(why.contains("sounds.revs") && why.contains("wav"), "{why}");
        let why = media("", "service = \"a.wav\"").unwrap_err();
        assert!(why.contains("pictures.service"), "{why}");
        let why = media("", "pages = [\"a.png\"]").unwrap_err();
        assert!(why.contains("4 pages"), "{why}");
        assert!(media("revs = \"../a.wav\"", "").is_err());
        for count in [0, 101] {
            let slides = vec!["\"a.png\""; count].join(", ");
            let why = media("", &format!("slides = [{slides}]")).unwrap_err();
            assert!(why.contains("1 to 100"), "{why}");
        }
    }

    #[test]
    fn a_sound_is_mono_16_bit_pcm_within_its_limits() {
        let ok = wave(1, 22_050, 16, 4000);
        assert_eq!(check_sound(Slot::Revs, &ok, 8044), Ok(()));
        assert!(check_sound(Slot::Revs, &wave(2, 22_050, 16, 4000), 8000).is_err());
        assert!(check_sound(Slot::Revs, &wave(1, 22_050, 8, 4000), 8000).is_err());
        assert!(check_sound(Slot::Revs, &wave(1, 96_000, 16, 4000), 8000).is_err());
        assert!(check_sound(Slot::Revs, &wave(1, 22_050, 16, 100), 8000).is_err());
        assert!(check_sound(Slot::Revs, &ok, MOST_ENGINE_BYTES + 1).is_err());
        assert_eq!(
            check_sound(Slot::Announcer, &wave(1, 22_050, 16, 100), 300),
            Ok(())
        );
        assert!(check_sound(Slot::Revs, b"ID3 an mp3 file", 15).is_err());
    }

    #[test]
    fn a_slideshow_is_of_the_cars_own_pictures_in_their_order() {
        let m = media("", "slides = [\"a.png\", \"b.pcx\"]").unwrap();
        assert_eq!(m.file(Slot::Slide(1)), Some("b.pcx"));
        assert_eq!(m.file(Slot::Slide(2)), None);
        assert_eq!(
            m.game_key("box/racer", Slot::Slide(0)).unwrap(),
            "files/s/extr/car/box/racer/slide1.png"
        );
        assert_eq!(check_picture_size(Slot::Slide(0), [640, 480]), Ok(()));
        assert!(check_picture_size(Slot::Slide(0), [800, 600]).is_err());
    }

    #[test]
    fn a_background_is_800_by_600_and_a_results_picture_is_small() {
        assert_eq!(check_picture_size(Slot::Service, [800, 600]), Ok(()));
        assert!(check_picture_size(Slot::Page(1), [640, 480]).is_err());
        assert_eq!(check_picture_size(Slot::Results, [52, 23]), Ok(()));
        assert!(check_picture_size(Slot::Results, [100, 23]).is_err());
    }
}
