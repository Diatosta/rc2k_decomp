//! The checks that make a folder in `mods` an accepted mod or a refused one, with the reason
//! in words. A refused mod is switched off whole: it is never half loaded, and its files are
//! not looked in.
//!
//! The folder is read by the program (`rc2k_decomp::mods`); this takes what it found.

use super::added::{self, Added};
use super::fingerprint::{Area, Fingerprint, combined, fingerprint, race_fingerprint};
use super::id::ModId;
use super::looks;
use super::manifest::Manifest;
use super::overlay::{ARCHIVE_ENDING, FOLDER, checked_key};
use super::rally::{CourseProgram, Place, Rally, id_of_key};
use super::stage::{self, StageDef};
use super::stage_faults;
use super::texts::{self, Texts};
use crate::programs::key::{Digest, ModuleHash};
use crate::programs::limits::MAX_MODULE_BYTES;
use crate::race::car_def::{CarFile, CarPatch, IconSpec, NewCar, Patched, stem_of_key};
use crate::race::car_media::CarMedia;
use crate::race::car_model::ModelSpec;
use rc2k_program::kind::Kind;

/// A mod that passed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accepted {
    pub manifest: Manifest,
    /// Whether the mod is a `.zip` and not a folder.
    pub archive: bool,
    /// The key of each file the mod holds, in the order of the folder; the files of its variants'
    /// folders are not among them (`variant_files`).
    pub keys: Vec<String>,
    /// The files of the variants' folders (`manifest.variants`), in the order of the folder.
    pub variant_files: Vec<VariantFile>,
    /// How many files of each kind the mod holds, the kinds in order (a variant's file is of
    /// the kind of the file it stands for).
    pub holds: Vec<(Area, usize)>,
    /// Of the files that decide play (those of every variant too, and the declaration of the
    /// settings that change play): the same whatever values the settings have.
    pub fingerprint: Fingerprint,
    /// Of the files that decide a race's times only (`Area::decides_times`: not the pictures a mod
    /// adds), with the variants and settings as for `fingerprint`: what the records of the mod's
    /// rallies were kept under before each stage had a key of its own (`record_keys`).
    pub race_fingerprint: Fingerprint,
    /// The files that decide a race's times, a hash for each piece of the mod they are part of,
    /// those of every variant too: what the keys of its stages' records are made of.
    pub race_pieces: Vec<(super::race_uses::Piece, Fingerprint)>,
    /// The rallies the mod adds (`rallies/<id>.toml`), in the order of their file names.
    pub rallies: Vec<Rally>,
    /// The stages the mod adds (`stages/<id>/`), in the order of their names.
    pub stages: Vec<StageDef>,
    /// The changes to the game's cars (`cars/<NN>.toml`) and to other mods' (`cars/<mod>/<car>.toml`),
    /// in the order of their file names.
    pub cars: Vec<CarPatch>,
    /// The cars the mod adds (`cars/<id>.toml`), in the order of their file names.
    pub new_cars: Vec<NewCar>,
    /// The programs the mod brings (`[[programs]]`), in the manifest's order.
    pub programs: Vec<Program>,
    /// The models and pictures the mod adds (`assets.toml`).
    pub added: Added,
    /// The mod's `lang/` files (none when it has none): what a program's `text:<key>` is read in.
    pub texts: Texts,
    /// The language the mod's texts are shown in for this player (none: the mod has no texts).
    pub shown_language: Option<texts::Shown>,
    /// What of the mod's files was left out, each with its file and the reason: things an edit
    /// left behind that no longer fit (a stage's times made for splits it no longer has). The
    /// mod is on without them, and the player is told.
    pub left_out: Vec<String>,
}

impl Accepted {
    /// The pieces of the mod's files (`race_uses`): what part of the game each decides, so a
    /// race that used none of them does not need the mod.
    pub fn pieces(&self) -> Vec<super::race_uses::Piece> {
        self.with_holding(super::race_uses::pieces_of)
    }

    /// The pieces with which the mod decides how a race made without it would go
    /// (`race_uses::deciding_pieces_of`).
    pub fn deciding_pieces(&self) -> Vec<super::race_uses::Piece> {
        self.with_holding(super::race_uses::deciding_pieces_of)
    }

    /// `then` of what the mod holds, as the pieces of its files are told from it.
    fn with_holding<T>(&self, then: impl FnOnce(&super::race_uses::Holding<'_>) -> T) -> T {
        let interface: Vec<&str> = self
            .programs
            .iter()
            .filter(|p| p.kind == Kind::Interface)
            .map(|p| p.file.as_str())
            .collect();
        let patch_keys: Vec<String> = self.cars.iter().map(CarPatch::key).collect();
        let patches: Vec<(&str, Patched, Vec<&str>)> = patch_keys
            .iter()
            .zip(&self.cars)
            .map(|(key, p)| (key.as_str(), p.car.clone(), p.media.keys().collect()))
            .collect();
        let car_keys: Vec<String> = self.new_cars.iter().map(NewCar::key).collect();
        let added_cars: Vec<(&str, &str, Vec<&str>)> = car_keys
            .iter()
            .zip(&self.new_cars)
            .map(|(key, c)| (key.as_str(), c.id.as_str(), c.media.keys().collect()))
            .collect();
        let keys: Vec<&str> = self
            .keys
            .iter()
            .map(String::as_str)
            .chain(self.variant_files.iter().map(|f| f.key.as_str()))
            .collect();
        then(&super::race_uses::Holding {
            keys: &keys,
            interface_files: &interface,
            builds_courses: self.programs.iter().any(|p| p.kind == Kind::CourseBuilder),
            patches: &patches,
            added_cars: &added_cars,
        })
    }

    /// `race_pieces` of the mod whose own files deciding play are `behaviour`, and its variants'
    /// `variants`, each with the text that tells the variant.
    fn race_pieces_of(
        &self,
        behaviour: &[(String, Vec<u8>)],
        variants: &[VariantBytes],
    ) -> Vec<(super::race_uses::Piece, Fingerprint)> {
        use super::record_keys::{PieceFile, race_pieces};
        self.with_holding(|holding| {
            let own = behaviour.iter().map(|(key, bytes)| (key, "", bytes));
            let of_variants = variants
                .iter()
                .map(|v| (&v.key, v.variant.as_str(), &v.bytes));
            race_pieces(own.chain(of_variants).filter_map(|(key, variant, bytes)| {
                Some(PieceFile {
                    piece: super::race_uses::piece_of(key, holding)?,
                    key,
                    variant,
                    bytes,
                })
            }))
        })
    }
}

/// A file of a variant's folder that decides play.
struct VariantBytes {
    /// The variant it is of, in words.
    variant: String,
    /// The key of the file it stands for.
    key: String,
    bytes: Vec<u8>,
}

/// A program of a mod, found in its files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The module's file, as the overlay keys it.
    pub file: String,
    /// The API version it was built for.
    pub api: u32,
    /// What the module is started for (the manifest's `kind`).
    pub kind: Kind,
    /// The SHA-256 of the module: what replays and the cache know it by, and what the player is shown.
    pub hash: ModuleHash,
    /// The module's size in bytes.
    pub len: usize,
}

impl Program {
    /// "build.wasm 4a1b2c3d (120 KB, api 1, course_builder)": a line for the mods page and the log.
    pub fn describe(&self) -> String {
        format!(
            "{} {} ({} KB, api {}, {})",
            self.file,
            self.hash.prefix(8),
            self.len.div_ceil(1024),
            self.api,
            self.kind.name()
        )
    }
}

/// How the refusal of a mod whose program's file is missing ends.
const NOT_BUILT: &str = " is not there (not built yet?)";

/// The refusal of such a mod when it was made on this machine with a program's project: what
/// makes the file. Short, so that the mods page's one line shows it whole after the mod's id.
pub const BUILD_IT: &str = "its program is not built: run build.sh or build.cmd in its project";

/// The refusal `why` of a mod made on this machine with a program's project: when it is that the
/// program's file is missing, it says what makes the file. Any other refusal is as it was.
pub fn with_build_step(why: String) -> String {
    if why.ends_with(NOT_BUILT) {
        BUILD_IT.to_owned()
    } else {
        why
    }
}

/// The programs `manifest` lists, with the module's hash from `behaviour` (the files that decide
/// play): each must be a file of the mod and no larger than the game loads.
fn programs_of(
    manifest: &Manifest,
    behaviour: &[(String, Vec<u8>)],
) -> Result<Vec<Program>, String> {
    manifest
        .programs
        .iter()
        .map(|def| {
            let (_, bytes) = behaviour
                .iter()
                .find(|(key, _)| *key == def.file)
                .ok_or_else(|| format!("the program {}{NOT_BUILT}", def.file))?;
            if bytes.len() > MAX_MODULE_BYTES {
                return Err(format!(
                    "the program {} is {} bytes, more than the {MAX_MODULE_BYTES} the game loads",
                    def.file,
                    bytes.len()
                ));
            }
            Ok(Program {
                file: def.file.clone(),
                api: def.api,
                kind: def.kind,
                hash: Digest::of(bytes),
                len: bytes.len(),
            })
        })
        .collect()
}

/// A file in the folder of a variant: the variant (its place in the manifest's) and the key of
/// the file it stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantFile {
    pub variant: usize,
    pub key: String,
}

/// What the overlay's resolved path may hold at most (the game's path buffer).
pub const PATH_ROOM: usize = 0x100;

/// What a mod's folder gave: its name, its manifest's text (or why it could not be read) and
/// its files as paths from the folder with `/`, the manifest not among them.
pub struct Found<'a> {
    /// The folder's name, or the archive's without `.zip`: the mod's id is meant to be it.
    pub folder: &'a str,
    /// Whether it is an archive.
    pub archive: bool,
    pub manifest: Result<&'a str, String>,
    pub files: &'a [String],
}

/// Whether a file or folder name is the system's own litter and not the mod's: names that
/// begin with a dot (`.DS_Store`, `.git`) and the two files Windows leaves in folders. They
/// are not looked at, so they cannot refuse a mod or change its fingerprint.
pub fn is_clutter(name: &str) -> bool {
    name.starts_with('.')
        || name.eq_ignore_ascii_case("thumbs.db")
        || name.eq_ignore_ascii_case("desktop.ini")
}

/// Whether a path from a mod's root is the mod's own notes: `README.md` (any case) at the root. The
/// notes are for the people who read the mod; the game does not look at them, so they are not a
/// file of the mod and cannot change its fingerprint. One deeper in the folder stays a file.
pub fn is_notes(path: &str) -> bool {
    path.eq_ignore_ascii_case("readme.md")
}

/// How the program hands a file's bytes over: the file's path from the mod's root and, for a
/// head only, how many bytes (none: the whole file).
pub type Read<'a> = dyn FnMut(&str, Option<usize>) -> Result<Vec<u8>, String> + 'a;

/// The pictures, sounds and models of the mod the game could not use: the first reason. A
/// file that cannot be read is a reason as well.
fn looks_files(keys: &[(&String, &String)], read: &mut Read<'_>) -> Result<(), String> {
    for (path, key) in keys {
        let Some(wanted) = looks::wanted(key) else {
            continue;
        };
        let head = match wanted {
            looks::Wanted::Head(n) => Some(n),
            looks::Wanted::Whole => None,
        };
        let bytes = read(path, head).map_err(|e| format!("the file {path} cannot be read: {e}"))?;
        looks::check(path, &bytes)?;
    }
    Ok(())
}

/// The most bytes of play data (the files held in memory to fingerprint: those that decide
/// play, a variant's among them) a mod may have. Pictures, sounds and films are never held.
pub const MOST_PLAY_BYTES: u64 = 256 << 20;

/// What is left of the bytes of play data a mod may have, as its files are read: a file is
/// asked for only as far as what is left, so no file is held past the most, whatever folder
/// it is in.
struct PlayBudget {
    most: u64,
    left: u64,
}

impl PlayBudget {
    fn new(most: u64) -> Self {
        Self { most, left: most }
    }

    /// The whole file at `path`, taken out of what is left; refused when the mod's play data
    /// would be more than the most.
    fn read(&mut self, path: &str, read: &mut Read<'_>) -> Result<Vec<u8>, String> {
        // One byte past what is left tells a file that is too long without holding it.
        let ask = usize::try_from(self.left.saturating_add(1)).unwrap_or(usize::MAX);
        let bytes =
            read(path, Some(ask)).map_err(|e| format!("the file {path} cannot be read: {e}"))?;
        match self.left.checked_sub(bytes.len() as u64) {
            Some(left) => {
                self.left = left;
                Ok(bytes)
            }
            None => Err(format!(
                "its files that decide play hold more than {} MB (reached at {path})",
                self.most >> 20
            )),
        }
    }
}

/// `files`' bytes of the files that decide play, read by `read` within `budget`.
fn behaviour_files(
    keys: &[(&String, &String)],
    read: &mut Read<'_>,
    budget: &mut PlayBudget,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = Vec::new();
    for (path, key) in keys {
        if Area::of(key).changes_play() {
            out.push(((*key).clone(), budget.read(path, read)?));
        }
    }
    Ok(out)
}

/// The mod `found` is, or the reason it is not one. `base_len` is the length of the text the
/// game's paths begin with (the folder the game's files are in): a file whose name would not
/// fit the game's path buffer once moved into the mod's folder is refused here, not when it
/// is asked for.
pub fn assess(found: &Found<'_>, base_len: usize, read: &mut Read<'_>) -> Result<Accepted, String> {
    assess_in(found, base_len, DEFAULT_GAME_LANGUAGE, read)
}

/// The language `assess` takes the player's to be: the game's own.
const DEFAULT_GAME_LANGUAGE: &str = "english";

/// The texts of the mod's `lang/` files, read within their size limit.
fn texts_of(
    manifest: &Manifest,
    pairs: &[(&String, &String)],
    read: &mut Read<'_>,
) -> Result<Texts, String> {
    let mut files = Vec::new();
    for (path, key) in pairs {
        let Some(code) = texts::code_of_key(key) else {
            continue;
        };
        let bytes = read(path, Some(texts::MOST_FILE_BYTES + 1))
            .map_err(|e| format!("the file {path} cannot be read: {e}"))?;
        let text = String::from_utf8(bytes).map_err(|_| format!("{key} is not UTF-8 text"))?;
        files.push((code.to_owned(), text));
        if files.len() > texts::MOST_LANGUAGES {
            break;
        }
    }
    Texts::from_files(manifest.default_language.as_deref(), &files)
}

/// `assess` for a player whose game is in `game_language` (the name of its language file, such as
/// `english`): the texts of the mod that name a key (`texts`) are the ones of that language.
pub fn assess_in(
    found: &Found<'_>,
    base_len: usize,
    game_language: &str,
    read: &mut Read<'_>,
) -> Result<Accepted, String> {
    judge(found, base_len, game_language, read, &mut Vec::new())
}

/// `assess_in`, with every fault of the mod's stages and rallies put in `faults`: the first is the
/// refusal's reason.
pub(super) fn judge(
    found: &Found<'_>,
    base_len: usize,
    game_language: &str,
    read: &mut Read<'_>,
    faults: &mut Vec<String>,
) -> Result<Accepted, String> {
    let text = found
        .manifest
        .as_ref()
        .map_err(|e| format!("mod.toml cannot be read: {e}"))?;
    let mut manifest = Manifest::parse(text)?;
    if manifest.id.as_str() != found.folder {
        return Err(format!(
            "the folder is named {} but the manifest's id is {}: the folder is named by the id",
            found.folder, manifest.id
        ));
    }
    // Room for the path of a file in the mod's folder: `<base>mods\<id>\<path>` and the NUL.
    let ending = if found.archive {
        ARCHIVE_ENDING.len()
    } else {
        0
    };
    let room =
        PATH_ROOM.saturating_sub(base_len + FOLDER.len() + 1 + found.folder.len() + ending + 1 + 1);
    let mut keyed: Vec<(&String, String)> = Vec::new();
    let mut by_key: std::collections::HashMap<String, &String> = std::collections::HashMap::new();
    for path in found.files {
        let key = checked_key(path).map_err(|e| e.to_string())?;
        if key.len() > room {
            return Err(format!(
                "the file {path} has a name too long for the game's path buffer \
                 ({} characters, {room} at most)",
                key.len()
            ));
        }
        if let Some(other) = by_key.insert(key.clone(), path) {
            return Err(format!(
                "the files {other} and {path} differ only in case: the game cannot tell them apart"
            ));
        }
        keyed.push((path, key));
    }
    let pairs: Vec<(&String, &String)> = keyed.iter().map(|(p, k)| (*p, k)).collect();
    looks_files(&pairs, read)?;
    let texts = texts_of(&manifest, &pairs, read)?;
    let resolve = |text: &str| texts.resolve(game_language, text);
    manifest.name = resolve(&manifest.name).map_err(|e| format!("name: {e}"))?;
    manifest.description =
        resolve(&manifest.description).map_err(|e| format!("description: {e}"))?;
    super::manifest::plain(&manifest.name, "name")?;
    if !manifest.description.is_empty() {
        super::manifest::plain(&manifest.description, "description")?;
    }
    for setting in &mut manifest.settings {
        setting.show_labels(resolve)?;
    }
    for piece in &mut manifest.hud_pieces {
        piece.name = resolve(&piece.name)
            .map_err(|e| format!("mod.toml: hud_pieces: `{}`: {e}", piece.id))?;
        super::manifest::plain(&piece.name, "hud_pieces name")?;
    }
    // The files of the variants' folders stand for other files; the rest are the mod's own.
    let mut own: Vec<(&String, &String)> = Vec::new();
    let mut in_variants: Vec<(&String, &String, VariantFile)> = Vec::new();
    for &(path, key) in &pairs {
        let standing = manifest
            .variants
            .iter()
            .enumerate()
            .find_map(|(n, v)| Some((n, v.stands_for(key)?)));
        match standing {
            Some((variant, stands)) => in_variants.push((
                path,
                key,
                VariantFile {
                    variant,
                    key: stands.to_owned(),
                },
            )),
            None => own.push((path, key)),
        }
    }
    let mut budget = PlayBudget::new(MOST_PLAY_BYTES);
    let behaviour = behaviour_files(&own, read, &mut budget)?;
    // An interface program only draws and offers menus: it is no play data, so it is not hashed.
    let interface_files: Vec<String> = manifest
        .programs
        .iter()
        .filter(|p| p.kind == Kind::Interface)
        .map(|p| p.file.clone())
        .collect();
    let interface = |key: &str| interface_files.iter().any(|f| f == key);
    let base_fingerprint = fingerprint(
        behaviour
            .iter()
            .filter(|(k, _)| !interface(k))
            .map(|(k, b)| (k.as_str(), b.as_slice())),
    );
    if let Some(why) = stage::files_problem(own.iter().map(|(_, k)| k.as_str())) {
        faults.push(why);
    }
    let own_keyed: Vec<(&String, String)> = own.iter().map(|(p, k)| (*p, (*k).clone())).collect();
    let mut left_out = Vec::new();
    let stages = stages_of(&manifest.id, &behaviour, &own_keyed, faults, &mut left_out);
    if let Err(why) = edit_sections_problem(&behaviour) {
        faults.push(why);
    }
    let base_race = race_fingerprint(
        behaviour
            .iter()
            .filter(|(k, _)| !interface(k))
            .map(|(k, b)| (k.as_str(), b.as_slice())),
    );
    let rallies = rallies_of(
        &manifest.id,
        &behaviour,
        &manifest.settings,
        &resolve,
        faults,
    );
    // The checks from here on are of the mod as a whole: they are for one whose stages and
    // rallies are right.
    if let Some(first) = faults.first() {
        return Err(first.clone());
    }
    // A setting a rally reads reaches its races: it changes play (the variants' files may mark
    // more below).
    let bound: Vec<&str> = rallies
        .iter()
        .flat_map(|rally| {
            rally
                .course
                .iter()
                .chain(rally.drives.iter().map(|d| &d.course))
        })
        .flat_map(CourseProgram::bound_settings)
        .collect();
    super::setting_def::mark_bound_as_play(&mut manifest.settings, bound);
    let (fingerprint, race_fingerprint, variant_bytes) = with_variants(
        &mut manifest,
        &stages,
        &in_variants,
        (base_fingerprint, base_race),
        read,
        &mut budget,
    )?;
    let variant_files: Vec<VariantFile> = in_variants.into_iter().map(|(_, _, f)| f).collect();
    let (cars, new_cars) = cars_of(&manifest.id, &behaviour, &resolve)?;
    let programs = programs_of(&manifest, &behaviour)?;
    let added = added_of(&manifest.id, &behaviour, &own)?;
    let car_files: Vec<CarFileParts<'_>> = car_files(&cars, &new_cars).collect();
    car_models_problem(&car_files, &added, &behaviour)?;
    car_media_problem(&car_files, &pairs, read)?;
    let mut holds: Vec<(Area, usize)> = Vec::new();
    let stand_for = variant_files.iter().map(|f| &f.key);
    for key in own.iter().map(|(_, k)| *k).chain(stand_for) {
        let area = if interface(key) {
            Area::Interface
        } else {
            Area::of(key)
        };
        match holds.iter_mut().find(|(a, _)| *a == area) {
            Some((_, n)) => *n += 1,
            None => holds.push((area, 1)),
        }
    }
    holds.sort_by_key(|(area, _)| *area);
    let mut accepted = Accepted {
        manifest,
        archive: found.archive,
        keys: own.into_iter().map(|(_, key)| key.clone()).collect(),
        variant_files,
        holds,
        fingerprint,
        race_fingerprint,
        race_pieces: Vec::new(),
        rallies,
        stages,
        cars,
        new_cars,
        programs,
        added,
        shown_language: texts.shown(game_language),
        texts,
        left_out,
    };
    accepted.race_pieces = accepted.race_pieces_of(&behaviour, &variant_bytes);
    Ok(accepted)
}

/// The models and pictures the mod's `assets.toml` lists, when it has one; a file of `models/` or
/// `pictures/` the list does not name is refused (such a folder is for what the list names).
fn added_of(
    id: &super::id::ModId,
    behaviour: &[(String, Vec<u8>)],
    own: &[(&String, &String)],
) -> Result<Added, String> {
    let keys: Vec<&str> = own.iter().map(|(_, k)| k.as_str()).collect();
    let Some((_, bytes)) = behaviour.iter().find(|(k, _)| k == added::FILE) else {
        if let Some(key) = keys
            .iter()
            .find(|k| k.starts_with(added::MODELS_FOLDER) || k.starts_with(added::PICTURES_FOLDER))
        {
            return Err(format!(
                "{key} is in a folder for added models and pictures, and the mod has no {}",
                added::FILE
            ));
        }
        return Ok(Added::default());
    };
    let text =
        std::str::from_utf8(bytes).map_err(|_| format!("{} is not UTF-8 text", added::FILE))?;
    let list = Added::parse(id, text, &keys)?;
    let named: Vec<&str> = list
        .models
        .iter()
        .map(|m| m.file.as_str())
        .chain(
            list.pictures
                .iter()
                .flat_map(|p| [Some(p.file.as_str()), p.big.as_deref()])
                .flatten(),
        )
        .collect();
    match keys.iter().find(|k| {
        (k.starts_with(added::MODELS_FOLDER) || k.starts_with(added::PICTURES_FOLDER))
            && !named.contains(k)
    }) {
        Some(key) => Err(format!(
            "{}: the file {key} is in a folder for added models and pictures, and the list names no model or picture with it",
            added::FILE
        )),
        None => Ok(list),
    }
}

/// Why the file at `path`, in the folder of the variant `variant`, cannot stand for the file
/// with the key `stands`.
fn variant_problem(
    manifest: &Manifest,
    stages: &[StageDef],
    path: &str,
    variant: usize,
    stands: &str,
) -> Option<String> {
    let v = &manifest.variants[variant];
    let game_file = stands.starts_with("files/") || stands.starts_with("srclvls/");
    let stage_picture = stage::split_key(stands).is_some_and(|(id, file)| {
        stage::picture_number(file).is_some() && stages.iter().any(|d| d.id == id)
    });
    (!game_file && !stage_picture).then(|| {
        format!(
            "the file {path} in the folder of the variant `{}` stands for `{stands}`, which is not a file \
             the game reads (files/.., srclvls/.. or a picture of one of the mod's stages)",
            v.folder
        )
    })
}

/// The mod's fingerprint with its variants and settings in it: the variants' files that decide
/// play and the declarations of the settings that change play are folded into the files' own
/// (a mod with none keeps the files' fingerprint). The same for the race fingerprint, from the
/// files that decide times; the settings that change play are folded into both. With them the
/// variants' files read.
fn with_variants(
    manifest: &mut Manifest,
    stages: &[StageDef],
    in_variants: &[(&String, &String, VariantFile)],
    (base, base_race): (Fingerprint, Fingerprint),
    read: &mut Read<'_>,
    budget: &mut PlayBudget,
) -> Result<(Fingerprint, Fingerprint, Vec<VariantBytes>), String> {
    let mut counted: Vec<Vec<(&str, Vec<u8>)>> = vec![Vec::new(); manifest.variants.len()];
    for (path, _, file) in in_variants {
        if let Some(why) = variant_problem(manifest, stages, path, file.variant, &file.key) {
            return Err(why);
        }
        if Area::of(&file.key).changes_play() {
            // The setting whose folder holds it decides play.
            let setting = &manifest.variants[file.variant].setting;
            if let Some(def) = manifest.settings.iter_mut().find(|d| d.id == *setting) {
                def.changes_play = true;
            }
            counted[file.variant].push((&file.key, budget.read(path, read)?));
        }
    }
    let fold = |base: Fingerprint, race: bool| {
        let hash = |files: Vec<(&str, &[u8])>| {
            if race {
                race_fingerprint(files)
            } else {
                fingerprint(files)
            }
        };
        let mut folded: Vec<(String, Fingerprint)> = Vec::new();
        for (v, files) in manifest.variants.iter().zip(&counted) {
            let print = hash(files.iter().map(|(k, b)| (*k, b.as_slice())).collect());
            // A variant whose files do not count leaves nothing in the hash.
            if print != hash(Vec::new()) {
                folded.push((variant_text(v), print));
            }
        }
        for def in manifest.settings.iter().filter(|d| d.changes_play) {
            folded.push((format!("setting {}", def.declaration()), Fingerprint(0)));
        }
        if folded.is_empty() {
            base
        } else {
            combined(base, folded.iter().map(|(k, f)| (k.as_str(), *f)))
        }
    };
    let (all, race) = (fold(base, false), fold(base_race, true));
    let variants = manifest.variants.iter().zip(counted);
    let files = variants
        .flat_map(|(v, files)| {
            let variant = variant_text(v);
            files.into_iter().map(move |(key, bytes)| VariantBytes {
                variant: variant.clone(),
                key: key.to_owned(),
                bytes,
            })
        })
        .collect();
    Ok((all, race, files))
}

/// What the fingerprints call the variant `v`.
fn variant_text(v: &super::setting_def::Variant) -> String {
    format!("variant {} {} {}", v.setting, v.value, v.folder)
}

/// The stages among the mod's data files, each checked (`stage_faults::check`): what is wrong with
/// them is put in `faults`. The stages the game can run; a stage's clocks and pace notes made for a road
/// it no longer has are left out, each told in `left`.
fn stages_of(
    mod_id: &super::id::ModId,
    behaviour: &[(String, Vec<u8>)],
    keyed: &[(&String, String)],
    faults: &mut Vec<String>,
    left: &mut Vec<String>,
) -> Vec<StageDef> {
    let mut found: Vec<(&str, &[u8])> = behaviour
        .iter()
        .filter_map(|(key, bytes)| Some((stage::id_of_manifest_key(key)?, bytes.as_slice())))
        .collect();
    found.sort_unstable_by_key(|(id, _)| *id);
    found
        .into_iter()
        .filter_map(|(id, manifest)| {
            let of_mod = |key: &str| {
                behaviour
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, bytes)| bytes.as_slice())
            };
            let bytes = |file: &str| of_mod(&stage::key(id, file));
            let holds = |file: &str| {
                let key = stage::key(id, file);
                keyed.iter().any(|(_, k)| *k == key)
            };
            let files = stage_faults::Files {
                manifest,
                course: bytes(stage::COURSE),
                holds: &holds,
                bytes: &bytes,
                of_mod: &of_mod,
            };
            stage_faults::check(mod_id, id, &files, faults, left)
        })
        .collect()
}

/// The first reason the sections a mod gives a stage of the game
/// (`srclvls/level<NN>/sections.toml`, its looks beside it) are not right, for each stage that has
/// them: the file itself, or a look it names that is not there in the settings' size.
fn edit_sections_problem(behaviour: &[(String, Vec<u8>)]) -> Result<(), String> {
    for (key, bytes) in behaviour {
        let Some(stage) = super::sections::edit_stage_of_key(key) else {
            continue;
        };
        let look_key = |file: &str| super::sections::edit_key(stage, file);
        let faults = super::sections::file_faults(key, look_key, bytes, |key| {
            behaviour
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, bytes)| bytes.as_slice())
        })?;
        if let Some(why) = faults.into_iter().next() {
            return Err(why);
        }
    }
    Ok(())
}

/// The rallies among the mod's data files the game can run; the reason another is not one is put in
/// `faults`, after the stages' there.
fn rallies_of(
    mod_id: &super::id::ModId,
    behaviour: &[(String, Vec<u8>)],
    settings: &[super::setting_def::Def],
    resolve: &dyn Fn(&str) -> Result<String, String>,
    faults: &mut Vec<String>,
) -> Vec<Rally> {
    let mut found: Vec<(&str, &[u8])> = behaviour
        .iter()
        .filter_map(|(key, bytes)| Some((id_of_key(key)?, bytes.as_slice())))
        .collect();
    found.sort_unstable_by_key(|(id, _)| *id);
    let mut rallies = Vec::new();
    for (id, bytes) in found {
        match rally_of(mod_id, id, bytes, behaviour, settings, resolve) {
            Ok(rally) => rallies.push(rally),
            Err(why) => faults.push(why),
        }
    }
    rallies
}

/// The rally `id` of the mod's data files, whose text is `bytes`: the reason when it is not one the
/// game can run, with where it is put right (a stage of the mod's own that is not there is taken
/// out of the rally in the editor's Rallies window; the rest is the file's text).
fn rally_of(
    mod_id: &super::id::ModId,
    id: &str,
    bytes: &[u8],
    behaviour: &[(String, Vec<u8>)],
    settings: &[super::setting_def::Def],
    resolve: &dyn Fn(&str) -> Result<String, String>,
) -> Result<Rally, String> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| format!("rallies/{id}.toml is not UTF-8 text"))?;
    let mut rally = Rally::parse_with(mod_id, id, text, resolve)?;
    // The settings a rally's rules and arguments are bound to are the rally's own mod's.
    let programs = rally
        .course
        .iter_mut()
        .chain(rally.drives.iter_mut().map(|drive| &mut drive.course));
    for program in programs {
        program
            .rules
            .check_settings(settings)
            .map_err(|e| format!("rallies/{id}.toml: {e}"))?;
        program
            .bind_args(settings)
            .map_err(|e| format!("rallies/{id}.toml: {e}"))?;
    }
    // A stage of this mod must be one it has; another mod's is looked for when the mods
    // are put together. A look file a stage is given must be one of the mod's, of a
    // stage's settings' size.
    for (scope, list) in rally.stage_lists() {
        for (n, s) in list.iter().enumerate() {
            if let Some(rc2k_program::action::Look::File(path)) = &s.conditions.look {
                let size = behaviour
                    .iter()
                    .find(|(key, _)| key == path)
                    .map(|(_, bytes)| bytes.len());
                let problem = match size {
                    None => Some("the mod has no such file".to_owned()),
                    Some(crate::race::stage_files::PREFS_SIZE) => None,
                    Some(len) => Some(format!(
                        "it is {len} bytes, not the {} of a stage's settings",
                        crate::race::stage_files::PREFS_SIZE
                    )),
                };
                if let Some(problem) = problem {
                    return Err(format!(
                        "rallies/{id}.toml: {scope}stage {}: the look {path}: {problem}",
                        n + 1
                    ));
                }
            }
            if let Place::Mod(named) = &s.place
                && named.mod_id == *mod_id
                && !behaviour
                    .iter()
                    .any(|(key, _)| stage::id_of_manifest_key(key) == Some(named.name()))
            {
                let why = format!(
                    "rallies/{id}.toml: {scope}stage {}: the mod has no stage `{}`",
                    n + 1,
                    named.name()
                );
                return Err(why);
            }
        }
    }
    Ok(rally)
}

/// What a car's file brings besides its figures, of a patch and of a new car.
struct CarFileParts<'a> {
    /// The file's key, for the reasons.
    key: String,
    icon: Option<&'a IconSpec>,
    own: Option<&'a ModelSpec>,
    media: &'a CarMedia,
}

/// The parts of the files of `patches` and of `added`.
fn car_files<'a>(
    patches: &'a [CarPatch],
    added: &'a [NewCar],
) -> impl Iterator<Item = CarFileParts<'a>> {
    let patches = patches.iter().map(|p| CarFileParts {
        key: p.key(),
        icon: p.icon.as_ref(),
        own: p.own.as_ref(),
        media: &p.media,
    });
    patches.chain(added.iter().map(|c| CarFileParts {
        key: c.key(),
        icon: c.icon.as_ref(),
        own: c.own.as_ref(),
        media: &c.media,
    }))
}

/// The car patches and the new cars among the data files of the mod `mod_id`; the first reason one
/// is not a file the game can use.
fn cars_of(
    mod_id: &ModId,
    behaviour: &[(String, Vec<u8>)],
    resolve: &dyn Fn(&str) -> Result<String, String>,
) -> Result<(Vec<CarPatch>, Vec<NewCar>), String> {
    let mut found: Vec<(&str, &[u8])> = behaviour
        .iter()
        .filter_map(|(key, bytes)| Some((stem_of_key(key)?, bytes.as_slice())))
        .collect();
    found.sort_unstable_by_key(|(stem, _)| *stem);
    let (mut patches, mut added) = (Vec::new(), Vec::new());
    for (stem, bytes) in found {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| format!("cars/{stem}.toml is not UTF-8 text"))?;
        match CarFile::parse_with(stem, text, resolve)? {
            CarFile::Patch(patch) => {
                if let Patched::Added(car) = &patch.car
                    && car.mod_id == *mod_id
                {
                    return Err(format!(
                        "{}: the car is the mod's own: change its file, cars/{}.toml",
                        patch.key(),
                        car.name()
                    ));
                }
                patches.push(patch);
            }
            CarFile::New(car) => added.push(car),
        }
    }
    Ok((patches, added))
}

/// The first reason a car file's sounds or menu pictures (`[sounds]`, `[pictures]`) cannot be used: a file the
/// mod does not hold, a sound that is not a mono 16 bit PCM WAVE of a size the game plays, a picture of the
/// wrong size.
fn car_media_problem(
    cars: &[CarFileParts<'_>],
    pairs: &[(&String, &String)],
    read: &mut Read<'_>,
) -> Result<(), String> {
    use super::super::race::car_media::{
        MOST_ANNOUNCER_BYTES, MOST_ENGINE_BYTES, Slot, check_picture_size, check_sound,
    };
    for car in cars {
        for (slot, key) in car.media.files() {
            let fail = |why: String| format!("{}: {}: {why}", car.key, slot.word());
            let path = pairs
                .iter()
                .find(|(_, k)| *k == key)
                .map(|(p, _)| *p)
                .ok_or_else(|| fail(format!("the mod has no file {key}")))?;
            let read_of = |read: &mut Read<'_>, most: Option<usize>| {
                read(path, most).map_err(|e| fail(format!("{path} cannot be read: {e}")))
            };
            if slot.is_sound() {
                let most = if *slot == Slot::Announcer {
                    MOST_ANNOUNCER_BYTES
                } else {
                    MOST_ENGINE_BYTES
                } as usize;
                let bytes = read_of(read, Some(most + 1))?;
                check_sound(*slot, &bytes[..bytes.len().min(0x1000)], bytes.len() as u64)
                    .map_err(|why| fail(format!("{path}: {why}")))?;
            } else if *slot == Slot::Mud {
                // Read as the race reads it: a file it cannot would end the race.
                let bytes = read_of(read, None)?;
                crate::gfx::big_picture::decode(&bytes)
                    .and_then(|picture| crate::race::mud::strength_maps(&picture))
                    .map_err(|why| fail(format!("{path}: {}", why.0)))?;
            } else {
                let head = read_of(read, Some(0x80))?;
                let size = if key.ends_with(".png") {
                    let at = |n: usize| {
                        head.get(n..n + 4)
                            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
                    };
                    at(16).zip(at(20))
                } else {
                    let word = |n: usize| {
                        head.get(n..n + 2)
                            .map(|b| u32::from(u16::from_le_bytes([b[0], b[1]])))
                    };
                    (|| {
                        Some((
                            word(8)?.checked_sub(word(4)?)? + 1,
                            word(10)?.checked_sub(word(6)?)? + 1,
                        ))
                    })()
                };
                let (width, height) =
                    size.ok_or_else(|| fail(format!("{path}: its head is cut short")))?;
                // The results picture is a sheet of the sprite builder, which draws without a palette.
                if *slot == Slot::Results && head.get(0x41) != Some(&3) {
                    return Err(fail(format!(
                        "{path}: the results picture is a PCX of full colour (3 planes of 8 bits)"
                    )));
                }
                check_picture_size(*slot, [width, height])
                    .map_err(|why| fail(format!("{path}: {why}")))?;
            }
        }
    }
    Ok(())
}

/// The first reason a car file's `[model]` or icon cannot be used: a model or picture of the mod's own that its
/// `assets.toml` does not list, or a model file that does not fit the car (`car_model::check_files`).
fn car_models_problem(
    cars: &[CarFileParts<'_>],
    added: &super::added::Added,
    behaviour: &[(String, Vec<u8>)],
) -> Result<(), String> {
    for car in cars {
        if let Some(icon) = car.icon {
            for (key, name) in [("icon", &icon.picture), ("icon_mask", &icon.mask)] {
                let fail = |why: String| format!("{}: car.{key}: {why}", car.key);
                let picture = added
                    .pictures
                    .iter()
                    .find(|p| p.name == *name)
                    .ok_or_else(|| {
                        fail(format!(
                            "the picture `{name}` is not a picture of the mod's assets.toml"
                        ))
                    })?;
                let (_, bytes) = behaviour
                    .iter()
                    .find(|(key, _)| *key == picture.file)
                    .ok_or_else(|| {
                        fail(format!("the picture's file {} is not read", picture.file))
                    })?;
                super::super::race::car_def::check_icon_sheet(bytes)
                    .map_err(|why| fail(format!("{}: {why}", picture.file)))?;
            }
        }
        let Some(spec) = car.own else { continue };
        let fail = |why: String| format!("{}: model: {why}", car.key);
        let file = |name: &str, what: &str| -> Result<&[u8], String> {
            let model = added
                .models
                .iter()
                .find(|m| m.name == name)
                .ok_or_else(|| {
                    fail(format!(
                        "the {what} `{name}` is not a model of the mod's assets.toml"
                    ))
                })?;
            behaviour
                .iter()
                .find(|(key, _)| *key == model.file)
                .map(|(_, bytes)| bytes.as_slice())
                .ok_or_else(|| fail(format!("the {what}'s file {} is not read", model.file)))
        };
        for name in &spec.pictures {
            if !name.contains('/') && !added.pictures.iter().any(|p| p.name == *name) {
                return Err(fail(format!(
                    "the picture `{name}` is not a picture of the mod's assets.toml"
                )));
            }
        }
        let body = file(&spec.body, "body")?;
        let dented = spec
            .dented
            .as_deref()
            .map(|n| file(n, "dented body"))
            .transpose()?;
        let hull = file(&spec.hull, "hull")?;
        super::super::race::car_model::check_files(spec, body, dented, hull).map_err(fail)?;
    }
    Ok(())
}

/// What `holds_text` says of a mod with only its manifest.
pub const HOLDS_NOTHING: &str = "no files";

/// "3 pictures, 1 course files": the kinds a mod holds, for a line; "no files" for a mod that is
/// only its manifest (it is accepted, and changes nothing).
pub fn holds_text(holds: &[(Area, usize)]) -> String {
    if holds.is_empty() {
        return HOLDS_NOTHING.to_owned();
    }
    holds
        .iter()
        .map(|(area, n)| format!("{n} {}", area.plural()))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str =
        "id = \"night\"\nname = \"Night\"\nversion = \"1.0.0\"\nauthor = \"A\"\n";

    /// What a file of a test mod holds: a picture's head the game can take, else some bytes.
    fn body(path: &str) -> Vec<u8> {
        if path.to_ascii_lowercase().ends_with(".pcx") {
            let mut head = vec![0u8; 0x80];
            head[0] = 0x0A;
            head[3] = 8;
            head[0x41] = 1;
            head
        } else {
            b"bytes".to_vec()
        }
    }

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    fn run(folder: &str, manifest: &str, names: &[&str]) -> Result<Accepted, String> {
        let list = files(names);
        let found = Found {
            folder,
            archive: false,
            manifest: Ok(manifest),
            files: &list,
        };
        assess(&found, 0, &mut |path, _| Ok(body(path)))
    }

    #[test]
    fn a_good_mod_is_accepted_with_what_it_holds() {
        let m = run(
            "night",
            MANIFEST,
            &[
                "Files/A/TX0001.PCX",
                "files/a/tx0002.pcx",
                "srclvls/level05/cdat00c",
            ],
        )
        .unwrap();
        assert_eq!(
            m.keys,
            [
                "files/a/tx0001.pcx",
                "files/a/tx0002.pcx",
                "srclvls/level05/cdat00c"
            ]
        );
        assert_eq!(holds_text(&m.holds), "1 course files, 2 pictures");
        assert_eq!(m.manifest.name, "Night");
    }

    #[test]
    fn the_pieces_of_a_mod_are_what_its_files_decide() {
        use crate::mods::race_uses::Piece;
        let m = run(
            "night",
            MANIFEST,
            &["files/a/tx0001.pcx", "srclvls/level05/cdat00c"],
        )
        .unwrap();
        assert_eq!(m.pieces(), [Piece::Every, Piece::GameStage(5)]);
        let m = run("night", MANIFEST, &["srclvls/level05/cdat00c"]).unwrap();
        assert_eq!(m.pieces(), [Piece::GameStage(5)]);
    }

    /// A mono or stereo 16 bit PCM WAVE head with `frames` frames of 22050 Hz.
    fn wave_of(channels: u16, frames: u32) -> Vec<u8> {
        let mut f = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0".to_vec();
        f.extend(channels.to_le_bytes());
        f.extend(22_050u32.to_le_bytes());
        f.extend((22_050 * 2 * u32::from(channels)).to_le_bytes());
        f.extend((2 * channels).to_le_bytes());
        f.extend(16u16.to_le_bytes());
        f.extend(b"data");
        f.extend((frames * 2 * u32::from(channels)).to_le_bytes());
        f
    }

    #[test]
    fn a_cars_own_sound_is_checked_when_the_mod_is_read() {
        let car = "[car]\nname = \"Box\"\nmodel = 3\n[sounds]\nrevs = \"media/revs.wav\"\n";
        let list = files(&["cars/box.toml", "media/revs.wav"]);
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &list,
        };
        let with = |wave: Vec<u8>| {
            assess(&found, 0, &mut |path, _| {
                Ok(if path.ends_with(".toml") {
                    car.as_bytes().to_vec()
                } else {
                    wave.clone()
                })
            })
        };
        let ok = with(wave_of(1, 4000)).unwrap();
        assert_eq!(ok.new_cars.len(), 1);
        let why = with(wave_of(2, 4000)).err().unwrap();
        assert!(
            why.contains("cars/box.toml: sounds.revs") && why.contains("mono"),
            "{why}"
        );
        let why = with(wave_of(1, 100)).err().unwrap();
        assert!(why.contains("at least"), "{why}");
        let only_car = files(&["cars/box.toml"]);
        let missing = Found {
            folder: "night",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &only_car,
        };
        let why = assess(&missing, 0, &mut |_, _| Ok(car.as_bytes().to_vec()))
            .err()
            .unwrap();
        assert!(why.contains("the mod has no file media/revs.wav"), "{why}");
    }

    #[test]
    fn a_cars_mud_picture_is_read_when_the_mod_is() {
        let car = "[car]\nname = \"Box\"\nmodel = 3\n[pictures]\nmud = \"media/mud.png\"\n";
        let list = files(&["cars/box.toml", "media/mud.png"]);
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &list,
        };
        let with = |picture: Vec<u8>| {
            assess(&found, 0, &mut |path, _| {
                Ok(if path.ends_with(".toml") {
                    car.as_bytes().to_vec()
                } else {
                    picture.clone()
                })
            })
        };
        let grey = |side: usize| {
            crate::gfx::png_write::encode_rgb(side as u32, side as u32, &vec![90; side * side * 3])
                .unwrap()
        };
        assert_eq!(with(grey(256)).unwrap().new_cars.len(), 1);
        let why = with(grey(128)).err().unwrap();
        assert!(
            why.contains("cars/box.toml: pictures.mud: media/mud.png") && why.contains("256 x 256"),
            "{why}"
        );
    }

    const WITH_PROGRAM: &str = "id = \"night\"\nname = \"Night\"\nversion = \"1.0.0\"\nauthor = \"A\"\n\
         [[programs]]\nfile = \"programs/build.wasm\"\napi = 1\n";

    #[test]
    fn a_program_is_found_hashed_and_counted_as_play() {
        let with = run(
            "night",
            WITH_PROGRAM,
            &["Programs/Build.wasm", "files/a/tx1.pcx"],
        )
        .unwrap();
        assert_eq!(with.programs.len(), 1);
        let program = &with.programs[0];
        assert_eq!(program.file, "programs/build.wasm");
        assert_eq!(program.hash, Digest::of(b"bytes"));
        assert_eq!(program.len, 5);
        assert!(program.describe().starts_with("programs/build.wasm "));
        assert_eq!(holds_text(&with.holds), "1 pictures, 1 programs");
        // It is play data: a mod without the module has another fingerprint.
        let none = run("night", MANIFEST, &["files/a/tx1.pcx"]).unwrap();
        assert_ne!(with.fingerprint, none.fingerprint);
        assert!(none.programs.is_empty());
    }

    #[test]
    fn an_interface_program_is_no_play_data() {
        let manifest = "id = \"night\"\nname = \"Night\"\nversion = \"1.0.0\"\nauthor = \"A\"\n\
             [[programs]]\nfile = \"programs/ui.wasm\"\napi = 1\nkind = \"interface\"\n";
        let ui = run("night", manifest, &["programs/ui.wasm", "files/a/tx1.pcx"]).unwrap();
        let none = run("night", MANIFEST, &["files/a/tx1.pcx"]).unwrap();
        // The same fingerprint as a mod with the pictures alone; the module is still hashed.
        assert_eq!(ui.fingerprint, none.fingerprint);
        assert_eq!(ui.programs.len(), 1);
        assert_eq!(holds_text(&ui.holds), "1 pictures, 1 interface programs");
        assert!(
            !ui.holds
                .iter()
                .any(|(area, _)| area.changes_play() || *area == Area::Programs)
        );
        // A course builder next to it still counts.
        let both = "id = \"night\"\nname = \"Night\"\nversion = \"1.0.0\"\nauthor = \"A\"\n\
             [[programs]]\nfile = \"programs/ui.wasm\"\napi = 1\nkind = \"interface\"\n\
             [[programs]]\nfile = \"programs/build.wasm\"\napi = 1\nkind = \"course_builder\"\n";
        let mixed = run(
            "night",
            both,
            &["programs/ui.wasm", "programs/build.wasm", "files/a/tx1.pcx"],
        )
        .unwrap();
        assert_ne!(mixed.fingerprint, none.fingerprint);
    }

    #[test]
    fn a_program_the_mod_does_not_hold_refuses_it_naming_the_file() {
        let e = run("night", WITH_PROGRAM, &["files/a/tx1.pcx"]).unwrap_err();
        assert!(
            e.contains("programs/build.wasm") && e.contains("is not there"),
            "{e}"
        );
    }

    #[test]
    fn a_picture_the_game_cannot_use_refuses_the_mod_naming_the_file() {
        let list = files(&["files/a/tx1.pcx", "files/a/tx2.pcx"]);
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &list,
        };
        let e = assess(&found, 0, &mut |path, _| {
            Ok(if path.ends_with("tx2.pcx") {
                vec![0; 0x80]
            } else {
                body(path)
            })
        })
        .unwrap_err();
        assert!(
            e.contains("files/a/tx2.pcx") && e.contains("not a PCX"),
            "{e}"
        );
    }

    #[test]
    fn the_head_of_a_picture_is_all_that_is_asked_for() {
        let list = files(&["files/a/tx1.pcx", "srclvls/level05/cdat00c"]);
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &list,
        };
        let mut asked = Vec::new();
        let result = assess(&found, 0, &mut |path, head| {
            asked.push((path.to_owned(), head));
            Ok(body(path))
        });
        assert!(result.is_ok(), "{result:?}");
        assert!(asked.contains(&("files/a/tx1.pcx".to_owned(), Some(0x80))));
        // A file that decides play is asked for whole, as far as a mod's play data may go.
        let whole = Some(MOST_PLAY_BYTES as usize + 1);
        assert!(asked.contains(&("srclvls/level05/cdat00c".to_owned(), whole)));
    }

    #[test]
    fn the_fingerprint_is_of_the_behaviour_files_read() {
        let a = run(
            "night",
            MANIFEST,
            &["srclvls/level05/cdat00c", "files/a/tx1.pcx"],
        )
        .unwrap();
        let b = run(
            "night",
            MANIFEST,
            &["files/a/tx2.pcx", "SRCLVLS/LEVEL05/CDAT00C"],
        )
        .unwrap();
        // The texture's name does not count, the course's case does not either.
        assert_eq!(a.fingerprint, b.fingerprint);
    }

    const NIGHT: &str =
        "[[settings]]\nid = \"night\"\nlabel = \"Night\"\nkind = \"switch\"\ndefault = false\n";
    const NIGHT_FILES: &str =
        "[[files_if]]\nsetting = \"night\"\nvalue = true\nfolder = \"v/night\"\n";

    fn with(extra: &str) -> String {
        format!("{MANIFEST}{extra}")
    }

    #[test]
    fn a_variants_files_are_kept_apart_and_counted_as_what_they_stand_for() {
        let m = run(
            "night",
            &with(&format!("{NIGHT}{NIGHT_FILES}")),
            &[
                "files/a/tx0001.pcx",
                "v/night/files/a/tx0001.pcx",
                "V/Night/files/a/tx0002.pcx",
            ],
        )
        .unwrap();
        assert_eq!(m.keys, ["files/a/tx0001.pcx"]);
        assert_eq!(
            m.variant_files,
            [
                VariantFile {
                    variant: 0,
                    key: "files/a/tx0001.pcx".into()
                },
                VariantFile {
                    variant: 0,
                    key: "files/a/tx0002.pcx".into()
                },
            ]
        );
        assert_eq!(holds_text(&m.holds), "3 pictures");
    }

    #[test]
    fn a_looks_variant_leaves_the_fingerprint_alone() {
        let plain = run(
            "night",
            MANIFEST,
            &["files/a/tx0001.pcx", "srclvls/level05/cdat00c"],
        )
        .unwrap();
        let m = run(
            "night",
            &with(&format!("{NIGHT}{NIGHT_FILES}")),
            &[
                "files/a/tx0001.pcx",
                "srclvls/level05/cdat00c",
                "v/night/files/a/tx0001.pcx",
            ],
        )
        .unwrap();
        assert_eq!(m.fingerprint, plain.fingerprint);
        assert_eq!(m.race_fingerprint, plain.race_fingerprint);
    }

    #[test]
    fn the_race_fingerprint_follows_the_files_that_decide_times() {
        let course = "srclvls/level05/cdat00c";
        let plain = run("night", MANIFEST, &[course]).unwrap();
        let looks = run("night", MANIFEST, &[course, "files/locale/english.loc"]).unwrap();
        let data = run("night", MANIFEST, &[course, "files/a/textinfo"]).unwrap();
        assert_eq!(looks.race_fingerprint, plain.race_fingerprint);
        assert_ne!(data.race_fingerprint, plain.race_fingerprint);
        // Nothing but the added pictures differs from the whole fingerprint.
        assert_eq!(plain.race_fingerprint, plain.fingerprint);
    }

    #[test]
    fn a_setting_changes_play_when_a_folder_of_its_variants_holds_a_file_that_decides_play() {
        let names = ["srclvls/level05/cdat00c", "v/night/files/a/textinfo"];
        let manifest = with(&format!("{NIGHT}{NIGHT_FILES}"));
        let m = run("night", &manifest, &names).unwrap();
        assert!(m.manifest.settings[0].changes_play);
        let without = run("night", &manifest, &["srclvls/level05/cdat00c"]).unwrap();
        assert!(!without.manifest.settings[0].changes_play);
        // The variant's file and the declaration are in the fingerprint.
        assert_ne!(m.fingerprint, without.fingerprint);
        let plain = run("night", MANIFEST, &["srclvls/level05/cdat00c"]).unwrap();
        assert_eq!(without.fingerprint, plain.fingerprint);
        // A looks-only variant leaves it a setting of looks.
        let looks = run(
            "night",
            &manifest,
            &["files/a/tx0001.pcx", "v/night/files/a/tx0001.pcx"],
        )
        .unwrap();
        assert!(!looks.manifest.settings[0].changes_play);
    }

    /// The files that decide play are read only as far as the bytes a mod may have of them,
    /// those of a variant's folder too: the file that goes past is refused and never held whole.
    #[test]
    fn play_data_past_the_most_is_refused_whatever_folder_it_is_in() {
        let asked = std::cell::RefCell::new(Vec::new());
        let mut read = |path: &str, head: Option<usize>| {
            asked.borrow_mut().push(head);
            let len: usize = if path.starts_with("v/") { 900 } else { 60 };
            Ok(vec![0u8; len.min(head.unwrap_or(usize::MAX))])
        };
        let mut budget = PlayBudget::new(100);
        assert_eq!(budget.read("srclvls/a", &mut read).map(|b| b.len()), Ok(60));
        let why = budget
            .read("v/night/files/a/big.ro3", &mut read)
            .unwrap_err();
        assert!(
            why.contains("decide play") && why.contains("big.ro3"),
            "{why}"
        );
        // Never the whole file: one byte past what was left.
        assert_eq!(*asked.borrow(), [Some(101), Some(41)]);
        let mut exact = PlayBudget::new(60);
        assert!(exact.read("srclvls/a", &mut read).is_ok());
    }

    #[test]
    fn a_setting_only_programs_may_read_leaves_play_and_the_fingerprint_alone() {
        let names = ["srclvls/level05/cdat00c"];
        let plain = run("night", MANIFEST, &names).unwrap();
        let read = run("night", &with(NIGHT), &names).unwrap();
        // No variant's files and no rally reads it: only a program may, and nothing a program
        // does with it reaches a race but through the race's own record.
        assert!(!read.manifest.settings[0].changes_play);
        assert_eq!(plain.fingerprint, read.fingerprint);
    }

    /// The mod `night` with the setting `setting` (`night`) and a rally whose course has `bound`
    /// (rules or arguments that may read `@night`).
    fn bound_rally(setting: &str, bound: &str) -> Result<Accepted, String> {
        let manifest = with(setting);
        let rally = format!(
            "name = \"R\"\n[course]\nprogram = \"other:course_builder\"\n{bound}\n{}",
            RALLY.trim_start_matches("name = \"Tour\"\n")
        );
        let names = ["srclvls/level05/cdat00c", "rallies/r.toml"];
        let list = files(&names);
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(&manifest),
            files: &list,
        };
        assess(&found, 0, &mut |path, _| {
            Ok(if path == "rallies/r.toml" {
                rally.as_bytes().to_vec()
            } else {
                body(path)
            })
        })
    }

    #[test]
    fn a_setting_a_rally_reads_changes_play_and_its_declaration_is_in_the_fingerprint() {
        // Another default: the same mod but for the declaration.
        let other = NIGHT.replace("false", "true");
        let fixed = "[course.rules]\ntyres = true";
        let m = bound_rally(NIGHT, fixed).unwrap();
        assert!(!m.manifest.settings[0].changes_play);
        assert_eq!(
            m.fingerprint,
            bound_rally(&other, fixed).unwrap().fingerprint
        );
        for bound in [
            "[course.rules]\ntyres = \"@night\"",
            "[course.args]\nlit = \"@night\"",
        ] {
            let m = bound_rally(NIGHT, bound).unwrap();
            assert!(m.manifest.settings[0].changes_play, "{bound}");
            let declared_otherwise = bound_rally(&other, bound).unwrap();
            assert_ne!(m.fingerprint, declared_otherwise.fingerprint, "{bound}");
        }
    }

    #[test]
    fn a_changes_play_key_is_an_unknown_key() {
        let e = run(
            "night",
            &with(&format!("{NIGHT}changes_play = true\n{NIGHT_FILES}")),
            &["files/a/tx0001.pcx"],
        )
        .unwrap_err();
        assert!(e.contains("changes_play"), "{e}");
    }

    #[test]
    fn a_variant_must_stand_for_a_file_the_game_reads() {
        let e = run(
            "night",
            &with(&format!("{NIGHT}{NIGHT_FILES}")),
            &["files/a/tx0001.pcx", "v/night/music/x.txt"],
        )
        .unwrap_err();
        assert!(
            e.contains("v/night/music/x.txt") && e.contains("not a file the game reads"),
            "{e}"
        );
        // The mod's own stage files cannot be varied but a stage's pictures can.
        let e = run(
            "night",
            &with(&format!("{NIGHT}{NIGHT_FILES}")),
            &["files/a/tx0001.pcx", "v/night/stages/flat/cdat00c"],
        )
        .unwrap_err();
        assert!(e.contains("not a file the game reads"), "{e}");
    }

    #[test]
    fn a_manifest_that_cannot_be_read_or_is_wrong_refuses_the_mod() {
        let list = files(&["files/x.pcx"]);
        let unread = Found {
            folder: "night",
            archive: false,
            manifest: Err("not found".into()),
            files: &list,
        };
        let e = assess(&unread, 0, &mut |_, _| Ok(vec![])).unwrap_err();
        assert!(e.contains("mod.toml") && e.contains("not found"), "{e}");
        assert!(run("night", "id = ", &["files/x"]).is_err());
    }

    #[test]
    fn the_folder_is_named_by_the_id() {
        let e = run("other", MANIFEST, &["files/x.pcx"]).unwrap_err();
        assert!(e.contains("other") && e.contains("night"), "{e}");
    }

    #[test]
    fn the_systems_litter_is_not_the_mods() {
        for name in [".DS_Store", ".git", "Thumbs.db", "DESKTOP.INI"] {
            assert!(is_clutter(name), "{name}");
        }
        for name in ["mod.toml", "thumbs.png", "a.db", "files"] {
            assert!(!is_clutter(name), "{name}");
        }
    }

    #[test]
    fn the_notes_at_the_root_are_not_a_file_of_the_mod() {
        for path in ["README.md", "readme.MD", "Readme.md"] {
            assert!(is_notes(path), "{path}");
        }
        for path in ["files/README.md", "README.txt", "README.md.bak", "mod.toml"] {
            assert!(!is_notes(path), "{path}");
        }
    }

    #[test]
    fn an_archive_has_less_room() {
        let list = files(&["y".repeat(196).as_str()]);
        let mut found = Found {
            folder: "night",
            archive: true,
            manifest: Ok(MANIFEST),
            files: &list,
        };
        // `.zip` takes four of the characters a folder would leave: 196 fit at base 44, a folder
        // takes 200 there.
        assert!(assess(&found, 44, &mut |path, _| Ok(body(path))).is_ok());
        assert!(assess(&found, 45, &mut |_, _| Ok(vec![])).is_err());
        found.archive = false;
        assert!(assess(&found, 45, &mut |path, _| Ok(body(path))).is_ok());
    }

    #[test]
    fn names_the_game_cannot_ask_for_are_refused() {
        assert!(run("night", MANIFEST, &["files/caf\u{e9}.pcx"]).is_err());
        let e = run("night", MANIFEST, &["var/rc2k.toml"]).unwrap_err();
        assert!(e.contains("saves"), "{e}");
    }

    #[test]
    fn names_that_differ_only_in_case_are_refused() {
        let e = run("night", MANIFEST, &["files/A.pcx", "files/a.PCX"]).unwrap_err();
        assert!(e.contains("A.pcx") && e.contains("a.PCX"), "{e}");
    }

    #[test]
    fn a_name_too_long_for_the_path_buffer_is_refused() {
        let long = format!("files/{}.pcx", "x".repeat(300));
        assert!(run("night", MANIFEST, &[&long]).is_err());
        // Room is what the game's own folder leaves: 0x100 - base - `mods\night\` - NUL.
        let list = files(&["y".repeat(200).as_str()]);
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &list,
        };
        assert!(assess(&found, 44, &mut |path, _| Ok(body(path))).is_ok());
        assert!(assess(&found, 45, &mut |_, _| Ok(vec![])).is_err());
    }

    #[test]
    fn a_behaviour_file_that_cannot_be_read_refuses_the_mod() {
        let list = files(&["srclvls/level05/cdat00c"]);
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &list,
        };
        let e = assess(&found, 0, &mut |_, _| Err("permission denied".into())).unwrap_err();
        assert!(
            e.contains("cdat00c") && e.contains("permission denied"),
            "{e}"
        );
    }

    const RALLY: &str = "name = \"Tour\"\n[[stage]]\ncourse = 41\n[[stage]]\ncourse = 42\n[[stage]]\ncourse = 43\n[[stage]]\ncourse = 44\n[[stage]]\ncourse = 45\n[[stage]]\ncourse = 46\n";

    fn with_rallies(given: &[(&str, &str)]) -> Result<Accepted, String> {
        let list = files(&given.iter().map(|(n, _)| *n).collect::<Vec<_>>());
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &list,
        };
        assess(&found, 0, &mut |path, _| {
            let text = given.iter().find(|(n, _)| *n == path).map(|(_, t)| *t);
            Ok(text.map_or_else(|| body(path), |t| t.as_bytes().to_vec()))
        })
    }

    #[test]
    fn rallies_are_read_in_the_order_of_their_names_and_belong_to_the_fingerprint() {
        let m = with_rallies(&[
            ("rallies/b.toml", RALLY),
            ("rallies/a.toml", &RALLY.replace("Tour", "First")),
        ])
        .unwrap();
        let names: Vec<_> = m
            .rallies
            .iter()
            .map(|r| (r.id.as_str(), r.name.as_str()))
            .collect();
        assert_eq!(names, [("a", "First"), ("b", "Tour")]);
        assert_eq!(holds_text(&m.holds), "2 data files");
        let other = with_rallies(&[
            ("rallies/b.toml", &RALLY.replace("45", "46")),
            ("rallies/a.toml", &RALLY.replace("Tour", "First")),
        ])
        .unwrap();
        assert_ne!(m.fingerprint, other.fingerprint);
    }

    #[test]
    fn a_bad_rally_refuses_its_whole_mod_naming_the_file() {
        let e = with_rallies(&[("rallies/b.toml", &RALLY.replace("41", "40"))]).unwrap_err();
        assert!(
            e.contains("rallies/b.toml") && e.contains("course 40"),
            "{e}"
        );
    }

    #[test]
    fn a_rally_stages_look_file_is_one_of_the_mods_of_a_stage_s_settings_size() {
        let given = RALLY.replacen(
            "course = 42",
            "course = 42\nlook = \"programs/night.look\"",
            1,
        );
        let settings = "x".repeat(crate::race::stage_files::PREFS_SIZE);
        let m = with_rallies(&[
            ("rallies/r.toml", &given),
            ("programs/night.look", &settings),
        ])
        .unwrap();
        assert!(m.rallies[0].stages[1].conditions.is_given());
        let e = with_rallies(&[("rallies/r.toml", &given)]).unwrap_err();
        assert!(
            e.contains(
                "rallies/r.toml: stage 2: the look programs/night.look: the mod has no such file"
            ),
            "{e}"
        );
        let e = with_rallies(&[("rallies/r.toml", &given), ("programs/night.look", "short")])
            .unwrap_err();
        assert!(e.contains("it is 5 bytes, not the 8300"), "{e}");
    }

    /// A mod with a stage `flat` (a made course) and the files `given` (path, bytes), which add
    /// to its files or replace the one of the same path.
    fn with_stage(given: &[(&str, Vec<u8>)]) -> Result<Accepted, String> {
        use crate::stage_edit::flat_course::flat_course;
        let course = flat_course().pack();
        let mut all: Vec<(&str, Vec<u8>)> = vec![
            (
                "stages/flat/stage.toml",
                b"name = \"Flat\"\nbase = 41\n".to_vec(),
            ),
            ("stages/flat/cdat00c", course),
        ];
        all.retain(|(n, _)| !given.iter().any(|(g, _)| g == n));
        all.extend(given.iter().cloned());
        let list = files(&all.iter().map(|(n, _)| *n).collect::<Vec<_>>());
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &list,
        };
        assess(&found, 0, &mut |path, _| {
            Ok(all
                .iter()
                .find(|(n, _)| *n == path)
                .map_or_else(|| body(path), |(_, b)| b.clone()))
        })
    }

    #[test]
    fn a_stage_is_read_and_its_files_belong_to_the_fingerprint() {
        let m = with_stage(&[]).unwrap();
        assert_eq!(m.stages.len(), 1);
        assert_eq!(
            (m.stages[0].id.as_str(), m.stages[0].base_course),
            ("flat", 41)
        );
        assert_eq!(holds_text(&m.holds), "2 course files");
        let other = with_stage(&[("stages/flat/localdat", vec![1, 2, 3])]).unwrap();
        assert_ne!(m.fingerprint, other.fingerprint);
    }

    #[test]
    fn a_bad_stage_refuses_its_whole_mod_naming_the_file() {
        let e = with_stage(&[("stages/flat/notes.txt", vec![])]).unwrap_err();
        assert!(
            e.contains("stages/flat/notes.txt") && e.contains("not a file"),
            "{e}"
        );
        let e = with_stage(&[("stages/flat/cdat00c", b"short".to_vec())]).unwrap_err();
        assert!(
            e.contains("stages/flat/cdat00c") && e.contains("not a course"),
            "{e}"
        );
    }

    #[test]
    fn a_stages_sections_and_their_looks_are_checked() {
        const TWO: &[u8] =
            b"[[section]]\nstart = 0\n[[section]]\nstart = 5\nlook = \"dusk.look\"\n";
        let look = vec![0u8; crate::race::stage_files::PREFS_SIZE];
        let m = with_stage(&[
            ("stages/flat/sections.toml", TWO.to_vec()),
            ("stages/flat/dusk.look", look.clone()),
        ])
        .unwrap();
        // The sections and the look are data of the mod: the fingerprint holds them.
        assert_ne!(m.fingerprint, with_stage(&[]).unwrap().fingerprint);
        let e = with_stage(&[("stages/flat/sections.toml", TWO.to_vec())]).unwrap_err();
        assert!(e.contains("no dusk.look"), "{e}");
        let e = with_stage(&[
            ("stages/flat/sections.toml", TWO.to_vec()),
            ("stages/flat/dusk.look", vec![0; 10]),
        ])
        .unwrap_err();
        assert!(
            e.contains("stages/flat/dusk.look") && e.contains("10 bytes"),
            "{e}"
        );
        let e = with_stage(&[(
            "stages/flat/sections.toml",
            b"[[section]]\nstart = 4\n".to_vec(),
        )])
        .unwrap_err();
        assert!(
            e.contains("stages/flat/sections.toml") && e.contains("checkpoint 0"),
            "{e}"
        );
    }

    #[test]
    fn the_sections_of_a_stage_of_the_game_are_checked_and_hashed_like_a_stages() {
        const TWO: &[u8] =
            b"[[section]]\nstart = 0\n[[section]]\nstart = 5\nlook = \"dusk.look\"\n";
        let look = vec![0u8; crate::race::stage_files::PREFS_SIZE];
        let plain = with_stage(&[]).unwrap();
        let m = with_stage(&[
            ("srclvls/level41/sections.toml", TWO.to_vec()),
            ("srclvls/level41/dusk.look", look.clone()),
        ])
        .unwrap();
        assert_ne!(m.fingerprint, plain.fingerprint);
        let e = with_stage(&[("srclvls/level41/sections.toml", TWO.to_vec())]).unwrap_err();
        assert!(e.contains("no dusk.look"), "{e}");
        let e = with_stage(&[
            ("srclvls/level41/sections.toml", TWO.to_vec()),
            ("srclvls/level41/dusk.look", vec![0; 10]),
        ])
        .unwrap_err();
        assert!(e.contains("10 bytes"), "{e}");
        // A look of another stage is not this stage's.
        let e = with_stage(&[
            ("srclvls/level41/sections.toml", TWO.to_vec()),
            ("srclvls/level42/dusk.look", look),
        ])
        .unwrap_err();
        assert!(e.contains("no dusk.look"), "{e}");
        // A table that is not right is told with the file's own name.
        let e = with_stage(&[(
            "srclvls/level41/sections.toml",
            b"[[section]]\nstart = 0\nwhen = 3\n".to_vec(),
        )])
        .unwrap_err();
        assert!(e.starts_with("srclvls/level41/sections.toml: "), "{e}");
    }

    #[test]
    fn a_picture_of_its_own_the_course_names_must_be_in_the_stage_folder() {
        use crate::race::extended_course::{ExtraTexture, Extras, join};
        use crate::stage_edit::flat_course::flat_course;
        let plain = flat_course().pack();
        // A texture past 255 whose picture (902) is the stage's own.
        let extras = Extras {
            textures: vec![ExtraTexture {
                kind: 902 << 4,
                ..ExtraTexture::default()
            }],
            pictures: vec![902],
            ..Extras::default()
        };
        let course = join(&plain, &extras).unwrap();
        let e = with_stage(&[("stages/flat/cdat00c", course.clone())]).unwrap_err();
        assert!(
            e.contains("stages/flat/cdat00c")
                && e.contains("picture 902")
                && e.contains("tx0902.pcx"),
            "{e}"
        );
        let with_picture = with_stage(&[
            ("stages/flat/cdat00c", course),
            ("stages/flat/tx0902.pcx", vec![1, 2, 3]),
        ]);
        // The file is a picture the looks check reads, so it is judged there, not as missing.
        assert!(
            !with_picture
                .err()
                .is_some_and(|e| e.contains("has no tx0902.pcx")),
        );
    }

    #[test]
    fn a_rally_may_name_a_stage_of_its_own_mod_only_when_it_has_it() {
        let rally = RALLY.replacen("course = 41", "stage = \"flat\"", 1);
        let m = with_stage(&[("rallies/r.toml", rally.clone().into_bytes())]).unwrap();
        assert_eq!(m.rallies.len(), 1);
        let rally = rally.replace("\"flat\"", "\"hills\"");
        let e = with_stage(&[("rallies/r.toml", rally.into_bytes())]).unwrap_err();
        assert!(e.contains("no stage `hills`"), "{e}");
    }

    #[test]
    fn car_patches_are_read_in_the_order_of_their_names_and_belong_to_the_fingerprint() {
        let m = with_rallies(&[
            ("cars/12.toml", "[spec]\nengine_top = 9000\n"),
            ("cars/03.toml", "[flags]\ngets_mud = false\n"),
        ])
        .unwrap();
        let cars: Vec<_> = m.cars.iter().map(|c| c.car.clone()).collect();
        assert_eq!(cars, [Patched::Game(3), Patched::Game(12)]);
        let other = with_rallies(&[
            ("cars/12.toml", "[spec]\nengine_top = 9001\n"),
            ("cars/03.toml", "[flags]\ngets_mud = false\n"),
        ])
        .unwrap();
        assert_ne!(m.fingerprint, other.fingerprint);
    }

    #[test]
    fn a_change_to_another_mods_car_is_read_and_one_to_its_own_is_refused() {
        let text = "[spec]\nengine_top = 9000\n";
        let m = with_rallies(&[("cars/other/kart.toml", text)]).unwrap();
        let kart = "other:kart".parse().unwrap();
        assert_eq!(m.cars[0].car, Patched::Added(kart));
        assert_eq!(
            m.pieces(),
            [crate::mods::race_uses::Piece::OtherCar(
                "other:kart".parse().unwrap()
            )]
        );
        let own = format!("cars/{}/kart.toml", m.manifest.id);
        let e = with_rallies(&[(own.as_str(), text)]).unwrap_err();
        assert!(e.contains(&own) && e.contains("cars/kart.toml"), "{e}");
    }

    #[test]
    fn a_change_to_a_car_may_name_only_the_models_and_files_its_mod_has() {
        let model = "[model]\nbody = \"b\"\nhull = \"h\"\n\
            pictures = [\"p\", \"p\", \"p\", \"p\", \"p\", \"p\", \"p\", \"p\"]\n\
            [model.wheels]\ntrack = 0.8\nfront = 1.3\nrear = 1.3\nheight = 0.3\n";
        let e = with_rallies(&[("cars/07.toml", model)]).unwrap_err();
        assert!(e.starts_with("cars/07.toml: model: "), "{e}");
        let sound = "[sounds]\nrevs = \"media/r.wav\"\n";
        let e = with_rallies(&[("cars/other/kart.toml", sound)]).unwrap_err();
        assert!(
            e.contains("cars/other/kart.toml: sounds.revs") && e.contains("media/r.wav"),
            "{e}"
        );
    }

    #[test]
    fn a_bad_car_patch_refuses_its_whole_mod_naming_the_file() {
        let e = with_rallies(&[("cars/12.toml", "[spec]\ngear_count = 9\n")]).unwrap_err();
        assert!(
            e.contains("cars/12.toml") && e.contains("gear_count"),
            "{e}"
        );
    }

    const NEW_CAR: &str = "[car]\nname = \"Fast Clone\"\nmodel = 3\n[spec]\nengine_top = 9000\n";

    #[test]
    fn new_cars_are_read_beside_the_patches_and_belong_to_the_fingerprint() {
        let m = with_rallies(&[
            ("cars/b_car.toml", NEW_CAR),
            ("cars/03.toml", "[flags]\ngets_mud = false\n"),
            ("cars/a_car.toml", NEW_CAR),
        ])
        .unwrap();
        assert_eq!(m.cars.len(), 1);
        let ids: Vec<_> = m.new_cars.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["a_car", "b_car"]);
        let other = with_rallies(&[
            ("cars/b_car.toml", &NEW_CAR.replace("9000", "9100")),
            ("cars/03.toml", "[flags]\ngets_mud = false\n"),
            ("cars/a_car.toml", NEW_CAR),
        ])
        .unwrap();
        assert_ne!(m.fingerprint, other.fingerprint);
    }

    #[test]
    fn a_bad_new_car_refuses_its_whole_mod_naming_the_file() {
        let e = with_rallies(&[("cars/a_car.toml", &NEW_CAR.replace("3", "40"))]).unwrap_err();
        assert!(
            e.contains("cars/a_car.toml") && e.contains("car.model"),
            "{e}"
        );
    }

    /// A mod with `lang/` files and a manifest naming keys, assessed for the game in `language`.
    fn with_texts(
        language: &str,
        manifest: &str,
        langs: &[(&str, &str)],
    ) -> Result<Accepted, String> {
        with_texts_and(language, manifest, langs, &[])
    }

    /// `with_texts`, the mod holding the files `more` as well (a program the manifest names).
    fn with_texts_and(
        language: &str,
        manifest: &str,
        langs: &[(&str, &str)],
        more: &[&str],
    ) -> Result<Accepted, String> {
        let mut names: Vec<String> = langs
            .iter()
            .map(|(c, _)| format!("lang/{c}.toml"))
            .collect();
        names.push("rallies/x.toml".into());
        names.extend(more.iter().map(|name| (*name).to_owned()));
        let found = Found {
            folder: "night",
            archive: false,
            manifest: Ok(manifest),
            files: &names,
        };
        assess_in(&found, 0, language, &mut |path, _| {
            if let Some(code) = texts::code_of_key(path) {
                let text = langs.iter().find(|(c, _)| *c == code).unwrap().1;
                return Ok(text.as_bytes().to_vec());
            }
            Ok(RALLY.replace("\"Tour\"", "\"text:rally\"").into_bytes())
        })
    }

    #[test]
    fn a_mod_shows_its_texts_in_the_players_language() {
        let manifest = "id = \"night\"\nname = \"text:name\"\nversion = \"1.0.0\"\nauthor = \"A\"\ndescription = \"text:d\"\n";
        let langs = [
            ("en", "name = \"Night\"\nd = \"Dark\"\nrally = \"Dusk\""),
            (
                "pt",
                "name = \"Noite\"\nd = \"Escuro\"\nrally = \"Crepusculo\"",
            ),
        ];
        let pt = with_texts("portuges", manifest, &langs).unwrap();
        assert_eq!(
            (pt.manifest.name.as_str(), pt.manifest.description.as_str()),
            ("Noite", "Escuro")
        );
        assert_eq!(pt.rallies[0].name, "Crepusculo");
        assert!(!pt.shown_language.as_ref().unwrap().is_default);
        let de = with_texts("german", manifest, &langs).unwrap();
        assert_eq!(de.manifest.name, "Night");
        let shown = de.shown_language.unwrap();
        assert_eq!((shown.code.as_str(), shown.is_default), ("en", true));
    }

    #[test]
    fn a_settings_labels_and_a_hud_pieces_name_are_in_the_players_language() {
        let manifest = "id = \"night\"\nname = \"text:name\"\nversion = \"1.0.0\"\nauthor = \"A\"\n\
            [[settings]]\nid = \"sky\"\nlabel = \"text:sky\"\nkind = \"choice\"\n\
            choices = [{ id = \"dry\", label = \"text:dry\" }, { id = \"wet\", label = \"Wet\" }]\n\
            default = \"dry\"\n\
            [[programs]]\nfile = \"programs/ui.wasm\"\napi = 1\nkind = \"interface\"\n\
            [[hud_pieces]]\nid = \"bar\"\nname = \"text:bar\"\n";
        let assessed = |language: &str, manifest: &str, langs: &[(&str, &str)]| {
            with_texts_and(language, manifest, langs, &["programs/ui.wasm"])
        };
        let langs = [
            (
                "en",
                "name = \"Night\"\nrally = \"Dusk\"\nsky = \"Sky\"\ndry = \"Dry\"\nbar = \"Bar\"",
            ),
            ("pt", "sky = \"Céu\"\ndry = \"Seco\"\nbar = \"Barra\""),
        ];
        let pt = assessed("portuges", manifest, &langs).unwrap();
        let sky = &pt.manifest.settings[0];
        assert_eq!(sky.label, "Céu");
        assert_eq!(
            sky.kind,
            crate::mods::setting_def::Kind::Choice(vec![
                ("dry".into(), "Seco".into()),
                ("wet".into(), "Wet".into())
            ])
        );
        assert_eq!(pt.manifest.hud_pieces[0].name, "Barra");
        let en = assessed("english", manifest, &langs).unwrap();
        assert_eq!(en.manifest.settings[0].label, "Sky");
        // A key no language has is refused naming the setting or the piece.
        let e = assessed(
            "english",
            &manifest.replace("text:dry", "text:nope"),
            &langs,
        )
        .unwrap_err();
        assert!(e.contains("`sky`") && e.contains("nope"), "{e}");
        let e = assessed(
            "english",
            &manifest.replace("text:bar", "text:nope"),
            &langs,
        )
        .unwrap_err();
        assert!(e.contains("`bar`") && e.contains("nope"), "{e}");
    }

    #[test]
    fn a_key_no_language_has_refuses_the_mod_naming_it() {
        let manifest =
            "id = \"night\"\nname = \"text:nope\"\nversion = \"1.0.0\"\nauthor = \"A\"\n";
        let e = with_texts(
            "english",
            manifest,
            &[("en", "name = \"N\"\nrally = \"R\"")],
        )
        .unwrap_err();
        assert!(e.contains("nope"), "{e}");
        // No lang folder at all: a key has nothing to be read in.
        let e = run("night", manifest, &[]).unwrap_err();
        assert!(e.contains("nope"), "{e}");
    }

    #[test]
    fn a_mod_of_only_its_manifest_is_accepted_and_holds_no_files() {
        let empty = run("night", MANIFEST, &[]).unwrap();
        assert!(empty.keys.is_empty());
        assert!(empty.holds.is_empty());
        assert_eq!(holds_text(&empty.holds), HOLDS_NOTHING);
        assert_eq!(holds_text(&empty.holds), "no files");
        // It changes nothing: its fingerprint is that of no files at all.
        assert_eq!(empty.fingerprint, fingerprint(std::iter::empty()));
        // A manifest that lists a program is still held to its file.
        let manifest = format!("{MANIFEST}[[programs]]\nfile = \"programs/ui.wasm\"\napi = 1\n");
        let e = run("night", &manifest, &[]).unwrap_err();
        assert!(
            e.contains("the program programs/ui.wasm is not there (not built yet?)"),
            "{e}"
        );
        // The maker of the mod, who has its project, is told what makes the file.
        assert_eq!(with_build_step(e), BUILD_IT);
        let other = "the folder is named night but mod.toml says day";
        assert_eq!(with_build_step(other.to_owned()), other);
    }

    #[test]
    fn language_files_are_looks_not_play() {
        let plain = run("night", MANIFEST, &["files/b/car.pcx"]).unwrap();
        let with = run("night", MANIFEST, &["files/b/car.pcx", "lang/en.toml"]);
        // The file here is not a language file's text, but its kind counts as a look.
        assert_eq!(Area::of("lang/en.toml"), Area::Language);
        assert!(with.is_err() || with.unwrap().fingerprint == plain.fingerprint);
    }
}
