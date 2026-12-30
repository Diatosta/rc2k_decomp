//! The switches that say how the program runs on this machine, not what the game does: which
//! renderer draws (`--renderer`) and whether another copy may run beside this one
//! (`--allow-another`), or runs as a numbered instance with its own saved state (`--instance`). The words after the program's own name, as `menu::launch` takes them.

use crate::race::car_def::Patched;
use crate::race::service_vans::VanChoice;

/// The switches that take a value (the next word, or after `=`).
pub(crate) const VALUED: [&str; 26] = [
    "service-picture",
    "car-icons",
    "van",
    "van-template",
    "describe-look",
    "new-mod",
    "mod-name",
    "mod-author",
    "project-dir",
    "check-mod",
    "renderer",
    "measure-stage",
    "stage-id",
    "only-mod",
    "pointer",
    "instance",
    "game-data",
    "render-replay",
    "out",
    "size",
    "fps",
    "quality",
    "encoder",
    "from",
    "to",
    "hud",
];

/// The switches that take none.
pub const PLAIN: [&str; 7] = [
    "--list-vans",
    "--program",
    "--allow-another",
    "--no-sound",
    "--mod-dev",
    "--no-mod-hud",
    "--no-mods",
];

/// What the program's words ask for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Switches {
    /// `--renderer`'s value as given (the last one), for the renderer's choice to check.
    pub renderer: Option<String>,
    /// `--pointer`: how the player points for this run, whatever the build and the options say.
    pub pointer: Option<crate::system::pointer_style::PointerStyle>,
    /// `--allow-another`: this copy starts although another copy is running in the folder.
    pub allow_another: bool,
    /// `--instance`'s number, 1 ..= `MOST_INSTANCES`: this copy is that instance of the folder.
    pub instance: Option<u32>,
    /// `--game-data`: the folder or zip the game's data is taken from when the program's folder
    /// has none (the first-run page's choice, given on the command line).
    pub game_data: Option<String>,
    /// `--render-replay`: the replay file (or slot) to render to a video instead of playing it.
    pub render_replay: Option<String>,
    /// `--out`: the video file (or, with no encoder at hand, the name its frames' folder is made
    /// from).
    pub out: Option<String>,
    /// `--size`: the video's width and height.
    pub size: Option<(u32, u32)>,
    /// `--fps`: the video's frames a second.
    pub fps: Option<u32>,
    /// `--quality`: how well the encoder keeps the picture.
    pub quality: Option<crate::race::render_dialog::Quality>,
    /// `--encoder`: whether a hardware encoder may be used (`automatic`) or only the software
    /// one (`software`).
    pub encoder: Option<crate::race::render_dialog::VideoEncoder>,
    /// `--measure-stage`: the file a run of the stage chosen by the launch switches writes the
    /// times of the computer driver in (the race is driven by the computer, on a clock of its own,
    /// with no picture or sound, and ends at the finish).
    pub measure_stage: Option<String>,
    /// `--stage-id`: with `--measure-stage` and `--only-mod`, the stage of that mod to measure
    /// (its folder's name in `stages/`).
    pub stage_id: Option<String>,
    /// `--only-mod`: the one mod in force for this run, whatever the player's list says.
    pub only_mod: Option<String>,
    /// `--mod-dev`: the mods' program files are watched, and one that changes is loaded again.
    pub mod_dev: bool,
    /// `--no-mods` (safe mode): no mod is read or put in force for this run; the player's list is
    /// kept as it is.
    pub no_mods: bool,
    /// `--no-mod-hud`: a render of a replay (`--render-replay`) leaves the mods' HUD out; without
    /// it the render draws the mods' HUD pieces that are on, as the viewer does.
    pub no_mod_hud: bool,
    /// `--no-sound`: the video has no sound.
    pub no_sound: bool,
    /// `--from` and `--to`: the part of the replay to render, in hundredths of a second from its
    /// start (the end of the replay when `--to` is not given).
    pub from_cs: Option<u32>,
    pub to_cs: Option<u32>,
    /// `--describe-look`: the look to print as the settings of a section, a file or a stage; the
    /// program ends when it is printed.
    pub describe_look: Option<String>,
    /// `--new-mod`: the id of a mod to make in the mods folder; the program ends when it is made.
    pub new_mod: Option<String>,
    /// `--mod-name` and `--mod-author`: what the new mod's manifest says (the id and a default
    /// when not given).
    pub mod_name: Option<String>,
    pub mod_author: Option<String>,
    /// `--program`: the new mod has a program, and a project to build it from.
    pub program: bool,
    /// `--project-dir`: the folder the new mod's project is made in, instead of the one beside
    /// the mods folder.
    pub project_dir: Option<String>,
    /// `--check-mod`: the id of a mod to read and start as a run would; the program says what
    /// it found and ends.
    pub check_mod: Option<String>,
    /// `--service-picture`: the car whose picture in the service area is drawn into `out`; the program
    /// ends when it is written.
    pub service_picture: Option<Patched>,
    /// `--car-icons`: the car whose small pictures (the race's icon with its mask, and the one of the
    /// results rows) are drawn into the folder `out`; the program ends when they are written.
    pub car_icons: Option<Patched>,
    /// `--van`: the van beside the car (the plain one when not given).
    pub van: Option<VanChoice>,
    /// `--van-template`: the file the plain van's picture is written into, to paint on; the program ends
    /// when it is written.
    pub van_template: Option<String>,
    /// `--list-vans`: the names `--van` takes are printed and the program ends.
    pub list_vans: bool,
    /// `--hud`: the first two cars' HUD pieces in the render (the viewer's own, which the
    /// render's replay has no other way to know: the players' settings are taken in by a race
    /// started from the menus).
    pub hud_bits: Option<[u32; 2]>,
}

/// The video sizes taken: each side from this many pixels up to that many (even sides are
/// needed by the common video formats; the game draws any).
pub(crate) const SIZE_RANGE: std::ops::RangeInclusive<u32> = 160..=16384;

/// The video frame rates taken.
pub(crate) const FPS_RANGE: std::ops::RangeInclusive<u32> = 1..=480;

/// A size as `--size` gives it: `1280x720`.
pub(crate) fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (w, h) = text.split_once(['x', 'X'])?;
    let (w, h) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (SIZE_RANGE.contains(&w) && SIZE_RANGE.contains(&h)).then_some((w, h))
}

/// The latest time `--from` and `--to` take, in seconds: the end of the longest replay the
/// program holds (its blocks are a second each).
pub(crate) const LATEST_SECONDS: u32 = crate::race::replay_v2::MOST_BLOCKS;

/// A time as `--from` and `--to` give it, in seconds with up to two decimals, as hundredths of a
/// second; from 0 to `LATEST_SECONDS` (whose hundredths a `u32` holds).
pub(crate) fn parse_seconds(text: &str) -> Option<u32> {
    let seconds: f64 = text.trim().parse().ok()?;
    (seconds.is_finite() && (0.0..=f64::from(LATEST_SECONDS)).contains(&seconds))
        .then(|| (seconds * 100.0).round() as u32)
}

/// The most instances `--instance` names.
pub(crate) const MOST_INSTANCES: u32 = 8;

impl Switches {
    /// The switches among `args` (the words after the program's own name). Refused: a
    /// `--renderer` with no value after it.
    pub fn from_args<S: AsRef<str>>(args: &[S]) -> Result<Self, String> {
        let mut found = Self::default();
        let mut i = 0;
        while i < args.len() {
            let word = args[i].as_ref();
            i += 1;
            if PLAIN.contains(&word) {
                match word {
                    "--no-sound" => found.no_sound = true,
                    "--mod-dev" => found.mod_dev = true,
                    "--no-mod-hud" => found.no_mod_hud = true,
                    "--no-mods" => found.no_mods = true,
                    "--program" => found.program = true,
                    "--list-vans" => found.list_vans = true,
                    _ => found.allow_another = true,
                }
                continue;
            }
            let Some(long) = word.strip_prefix("--") else {
                continue;
            };
            let (key, inline) = match long.split_once('=') {
                Some((k, v)) => (k, Some(v.to_string())),
                None => (long, None),
            };
            // Another switch's value is no switch of ours, whatever it looks like.
            if !VALUED.contains(&key) {
                if inline.is_none() && crate::cli::takes_value(word) {
                    i += 1;
                }
                continue;
            }
            let value = match inline {
                Some(v) => v,
                None => {
                    let v = args
                        .get(i)
                        .ok_or_else(|| format!("--{key} needs a value"))?;
                    i += 1;
                    v.as_ref().to_string()
                }
            };
            if key == "instance" {
                let number = value
                    .parse::<u32>()
                    .ok()
                    .filter(|n| (1..=MOST_INSTANCES).contains(n))
                    .ok_or_else(|| {
                        format!("--instance {value}: a number from 1 to {MOST_INSTANCES} is wanted")
                    })?;
                found.instance = Some(number);
            } else if key == "game-data" {
                found.game_data = Some(value);
            } else if key == "render-replay" {
                found.render_replay = Some(value);
            } else if key == "measure-stage" {
                found.measure_stage = Some(value);
            } else if key == "stage-id" {
                found.stage_id = Some(value);
            } else if key == "only-mod" {
                found.only_mod = Some(value);
            } else if key == "describe-look" {
                found.describe_look = Some(value);
            } else if key == "new-mod" {
                found.new_mod = Some(value);
            } else if key == "mod-name" {
                found.mod_name = Some(value);
            } else if key == "mod-author" {
                found.mod_author = Some(value);
            } else if key == "project-dir" {
                found.project_dir = Some(value);
            } else if key == "check-mod" {
                found.check_mod = Some(value);
            } else if key == "service-picture" {
                found.service_picture = Some(
                    Patched::read(&value)
                        .map_err(|why| format!("--service-picture {value}: {why}"))?,
                );
            } else if key == "car-icons" {
                found.car_icons = Some(
                    Patched::read(&value).map_err(|why| format!("--car-icons {value}: {why}"))?,
                );
            } else if key == "van" {
                found.van = Some(VanChoice::read(&value)?);
            } else if key == "van-template" {
                found.van_template = Some(value);
            } else if key == "out" {
                found.out = Some(value);
            } else if key == "size" {
                found.size = Some(parse_size(&value).ok_or_else(|| {
                    format!(
                        "--size {value}: a size like 1280x720 is wanted (sides of 160 to 16384)"
                    )
                })?);
            } else if key == "fps" {
                found.fps = Some(
                    value
                        .parse::<u32>()
                        .ok()
                        .filter(|n| FPS_RANGE.contains(n))
                        .ok_or_else(|| {
                            format!("--fps {value}: a number from 1 to 480 is wanted")
                        })?,
                );
            } else if key == "from" || key == "to" {
                let cs = parse_seconds(&value).ok_or_else(|| {
                    format!(
                        "--{key} {value}: a time in seconds from 0 to {LATEST_SECONDS}, like 90 or 12.5, is wanted"
                    )
                })?;
                if key == "from" {
                    found.from_cs = Some(cs);
                } else {
                    found.to_cs = Some(cs);
                }
            } else if key == "hud" {
                found.hud_bits =
                    Some(parse_hud(&value).ok_or_else(|| {
                        format!("--hud {value}: two numbers, like 31,0, are wanted")
                    })?);
            } else if key == "encoder" {
                found.encoder = Some(
                    crate::race::render_dialog::VideoEncoder::of(&value).ok_or_else(|| {
                        format!("--encoder {value}: automatic or software is wanted")
                    })?,
                );
            } else if key == "quality" {
                found.quality = Some(crate::race::render_dialog::Quality::of(&value).ok_or_else(
                    || format!("--quality {value}: low, medium, high or best is wanted"),
                )?);
            } else if key == "pointer" {
                found.pointer = Some(
                    crate::system::pointer_style::PointerStyle::of(&value).ok_or_else(|| {
                        format!(
                            "--pointer {value}: {} is wanted",
                            crate::system::pointer_style::PointerStyle::names()
                        )
                    })?,
                );
            } else {
                found.renderer = Some(value);
            }
        }
        if found.no_mods && found.only_mod.is_some() {
            return Err("--no-mods does not go with --only-mod".to_owned());
        }
        if found.new_mod.is_none()
            && (found.mod_name.is_some()
                || found.mod_author.is_some()
                || found.program
                || found.project_dir.is_some())
        {
            return Err(
                "--mod-name, --mod-author, --program and --project-dir go with --new-mod <id>"
                    .to_owned(),
            );
        }
        if found.project_dir.is_some() && !found.program {
            return Err(
                "--project-dir goes with --program (only a mod with a program has a project)"
                    .to_owned(),
            );
        }
        if found.check_mod.is_some() && (found.no_mods || found.new_mod.is_some()) {
            return Err("--check-mod does not go with --no-mods or --new-mod".to_owned());
        }
        found.check_car_pictures()?;
        Ok(found)
    }
}

impl Switches {
    /// Whether the run draws pictures of a car into `out`.
    pub fn makes_pictures_of_a_car(&self) -> bool {
        self.service_picture.is_some() || self.car_icons.is_some()
    }

    /// Refuses the switches of a car's pictures that do not go together.
    fn check_car_pictures(&self) -> Result<(), String> {
        if self.van.is_some() && self.service_picture.is_none() {
            return Err("--van goes with --service-picture <car>".to_owned());
        }
        let (name, car, out) = if let Some(car) = &self.service_picture {
            ("--service-picture", Some(car), "<file.png>")
        } else if let Some(car) = &self.car_icons {
            ("--car-icons", Some(car), "<folder>")
        } else if self.van_template.is_some() {
            ("--van-template", None, "")
        } else {
            return Ok(());
        };
        let others = [
            ("--car-icons", self.car_icons.is_some()),
            ("--van-template", self.van_template.is_some()),
            ("--render-replay", self.render_replay.is_some()),
            ("--measure-stage", self.measure_stage.is_some()),
            ("--check-mod", self.check_mod.is_some()),
            ("--new-mod", self.new_mod.is_some()),
            ("--describe-look", self.describe_look.is_some()),
        ];
        if let Some((other, _)) = others
            .iter()
            .find(|(other, given)| *given && *other != name)
        {
            return Err(format!("{name} does not go with {other}: ask for one"));
        }
        let Some(car) = car else {
            return Ok(());
        };
        if self.no_mods && matches!(car, Patched::Added(_)) {
            return Err(format!("--no-mods leaves out the mod of the car of {name}"));
        }
        if self.out.is_none() {
            return Err(format!("{name} needs --out {out}"));
        }
        Ok(())
    }
}

/// `--hud`'s value: two numbers parted by a comma.
fn parse_hud(value: &str) -> Option<[u32; 2]> {
    let (first, second) = value.split_once(',')?;
    Some([first.trim().parse().ok()?, second.trim().parse().ok()?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switches_are_read_with_their_values() {
        assert_eq!(Switches::from_args::<&str>(&[]), Ok(Switches::default()));
        let s = Switches::from_args(&["--renderer", "software", "--allow-another"]).unwrap();
        assert_eq!(s.renderer.as_deref(), Some("software"));
        assert!(s.allow_another);
        let s = Switches::from_args(&["--renderer=gpu", "--renderer", "software"]).unwrap();
        assert_eq!(s.renderer.as_deref(), Some("software"));
        assert!(!s.allow_another);
    }

    #[test]
    fn a_cars_pictures_are_read_with_what_goes_with_them() {
        let s = Switches::from_args(&[
            "--service-picture",
            "boxes:boxy",
            "--van=ford",
            "--out",
            "a.png",
        ])
        .unwrap();
        assert_eq!(
            s.service_picture,
            Some(Patched::Added("boxes:boxy".parse().unwrap()))
        );
        assert_eq!(s.van, Some(VanChoice::read("ford").unwrap()));
        assert_eq!(s.out.as_deref(), Some("a.png"));
        let s = Switches::from_args(&["--service-picture", "game:14", "--out", "a.png"]).unwrap();
        assert_eq!(s.service_picture, Some(Patched::Game(14)));
        assert_eq!(s.van, None);
        let s = Switches::from_args(&["--van-template", "van.png"]).unwrap();
        assert_eq!(s.van_template.as_deref(), Some("van.png"));
        assert!(Switches::from_args(&["--list-vans"]).unwrap().list_vans);
        let s = Switches::from_args(&["--car-icons", "game:4", "--out", "a"]).unwrap();
        assert_eq!(s.car_icons, Some(Patched::Game(4)));
        assert!(s.makes_pictures_of_a_car());
        for (args, why) in [
            (&["--service-picture", "a:b"][..], "--out"),
            (&["--car-icons", "a:b"], "--out <folder>"),
            (&["--car-icons", "boxy", "--out", "a"], "boxy"),
            (
                &["--car-icons", "a:b", "--out", "a", "--no-mods"],
                "--no-mods",
            ),
            (
                &[
                    "--car-icons",
                    "a:b",
                    "--out",
                    "a",
                    "--service-picture",
                    "a:b",
                ],
                "--car-icons",
            ),
            (
                &["--car-icons", "a:b", "--out", "a", "--van", "ford"],
                "--van",
            ),
            (&["--service-picture", "boxy", "--out", "a.png"], "boxy"),
            (&["--service-picture", "game:34", "--out", "a.png"], "33"),
            (&["--van", "ford"], "--service-picture"),
            (
                &[
                    "--service-picture",
                    "a:b",
                    "--out",
                    "a.png",
                    "--van",
                    "lada",
                ],
                "ford",
            ),
            (
                &["--service-picture", "a:b", "--out", "a.png", "--no-mods"],
                "--no-mods",
            ),
            (
                &[
                    "--service-picture",
                    "a:b",
                    "--out",
                    "a.png",
                    "--render-replay",
                    "1",
                ],
                "--render-replay",
            ),
            (
                &["--van-template", "v.png", "--check-mod", "a"],
                "--check-mod",
            ),
        ] {
            let said = Switches::from_args(args).unwrap_err();
            assert!(said.contains(why), "{args:?}: {said}");
        }
    }

    #[test]
    fn a_new_mod_is_read_with_what_goes_with_it() {
        let s = Switches::from_args(&[
            "--new-mod",
            "night",
            "--mod-name=Night stages",
            "--mod-author",
            "A. Driver",
            "--program",
            "--project-dir",
            "/home/a/night",
        ])
        .unwrap();
        assert_eq!(s.new_mod.as_deref(), Some("night"));
        assert_eq!(s.mod_name.as_deref(), Some("Night stages"));
        assert_eq!(s.mod_author.as_deref(), Some("A. Driver"));
        assert!(s.program);
        assert_eq!(s.project_dir.as_deref(), Some("/home/a/night"));
        // What describes a new mod goes with one only.
        for alone in [
            &["--mod-name", "x"][..],
            &["--mod-author", "x"],
            &["--program"],
        ] {
            let why = Switches::from_args(alone).unwrap_err();
            assert!(why.contains("go with --new-mod"), "{why}");
        }
        let why = Switches::from_args(&["--new-mod", "x", "--project-dir", "p"]).unwrap_err();
        assert!(why.contains("--program"), "{why}");
        assert!(Switches::from_args(&["--new-mod"]).is_err());
    }

    #[test]
    fn a_look_to_describe_is_read() {
        let s = Switches::from_args(&["--describe-look", "level43"]).unwrap();
        assert_eq!(s.describe_look.as_deref(), Some("level43"));
        assert!(Switches::from_args(&["--describe-look"]).is_err());
    }

    #[test]
    fn a_mod_to_check_is_read() {
        let s = Switches::from_args(&["--check-mod", "night"]).unwrap();
        assert_eq!(s.check_mod.as_deref(), Some("night"));
        assert!(Switches::from_args(&["--check-mod", "a", "--no-mods"]).is_err());
        assert!(Switches::from_args(&["--check-mod", "a", "--new-mod", "b"]).is_err());
    }

    #[test]
    fn safe_mode_is_read_and_does_not_go_with_a_mod_only_run() {
        assert!(Switches::from_args(&["--no-mods"]).unwrap().no_mods);
        assert!(!Switches::from_args::<&str>(&[]).unwrap().no_mods);
        assert!(Switches::from_args(&["--no-mods", "--only-mod", "a"]).is_err());
        assert!(Switches::from_args(&["--only-mod=a", "--no-mods"]).is_err());
    }

    #[test]
    fn the_measure_switches_are_read_with_their_values() {
        let s = Switches::from_args(&[
            "--only-mod",
            "my_stages",
            "--stage-id=flat",
            "--measure-stage",
            "out.txt",
            "--stage",
            "7-1",
        ])
        .unwrap();
        assert_eq!(s.only_mod.as_deref(), Some("my_stages"));
        assert_eq!(s.stage_id.as_deref(), Some("flat"));
        assert_eq!(s.measure_stage.as_deref(), Some("out.txt"));
        assert!(Switches::from_args(&["--measure-stage"]).is_err());
        assert_eq!(
            Switches::from_args(&["--stage", "7-1"]),
            Ok(Switches::default())
        );
    }

    #[test]
    fn a_pointer_style_is_a_known_name() {
        use crate::system::pointer_style::PointerStyle;
        let s = Switches::from_args(&["--pointer", "touch"]).unwrap();
        assert_eq!(s.pointer, Some(PointerStyle::Touch));
        let s = Switches::from_args(&["--pointer=mouse", "--pointer=touch"]).unwrap();
        assert_eq!(s.pointer, Some(PointerStyle::Touch));
        assert!(Switches::from_args(&["--pointer", "finger"]).is_err());
        assert!(Switches::from_args(&["--pointer"]).is_err());
    }

    #[test]
    fn an_instance_is_a_small_number() {
        let s = Switches::from_args(&["--instance", "3"]).unwrap();
        assert_eq!(s.instance, Some(3));
        assert_eq!(
            Switches::from_args(&["--instance=1"]).unwrap().instance,
            Some(1)
        );
        assert!(Switches::from_args(&["--instance", "0"]).is_err());
        assert!(Switches::from_args(&["--instance", "9"]).is_err());
        assert!(Switches::from_args(&["--instance=two"]).is_err());
        assert!(Switches::from_args(&["--instance"]).is_err());
    }

    #[test]
    fn the_video_switches_are_read_and_checked() {
        let s = Switches::from_args(&[
            "--render-replay",
            "r.rpl",
            "--out=v.mp4",
            "--size",
            "1280x720",
            "--fps",
            "60",
        ])
        .unwrap();
        assert_eq!(s.render_replay.as_deref(), Some("r.rpl"));
        assert_eq!(s.out.as_deref(), Some("v.mp4"));
        assert_eq!((s.size, s.fps), (Some((1280, 720)), Some(60)));
        assert_eq!(parse_size("1920X1080"), Some((1920, 1080)));
        for bad in ["1280", "x720", "10x10", "1280x", "99999x720"] {
            assert!(Switches::from_args(&["--size", bad]).is_err(), "{bad}");
        }
        assert!(Switches::from_args(&["--fps", "0"]).is_err());
        assert!(Switches::from_args(&["--fps", "fast"]).is_err());
        let s = Switches::from_args(&["--quality=Best", "--no-sound"]).unwrap();
        assert_eq!(s.quality, Some(crate::race::render_dialog::Quality::Best));
        assert!(s.no_sound && !s.allow_another && !s.mod_dev);
        assert!(Switches::from_args(&["--mod-dev"]).unwrap().mod_dev);
        assert!(Switches::from_args(&["--no-mod-hud"]).unwrap().no_mod_hud);
        assert!(!s.no_mod_hud);
        assert!(Switches::from_args(&["--quality", "loud"]).is_err());
        let s = Switches::from_args(&["--encoder=Software"]).unwrap();
        assert_eq!(
            s.encoder,
            Some(crate::race::render_dialog::VideoEncoder::Software)
        );
        assert!(Switches::from_args(&["--encoder", "gpu"]).is_err());
        let s = Switches::from_args(&["--from", "12.5", "--to=90"]).unwrap();
        assert_eq!((s.from_cs, s.to_cs), (Some(1250), Some(9000)));
        assert!(Switches::from_args(&["--from", "-1"]).is_err());
        assert!(Switches::from_args(&["--to", "soon"]).is_err());
        // A long course's replay: a part half an hour in, and the last second a replay can hold.
        let s = Switches::from_args(&["--from", "1706.00", "--to", "1712"]).unwrap();
        assert_eq!((s.from_cs, s.to_cs), (Some(170_600), Some(171_200)));
        let last = LATEST_SECONDS.to_string();
        let s = Switches::from_args(&["--to", last.as_str()]).unwrap();
        assert_eq!(s.to_cs, Some(LATEST_SECONDS * 100));
        let past = (LATEST_SECONDS + 1).to_string();
        assert!(Switches::from_args(&["--to", past.as_str()]).is_err());
        let s = Switches::from_args(&["--hud", "31,0"]).unwrap();
        assert_eq!(s.hud_bits, Some([31, 0]));
        assert!(Switches::from_args(&["--hud", "31"]).is_err());
    }

    #[test]
    fn a_value_is_not_a_switch_and_may_not_be_missing() {
        // The word after a valued switch is its value, whatever it looks like.
        let s = Switches::from_args(&["--renderer", "--allow-another"]).unwrap();
        assert_eq!(s.renderer.as_deref(), Some("--allow-another"));
        assert!(!s.allow_another);
        assert!(Switches::from_args(&["--renderer"]).is_err());
        // Nor is it ours when another switch takes it.
        let s = Switches::from_args(&["--stage", "--allow-another", "--car=x"]).unwrap();
        assert_eq!(s, Switches::default());
    }
}
