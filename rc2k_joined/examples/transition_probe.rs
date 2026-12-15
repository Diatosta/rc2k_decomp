//! Lists each join of the targets with what the builder reports about it (a measuring tool): the
//! places of its two ends, and the report's lines.
//! usage: transition_probe <record dir | game install> <mod programs dir> [target]
//! (a game install is read as it is when the environment variable INSTALL is set)
#![allow(
    clippy::disallowed_methods,
    clippy::type_complexity,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::Direction;
use rc2k_joined::course::CourseImage;
use rc2k_joined::doc_entries;
use rc2k_joined::inspect;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source, StageSource};

struct Files {
    record: String,
    programs: String,
}

impl Source for Files {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        let path = if key == JOINS_FILE {
            format!("{}/joins.toml", self.programs)
        } else if let Some(name) = key.strip_prefix("programs/joins/") {
            format!("{}/joins/{name}", self.programs)
        } else if let (Some(rest), Ok(root)) =
            (key.strip_prefix("stages/"), std::env::var("MOD_ROOT"))
        {
            // A mod's stage, from the mod's folder.
            format!("{root}/stages/{rest}")
        } else if std::env::var_os("INSTALL").is_some() {
            // The install's files, the names matched without regard to case; a stage's source
            // course is the packed one.
            let (key, packed) = match key.strip_prefix("srclvls/") {
                Some(rest) => (format!("files/levels/{rest}.sq"), true),
                None => (key.to_owned(), false),
            };
            let mut path = std::path::PathBuf::from(&self.record);
            for part in key.split('/') {
                let found = std::fs::read_dir(&path)
                    .map_err(|_| ReadError::NotFound)?
                    .flatten()
                    .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))
                    .ok_or(ReadError::NotFound)?;
                path = found.path();
            }
            let bytes = std::fs::read(path).map_err(|_| ReadError::NotFound)?;
            if !packed {
                return Ok(bytes);
            }
            let dwords = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            let mut buffer = vec![0u8; dwords * 4 + bytes.len() + 0x10];
            buffer[..bytes.len()].copy_from_slice(&bytes);
            let written = rc2k_core::files::packed::unpack(&mut buffer, bytes.len())
                .map_err(|_| ReadError::NotFound)?;
            buffer.truncate(written);
            return Ok(buffer);
        } else {
            format!("{}/{}", self.record, key.replace('/', "__"))
        };
        std::fs::read(path).map_err(|_| ReadError::NotFound)
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        record: a[0].clone(),
        programs: a[1].clone(),
    };
    let only = a.get(2).filter(|t| !t.is_empty());
    // STAGES names a course of any stages instead of the rallies: `21f,54b,mod-track@21f` (a
    // stage of the game by its number or a mod's by its folder and the stage it is driven as,
    // then f or b for the way driven).
    let custom = std::env::var("STAGES").ok().map(|list| {
        let mut request = Request::game(Vec::new(), Direction::Forward);
        let mut ids = Vec::new();
        for item in list.split(',') {
            let (stage, way) = item.split_at(item.len() - 1);
            request.ways.push(if way == "b" {
                Direction::Backward
            } else {
                Direction::Forward
            });
            match stage.split_once('@') {
                Some((name, base)) => {
                    ids.push(
                        rc2k_joined::stage_names::MOD_STAGE_NUMBER_FROM + ids.len() as u32 + 1,
                    );
                    request.sources.push(StageSource::Mod {
                        name: name.to_owned(),
                        base: base.parse().unwrap(),
                    });
                }
                None => {
                    ids.push(stage.parse().unwrap());
                    request
                        .sources
                        .push(StageSource::Game(stage.parse().unwrap()));
                }
            }
        }
        request.places = rc2k_joined::course_joins::tags_of(&ids);
        request
    });
    let targets = match &custom {
        Some(_) => vec!["custom".to_owned()],
        None => doc_entries::legacy_targets(),
    };
    for target in targets {
        if custom.is_none() && only.is_some_and(|t| *t != target) {
            continue;
        }
        let request = match &custom {
            Some(request) => request.clone(),
            None => {
                let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
                Request::game(places, direction)
            }
        };
        let built = program::build(&mut files, &request, "").unwrap();
        let first = program::output(&built).unwrap();
        let (_, frame) = program::course_of(&mut files, &first, &request).unwrap();
        let mut image = CourseImage::parse(&built.course.file()).unwrap();
        // Which stage each face is from (none: the builder's own), for the listings.
        image.origin = (built.course.origins.iter())
            .map(|o| o.filter(|o| o.stage != rc2k_joined::course::MADE_STAGE))
            .collect();
        if std::env::var_os("REPORT").is_some() {
            for line in built.report.lines() {
                println!("REPORT {target} {line}");
            }
        }
        let joins: Vec<[u32; 2]> = frame.joins().collect();
        if let Ok(wanted) = std::env::var("PIC") {
            // PIC=number: every face in that picture of the game's, as FACES lists a face.
            let wanted: u32 = wanted.parse().unwrap();
            for (index, f) in image.faces.iter().enumerate() {
                let entry = rc2k_joined::course::texture_of(f) as usize;
                let Some(info) = inspect::describe(&image, &image.origin, index) else {
                    continue;
                };
                if built.textures.get(entry).map(|t| t.number) != Some(wanted) {
                    continue;
                }
                let ys = info.corners.iter().map(|c| c[1]);
                println!(
                    "PIC {target} at {:.0} {:.0} tall {:.1} {:?} kind {:02x} sw {:04x} light {:?}/{:?} {}",
                    info.centre[0],
                    info.centre[2],
                    ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min),
                    info.class,
                    f[0],
                    rc2k_joined::course::switches(f),
                    &f[0x14..0x18],
                    &f[0x28..0x2C],
                    f[0x20..0x30]
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>(),
                );
            }
            continue;
        }
        if std::env::var_os("WALLPICS").is_some() {
            // WALLPICS: the upright faces (a metre tall or more) whose picture is one the
            // route's checkpoints stand on (a road's), and where they are: a wall in a road's
            // picture is a stage's own parapet or bank, or a fault of the builder's near a join.
            let number = |f: &[u8; 64]| {
                let entry = rc2k_joined::course::texture_of(f) as usize;
                built.textures.get(entry).map(|t| t.number)
            };
            let mut roads = std::collections::BTreeMap::<u32, usize>::new();
            for &c in &image.chain().unwrap() {
                let named = rc2k_joined::course::dword(&image.faces[c], 0x3C) as usize;
                if let Some(n) = image.faces.get(named).and_then(number) {
                    *roads.entry(n).or_default() += 1;
                }
            }
            roads.retain(|_, count| *count >= 8);
            let mut found = 0;
            for (index, f) in image.faces.iter().enumerate() {
                let Some(info) = inspect::describe(&image, &image.origin, index) else {
                    continue;
                };
                let ys = info.corners.iter().map(|c| c[1]);
                let tall = ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min);
                let Some(n) = number(f).filter(|n| roads.contains_key(n)) else {
                    continue;
                };
                if info.flatness.is_none_or(|flat| flat > 0.3) || tall < 1.0 {
                    continue;
                }
                found += 1;
                println!(
                    "WALLPIC {target} at {:.0} {:.0} {:.0} tall {tall:.1} pic {n} kind {:02x} sw {:04x}",
                    info.centre[0],
                    info.centre[1],
                    info.centre[2],
                    f[0],
                    rc2k_joined::course::switches(f),
                );
            }
            println!("WALLPICS {target} {found}");
            continue;
        }
        if std::env::var_os("TABLE").is_some() {
            // TABLE: the course's texture entries (entry, the game's number, tint, speed).
            for (entry, t) in built.textures.iter().enumerate() {
                println!(
                    "TABLE {target} {entry} {} tint {:08x} speed {}",
                    t.number, t.tint, t.speed
                );
            }
            continue;
        }
        if let Ok(spec) = std::env::var("FACES") {
            faces(&built, &image, &frame, &target, &spec);
            continue;
        }
        if let Ok(spec) = std::env::var("NEAR") {
            // NEAR="join metres radius [least]": every upright face at least `least` metres tall
            // (3 unless given; LYING: the lying faces instead) with a corner within `radius`
            // metres of the place that many metres along the join: each corner as metres along
            // the route from that place, metres left of the route and height over the place,
            // then what the face is and where it is from.
            let n: Vec<f64> = spec.split(' ').map(|v| v.parse().unwrap()).collect();
            let ((x, z), (dx, dz), _) = frame.point_at(n[0] as usize, n[1]).unwrap();
            let least = n.get(3).copied().unwrap_or(3.0);
            let near = inspect::faces_near(&image, (x, z), n[2]);
            let floor = inspect::ground_below(&image, &near, [x, 1.0e6, z], None).unwrap_or(0.0);
            let number = |entry: u16| built.textures.get(entry as usize).map_or(0, |t| t.number);
            let mut lines: Vec<(f64, String)> = Vec::new();
            for index in near {
                let Some(info) = inspect::describe(&image, &image.origin, index) else {
                    continue;
                };
                let ys = info.corners.iter().map(|c| c[1]);
                let tall = ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min);
                let lying = std::env::var_os("LYING").is_some();
                if lying != info.flatness.is_some_and(|f| f > 0.5) || (!lying && tall < least) {
                    continue;
                }
                let f = &image.faces[index];
                let corners: Vec<String> = (info.corners.iter())
                    .map(|c| {
                        // The route's place nearest the corner.
                        let (mut best, mut at) = ((f64::MAX, 0.0, 0.0), n[1] - n[2]);
                        while at <= n[1] + n[2] {
                            if let Some(((px, pz), (dx, dz), (lx, lz))) =
                                frame.point_at(n[0] as usize, at)
                            {
                                let (rx, rz) = (c[0] - px, c[2] - pz);
                                let along = rx * dx + rz * dz;
                                if along.abs() < best.0 {
                                    best = (along.abs(), at + along - n[1], rx * lx + rz * lz);
                                }
                            }
                            at += 1.0;
                        }
                        format!("({:.1} {:.1} {:.1})", best.1, best.2, c[1] - floor)
                    })
                    .collect();
                let (rx, rz) = (info.centre[0] - x, info.centre[2] - z);
                lines.push((
                    rx * dx + rz * dz,
                    format!(
                        "NEAR {target} {} {} kind {:02x} pic {} over {} sw {:04x} light {:?}/{:?} {}",
                        corners.join(" "),
                        info.origin.map_or("made".to_owned(), |o| format!("stage{}", o.stage)),
                        f[0],
                        number(rc2k_joined::course::texture_of(f)),
                        number(rc2k_joined::course::second_texture_of(f)),
                        rc2k_joined::course::switches(f),
                        &f[0x14..0x18],
                        &f[0x28..0x2C],
                        f[0x20..0x30]
                            .iter()
                            .map(|b| format!("{b:02x}"))
                            .collect::<String>(),
                    ),
                ));
            }
            lines.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, line) in lines {
                println!("{line}");
            }
            continue;
        }
        if std::env::var_os("GAPS").is_some() {
            gaps(&image, &frame, &target, &joins);
            continue;
        }
        if std::env::var_os("SLITS").is_some() {
            slits(&image, &frame, &target, &joins);
            continue;
        }
        if std::env::var_os("AUDIT").is_some() {
            audit(&mut files, &built, &image, &frame, &target);
            continue;
        }
        if let Ok(spec) = std::env::var("AT") {
            // AT="join metres name": the two views' CAM lines of the place that many metres
            // from the join's first end (before it or past its last: inside a stage).
            let parts: Vec<&str> = spec.split(' ').collect();
            let (join, at): (usize, f64) = (parts[0].parse().unwrap(), parts[1].parse().unwrap());
            let ((x, z), (dx, dz), _) = frame.point_at(join, at).unwrap();
            let ground = |x: f64, z: f64| {
                let near = inspect::faces_near(&image, (x, z), 30.0);
                inspect::ground_below(&image, &near, [x, 1.0e6, z], None)
            };
            let yaw = dx.atan2(dz).to_degrees();
            for (view, back, up, pitch) in [("drive", 20.0, 1.3, -4.0), ("high", 38.0, 10.0, -15.0)]
            {
                let (cx, cz) = (x - dx * back, z - dz * back);
                let y = ground(cx, cz).or(ground(x, z)).unwrap_or(0.0) + up;
                println!(
                    "CAM {target} {}_{view} {cx:.1} {y:.1} {cz:.1} {yaw:.1} {pitch:.1}",
                    parts[2]
                );
            }
            continue;
        }
        for (join, stages) in joins.iter().enumerate() {
            let (from, to) = frame.ends(join).unwrap();
            let total = to - from;
            let ground = |x: f64, z: f64| {
                let near = inspect::faces_near(&image, (x, z), 30.0);
                inspect::ground_below(&image, &near, [x, 1.0e6, z], None)
            };
            for (end, at) in [("start", 0.0), ("middle", total / 2.0), ("end", total)] {
                let ((x, z), (dx, dz), _) = frame.point_at(join, at).unwrap();
                println!(
                    "JOIN {target} {join} {}-{} {end} {x:.1} {:.1} {z:.1} {dx:.3} {dz:.3} {total:.0}",
                    stages[0],
                    stages[1],
                    ground(x, z).unwrap_or(0.0),
                );
                // The views of the place: a driver's, and one from above and behind.
                let yaw = dx.atan2(dz).to_degrees();
                for (view, back, up, pitch) in
                    [("drive", 20.0, 1.3, -4.0), ("high", 38.0, 10.0, -15.0)]
                {
                    let (cx, cz) = (x - dx * back, z - dz * back);
                    let y = ground(cx, cz).or(ground(x, z)).unwrap_or(0.0) + up;
                    println!(
                        "CAM {target} j{join}_{}_{}_{end}_{view} {cx:.1} {y:.1} {cz:.1} {yaw:.1} {pitch:.1}",
                        stages[0], stages[1]
                    );
                }
            }
        }
    }
}

/// FACES="join from to [reach]": every face whose middle lies beside the join's road between
/// `from` and `to` metres from its first end and within `reach` metres of the route (30 unless
/// given): where it is (metres along, metres left of the route), its lowest and highest point,
/// what it is, its kind, pictures (the course's entry and the game's number), switches and
/// light, and the stage's face it came from (none: the builder's own).
fn faces(
    built: &rc2k_joined::Built,
    image: &CourseImage,
    frame: &rc2k_joined::join_frame::RouteFrame,
    target: &str,
    spec: &str,
) {
    use rc2k_joined::course::{second_texture_of, switches, texture_of};
    let numbers: Vec<f64> = spec.split(' ').map(|v| v.parse().unwrap()).collect();
    let (join, from, to) = (numbers[0] as usize, numbers[1], numbers[2]);
    let reach = numbers.get(3).copied().unwrap_or(30.0);
    let number = |entry: u16| built.textures.get(entry as usize).map_or(0, |t| t.number);
    let mut lines: Vec<(f64, String)> = Vec::new();
    let mut at = from;
    while at < to {
        let ((x, z), (dx, dz), (lx, lz)) = frame.point_at(join, at).unwrap();
        for index in inspect::faces_near(image, (x, z), reach + 12.0) {
            let Some(info) = inspect::describe(image, &image.origin, index) else {
                continue;
            };
            let (rx, rz) = (info.centre[0] - x, info.centre[2] - z);
            let (along, left) = (rx * dx + rz * dz, rx * lx + rz * lz);
            if !(0.0..1.0).contains(&along) || left.abs() > reach {
                continue;
            }
            let f = &image.faces[index];
            let ys = info.corners.iter().map(|c| c[1]);
            let (low, high) = (
                ys.clone().fold(f64::MAX, f64::min),
                ys.fold(f64::MIN, f64::max),
            );
            lines.push((
                at + along,
                format!(
                    "FACE {target} j{join} {:7.1} {left:6.1} y {low:.1}..{high:.1} {:?} kind {:02x} pic {}({}) over {}({}) sw {:04x} light {:?}/{:?} flat {:.2} {}",
                    at + along,
                    info.class,
                    f[0],
                    texture_of(f),
                    number(texture_of(f)),
                    second_texture_of(f),
                    number(second_texture_of(f)),
                    switches(f),
                    &f[0x14..0x18],
                    &f[0x28..0x2C],
                    info.flatness.unwrap_or(-1.0),
                    f[0x20..0x30]
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>(),
                ),
            ));
        }
        at += 1.0;
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, line) in lines {
        println!("{line}");
    }
}

/// The surface letters by kind (the texture records' surface bytes).
const SURFACE_LETTERS: &[u8; 16] = b".TGMSWDgrICsX???";

/// AUDIT: for each join a map of the ground's surfaces (the game's own records of each picture's
/// four cells) across the road, a line each 8 m from 120 m inside the stage before to 120 m inside
/// the stage after, with the picture under the route's middle.
fn audit(
    files: &mut Files,
    built: &rc2k_joined::Built,
    image: &CourseImage,
    frame: &rc2k_joined::join_frame::RouteFrame,
    target: &str,
) {
    use rc2k_joined::course::{switches, texture_of};
    let read = |files: &mut Files, key: &str| files.read(key).unwrap();
    let (a, m, b) = (
        read(files, "files/a/textinfo"),
        read(files, "files/m/markinfo"),
        read(files, "files/b/textinfo"),
    );
    let kinds = rc2k_joined::land_pictures::KindRecords::of_files(&a, &m, &b);
    let offset: usize = std::env::var("AUDIT_AT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0x20);
    let letter = |face: usize, second: bool| -> char {
        let f = &image.faces[face];
        let entry = if second {
            rc2k_joined::course::second_texture_of(f) as usize
        } else {
            texture_of(f) as usize
        };
        if second && entry == 0 {
            return '.';
        }
        let own = built
            .texture_records
            .iter()
            .find(|(e, _)| *e as usize == entry);
        let record: Option<Vec<u8>> = match own {
            Some((_, r)) => Some(r.to_vec()),
            None => built
                .textures
                .get(entry)
                .and_then(|t| kinds.record(t.number))
                .map(|r| r.to_vec()),
        };
        let Some(record) = record else { return '?' };
        let cells = &record[offset..offset + 4];
        let first = SURFACE_LETTERS[usize::from(cells[0] & 0xF)] as char;
        if cells.iter().all(|c| c & 0xF == cells[0] & 0xF) {
            first
        } else {
            '+'
        }
    };
    if std::env::var_os("AUDIT_DUMP").is_some() {
        for (n, t) in built.textures.iter().enumerate().take(70) {
            let hex: String = kinds
                .record(t.number)
                .map(|r| r.iter().map(|b| format!("{b:02x}")).collect())
                .unwrap_or_default();
            println!("DUMP {n} {} {hex}", t.number);
        }
    }
    let joins: Vec<[u32; 2]> = frame.joins().collect();
    for (join, stages) in joins.iter().enumerate() {
        let (from, to) = frame.ends(join).unwrap();
        let total = to - from;
        println!(
            "AUDIT {target} join {join} {}-{} {total:.0} m",
            stages[0], stages[1]
        );
        let mut at = -120.0;
        while at <= total + 120.0 {
            let ((x, z), _, (lx, lz)) = frame.point_at(join, at).unwrap();
            let near = inspect::faces_near(image, (x, z), 40.0);
            let top = inspect::ground_under(image, &near, [x, 1.0e6, z], None);
            let y = top.map_or(1.0e6, |(y, _)| y + 12.0);
            let mut row = String::new();
            let mut over = String::new();
            for l in (-18..=18).rev() {
                let (px, pz) = (x + lx * f64::from(l), z + lz * f64::from(l));
                let found = inspect::ground_under(image, &near, [px, y, pz], None);
                row.push(found.map_or(' ', |(_, face)| letter(face, false)));
                over.push(found.map_or(' ', |(_, face)| letter(face, true)));
                if l == 1 || l == 0 {
                    row.push('|');
                    over.push('|');
                }
            }
            let mid = top.map(|(_, face)| {
                let f = &image.faces[face];
                format!(
                    "{:x}:{}{}{}",
                    f[0],
                    texture_of(f),
                    if f[0x21] != 0 { "*" } else { "" },
                    if switches(f) & 0x80 != 0 { "!" } else { "" }
                )
            });
            println!("AUDIT {at:6.0} {row} {over} {}", mid.unwrap_or_default());
            at += 8.0;
        }
    }
}

/// SLITS: at each join's two ends, every end of a stage's tall wall (3.5 m or more) within 6 m
/// before the line that no wall of the stage goes on from towards the road, with how far (on
/// the plan) the nearest wall of the builder's stands from it: a gap is a slit the sky shows
/// through. Each line: the end's metres before the line, to the left and its height, the gap.
fn slits(
    image: &CourseImage,
    frame: &rc2k_joined::join_frame::RouteFrame,
    target: &str,
    joins: &[[u32; 2]],
) {
    for (join, stages) in joins.iter().enumerate() {
        let (from, to) = frame.ends(join).unwrap();
        for (name, at, sign) in [("start", 0.0, 1.0), ("end", to - from, -1.0)] {
            let ((x, z), (dx, dz), (lx, lz)) = frame.point_at(join, at).unwrap();
            // A place as metres on towards the road and to the left.
            let place = |c: [f64; 3]| {
                let (rx, rz) = (c[0] - x, c[2] - z);
                (sign * (rx * dx + rz * dz), rx * lx + rz * lz)
            };
            // The feet of the tall upright faces near the line: their two ends, top, and whose.
            let mut feet: Vec<([[f64; 3]; 2], f64, bool)> = Vec::new();
            for index in inspect::faces_near(image, (x, z), 80.0) {
                let Some(info) = inspect::describe(image, &image.origin, index) else {
                    continue;
                };
                if info.corners.len() != 4 || info.flatness.is_none_or(|f| f > 0.5) {
                    continue;
                }
                let mut c = info.corners.clone();
                c.sort_by(|a, b| a[1].total_cmp(&b[1]));
                let tall = c[3][1] - c[0][1];
                let made = info.origin.is_none();
                if tall < if made { 2.0 } else { 3.5 } {
                    continue;
                }
                feet.push(([c[0], c[1]], c[3][1], made));
            }
            let near = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).hypot(a[2] - b[2]);
            for (ends, top, made) in &feet {
                if *made {
                    continue;
                }
                for k in 0..2 {
                    let (end, other) = (ends[k], ends[1 - k]);
                    let (on, left) = place(end);
                    if !(-6.0..=0.3).contains(&on) || left.abs() > 60.0 || place(other).0 > on {
                        continue;
                    }
                    // No wall of the stage goes on from here towards the road.
                    let goes_on = feet.iter().any(|(e, _, m)| {
                        !*m && (0..2)
                            .any(|j| near(e[j], end) < 0.15 && place(e[1 - j]).0 > on + 0.3)
                    });
                    if goes_on {
                        continue;
                    }
                    let gap = (feet.iter().filter(|f| f.2))
                        .map(|(e, _, _)| {
                            let (ax, az) = (e[1][0] - e[0][0], e[1][2] - e[0][2]);
                            let t = (((end[0] - e[0][0]) * ax + (end[2] - e[0][2]) * az)
                                / (ax * ax + az * az).max(1e-9))
                            .clamp(0.0, 1.0);
                            (end[0] - e[0][0] - ax * t).hypot(end[2] - e[0][2] - az * t)
                        })
                        .fold(f64::MAX, f64::min);
                    println!(
                        "SLIT {target} {join} {}-{} {name} on {on:.1} left {left:.1} tall {:.1} gap {}",
                        stages[0],
                        stages[1],
                        top - end[1],
                        if gap > 100.0 {
                            "none".to_owned()
                        } else {
                            format!("{gap:.1}")
                        },
                    );
                }
            }
        }
    }
}

/// GAPS: along each join (and 12 m into the stages), every end of a run of walls that a car
/// could pass: an end of the builder's wall, or of a stage's within 12 m of the join, where
/// what stands there (a metre or more over the ground) stops, with how far (on the plan) the
/// nearest other standing face is. Each line: the end's metres along the join, to the left,
/// whose it is, the gap ("open": none within 30 m).
fn gaps(
    image: &CourseImage,
    frame: &rc2k_joined::join_frame::RouteFrame,
    target: &str,
    joins: &[[u32; 2]],
) {
    const STANDS: f64 = 1.0;
    for (join, stages) in joins.iter().enumerate() {
        let (from, to) = frame.ends(join).unwrap();
        let total = to - from;
        let mut near: Vec<usize> = Vec::new();
        let mut at = -20.0;
        while at <= total + 20.0 {
            let ((x, z), _, _) = frame.point_at(join, at).unwrap();
            near.extend(inspect::faces_near(image, (x, z), 75.0));
            at += 40.0;
        }
        near.sort_unstable();
        near.dedup();
        // The standing stretches: two plan ends, and whether the builder's.
        let mut stand: Vec<([[f64; 2]; 2], bool)> = Vec::new();
        for &index in &near {
            let Some(info) = inspect::describe(image, &image.origin, index) else {
                continue;
            };
            if info.corners.len() != 4 || info.flatness.is_none_or(|f| f > 0.5) {
                continue;
            }
            let mut c = info.corners.clone();
            c.sort_by(|a, b| a[1].total_cmp(&b[1]));
            let (a, b) = (c[0], c[1]);
            if (a[0] - b[0]).hypot(a[2] - b[2]) < 0.5 {
                continue;
            }
            // The top over each end of the foot.
            let top = |f: [f64; 3]| {
                let d = |t: [f64; 3]| (t[0] - f[0]).hypot(t[2] - f[2]);
                if d(c[2]) <= d(c[3]) { c[2][1] } else { c[3][1] }
            };
            let ground = |f: [f64; 3]| {
                let around = inspect::faces_near(image, (f[0], f[2]), 20.0);
                inspect::ground_below(image, &around, [f[0], 1.0e6, f[2]], None).unwrap_or(f[1])
            };
            let (ga, gb) = (ground(a), ground(b));
            if a[1] - ga > 1.5 && b[1] - gb > 1.5 {
                continue;
            }
            let (ca, cb) = (top(a) - ga - STANDS, top(b) - gb - STANDS);
            if ca < 0.0 && cb < 0.0 {
                continue;
            }
            // The part of the foot over which the face stands.
            let (ta, tb) = if ca < 0.0 {
                (ca / (ca - cb), 1.0)
            } else if cb < 0.0 {
                (0.0, ca / (ca - cb))
            } else {
                (0.0, 1.0)
            };
            let on = |t: f64| [a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t];
            stand.push(([on(ta), on(tb)], info.origin.is_none()));
        }
        let apart = |p: [f64; 2], s: &[[f64; 2]; 2]| {
            let (ax, az) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
            let t = (((p[0] - s[0][0]) * ax + (p[1] - s[0][1]) * az)
                / (ax * ax + az * az).max(1e-9))
            .clamp(0.0, 1.0);
            (p[0] - s[0][0] - ax * t).hypot(p[1] - s[0][1] - az * t)
        };
        let mut seen: Vec<[f64; 2]> = Vec::new();
        for (n, (ends, made)) in stand.iter().enumerate() {
            for k in 0..2 {
                let p = ends[k];
                let Some(place) = frame.locate((p[0], p[1])) else {
                    continue;
                };
                if place.join != join || place.side.abs() > 45.0 {
                    continue;
                }
                let within = if *made { 0.0 } else { 12.0 };
                if place.at < -12.0 || place.to_second < -12.0 {
                    continue;
                }
                if !*made && place.at > within && place.to_second > within {
                    continue;
                }
                // The nearest other standing stretch that is not this one drawn again.
                let gap = (stand.iter().enumerate())
                    .filter(|&(m, (other, _))| {
                        m != n
                            && !(0..2)
                                .all(|j| apart(other[j], ends) < 0.3 && apart(ends[j], other) < 0.3)
                    })
                    .map(|(_, (other, _))| apart(p, other))
                    .fold(f64::MAX, f64::min);
                if gap < 1.8 || seen.iter().any(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < 0.5) {
                    continue;
                }
                seen.push(p);
                println!(
                    "GAP {target} {join} {}-{} at {:.0} of {total:.0} left {:.1} {} gap {}",
                    stages[0],
                    stages[1],
                    place.at,
                    place.side,
                    if *made { "made" } else { "stage" },
                    if gap > 30.0 {
                        "open".to_owned()
                    } else {
                        format!("{gap:.1}")
                    },
                );
            }
        }
    }
}
