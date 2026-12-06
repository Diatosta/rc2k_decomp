//! The built rally kept as a file: its key (a hash of everything the build reads) and the file's
//! format. A start that finds a file made from the same inputs reads the rally from it instead of
//! building it again; any change to an input changes the key, so the file is then not used (and is
//! written again after the build).
//!
//! The file is: a header (magic, format number, the key, the payload's length and hash) and the
//! payload, the rally's parts as little-endian numbers and length-prefixed lists. Every read is
//! bounded: a short, damaged, altered or other-version file is refused with its reason (`CacheError`),
//! and the caller builds the rally instead.
//!
//! The build also reads the object models' files (for how far each model reaches); the key cannot
//! hold those without reading them all, so the file lists the reaches the build used, and the
//! reader checks that each is still what the model's file gives (`Entry::reaches`).

use super::blend::{Frame, Part, Sheet, Texture};
use super::camera;
use super::course::{Origin, Packed};
use super::entries::TextureEntry;
use super::layout::Placement;
use super::prefs::{ExtraPicture, MergeReport, PictureList};
use super::rally_map::RallyMap;
use super::stage_map::TileMap;
use super::{
    Built, Direction, EndReport, Report, RoadReport, Role, Section, StageFiles, StageReport,
    TimedPlace,
};
use crate::game::KIND_RECORD;

/// A hash of the crate's source files, made when it is built: any change to the crate (the
/// builder and everything it calls included) is another hash, so a kept build made by other code
/// is never used.
pub const SOURCE_HASH: &str = env!("RC2K_JOINED_SOURCE_HASH");

/// The file's format number: bumped when this module's layout changes.
const FORMAT: u32 = 4;

/// The file's first bytes.
const MAGIC: &[u8; 8] = b"RC2KCONN";

/// The header's size: magic, format, key, payload length, payload hash.
const HEADER: usize = 8 + 4 + KEY_BYTES + 8 + KEY_BYTES;

/// The bytes of a key (and of the payload's hash).
pub const KEY_BYTES: usize = 16;

/// A hash of what a build reads.
pub type Key = [u8; KEY_BYTES];

/// The extension of a cache file.
pub const EXTENSION: &str = "rcc";

/// The rallies the game has, by their tens digit.
const RALLIES: [u32; 6] = [2, 3, 4, 5, 6, 7];

/// The most files kept: a file for each of the six rallies and the two directions.
pub const MOST_FILES: usize = 12;

/// Why a cache file is not used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheError(pub String);

impl CacheError {
    fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

impl std::fmt::Display for CacheError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// What the build read, apart from the object models' files.
pub struct Inputs<'a> {
    pub files: &'a [StageFiles],
    pub texture_info: &'a [u8],
    pub direction: Direction,
    /// The joins text in force.
    pub joins: &'a str,
    /// The game's own version.
    pub program: &'a str,
    /// `SOURCE_HASH` (a field so that a test can change it).
    pub source: &'a str,
}

/// The hash of everything the build reads. Each part is preceded by its length, so that no two
/// inputs hash the same by moving bytes from one part to the next.
pub fn key(inputs: &Inputs) -> Key {
    let mut hash = Fnv::new();
    hash.part(inputs.source.as_bytes());
    hash.part(&FORMAT.to_le_bytes());
    hash.part(inputs.program.as_bytes());
    hash.part(&[inputs.direction.number() as u8]);
    hash.part(inputs.joins.as_bytes());
    hash.part(inputs.texture_info);
    hash.part(&(inputs.files.len() as u64).to_le_bytes());
    for file in inputs.files {
        hash.part(&file.number.to_le_bytes());
        hash.part(&file.course);
        hash.part(&file.prefs);
        hash.part(&file.map);
    }
    hash.finish()
}

/// FNV-1a over 128 bits (a hash to tell inputs apart, not to resist an attack).
struct Fnv(u128);

impl Fnv {
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

    fn new() -> Self {
        Self(Self::OFFSET)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u128::from(b)).wrapping_mul(Self::PRIME);
        }
    }

    fn part(&mut self, bytes: &[u8]) {
        self.bytes(&(bytes.len() as u64).to_le_bytes());
        self.bytes(bytes);
    }

    fn finish(&self) -> Key {
        self.0.to_le_bytes()
    }
}

fn hash_of(bytes: &[u8]) -> Key {
    let mut hash = Fnv::new();
    hash.bytes(bytes);
    hash.finish()
}

/// The name of the file kept for a rally (its tens digit) and way.
pub fn file_name(rally: u32, direction: Direction) -> String {
    let way = match direction {
        Direction::Forward => "forward",
        Direction::Backward => "backward",
    };
    format!("rally{rally}_{way}.{EXTENSION}")
}

/// Whether a file of the cache's folder is one the cache keeps: the name of one of the rallies'
/// files (`file_name`). Anything else with the cache's extension, or a half-written file's, is
/// an old file to be removed.
pub fn is_kept_name(name: &str) -> bool {
    RALLIES.into_iter().any(|rally| {
        [Direction::Forward, Direction::Backward]
            .into_iter()
            .any(|d| file_name(rally, d) == name)
    })
}

/// Whether a file of the cache's folder is the cache's own (kept or old) and not something else
/// that was put there.
pub fn is_cache_file(name: &str) -> bool {
    name.ends_with(&format!(".{EXTENSION}")) || name.ends_with(&format!(".{EXTENSION}.tmp"))
}

/// A rally read from a file, with the reaches the build had of the object models.
pub struct Entry {
    pub built: Built,
    /// (object kind, reach in metres) of every model the build asked for.
    pub reaches: Vec<(u32, f64)>,
}

/// The file's bytes for a rally built from inputs with `key`, the build having used `reaches`.
pub fn encode(key: &Key, built: &Built, reaches: &[(u32, f64)]) -> Vec<u8> {
    let mut payload = Writer::default();
    payload.list(reaches, |w, &(kind, reach)| {
        w.u32(kind);
        w.f64(reach);
    });
    write_built(&mut payload, built);
    let payload = payload.0;
    let mut file = Vec::with_capacity(HEADER + payload.len());
    file.extend_from_slice(MAGIC);
    file.extend_from_slice(&FORMAT.to_le_bytes());
    file.extend_from_slice(key);
    file.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    file.extend_from_slice(&hash_of(&payload));
    file.extend_from_slice(&payload);
    file
}

/// The rally in a file made for inputs with `key`. Refused: a file that is short, is not a cache
/// file, is of another format, was made from other inputs, or is damaged.
pub fn decode(file: &[u8], key: &Key) -> Result<Entry, CacheError> {
    if file.len() < HEADER {
        return Err(CacheError::new(format!(
            "the file is {} bytes, shorter than its {HEADER}-byte header",
            file.len()
        )));
    }
    if &file[..8] != MAGIC {
        return Err(CacheError::new("the file is not a connected-rally cache"));
    }
    let format = u32::from_le_bytes(file[8..12].try_into().unwrap_or_default());
    if format != FORMAT {
        return Err(CacheError::new(format!(
            "the file is of format {format}, this game reads {FORMAT}"
        )));
    }
    if file[12..12 + KEY_BYTES] != key[..] {
        return Err(CacheError::new(
            "the file was made from other inputs (stage files, joins, direction or version)",
        ));
    }
    let at = 12 + KEY_BYTES;
    let length = u64::from_le_bytes(file[at..at + 8].try_into().unwrap_or_default());
    let payload = &file[HEADER..];
    if length != payload.len() as u64 {
        return Err(CacheError::new(format!(
            "the file holds {} bytes after its header, its header says {length}",
            payload.len()
        )));
    }
    if file[at + 8..HEADER] != hash_of(payload)[..] {
        return Err(CacheError::new("the file's contents are damaged"));
    }
    let mut reader = Reader(payload);
    let reaches = reader.list(|r| Ok((r.u32()?, r.f64()?)))?;
    let built = read_built(&mut reader)?;
    if !reader.0.is_empty() {
        return Err(CacheError::new(format!(
            "{} bytes follow the rally's parts",
            reader.0.len()
        )));
    }
    Ok(Entry { built, reaches })
}

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn bool(&mut self, v: bool) {
        self.u8(u8::from(v));
    }

    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn usize(&mut self, v: usize) {
        self.u64(v as u64);
    }

    fn f64(&mut self, v: f64) {
        self.u64(v.to_bits());
    }

    fn bytes(&mut self, v: &[u8]) {
        self.usize(v.len());
        self.0.extend_from_slice(v);
    }

    fn str(&mut self, v: &str) {
        self.bytes(v.as_bytes());
    }

    fn option<T>(&mut self, v: &Option<T>, mut put: impl FnMut(&mut Self, &T)) {
        self.bool(v.is_some());
        if let Some(v) = v {
            put(self, v);
        }
    }

    fn list<T>(&mut self, v: &[T], mut put: impl FnMut(&mut Self, &T)) {
        self.usize(v.len());
        for item in v {
            put(self, item);
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], CacheError> {
        if n > self.0.len() {
            return Err(CacheError::new("the file ends inside a part of the rally"));
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], CacheError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, CacheError> {
        Ok(self.take(1)?[0])
    }

    fn bool(&mut self) -> Result<bool, CacheError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(CacheError::new(format!("a flag of {other}"))),
        }
    }

    fn u32(&mut self) -> Result<u32, CacheError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn i32(&mut self) -> Result<i32, CacheError> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, CacheError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    fn usize(&mut self) -> Result<usize, CacheError> {
        usize::try_from(self.u64()?).map_err(|_| CacheError::new("a number too large"))
    }

    fn f64(&mut self) -> Result<f64, CacheError> {
        Ok(f64::from_bits(self.u64()?))
    }

    fn bytes(&mut self) -> Result<Vec<u8>, CacheError> {
        let n = self.usize()?;
        Ok(self.take(n)?.to_vec())
    }

    fn str(&mut self) -> Result<String, CacheError> {
        String::from_utf8(self.bytes()?).map_err(|_| CacheError::new("text that is not UTF-8"))
    }

    fn option<T>(
        &mut self,
        mut get: impl FnMut(&mut Self) -> Result<T, CacheError>,
    ) -> Result<Option<T>, CacheError> {
        if self.bool()? {
            get(self).map(Some)
        } else {
            Ok(None)
        }
    }

    /// A list; its length is checked against what is left, as every item takes a byte at least.
    fn list<T>(
        &mut self,
        mut get: impl FnMut(&mut Self) -> Result<T, CacheError>,
    ) -> Result<Vec<T>, CacheError> {
        let n = self.usize()?;
        if n > self.0.len() {
            return Err(CacheError::new(format!(
                "a list of {n} items with {} bytes left",
                self.0.len()
            )));
        }
        (0..n).map(|_| get(self)).collect()
    }
}

fn write_built(w: &mut Writer, built: &Built) {
    // Destructured whole: a part added to `Built` does not compile until it is kept here (and
    // `FORMAT` is bumped for that).
    let Built {
        course,
        prefs,
        textures,
        sections,
        stage_ranges,
        extra_slots,
        extra_pictures,
        sheets,
        info_records,
        map,
        report,
    } = built;
    let Packed {
        header,
        records,
        faces,
        points,
        origins,
    } = course;
    w.0.extend_from_slice(header);
    w.bytes(records);
    w.bytes(faces);
    w.bytes(points);
    w.list(origins, |w, o| {
        w.option(o, |w, &Origin { stage, face, kind }| {
            w.u32(stage);
            w.u32(face);
            w.0.push(kind);
        });
    });
    w.bytes(prefs);
    w.list(textures, |w, t| {
        let TextureEntry {
            number,
            tint,
            speed,
            frames,
        } = t;
        w.u32(*number);
        w.u32(*tint);
        w.0.extend_from_slice(&speed.to_le_bytes());
        for frame in frames {
            w.0.extend_from_slice(&frame.to_le_bytes());
        }
    });
    w.list(sections, |w, section| {
        w.bytes(&section.prefs);
        w.u32(section.sky_slot);
    });
    w.list(stage_ranges, |w, &(a, b)| {
        w.u32(a);
        w.u32(b);
    });
    w.list(extra_slots, |w, &(a, b)| {
        w.u32(a);
        w.u32(b);
    });
    w.list(extra_pictures, |w, p| {
        w.u32(p.picture);
        w.u8(match p.list {
            PictureList::Objects => 0,
            PictureList::Faces => 1,
            PictureList::Sky => 2,
        });
    });
    w.list(sheets, |w, sheet| {
        w.u32(sheet.picture);
        w.u32(sheet.weight);
        w.list(&sheet.parts, |w, part| {
            write_texture(w, &part.first);
            write_texture(w, &part.second);
            w.0.extend_from_slice(&part.turn);
            w.usize(part.at.0);
            w.usize(part.at.1);
        });
    });
    w.list(info_records, |w, (number, record)| {
        w.u32(*number);
        w.0.extend_from_slice(record);
    });
    w.option(map, |w, map| {
        let RallyMap {
            table,
            places,
            lines,
        } = map;
        let TileMap {
            width,
            height,
            words,
            pixels,
        } = table;
        w.usize(*width);
        w.usize(*height);
        w.list(words, |w, &v| w.u32(v));
        w.list(pixels, |w, p| w.0.extend_from_slice(p));
        w.list(places, |w, &(n, at)| {
            w.usize(n);
            w.0.extend_from_slice(&at[0].to_le_bytes());
            w.0.extend_from_slice(&at[1].to_le_bytes());
        });
        w.list(lines, |w, line| w.str(line));
    });
    write_report(w, report);
}

fn write_texture(w: &mut Writer, t: &Texture) {
    let Texture { picture, frame } = t;
    let Frame {
        u0,
        v0,
        du,
        dv,
        swap,
    } = frame;
    w.u32(*picture);
    for v in [u0, v0, du, dv] {
        w.i32(*v);
    }
    w.bool(*swap);
}

fn write_report(w: &mut Writer, report: &Report) {
    let Report {
        direction,
        stages,
        roads,
        merge,
        timed,
        checkpoints,
        faces,
        points,
        records,
        textures,
        walls_cleared,
        finish_calls_dropped,
        marks_cleared,
        swapped_faces,
        fade_sheets,
        map_refused,
        edits,
        welded_points,
        floating_walls,
        cameras,
        edit_notes,
    } = report;
    w.u8(direction.number() as u8);
    w.list(stages, |w, s| {
        let StageReport {
            number,
            placement,
            first_checkpoint,
            last_checkpoint,
        } = s;
        let Placement {
            turns,
            cells_x,
            cells_z,
            up,
        } = placement;
        w.u32(*number);
        w.u32(*turns);
        w.i32(*cells_x);
        w.i32(*cells_z);
        w.i32(*up);
        w.usize(*first_checkpoint);
        w.usize(*last_checkpoint);
    });
    w.list(roads, |w, r| {
        let RoadReport {
            from,
            to,
            length,
            checkpoints,
            faces,
            objects,
            from_look,
            to_look,
            entries,
            fade_pairs,
            fade_entries,
            fade_sheets,
            fade_steps,
            ends,
        } = r;
        w.u32(*from);
        w.u32(*to);
        w.f64(*length);
        w.usize(*checkpoints);
        w.usize(*faces);
        w.usize(*objects);
        w.str(from_look);
        w.str(to_look);
        for v in [entries, fade_pairs, fade_entries, fade_sheets, fade_steps] {
            w.usize(*v);
        }
        for end in ends {
            let EndReport { steps, pairs, why } = end;
            w.usize(*steps);
            w.usize(*pairs);
            w.option(why, |w, why| w.str(why));
        }
    });
    let MergeReport {
        pictures_held,
        pictures_extra,
        kinds,
        slots_beyond,
        kinds_left_out,
        markers_left_out,
        left_out,
        textures_used,
    } = merge;
    for v in [
        pictures_held,
        pictures_extra,
        kinds,
        slots_beyond,
        kinds_left_out,
        markers_left_out,
    ] {
        w.usize(*v);
    }
    w.list(left_out, |w, &(a, b)| {
        w.u32(a);
        w.usize(b);
    });
    w.list(textures_used, |w, &(a, b)| {
        w.u32(a);
        w.usize(b);
    });
    w.list(timed, |w, t| {
        w.u32(t.stage);
        w.u8(match t.role {
            Role::Mark => 0,
            Role::Start => 1,
            Role::Split => 2,
            Role::Finish => 3,
        });
        w.usize(t.checkpoint);
    });
    for v in [
        checkpoints,
        faces,
        points,
        records,
        textures,
        walls_cleared,
        finish_calls_dropped,
        marks_cleared,
        swapped_faces,
        fade_sheets,
        edits,
        welded_points,
        floating_walls,
    ] {
        w.usize(*v);
    }
    w.option(map_refused, |w, why| w.str(why));
    w.usize(cameras.trimmed);
    w.list(&cameras.roads, |w, road| {
        for set in road {
            for v in [set.added, set.removed, set.unseen] {
                w.usize(v);
            }
        }
    });
    w.list(edit_notes, |w, note| w.str(note));
}

fn read_built(r: &mut Reader) -> Result<Built, CacheError> {
    let header = r.array()?;
    let records = r.bytes()?;
    let faces = r.bytes()?;
    let points = r.bytes()?;
    let origins = r.list(|r| {
        r.option(|r| {
            Ok(Origin {
                stage: r.u32()?,
                face: r.u32()?,
                kind: r.u8()?,
            })
        })
    })?;
    let course = Packed {
        header,
        records,
        faces,
        points,
        origins,
    };
    let prefs = r.bytes()?;
    let textures = r.list(|r| {
        Ok(TextureEntry {
            number: r.u32()?,
            tint: r.u32()?,
            speed: u16::from_le_bytes(r.array()?),
            frames: {
                let mut frames = [0u16; 8];
                for frame in &mut frames {
                    *frame = u16::from_le_bytes(r.array()?);
                }
                frames
            },
        })
    })?;
    let sections = r.list(|r| {
        Ok(Section {
            prefs: r.bytes()?,
            sky_slot: r.u32()?,
        })
    })?;
    let stage_ranges = r.list(|r| Ok((r.u32()?, r.u32()?)))?;
    let extra_slots = r.list(|r| Ok((r.u32()?, r.u32()?)))?;
    let extra_pictures = r.list(|r| {
        let picture = r.u32()?;
        let list = match r.u8()? {
            0 => PictureList::Objects,
            1 => PictureList::Faces,
            2 => PictureList::Sky,
            other => return Err(CacheError::new(format!("a picture list of {other}"))),
        };
        Ok(ExtraPicture { picture, list })
    })?;
    let sheets = r.list(|r| {
        Ok(Sheet {
            picture: r.u32()?,
            weight: r.u32()?,
            parts: r.list(|r| {
                Ok(Part {
                    first: read_texture(r)?,
                    second: read_texture(r)?,
                    turn: r.array()?,
                    at: (r.usize()?, r.usize()?),
                })
            })?,
        })
    })?;
    let info_records = r.list(|r| Ok((r.u32()?, r.array::<KIND_RECORD>()?)))?;
    let map = r.option(|r| {
        let table = TileMap {
            width: r.usize()?,
            height: r.usize()?,
            words: r.list(Reader::u32)?,
            pixels: r.list(Reader::array)?,
        };
        let places = r.list(|r| {
            let n = r.usize()?;
            let x = u16::from_le_bytes(r.array()?);
            let y = u16::from_le_bytes(r.array()?);
            Ok((n, [x, y]))
        })?;
        let lines = r.list(Reader::str)?;
        Ok(RallyMap {
            table,
            places,
            lines,
        })
    })?;
    let report = read_report(r)?;
    Ok(Built {
        course,
        prefs,
        textures,
        sections,
        stage_ranges,
        extra_slots,
        extra_pictures,
        sheets,
        info_records,
        map,
        report,
    })
}

fn read_texture(r: &mut Reader) -> Result<Texture, CacheError> {
    Ok(Texture {
        picture: r.u32()?,
        frame: Frame {
            u0: r.i32()?,
            v0: r.i32()?,
            du: r.i32()?,
            dv: r.i32()?,
            swap: r.bool()?,
        },
    })
}

fn read_report(r: &mut Reader) -> Result<Report, CacheError> {
    let direction = match r.u8()? {
        0 => Direction::Forward,
        1 => Direction::Backward,
        other => return Err(CacheError::new(format!("a direction of {other}"))),
    };
    let stages = r.list(|r| {
        Ok(StageReport {
            number: r.u32()?,
            placement: Placement {
                turns: r.u32()?,
                cells_x: r.i32()?,
                cells_z: r.i32()?,
                up: r.i32()?,
            },
            first_checkpoint: r.usize()?,
            last_checkpoint: r.usize()?,
        })
    })?;
    let roads = r.list(|r| {
        let from = r.u32()?;
        let to = r.u32()?;
        let length = r.f64()?;
        let checkpoints = r.usize()?;
        let faces = r.usize()?;
        let objects = r.usize()?;
        let from_look = r.str()?;
        let to_look = r.str()?;
        let entries = r.usize()?;
        let fade_pairs = r.usize()?;
        let fade_entries = r.usize()?;
        let fade_sheets = r.usize()?;
        let fade_steps = r.usize()?;
        let end = |r: &mut Reader| {
            Ok::<_, CacheError>(EndReport {
                steps: r.usize()?,
                pairs: r.usize()?,
                why: r.option(Reader::str)?,
            })
        };
        let ends = [end(r)?, end(r)?];
        Ok(RoadReport {
            from,
            to,
            length,
            checkpoints,
            faces,
            objects,
            from_look,
            to_look,
            entries,
            fade_pairs,
            fade_entries,
            fade_sheets,
            fade_steps,
            ends,
        })
    })?;
    let merge = MergeReport {
        pictures_held: r.usize()?,
        pictures_extra: r.usize()?,
        kinds: r.usize()?,
        slots_beyond: r.usize()?,
        kinds_left_out: r.usize()?,
        markers_left_out: r.usize()?,
        left_out: r.list(|r| Ok((r.u32()?, r.usize()?)))?,
        textures_used: r.list(|r| Ok((r.u32()?, r.usize()?)))?,
    };
    let timed = r.list(|r| {
        let stage = r.u32()?;
        let role = match r.u8()? {
            0 => Role::Mark,
            1 => Role::Start,
            2 => Role::Split,
            3 => Role::Finish,
            other => return Err(CacheError::new(format!("a place role of {other}"))),
        };
        Ok(TimedPlace {
            stage,
            role,
            checkpoint: r.usize()?,
        })
    })?;
    let checkpoints = r.usize()?;
    let faces = r.usize()?;
    let points = r.usize()?;
    let records = r.usize()?;
    let textures = r.usize()?;
    let walls_cleared = r.usize()?;
    let finish_calls_dropped = r.usize()?;
    let marks_cleared = r.usize()?;
    let swapped_faces = r.usize()?;
    let fade_sheets = r.usize()?;
    let edits = r.usize()?;
    let welded_points = r.usize()?;
    let floating_walls = r.usize()?;
    let map_refused = r.option(Reader::str)?;
    let cameras = camera::Report {
        trimmed: r.usize()?,
        roads: r.list(|r| {
            let mut road = [camera::SetReport::default(); 2];
            for set in &mut road {
                *set = camera::SetReport {
                    added: r.usize()?,
                    removed: r.usize()?,
                    unseen: r.usize()?,
                };
            }
            Ok(road)
        })?,
    };
    let edit_notes = r.list(Reader::str)?;
    Ok(Report {
        direction,
        stages,
        roads,
        merge,
        timed,
        checkpoints,
        faces,
        points,
        records,
        textures,
        walls_cleared,
        finish_calls_dropped,
        marks_cleared,
        swapped_faces,
        fade_sheets,
        map_refused,
        edits,
        welded_points,
        floating_walls,
        cameras,
        edit_notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (Vec<StageFiles>, Vec<u8>) {
        super::super::tests::sample_rally()
    }

    fn built_of(files: &[StageFiles], info: &[u8]) -> Built {
        super::super::build_rally(
            files,
            info,
            Direction::Forward,
            "",
            &super::super::tests::flat(files),
        )
        .unwrap()
    }

    fn inputs<'a>(files: &'a [StageFiles], info: &'a [u8], joins: &'a str) -> Inputs<'a> {
        Inputs {
            files,
            texture_info: info,
            direction: Direction::Forward,
            joins,
            program: "1.0",
            source: SOURCE_HASH,
        }
    }

    #[test]
    fn a_built_rally_is_read_back_as_it_was() {
        let (files, info) = sample();
        let built = built_of(&files, &info);
        let key = key(&inputs(&files, &info, ""));
        let reaches = [(6, 2.0), (7, 3.5)];
        let file = encode(&key, &built, &reaches);
        let entry = decode(&file, &key).unwrap();
        assert_eq!(format!("{:?}", entry.built), format!("{built:?}"));
        assert_eq!(entry.reaches, reaches);
        assert_eq!(entry.built.course.file(), built.course.file());
    }

    #[test]
    fn a_map_and_a_refusal_survive_the_file() {
        let (files, info) = sample();
        let mut built = built_of(&files, &info);
        built.map = Some(RallyMap {
            table: TileMap {
                width: 2,
                height: 1,
                words: vec![0, 1],
                pixels: vec![[1, 2, 3], [4, 5, 6]],
            },
            places: vec![(3, [7, 8])],
            lines: vec!["a line".to_owned()],
        });
        built.report.map_refused = Some("why".to_owned());
        built.report.roads[0].ends[1].why = Some("a clean line".to_owned());
        let key = [9; KEY_BYTES];
        let entry = decode(&encode(&key, &built, &[]), &key).unwrap();
        assert_eq!(format!("{:?}", entry.built), format!("{built:?}"));
    }

    #[test]
    fn a_changed_input_changes_the_key() {
        let (files, info) = sample();
        let base = key(&inputs(&files, &info, ""));
        assert_eq!(base, key(&inputs(&files, &info, "")));
        assert_ne!(base, key(&inputs(&files, &info, "# a join")));
        let mut other_info = info.clone();
        other_info[0] ^= 1;
        assert_ne!(base, key(&inputs(&files, &other_info, "")));
        let mut other = Inputs {
            direction: Direction::Backward,
            ..inputs(&files, &info, "")
        };
        assert_ne!(base, key(&other));
        other = Inputs {
            program: "1.1",
            ..inputs(&files, &info, "")
        };
        assert_ne!(base, key(&other));
        other = Inputs {
            source: "another source hash",
            ..inputs(&files, &info, "")
        };
        assert_ne!(base, key(&other));
        for field in 0..4 {
            let mut changed = files.clone();
            match field {
                0 => changed[1].course[10] ^= 1,
                1 => changed[1].prefs[10] ^= 1,
                2 => changed[1].map.push(1),
                _ => changed[1].number += 1,
            }
            assert_ne!(base, key(&inputs(&changed, &info, "")), "field {field}");
        }
        // Bytes moved from one part to the next do not make the same key.
        let mut moved = files.clone();
        let byte = moved[0].course.pop().unwrap();
        moved[0].prefs.insert(0, byte);
        assert_ne!(base, key(&inputs(&moved, &info, "")));
    }

    #[test]
    fn a_file_that_cannot_be_used_says_why() {
        let (files, info) = sample();
        let built = built_of(&files, &info);
        let key = key(&inputs(&files, &info, ""));
        let file = encode(&key, &built, &[]);
        let why = |bytes: &[u8], key: &Key| decode(bytes, key).err().unwrap().0;

        assert!(why(&file[..HEADER - 1], &key).contains("shorter than"));
        assert!(why(&file[..file.len() - 1], &key).contains("header says"));
        let mut other = file.clone();
        other[0] = b'X';
        assert!(why(&other, &key).contains("not a connected-rally cache"));
        let mut other = file.clone();
        other[8] = FORMAT as u8 + 1;
        assert!(why(&other, &key).contains(&format!("format {}", FORMAT + 1)));
        let mut other_key = key;
        other_key[0] ^= 1;
        assert!(why(&file, &other_key).contains("other inputs"));
        let mut damaged = file.clone();
        let middle = HEADER + (file.len() - HEADER) / 2;
        damaged[middle] ^= 0x55;
        assert!(why(&damaged, &key).contains("damaged"));
        let mut longer = file.clone();
        longer.push(0);
        assert!(why(&longer, &key).contains("header says"));
    }

    /// A payload that passes the hash but whose parts are wrong is refused, not read past.
    #[test]
    fn a_payload_with_wrong_parts_is_refused() {
        let key = [1; KEY_BYTES];
        let seal = |payload: &[u8]| {
            let mut file = Vec::new();
            file.extend_from_slice(MAGIC);
            file.extend_from_slice(&FORMAT.to_le_bytes());
            file.extend_from_slice(&key);
            file.extend_from_slice(&(payload.len() as u64).to_le_bytes());
            file.extend_from_slice(&hash_of(payload));
            file.extend_from_slice(payload);
            file
        };
        let huge = u64::MAX.to_le_bytes();
        assert!(decode(&seal(&huge), &key).is_err());
        assert!(decode(&seal(&[]), &key).is_err());
        let mut few = Vec::new();
        few.extend_from_slice(&0u64.to_le_bytes());
        assert!(decode(&seal(&few), &key).is_err());
    }

    #[test]
    fn only_the_rallies_own_names_are_kept() {
        assert_eq!(file_name(4, Direction::Forward), "rally4_forward.rcc");
        assert!(is_kept_name("rally4_forward.rcc"));
        assert!(is_kept_name(&file_name(7, Direction::Backward)));
        assert!(!is_kept_name("rally4_forward.rcc.tmp"));
        assert!(!is_kept_name("old.rcc"));
        assert!(is_cache_file("old.rcc"));
        assert!(is_cache_file("rally4_forward.rcc.tmp"));
        assert!(!is_cache_file("notes.txt"));
        let all = RALLIES
            .into_iter()
            .flat_map(|r| [Direction::Forward, Direction::Backward].map(|d| file_name(r, d)))
            .count();
        assert_eq!(all, MOST_FILES);
    }
}
