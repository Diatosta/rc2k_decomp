//! Reading the `mods` folder: each folder in it, and each `.zip` archive, is one mod, read
//! whole (its manifest, the list of its files, the bytes of those that decide play) and
//! assessed by `rc2k_core::mods::assess`. A folder and an archive are read the same way
//! (`Source`). Nothing here keeps a file open or in memory afterwards, except the directory
//! of an archive, which the program keeps to read its files out of it.

use rc2k_core::mods::MOST_FOLDER_DEPTH as MOST_DEPTH;
use rc2k_core::mods::assess::{Accepted, Found, is_clutter, is_notes, judge};
use rc2k_core::mods::fingerprint::Area;
use rc2k_core::mods::manifest::needs_newer_game;
use rc2k_core::mods::overlay::{ARCHIVE_ENDING, key};
use rc2k_core::mods::repair::Told;
use rc2k_core::mods::zip;
use rc2k_core::stage_edit::merge::stage_of_key;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The manifest's name inside a mod's folder.
const MANIFEST: &str = "mod.toml";

/// A folder or an archive of `mods` and what became of it.
pub struct Folder {
    /// The folder's name, or the archive's without `.zip`.
    pub name: String,
    pub result: Result<Accepted, String>,
    /// The archive's directory, kept for an archive that was accepted.
    pub archive: Option<Archive>,
    /// The stage edit lists an accepted mod holds: each file's key and its text.
    pub edit_lists: Vec<(String, Result<String, String>)>,
}

/// An archive's directory: where each file is, by its key.
#[derive(Clone, Debug)]
pub struct Archive {
    path: PathBuf,
    entries: HashMap<String, zip::Entry>,
}

/// What an archive's read says of a file it does not have (the one reason a read failing is no
/// fault: the mod simply has no such file).
pub const NO_SUCH_FILE: &str = "holds no such file";

impl Archive {
    /// The directory of the archive at `path`.
    fn open(path: &Path) -> Result<Archive, String> {
        let io = |e: std::io::Error| format!("{} cannot be read: {e}", path.display());
        let mut file = open_regular(path)?;
        let len = file.metadata().map_err(io)?.len();
        let tail_len = len.min(zip::MOST_END_SEARCH as u64);
        let mut tail = vec![0; tail_len as usize];
        file.seek(SeekFrom::Start(len - tail_len)).map_err(io)?;
        file.read_exact(&mut tail).map_err(io)?;
        let end = zip::find_end(&tail, len)?;
        let mut directory = vec![0; end.directory_len as usize];
        file.seek(SeekFrom::Start(end.directory_at)).map_err(io)?;
        file.read_exact(&mut directory).map_err(io)?;
        let mut entries = HashMap::new();
        for entry in zip::directory(&directory, &end)? {
            // As deep as a folder's files may be: a mod sent to another machine is written out.
            if entry.name.split('/').count() > MOST_DEPTH + 1 {
                return Err(format!("folders more than {MOST_DEPTH} deep"));
            }
            let Some(k) = key(entry.name.as_bytes()) else {
                // Litter is left out; any other name the game could not ask for refuses the
                // archive, as it refuses a folder holding such a file.
                if entry.name.split('/').any(is_clutter) {
                    continue;
                }
                return Err(rc2k_core::mods::overlay::BadPath::Character(entry.name).to_string());
            };
            // The local header says what the directory says, or the archive is not one.
            check_local(&mut file, &entry, &io)?;
            if entries.insert(k, entry.clone()).is_some() {
                return Err(format!(
                    "the files {} and another differ only in case",
                    entry.name
                ));
            }
        }
        Ok(Archive {
            path: path.to_path_buf(),
            entries,
        })
    }

    /// The names of the files in the order of the archive's own names, the litter left out.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .entries
            .values()
            .map(|e| e.name.clone())
            .filter(|n| !n.split('/').any(is_clutter))
            .collect();
        names.sort();
        names
    }

    /// Whether the archive holds a file whose key is `wanted`.
    pub fn holds(&self, wanted: &[u8]) -> bool {
        key(wanted).is_some_and(|k| self.entries.contains_key(&k))
    }

    /// The file whose key is `wanted` (`overlay::key`), unpacked.
    pub fn read(&self, wanted: &[u8]) -> Result<Vec<u8>, String> {
        self.read_up_to(wanted, None)
    }

    /// The same, or only its first `head` bytes (the rest is not unpacked).
    fn read_up_to(&self, wanted: &[u8], head: Option<usize>) -> Result<Vec<u8>, String> {
        let entry = key(wanted)
            .and_then(|k| self.entries.get(&k))
            .ok_or_else(|| format!("{} {NO_SUCH_FILE}", self.path.display()))?;
        let io = |e: std::io::Error| format!("{} cannot be read: {e}", self.path.display());
        let mut file = open_regular(&self.path)?;
        check_local(&mut file, entry, &io)?;
        let mut packed = vec![0; entry.packed_len as usize];
        file.read_exact(&mut packed).map_err(io)?;
        match head {
            Some(limit) => zip::unpack_head(entry, &packed, limit),
            None => zip::unpack(entry, &packed),
        }
    }
}

/// Opens the archive at `path`, which must be a regular file: a pipe, a device or a socket (that
/// would block or never end) and a link are refused before anything is opened.
fn open_regular(path: &Path) -> Result<std::fs::File, String> {
    let kind = std::fs::symlink_metadata(path)
        .map_err(|e| format!("{} cannot be read: {e}", path.display()))?
        .file_type();
    if !kind.is_file() {
        let what = if kind.is_symlink() {
            "a link"
        } else if kind.is_dir() {
            "a folder"
        } else {
            "not a regular file (a pipe, a device or a socket)"
        };
        return Err(format!(
            "{} is {what}: only a regular .zip file is read",
            path.display()
        ));
    }
    std::fs::File::open(path).map_err(|e| format!("{} cannot be read: {e}", path.display()))
}

/// Leaves `file` where the data of `entry` begins, after its local header was compared with the
/// directory's entry (`zip::data_offset`).
fn check_local(
    file: &mut std::fs::File,
    entry: &zip::Entry,
    io: &dyn Fn(std::io::Error) -> String,
) -> Result<(), String> {
    file.seek(SeekFrom::Start(entry.header_at)).map_err(io)?;
    let mut header = [0; zip::LOCAL_LEN];
    file.read_exact(&mut header).map_err(io)?;
    let skip = zip::data_offset(&header, entry)? - zip::LOCAL_LEN as u64;
    let mut name = vec![0; entry.name.len()];
    file.read_exact(&mut name).map_err(io)?;
    zip::check_local_name(&name, entry)?;
    // The rest of the name field's room is the extra field.
    let extra = skip - name.len() as u64;
    file.seek(SeekFrom::Current(extra as i64)).map_err(io)?;
    Ok(())
}

/// Where a mod's files are.
enum Source {
    Folder(PathBuf),
    /// An archive, and the player's saved copies of its files (`mods::store`), which a build reads
    /// in place of the archive's: the mod is assessed, fingerprinted, measured and sent as it is
    /// played.
    Archive(Archive, Saved),
}

/// The player's saved copies of an archive mod's files: each path from the mod's root with `/`
/// and its length, sorted by path.
struct Saved {
    id: String,
    files: Vec<(String, u64)>,
}

impl Saved {
    /// None: an archive that is not in the `mods` folder (one a player picked to add).
    fn none() -> Self {
        Saved {
            id: String::new(),
            files: Vec::new(),
        }
    }

    /// The saved copies of the mod `id`.
    fn of(id: &str) -> Result<Self, String> {
        Ok(Saved {
            id: id.to_owned(),
            files: super::store::saved_files(id)?,
        })
    }

    fn len(&self, path: &str) -> Option<u64> {
        self.files
            .binary_search_by(|(p, _)| p.as_str().cmp(path))
            .ok()
            .map(|n| self.files[n].1)
    }
}

/// The archive `archive` of the mod `name` of `mods`, with the player's saved copies of its files.
fn archive_source(archive: Archive, name: &str) -> Result<Source, String> {
    Ok(Source::Archive(archive, Saved::of(name)?))
}

impl Source {
    /// The mod's files as paths from its root with `/`, the manifest, the notes (`README.md`) and the
    /// litter left out.
    fn files(&self) -> Result<Vec<String>, String> {
        match self {
            Source::Folder(dir) => {
                let mut files = Vec::new();
                files_under(dir, dir, 0, &mut files)?;
                files.retain(|name| !is_notes(name));
                Ok(files)
            }
            Source::Archive(archive, saved) => {
                let mut names: Vec<String> = archive
                    .names()
                    .into_iter()
                    .filter(|name| !name.eq_ignore_ascii_case(MANIFEST) && !is_notes(name))
                    .collect();
                // A saved copy of a file the archive does not have is a file of the mod too.
                let extra: Vec<String> = saved
                    .files
                    .iter()
                    .map(|(path, _)| path)
                    .filter(|path| !archive.holds(path.as_bytes()))
                    .cloned()
                    .collect();
                names.extend(extra);
                Ok(names)
            }
        }
    }

    /// The file's bytes, or only its first `head` when asked.
    fn read(&self, path: &str, head: Option<usize>) -> Result<Vec<u8>, String> {
        match self {
            Source::Folder(dir) => {
                let place = dir.join(path);
                // Only a file of the folder itself is opened: a link could lead anywhere, and a
                // pipe or a device would never end.
                let kind = std::fs::symlink_metadata(&place).map_err(|e| e.to_string())?;
                if !kind.is_file() {
                    return Err(format!(
                        "{} is a link or another special file, which a mod cannot hold",
                        place.display()
                    ));
                }
                let file = std::fs::File::open(place).map_err(|e| e.to_string())?;
                let mut bytes = Vec::new();
                file.take(head.map_or(u64::MAX, |n| n as u64))
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                Ok(bytes)
            }
            Source::Archive(archive, saved) => {
                if saved.len(path).is_none() {
                    return archive.read_up_to(path.as_bytes(), head);
                }
                let bytes = super::store::read(&saved.id, path)?
                    .ok_or_else(|| format!("the saved {path} went away while it was read"))?;
                Ok(match head {
                    Some(n) => bytes.into_iter().take(n).collect(),
                    None => bytes,
                })
            }
        }
    }

    fn manifest(&self) -> Result<String, String> {
        // One byte past the most: enough for the parser to refuse a longer manifest by its size.
        let bytes = self.read(MANIFEST, Some(rc2k_core::mods::MOST_MANIFEST_BYTES + 1))?;
        String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".to_owned())
    }
}

/// The files under `dir` as paths from `root` with `/`, the litter left out. A link, a file
/// that is neither a file nor a folder, or a name that is not text is a reason to refuse the
/// whole mod.
fn files_under(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) -> Result<(), String> {
    if depth > MOST_DEPTH {
        return Err(format!("folders more than {MOST_DEPTH} deep"));
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("the folder {} cannot be listed: {e}", dir.display()))?
        .collect::<Result<_, _>>()
        .map_err(|e| format!("the folder {} cannot be listed: {e}", dir.display()))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let Some(text) = name.to_str() else {
            return Err(format!("the name {} is not text", name.to_string_lossy()));
        };
        if is_clutter(text) {
            continue;
        }
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
        if kind.is_dir() {
            files_under(root, &path, depth + 1, out)?;
        } else if kind.is_file() {
            let relative = path.strip_prefix(root).unwrap_or(&path);
            let parts: Vec<_> = relative.iter().map(|p| p.to_string_lossy()).collect();
            let relative = parts.join("/");
            // The manifest is the folder's own file, not one of the mod's.
            if relative != MANIFEST {
                out.push(relative);
                // Stop listing a folder that holds far more than a mod may.
                if out.len() > LOCAL_FILES_MOST {
                    return Err(format!("it holds more than {LOCAL_FILES_MOST} files"));
                }
            }
        } else {
            return Err(format!(
                "{} is a link or another special file, which a mod cannot hold",
                path.display()
            ));
        }
    }
    Ok(())
}

/// The mod `name` in `source` assessed; `base_len` is the length of the text the game's paths
/// begin with.
fn one(source: &Source, name: &str, base_len: usize) -> Result<Accepted, String> {
    judged(source, name, base_len, &mut Told::default())
}

/// `one`, with every fault of the mod's stages and rallies put in `told`.
fn judged(
    source: &Source,
    name: &str,
    base_len: usize,
    told: &mut Told,
) -> Result<Accepted, String> {
    // First of all: a mod for a later game may be anything this game does not know.
    let manifest = source.manifest();
    if let Ok(text) = &manifest
        && let Some(why) = needs_newer_game(text, game_version())
    {
        return Err(why);
    }
    // The count and size come from the directory or the metadata, before any other file is read:
    // `assess` holds the play data of the mod in memory.
    check_size(source)?;
    let files = source.files()?;
    let found = Found {
        folder: name,
        archive: matches!(source, Source::Archive(..)),
        manifest: manifest.as_deref().map_err(Clone::clone),
        files: &files,
    };
    let language = crate::language::own_texts::game_language_name();
    let mut read = |path: &str, head: Option<usize>| source.read(path, head);
    judge(&found, base_len, &language, &mut read, told)
}

/// This program's version, as the mods' `game` asks for it.
fn game_version() -> rc2k_core::mods::manifest::Version {
    env!("CARGO_PKG_VERSION")
        .parse()
        .expect("the package version is three numbers")
}

/// The stage edit lists of an accepted mod (`rc2k_core::stage_edit::merge`): each file's key and
/// its text, or why it could not be read.
fn edit_lists(
    source: &Source,
    accepted: &Result<Accepted, String>,
) -> Vec<(String, Result<String, String>)> {
    let Ok(accepted) = accepted else {
        return Vec::new();
    };
    if !accepted.keys.iter().any(|k| stage_of_key(k).is_some()) {
        return Vec::new();
    }
    let Ok(files) = source.files() else {
        return Vec::new();
    };
    files
        .iter()
        .filter_map(|path| Some((key(path.as_bytes())?, path)))
        .filter(|(key, _)| stage_of_key(key).is_some())
        .map(|(key, path)| {
            let most = rc2k_core::mods::MOST_EDIT_TEXT_BYTES + 1;
            let text = source.read(path, Some(most)).and_then(|bytes| {
                String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".to_owned())
            });
            (key, text)
        })
        .collect()
}

/// The mod `name` of `root` as a source: its folder, or its archive.
fn open_source(root: &Path, name: &str) -> Result<Source, String> {
    let dir = root.join(name);
    if dir.is_dir() {
        return Ok(Source::Folder(dir));
    }
    let archive = root.join(format!("{name}{ARCHIVE_ENDING}"));
    archive_source(Archive::open(&archive)?, name)
}

/// How many bytes the files of the mod `name` of `root` hold (its manifest too) and how many files
/// that is, read from the folder's or the archive's directory: nothing is read.
pub fn measure(root: &Path, name: &str) -> Result<(u64, usize), String> {
    measure_source(&open_source(root, name)?)
}

fn measure_source(source: &Source) -> Result<(u64, usize), String> {
    let mut files = source.files()?;
    files.push(MANIFEST.to_owned());
    let mut bytes = 0u64;
    for path in &files {
        bytes += match source {
            Source::Folder(dir) => std::fs::metadata(dir.join(path))
                .map_err(|e| format!("{path}: {e}"))?
                .len(),
            Source::Archive(archive, saved) => match saved.len(path) {
                Some(len) => len,
                None => key(path.as_bytes())
                    .and_then(|k| archive.entries.get(&k))
                    .map(|e| e.len)
                    .ok_or_else(|| format!("{path} is not in the archive"))?,
            },
        };
    }
    Ok((bytes, files.len()))
}

/// The most files a mod in `mods` may hold: a sanity bound far above any real pack (the hires
/// pack has under a thousand), so that a listing cannot run away.
const LOCAL_FILES_MOST: usize = 65_536;
/// The most bytes of play data a mod may have (the core's: its files are read within it, this
/// check refuses by the sizes alone, before any read, where the paths tell enough).
const PLAY_BYTES_MOST: u64 = rc2k_core::mods::assess::MOST_PLAY_BYTES;

/// Why a mod of these files (path, size) holds too much to be read, if it does.
fn size_problem(files: &[(String, u64)]) -> Option<String> {
    if files.len() > LOCAL_FILES_MOST {
        return Some(format!("it holds more than {LOCAL_FILES_MOST} files"));
    }
    let play: u64 = files
        .iter()
        .filter(|(path, _)| key(path.as_bytes()).is_some_and(|k| Area::of(&k).changes_play()))
        .map(|(_, len)| len)
        .sum();
    (play > PLAY_BYTES_MOST).then(|| {
        format!(
            "its files that decide play hold more than {} MB",
            PLAY_BYTES_MOST >> 20
        )
    })
}

/// Refuses a mod whose play data or file count is more than can be read, from the directory or
/// the metadata, before any read.
fn check_size(source: &Source) -> Result<(), String> {
    let mut files = source.files()?;
    files.push(MANIFEST.to_owned());
    let mut sized = Vec::with_capacity(files.len());
    for path in files {
        let len = match source {
            Source::Folder(dir) => std::fs::metadata(dir.join(&path))
                .map_err(|e| format!("{path}: {e}"))?
                .len(),
            Source::Archive(archive, saved) => saved.len(&path).unwrap_or_else(|| {
                key(path.as_bytes())
                    .and_then(|k| archive.entries.get(&k))
                    .map_or(0, |e| e.len)
            }),
        };
        sized.push((path, len));
    }
    size_problem(&sized).map_or(Ok(()), Err)
}

/// The mod a player picked, a `.zip` or (`folder`) a folder at `path` anywhere on the machine,
/// checked as a mod of the `mods` folder would be, under the id its manifest gives: the reason
/// when it is not one. Nothing is copied.
pub fn assess_picked(path: &Path, folder: bool, base_len: usize) -> Result<Accepted, String> {
    let source = if folder {
        if !path.is_dir() {
            return Err(format!("{} is not a folder", path.display()));
        }
        Source::Folder(path.to_path_buf())
    } else {
        Source::Archive(
            Archive::open(path)
                .map_err(|e| format!("it is not a zip file that can be read ({e})"))?,
            Saved::none(),
        )
    };
    let kind = if folder { "folder" } else { "zip file" };
    let manifest = source.manifest().map_err(|e| {
        format!("it is not a mod: the {kind} has no readable mod.toml at its top ({e})")
    })?;
    let id = rc2k_core::mods::manifest::Manifest::parse(&manifest)
        .map_err(|e| format!("mod.toml is not right: {e}"))?
        .id;
    // The sizes a mod may have are those of a mod of the folder (`check_size`, in `one`): a set
    // of large pictures is added from the page as it is copied in by hand. What a host can send
    // is the network's own, smaller bound, told where a mod is offered.
    one(&source, id.as_str(), base_len)
}

/// Every file of the mod `name` of `root`, the manifest included (as `mod.toml`), each as its
/// path from the mod's root with `/` and its bytes: what is sent to a machine that lacks the mod.
/// Refused when the mod holds more than a bundle may (`rc2k_core::net::mod_sync`).
pub fn read_all(root: &Path, name: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    use rc2k_core::net::mod_sync::{BUNDLE_BYTES_MOST, FILES_MOST};
    let source = open_source(root, name)?;
    let mut paths = source.files()?;
    paths.push(MANIFEST.to_owned());
    if paths.len() > FILES_MOST {
        return Err(format!("more than {FILES_MOST} files"));
    }
    let mut total = 0usize;
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        // One byte past what is left of the most: a longer file is told without being held.
        let left = (BUNDLE_BYTES_MOST as usize).saturating_sub(total);
        let bytes = source.read(&path, Some(left.saturating_add(1)))?;
        total += bytes.len();
        if total > BUNDLE_BYTES_MOST as usize {
            return Err(format!("more than {} MB", BUNDLE_BYTES_MOST >> 20));
        }
        files.push((path, bytes));
    }
    Ok(files)
}

/// Each name of a mods folder with the folder and the archive that carry it.
type Carriers = std::collections::BTreeMap<String, (Option<PathBuf>, Option<PathBuf>)>;

/// The folder and the archive that carry each name of `root`, a mod's place (a missing `root` has
/// none). Other files beside them are not mods and are not looked at; a folder that cannot be
/// listed is an error.
fn carriers(root: &Path) -> Result<Carriers, String> {
    let mut found = Carriers::new();
    let listing = match std::fs::read_dir(root) {
        Ok(listing) => listing,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(found),
        Err(e) => {
            return Err(format!(
                "the folder {} cannot be listed: {e}",
                root.display()
            ));
        }
    };
    for entry in listing.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_clutter(&name) {
            continue;
        }
        let path = entry.path();
        // A link to a folder is followed here: the player's own way of keeping a mod elsewhere. A link
        // to an archive is not (`Archive::open` refuses it with its reason).
        if path.is_dir() {
            found.entry(name).or_default().0 = Some(path);
        } else if let Some(stem) = name
            .len()
            .checked_sub(ARCHIVE_ENDING.len())
            .filter(|&at| {
                name.is_char_boundary(at) && name[at..].eq_ignore_ascii_case(ARCHIVE_ENDING)
            })
            .map(|at| name[..at].to_owned())
        {
            found.entry(stem).or_default().1 = Some(path);
        }
    }
    Ok(found)
}

/// The names of the mods `root` holds, as `scan` names them, whatever a check of them would say:
/// what is installed there.
pub fn names(root: &Path) -> Result<Vec<String>, String> {
    Ok(carriers(root)?.into_keys().collect())
}

/// What to do about a stage of a mod that is an archive, which the editor cannot save into.
#[cfg(debug_ui)]
const UNPACK: &str = "its mod is a .zip, which the editor cannot save into: unpack it into a folder of the mods folder and take the .zip away";

/// What is wrong with the mod `name` of `root`, read now, as the stage editor is told of it: every
/// fault of its stages and rallies, and the refusal's reason when it is none of theirs. None: the
/// game takes the mod.
#[cfg(debug_ui)]
pub fn faults(root: &Path, name: &str, base_len: usize) -> Option<Told> {
    let mut told = Told::default();
    let archive = root.join(format!("{name}{ARCHIVE_ENDING}"));
    let verdict = if archive.exists() && root.join(name).is_dir() {
        Err(both_there(name))
    } else {
        open_source(root, name).and_then(|source| {
            let verdict = judged(&source, name, base_len, &mut told);
            if matches!(source, Source::Archive(..)) {
                for stage in &mut told.stages {
                    stage.read = Err(UNPACK.to_owned());
                }
            }
            verdict
        })
    };
    verdict.err().map(|why| told.refused_for(&why))
}

/// The refusal of a name that both a folder and an archive have.
fn both_there(name: &str) -> String {
    format!(
        "both the folder {name} and the archive {name}{ARCHIVE_ENDING} are there: the \
         program does not choose between them; remove one"
    )
}

/// Every folder and archive of `root` (a missing `root` has none), by name, each assessed.
/// Other files beside them are not mods and are not looked at; a name held by both a folder and
/// an archive is held by neither (both are refused as one mod with the reason); a folder that
/// cannot be listed is an error.
pub fn scan(root: &Path, base_len: usize) -> Result<Vec<Folder>, String> {
    let found = carriers(root)?;
    Ok(found
        .into_iter()
        .map(|(name, (dir, archive))| match (dir, archive) {
            (Some(_), Some(_)) => Folder {
                result: Err(both_there(&name)),
                name,
                archive: None,
                edit_lists: Vec::new(),
            },
            (Some(dir), None) => {
                let source = Source::Folder(dir);
                let result = one(&source, &name, base_len);
                Folder {
                    edit_lists: edit_lists(&source, &result),
                    result,
                    name,
                    archive: None,
                }
            }
            (None, Some(path)) => {
                match Archive::open(&path).and_then(|archive| archive_source(archive, &name)) {
                    Ok(source) => {
                        let result = one(&source, &name, base_len);
                        let edit_lists = edit_lists(&source, &result);
                        let Source::Archive(archive, _) = source else {
                            unreachable!("made an archive above")
                        };
                        Folder {
                            archive: result.is_ok().then_some(archive),
                            result,
                            name,
                            edit_lists,
                        }
                    }
                    Err(why) => Folder {
                        result: Err(why),
                        name,
                        archive: None,
                        edit_lists: Vec::new(),
                    },
                }
            }
            (None, None) => unreachable!("every name has a folder or an archive"),
        })
        .collect())
}

#[cfg(test)]
mod hostile_tests;

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn scratch(name: &str) -> PathBuf {
        let dir = crate::test_support::scratch_dir("rc2k_mods", name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(super) fn manifest(id: &str) -> String {
        format!("id = \"{id}\"\nname = \"N\"\nversion = \"1.0.0\"\nauthor = \"A\"\n")
    }

    /// The head of a PCX picture the game can take.
    pub(super) fn pcx_head() -> Vec<u8> {
        let mut head = vec![0u8; 0x80];
        (head[0], head[3], head[0x41]) = (0x0A, 8, 1);
        head
    }

    pub(super) fn write(path: &Path, text: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[cfg(debug_ui)]
    #[test]
    fn what_is_wrong_with_one_mod_is_told_to_the_editor() {
        let root = scratch("faults");
        write(&root.join("good/mod.toml"), manifest("good").as_bytes());
        assert!(faults(&root, "good", 0).is_none());
        write(&root.join("bad/mod.toml"), manifest("bad").as_bytes());
        write(&root.join("bad/stages/s/stage.toml"), b"name = \"S\"");
        let told = faults(&root, "bad", 0).unwrap();
        assert_eq!(told.stages.len(), 1);
        assert!(told.stages[0].read.is_err() && !told.faults.is_empty());
        // Nothing the editor can do for a name that a folder and an archive have.
        write(&root.join("bad.zip"), b"");
        let told = faults(&root, "bad", 0).unwrap();
        assert!(told.stages.is_empty() && told.faults[0].why.contains("remove one"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn folders_are_read_in_order_and_assessed() {
        let root = scratch("order");
        write(&root.join("b/mod.toml"), manifest("b").as_bytes());
        write(&root.join("b/Files/A/TX1.PCX"), &pcx_head());
        write(&root.join("b/.git/config"), b"litter");
        write(&root.join("a/mod.toml"), manifest("a").as_bytes());
        write(&root.join("a/srclvls/level05/cdat00c"), b"c");
        write(&root.join("loose_file.txt"), b"not a mod");
        write(&root.join("bad/files/x.pcx"), b"no manifest");
        let found = scan(&root, 0).unwrap();
        let names: Vec<_> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "bad"]);
        assert_eq!(
            found[0].result.as_ref().unwrap().keys,
            ["srclvls/level05/cdat00c"]
        );
        assert_eq!(found[1].result.as_ref().unwrap().keys, ["files/a/tx1.pcx"]);
        let reason = found[2].result.as_ref().unwrap_err();
        assert!(reason.contains("mod.toml"), "{reason}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_mod_for_a_later_game_is_refused_with_the_version_whatever_else_it_holds() {
        let root = scratch("later");
        let text = manifest("later") + "game = \">= 999.0\"\nnew_key = 1\n";
        write(&root.join("later/mod.toml"), text.as_bytes());
        write(&root.join("later/new_folder/x.new"), b"?");
        let found = scan(&root, 0).unwrap();
        let reason = found[0].result.as_ref().unwrap_err();
        assert!(reason.contains("needs the game >= 999.0.0"), "{reason}");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A zip of `files` stored whole, as an archiver would write it.
    pub(super) fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut directory) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let at = out.len() as u32;
            let crc = zip::crc32(data);
            let sizes = [
                crc.to_le_bytes(),
                (data.len() as u32).to_le_bytes(),
                (data.len() as u32).to_le_bytes(),
            ]
            .concat();
            out.extend([0x50, 0x4B, 3, 4, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            out.extend(&sizes);
            out.extend((name.len() as u16).to_le_bytes());
            out.extend([0, 0]);
            out.extend(name.as_bytes());
            out.extend(*data);
            directory.extend([0x50, 0x4B, 1, 2, 20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            directory.extend(&sizes);
            directory.extend((name.len() as u16).to_le_bytes());
            directory.extend([0; 12]);
            directory.extend(at.to_le_bytes());
            directory.extend(name.as_bytes());
        }
        let from = out.len() as u32;
        out.extend(&directory);
        out.extend([0x50, 0x4B, 5, 6, 0, 0, 0, 0]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((directory.len() as u32).to_le_bytes());
        out.extend(from.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    #[test]
    fn an_archive_is_read_like_a_folder() {
        let root = scratch("zip");
        let m = manifest("z");
        write(
            &root.join("z.ZIP"),
            &zip_of(&[
                ("mod.toml", m.as_bytes()),
                ("Files/A/TX1.PCX", &pcx_head()),
                ("srclvls/level05/cdat00c", b"course"),
            ]),
        );
        let found = scan(&root, 0).unwrap();
        assert_eq!(found.len(), 1);
        let accepted = found[0].result.as_ref().unwrap();
        assert!(accepted.archive);
        assert_eq!(
            accepted.keys,
            ["files/a/tx1.pcx", "srclvls/level05/cdat00c"]
        );
        let archive = found[0].archive.as_ref().unwrap();
        assert_eq!(archive.read(b"FILES\\a\\tx1.pcx").unwrap(), pcx_head());
        assert!(archive.read(b"files/a/none.pcx").is_err());
        // The same files in a folder have the same fingerprint.
        write(&root.join("f/mod.toml"), manifest("f").as_bytes());
        write(&root.join("f/srclvls/level05/cdat00c"), b"course");
        let folder = scan(&root, 0).unwrap();
        let by = |n: &str| {
            folder
                .iter()
                .find(|f| f.name == n)
                .unwrap()
                .result
                .as_ref()
                .unwrap()
                .fingerprint
        };
        assert_eq!(by("f"), by("z"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_picked_file_or_folder_is_checked_under_the_id_of_its_manifest() {
        let root = scratch("picked");
        // A zip with any name, a folder with any name: the id is the manifest's.
        write(
            &root.join("whatever.zip"),
            &zip_of(&[
                ("mod.toml", manifest("zed").as_bytes()),
                ("files/a/tx1.pcx", &pcx_head()),
            ]),
        );
        let accepted = assess_picked(&root.join("whatever.zip"), false, 0).unwrap();
        assert_eq!(accepted.manifest.id.as_str(), "zed");
        assert!(accepted.archive);
        write(&root.join("any/mod.toml"), manifest("eff").as_bytes());
        write(&root.join("any/files/a/tx1.pcx"), &pcx_head());
        let accepted = assess_picked(&root.join("any"), true, 0).unwrap();
        assert_eq!(accepted.manifest.id.as_str(), "eff");
        // What is no mod says so: text, a zip with no manifest at its top, a folder given as a file.
        write(&root.join("text.zip"), b"only text");
        let why = assess_picked(&root.join("text.zip"), false, 0).unwrap_err();
        assert!(why.contains("zip"), "{why}");
        write(
            &root.join("deep.zip"),
            &zip_of(&[("m/mod.toml", b"x"), ("m/f.pcx", b"x")]),
        );
        let why = assess_picked(&root.join("deep.zip"), false, 0).unwrap_err();
        assert!(
            why.contains("not a mod") && why.contains("mod.toml"),
            "{why}"
        );
        assert!(assess_picked(&root.join("any"), false, 0).is_err());
        assert!(assess_picked(&root.join("deep.zip"), true, 0).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A mod in an archive gives a program its pictures, sounds and models as a mod in a folder
    /// does: only the names the editor's store can hold are looked for there first.
    #[test]
    fn an_archive_mod_reads_its_own_files_of_any_kind() {
        let root = scratch("own_archive");
        write(
            &root.join("m.zip"),
            &zip_of(&[
                ("mod.toml", manifest("m").as_bytes()),
                ("programs/page.png", b"picture"),
                ("programs/sounds/go.wav", b"sound"),
            ]),
        );
        let place = super::super::OwnPlace {
            id: "m".to_owned(),
            archive: Some(Archive::open(&root.join("m.zip")).unwrap()),
            root: None,
        };
        assert_eq!(place.read("programs/page.png"), Ok(b"picture".to_vec()));
        assert_eq!(place.read("programs/sounds/go.wav"), Ok(b"sound".to_vec()));
        assert_eq!(
            place.read("programs/none.png"),
            Err(super::super::OwnError::NotThere)
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_picked_mod_may_be_as_large_as_one_copied_in_by_hand() {
        // More files than a host sends of one mod: the page adds it as the folder would hold it.
        let root = scratch("picked_large");
        let files = rc2k_core::net::mod_sync::FILES_MOST + 10;
        write(&root.join("pack/mod.toml"), manifest("pack").as_bytes());
        for n in 0..files {
            write(&root.join(format!("pack/files/a/tx{n}.pcx")), &pcx_head());
        }
        let accepted = assess_picked(&root.join("pack"), true, 0).unwrap();
        assert_eq!(accepted.manifest.id.as_str(), "pack");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn what_is_held_in_memory_is_bounded_and_the_total_size_is_not() {
        let sized = |names: &[(&str, u64)]| -> Vec<(String, u64)> {
            names.iter().map(|&(n, l)| (n.to_owned(), l)).collect()
        };
        // Many big pictures: a texture pack of any size.
        assert_eq!(size_problem(&sized(&[("files/a/tx1.png", 3 << 30)])), None);
        assert!(size_problem(&sized(&[("srclvls/x.dat", PLAY_BYTES_MOST + 1)])).is_some());
        let many: Vec<(String, u64)> = (0..=LOCAL_FILES_MOST)
            .map(|n| (format!("f{n}"), 0))
            .collect();
        assert!(size_problem(&many).unwrap().contains("files"));
    }

    /// A mod shaped like the hires pack (more than 32 MB of big pictures, many files) is read as a
    /// folder and as an archive.
    #[test]
    fn a_mod_of_many_big_pictures_is_accepted_as_folder_and_as_zip() {
        let root = scratch("hires");
        let mut picture = pcx_head();
        picture.resize(7 << 20, 0);
        write(&root.join("f/mod.toml"), manifest("f").as_bytes());
        let mut files = vec![("mod.toml".to_owned(), manifest("z").into_bytes())];
        for n in 0..6 {
            write(&root.join(format!("f/files/a/tx{n}.pcx")), &picture);
            files.push((format!("files/a/tx{n}.pcx"), picture.clone()));
        }
        let borrowed: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .collect();
        write(&root.join("z.zip"), &zip_of(&borrowed));
        let found = scan(&root, 0).unwrap();
        for f in &found {
            assert!(
                f.result.is_ok(),
                "{}: {:?}",
                f.name,
                f.result.as_ref().err()
            );
        }
        assert_eq!(found.len(), 2);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_archive_with_a_name_the_game_cannot_ask_for_is_refused() {
        let root = scratch("badname");
        write(
            &root.join("c.zip"),
            &zip_of(&[
                ("mod.toml", manifest("c").as_bytes()),
                ("files/caf\u{e9}.pcx", &pcx_head()),
            ]),
        );
        write(
            &root.join("l.zip"),
            &zip_of(&[
                ("mod.toml", manifest("l").as_bytes()),
                ("files/a/tx1.pcx", &pcx_head()),
                ("__MACOSX/._x.pcx", b"x"),
                (".DS_Store", b"x"),
            ]),
        );
        let found = scan(&root, 0).unwrap();
        let by = |n: &str| found.iter().find(|f| f.name == n).unwrap();
        let why = by("c").result.as_ref().unwrap_err();
        assert!(why.contains("caf"), "{why}");
        assert!(
            by("l").result.is_ok(),
            "{:?}",
            by("l").result.as_ref().err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_notes_of_a_mod_are_not_its_files() {
        let root = scratch("notes");
        let pic = pcx_head();
        write(&root.join("f/mod.toml"), manifest("f").as_bytes());
        write(&root.join("f/files/a/tx1.pcx"), &pic);
        write(&root.join("g/mod.toml"), manifest("g").as_bytes());
        write(&root.join("g/files/a/tx1.pcx"), &pic);
        write(&root.join("g/README.md"), b"# what this mod is");
        let with_notes = |name: &str, notes: bool| {
            let mut entries = vec![
                ("mod.toml", manifest(name).into_bytes()),
                ("files/a/tx1.pcx", pic.clone()),
            ];
            if notes {
                entries.push(("readme.md", b"notes".to_vec()));
            }
            let entries: Vec<(&str, &[u8])> =
                entries.iter().map(|(n, b)| (*n, b.as_slice())).collect();
            zip_of(&entries)
        };
        write(&root.join("h.zip"), &with_notes("h", false));
        write(&root.join("i.zip"), &with_notes("i", true));
        let found = scan(&root, 0).unwrap();
        let ok = |n: &str| {
            let f = found.iter().find(|f| f.name == n).unwrap();
            f.result.as_ref().unwrap_or_else(|e| panic!("{n}: {e}"))
        };
        // The notes change neither the list of files nor the fingerprint.
        assert_eq!(ok("f").keys, ok("g").keys);
        assert_eq!(ok("g").keys, ["files/a/tx1.pcx"]);
        assert_eq!(ok("f").fingerprint, ok("g").fingerprint);
        assert_eq!(ok("h").keys, ok("i").keys);
        assert_eq!(ok("h").fingerprint, ok("i").fingerprint);
        // Notes deeper in the folder are a file of the mod, as before.
        write(&root.join("f/files/README.md"), b"x");
        let again = scan(&root, 0).unwrap();
        let f = again.iter().find(|f| f.name == "f").unwrap();
        assert!(f.result.as_ref().unwrap().keys.len() > 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_folder_and_an_archive_of_one_name_are_both_refused() {
        let root = scratch("both");
        write(&root.join("z/mod.toml"), manifest("z").as_bytes());
        write(&root.join("z/files/x.pcx"), b"x");
        write(
            &root.join("z.zip"),
            &zip_of(&[
                ("mod.toml", manifest("z").as_bytes()),
                ("files/x.pcx", b"y"),
            ]),
        );
        let found = scan(&root, 0).unwrap();
        assert_eq!(found.len(), 1);
        let why = found[0].result.as_ref().unwrap_err();
        assert!(why.contains("both") && why.contains("z.zip"), "{why}");
        assert!(found[0].archive.is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_broken_archive_is_refused_with_its_reason() {
        let root = scratch("broken");
        write(
            &root.join("z.zip"),
            b"this is not a zip file at all, it is only text",
        );
        write(
            &root.join("e.zip"),
            &zip_of(&[("mod.toml", manifest("e").as_bytes()), ("../x.pcx", b"x")]),
        );
        write(&root.join("n.zip"), &zip_of(&[("files/x.pcx", b"x")]));
        let found = scan(&root, 0).unwrap();
        let why = |n: &str| {
            found
                .iter()
                .find(|f| f.name == n)
                .unwrap()
                .result
                .as_ref()
                .unwrap_err()
                .clone()
        };
        assert!(why("z").contains("zip"), "{}", why("z"));
        assert!(why("e").contains(".."), "{}", why("e"));
        assert!(why("n").contains("mod.toml"), "{}", why("n"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_file_the_game_cannot_use_refuses_a_folder_and_an_archive_by_name() {
        let root = scratch("looks");
        write(&root.join("f/mod.toml"), manifest("f").as_bytes());
        write(&root.join("f/files/d/snd/x.wav"), b"ID3 an mp3 renamed");
        write(
            &root.join("z.zip"),
            &zip_of(&[
                ("mod.toml", manifest("z").as_bytes()),
                ("files/a/tx1.pcx", &pcx_head()),
                ("files/g/frnt/obj0601.ro3", &[1; 60]),
            ]),
        );
        let found = scan(&root, 0).unwrap();
        let reason = found[0].result.as_ref().unwrap_err();
        assert!(
            reason.contains("files/d/snd/x.wav") && reason.contains("WAVE"),
            "{reason}"
        );
        let reason = found[1].result.as_ref().unwrap_err();
        assert!(reason.contains("obj0601.ro3"), "{reason}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn no_mods_folder_is_no_mods() {
        let root = scratch("none");
        assert!(scan(&root.join("missing"), 0).unwrap().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_inside_a_mod_refuses_the_mod() {
        let root = scratch("link");
        write(&root.join("m/mod.toml"), manifest("m").as_bytes());
        write(&root.join("m/files/x.pcx"), b"x");
        std::os::unix::fs::symlink("/etc/hostname", root.join("m/files/y.pcx")).unwrap();
        let found = scan(&root, 0).unwrap();
        let reason = found[0].result.as_ref().unwrap_err();
        assert!(reason.contains("link"), "{reason}");
        std::fs::remove_dir_all(root).unwrap();
    }
}
