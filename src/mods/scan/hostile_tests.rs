//! Hostile mods against the scan: archives and folders made to write outside their place, to
//! take the machine's memory, or to show the game other files than they hold. Each is refused
//! with its reason and nothing on the disk changes (a scan reads; it never unpacks).

use super::tests::{manifest, pcx_head, scratch, write, zip_of};
use super::*;

/// What a file outside the mods folder holds.
#[cfg(unix)]
const SECRET: &[u8] = b"kept from mods";

/// A file of a play-deciding kind (held in memory whole to be fingerprinted).
const PLAY_FILE: &str = "srclvls/x.dat";

/// An entry of an archive that may lie: `data` is what the archive holds, the rest is what its
/// directory says.
struct Lie {
    name: String,
    method: u16,
    data: Vec<u8>,
    packed: u32,
    len: u32,
    crc: u32,
}

const STORED: u16 = 0;
const DEFLATED: u16 = 8;

impl Lie {
    /// An honest stored file.
    fn stored(name: &str, data: &[u8]) -> Lie {
        Lie {
            name: name.to_owned(),
            method: STORED,
            data: data.to_vec(),
            packed: data.len() as u32,
            len: data.len() as u32,
            crc: zip::crc32(data),
        }
    }

    /// An honest deflated file.
    fn deflated(name: &str, plain: &[u8]) -> Lie {
        let data = miniz_oxide::deflate::compress_to_vec(plain, 6);
        Lie {
            name: name.to_owned(),
            method: DEFLATED,
            packed: data.len() as u32,
            len: plain.len() as u32,
            crc: zip::crc32(plain),
            data,
        }
    }
}

/// The archive of `entries`, each written at the place `place` gives it (its own, in order, when
/// `None`).
fn lying_zip(entries: &[Lie], place: impl Fn(usize) -> Option<u32>) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for (n, e) in entries.iter().enumerate() {
        let at = out.len() as u32;
        let sizes = [
            e.crc.to_le_bytes(),
            e.packed.to_le_bytes(),
            e.len.to_le_bytes(),
        ]
        .concat();
        out.extend([0x50, 0x4B, 3, 4, 20, 0, 0, 0]);
        out.extend(e.method.to_le_bytes());
        out.extend([0; 4]);
        out.extend(&sizes);
        out.extend((e.name.len() as u16).to_le_bytes());
        out.extend([0, 0]);
        out.extend(e.name.as_bytes());
        out.extend(&e.data);
        directory.extend([0x50, 0x4B, 1, 2, 20, 0, 20, 0, 0, 0]);
        directory.extend(e.method.to_le_bytes());
        directory.extend([0; 4]);
        directory.extend(&sizes);
        directory.extend((e.name.len() as u16).to_le_bytes());
        directory.extend([0; 12]);
        directory.extend(place(n).unwrap_or(at).to_le_bytes());
        directory.extend(e.name.as_bytes());
    }
    let from = out.len() as u32;
    out.extend(&directory);
    out.extend([0x50, 0x4B, 5, 6, 0, 0, 0, 0]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((directory.len() as u32).to_le_bytes());
    out.extend(from.to_le_bytes());
    out.extend([0, 0]);
    out
}

/// Every file and folder under `dir` with its size: what a scan must leave as it was.
fn listing(dir: &Path) -> Vec<(PathBuf, u64)> {
    let mut found = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(next) = open.pop() {
        for entry in std::fs::read_dir(&next).unwrap().flatten() {
            let kind = entry.file_type().unwrap();
            let size = if kind.is_file() {
                entry.metadata().unwrap().len()
            } else {
                0
            };
            found.push((entry.path(), size));
            if kind.is_dir() {
                open.push(entry.path());
            }
        }
    }
    found.sort();
    found
}

/// The scan of the mods folder `mods` of a scratch tree: why each mod was refused (`None` for
/// one accepted), by name. Checks that the tree is as it was.
fn refusals(top: &Path) -> Vec<(String, Option<String>)> {
    let before = listing(top);
    let found = scan(&top.join("mods"), 0).unwrap();
    assert_eq!(listing(top), before, "the scan changed the disk");
    found
        .into_iter()
        .map(|f| (f.name, f.result.err()))
        .collect()
}

/// Why the one archive `bytes` is refused.
fn refusal_of(name: &str, bytes: &[u8]) -> String {
    let top = scratch(&format!("hostile_{name}"));
    write(&top.join("mods/m.zip"), bytes);
    let found = refusals(&top);
    std::fs::remove_dir_all(top).unwrap();
    match found.as_slice() {
        [(_, Some(why))] => why.clone(),
        other => panic!("{name}: not refused: {other:?}"),
    }
}

#[test]
fn an_archive_with_a_name_that_leaves_its_place_or_names_a_device_is_refused() {
    let deep = format!("{}x.pcx", "a/".repeat(MOST_DEPTH + 1));
    let long = format!("files/{}.pcx", "x".repeat(300));
    let names = [
        "../x.pcx",
        "files/../../x.pcx",
        "files/..",
        "/abs/x.pcx",
        "C:/x.pcx",
        "c:x.pcx",
        "files\\..\\x.pcx",
        "\\\\server\\share\\x.pcx",
        "files/x.pcx\0.txt",
        "files/con.pcx",
        "files/NUL",
        "files/com1.txt",
        "files/nul .pcx",
        "files/aux/x.pcx",
        "files/x.pcx:stream",
        "files/x.pcx.",
        "files/x.pcx ",
        "files/ x.pcx",
        "files//x.pcx",
        "files/x\n.pcx",
        "files/x*.pcx",
        "files/caf\u{e9}.pcx",
        "var/rc2k.toml",
        "savedata/slot1",
        "~/x.pcx/..",
        &deep,
    ];
    let top = scratch("hostile_names");
    for (n, name) in names.iter().enumerate() {
        let id = format!("m{n}");
        write(
            &top.join(format!("mods/{id}.zip")),
            &zip_of(&[("mod.toml", manifest(&id).as_bytes()), (name, &pcx_head())]),
        );
    }
    // A name longer than a file system takes is no harm in an archive (nothing is unpacked), but
    // the scan must come through it.
    write(
        &top.join("mods/long.zip"),
        &zip_of(&[
            ("mod.toml", manifest("long").as_bytes()),
            (&long, &pcx_head()),
        ]),
    );
    let found = refusals(&top);
    for (n, name) in names.iter().enumerate() {
        let id = format!("m{n}");
        let (_, why) = found.iter().find(|(f, _)| *f == id).unwrap();
        assert!(why.is_some(), "{name:?} was accepted");
    }
    std::fs::remove_dir_all(top).unwrap();
}

#[test]
fn an_archive_holding_a_file_twice_is_refused() {
    let toml = manifest("m");
    for second in ["files/a/tx1.pcx", "FILES/A/TX1.PCX", "files\\a\\tx1.pcx"] {
        let why = refusal_of(
            "twice",
            &zip_of(&[
                ("mod.toml", toml.as_bytes()),
                ("files/a/tx1.pcx", &pcx_head()),
                (second, &pcx_head()),
            ]),
        );
        assert!(
            why.contains("differ only in case") || why.contains('\\'),
            "{why}"
        );
    }
    // Two manifests: the game would read one and a tool unpack the other.
    let why = refusal_of(
        "manifests",
        &zip_of(&[
            ("mod.toml", toml.as_bytes()),
            ("MOD.TOML", manifest("other").as_bytes()),
        ]),
    );
    assert!(why.contains("differ only in case"), "{why}");
}

#[test]
fn an_archive_whose_directory_lies_about_a_file_is_refused() {
    let toml = manifest("m");
    let honest = || Lie::stored("mod.toml", toml.as_bytes());
    let refused = |name: &str, lie: Lie| refusal_of(name, &lying_zip(&[honest(), lie], |_| None));

    // More in the data than the directory says, and less.
    let mut longer = Lie::deflated(PLAY_FILE, &[7; 100_000]);
    longer.len = 16;
    let why = refused("longer", longer);
    assert!(why.contains(PLAY_FILE), "{why}");
    let mut shorter = Lie::deflated(PLAY_FILE, &[7; 16]);
    shorter.len = 100_000;
    let why = refused("shorter", shorter);
    assert!(why.contains("not the length"), "{why}");

    // Another checksum than the bytes have.
    let mut other = Lie::stored(PLAY_FILE, b"the stage's own data");
    other.crc ^= 1;
    let why = refused("crc", other);
    assert!(why.contains("checksum"), "{why}");

    // A stored file of two lengths; a file that reaches past the archive's files; a file larger
    // than any file of a mod may be.
    let mut two = Lie::stored(PLAY_FILE, &[0; 64]);
    two.len = 1 << 20;
    let why = refused("two", two);
    assert!(why.contains("two lengths"), "{why}");
    let mut past = Lie::deflated(PLAY_FILE, &[0; 64]);
    past.packed = 0x7FFF_FFFF;
    let why = refused("past", past);
    assert!(why.contains("reaches"), "{why}");
    let mut huge = Lie::deflated(PLAY_FILE, &[0; 64]);
    huge.len = zip::MOST_FILE_BYTES as u32 + 1;
    let why = refused("huge", huge);
    assert!(why.contains("larger than"), "{why}");

    // Data that is not what its packing says.
    let mut rubbish = Lie::stored(PLAY_FILE, &[0xFF; 64]);
    rubbish.method = DEFLATED;
    let why = refused("rubbish", rubbish);
    assert!(why.contains("cannot be unpacked"), "{why}");

    // A file said to lie where there is no file's header (in the middle of the manifest's).
    let why = refusal_of(
        "nowhere",
        &lying_zip(&[honest(), Lie::stored(PLAY_FILE, &[1; 8])], |n| {
            (n == 1).then_some(3)
        }),
    );
    assert!(why.contains("header"), "{why}");
}

#[test]
fn an_archive_that_unpacks_to_far_more_than_it_holds_is_refused_before_it_is_unpacked() {
    let toml = manifest("m");
    // Thirty megabytes of nothing in a few kilobytes, said to be one kilobyte: the unpacking
    // stops at what the directory says.
    let mut bomb = Lie::deflated(PLAY_FILE, &vec![0; 30 << 20]);
    assert!(bomb.data.len() < 100_000);
    bomb.len = 1024;
    let started = std::time::Instant::now();
    let why = refusal_of(
        "bomb",
        &lying_zip(&[Lie::stored("mod.toml", toml.as_bytes()), bomb], |_| None),
    );
    assert!(why.contains("cannot be unpacked"), "{why}");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));

    // Many files of play data, each within a file's limit and together far past what the game
    // holds in memory: refused from the directory alone (the data here is not even a stream).
    let mut entries = vec![Lie::stored("mod.toml", toml.as_bytes())];
    for n in 0..40 {
        entries.push(Lie {
            name: format!("srclvls/x{n}.dat"),
            method: DEFLATED,
            data: vec![0xFF; 16],
            packed: 16,
            len: 200 << 20,
            crc: 0,
        });
    }
    let why = refusal_of("many", &lying_zip(&entries, |_| None));
    assert!(why.contains("more than 256 MB"), "{why}");

    // The same file's data given to every entry (an archive of overlapping files).
    let shared = Lie::deflated("srclvls/x0.dat", &vec![0; 200 << 20]);
    let mut entries = vec![Lie::stored("mod.toml", toml.as_bytes())];
    entries.extend((0..40).map(|n| Lie {
        name: format!("srclvls/x{n}.dat"),
        method: DEFLATED,
        data: if n == 0 {
            shared.data.clone()
        } else {
            Vec::new()
        },
        packed: shared.packed,
        len: shared.len,
        crc: shared.crc,
    }));
    let first = (30 + "mod.toml".len() + toml.len()) as u32;
    let why = refusal_of(
        "overlap",
        &lying_zip(&entries, |n| (n > 0).then_some(first)),
    );
    // Refused by the sizes the directory adds up to, or (as the shared entries' names are not the
    // first file's) already by the local header of the second.
    assert!(
        why.contains("more than 256 MB") || why.contains("local header"),
        "{why}"
    );
}

// Links are made with Unix calls.
#[cfg(unix)]
#[test]
fn a_folder_with_links_deep_folders_or_names_the_game_cannot_use_is_refused() {
    let top = scratch("hostile_folders");
    let mods = top.join("mods");
    let secret = top.join("outside/secret.txt");
    write(&secret, SECRET);
    let make = |id: &str| {
        write(&mods.join(id).join("mod.toml"), manifest(id).as_bytes());
        mods.join(id)
    };
    // A link to a file, to a folder, to itself, and to nothing.
    let dir = make("linkfile");
    std::os::unix::fs::symlink(&secret, dir.join("readme.txt")).unwrap();
    let dir = make("linkdir");
    std::os::unix::fs::symlink(top.join("outside"), dir.join("files")).unwrap();
    let dir = make("loop");
    std::os::unix::fs::symlink(&dir, dir.join("files")).unwrap();
    let dir = make("dangling");
    std::os::unix::fs::symlink("/nonexistent/x", dir.join("x.pcx")).unwrap();
    // The manifest itself a link.
    std::fs::create_dir_all(mods.join("linkmanifest/files")).unwrap();
    std::os::unix::fs::symlink(&secret, mods.join("linkmanifest/mod.toml")).unwrap();
    // Folders deeper than a mod's go.
    let dir = make("deep");
    write(
        &dir.join("a/".repeat(MOST_DEPTH + 1)).join("x.pcx"),
        &pcx_head(),
    );
    // Names a Linux folder can hold and the game cannot ask for.
    for (id, name) in [
        ("backslash", "files\\..\\x.pcx"),
        ("newline", "x\n.pcx"),
        ("device", "con.pcx"),
        ("spaced", "nul .txt"),
        ("stream", "x.pcx:s"),
        ("dot", "x.pcx."),
        ("accent", "caf\u{e9}.pcx"),
    ] {
        write(&make(id).join("files").join(name), &pcx_head());
    }
    // Two files that are one to Windows.
    let dir = make("twins");
    write(&dir.join("files/a/tx1.pcx"), &pcx_head());
    write(&dir.join("files/a/TX1.PCX"), &pcx_head());
    // The player's saves.
    write(&make("saves").join("var/rc2k.toml"), b"x");
    // A folder whose name is not its mod's id, or no id at all.
    write(&mods.join("Other Name/mod.toml"), manifest("m").as_bytes());
    write(&mods.join("con/mod.toml"), manifest("con").as_bytes());

    let found = refusals(&top);
    assert_eq!(found.len(), 17);
    for (name, why) in &found {
        assert!(why.is_some(), "{name} was accepted");
    }
    let why = |name: &str| {
        let (_, why) = found.iter().find(|(f, _)| f == name).unwrap();
        why.clone().unwrap()
    };
    for linked in ["linkfile", "linkdir", "loop", "dangling", "linkmanifest"] {
        assert!(why(linked).contains("link"), "{linked}: {}", why(linked));
    }
    assert!(why("deep").contains("deep"), "{}", why("deep"));
    // What the link leads to is neither read into a message nor touched.
    assert!(found.iter().all(|(_, why)| {
        !why.as_deref()
            .unwrap_or_default()
            .contains("kept from mods")
    }));
    assert_eq!(std::fs::read(&secret).unwrap(), SECRET);
    // A name with a line break is quoted on one line.
    assert!(why("newline").contains("x\\n.pcx"), "{}", why("newline"));
    std::fs::remove_dir_all(top).unwrap();
}

// Links are made with Unix calls.
#[cfg(unix)]
#[test]
fn a_picked_folder_whose_manifest_is_a_link_is_not_read() {
    let top = scratch("hostile_picked");
    let secret = top.join("outside/secret.toml");
    write(&secret, b"id = \"kept from mods\"\n");
    std::fs::create_dir_all(top.join("m")).unwrap();
    std::os::unix::fs::symlink(&secret, top.join("m/mod.toml")).unwrap();
    let why = assess_picked(&top.join("m"), true, 0).unwrap_err();
    assert!(why.contains("link"), "{why}");
    assert!(!why.contains("kept from mods"), "{why}");
    std::fs::remove_dir_all(top).unwrap();
}

/// The archive of a manifest and a file, with the second file's local header changed at `field`
/// (a byte offset in the header) to `value`.
fn with_local_changed(field: usize, value: &[u8]) -> Vec<u8> {
    let toml = manifest("m");
    let mut bytes = zip_of(&[
        ("mod.toml", toml.as_bytes()),
        ("files/a/tx1.pcx", &pcx_head()),
    ]);
    let second = bytes
        .windows(4)
        .enumerate()
        .filter(|(_, w)| *w == [0x50, 0x4B, 3, 4])
        .nth(1)
        .map(|(at, _)| at)
        .unwrap();
    bytes[second + field..second + field + value.len()].copy_from_slice(value);
    bytes
}

#[test]
fn an_archive_whose_local_headers_differ_from_its_directory_is_refused_whole() {
    // The honest archive is accepted, so the refusals below are the headers' own.
    let honest = with_local_changed(0, &[0x50, 0x4B, 3, 4]);
    let top = scratch("hostile_local_honest");
    write(&top.join("mods/m.zip"), &honest);
    assert_eq!(refusals(&top), [("m".to_owned(), None)]);
    std::fs::remove_dir_all(top).unwrap();

    let cases: [(&str, usize, &[u8], &str); 6] = [
        ("method", 8, &[8, 0], "method"),
        ("crc", 14, &[1, 2, 3, 4], "checksum"),
        ("packed", 18, &[1, 0, 0, 0], "packed size"),
        ("size", 22, &[1, 0, 0, 0], "size"),
        ("namelen", 26, &[3, 0], "name"),
        // The same length, another name.
        ("name", 30, b"files/a/tx2.pcx", "name"),
    ];
    for (label, field, value, word) in cases {
        let why = refusal_of(label, &with_local_changed(field, value));
        assert!(
            why.contains("local header") && why.contains(word),
            "{label}: {why}"
        );
        assert!(why.contains("files/a/tx1.pcx"), "{label}: {why}");
    }
}

#[test]
fn a_local_header_that_leaves_its_sizes_to_a_data_descriptor_is_not_a_mismatch() {
    // Flag bit 3: the sizes and checksum follow the data, the header holds zeros.
    let mut bytes = with_local_changed(6, &[8, 0]);
    let second = bytes
        .windows(4)
        .enumerate()
        .filter(|(_, w)| *w == [0x50, 0x4B, 3, 4])
        .nth(1)
        .map(|(at, _)| at)
        .unwrap();
    bytes[second + 14..second + 26].fill(0);
    let top = scratch("hostile_local_descriptor");
    write(&top.join("mods/m.zip"), &bytes);
    assert_eq!(refusals(&top), [("m".to_owned(), None)]);
    std::fs::remove_dir_all(top).unwrap();
}

// A pipe and a link are made with Unix calls.
#[cfg(unix)]
#[test]
fn a_zip_that_is_a_pipe_a_link_or_a_folder_is_refused_before_it_is_opened() {
    let top = scratch("hostile_not_regular");
    let mods = top.join("mods");
    std::fs::create_dir_all(&mods).unwrap();
    // A pipe nobody writes to: opening it for reading would wait for ever.
    let status = std::process::Command::new("mkfifo")
        .arg(mods.join("pipe.zip"))
        .status()
        .unwrap();
    assert!(status.success());
    // A link to an honest archive, and a folder named like an archive.
    let toml = manifest("m");
    write(
        &top.join("outside/real.zip"),
        &zip_of(&[("mod.toml", toml.as_bytes())]),
    );
    std::os::unix::fs::symlink(top.join("outside/real.zip"), mods.join("link.zip")).unwrap();
    // A real archive beside them is still read.
    write(
        &mods.join("m.zip"),
        &zip_of(&[
            ("mod.toml", toml.as_bytes()),
            ("files/a/tx1.pcx", &pcx_head()),
        ]),
    );
    let started = std::time::Instant::now();
    let found: Vec<_> = refusals(&top);
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    let why = |name: &str| {
        found
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, why)| why.clone())
            .unwrap_or_default()
    };
    assert!(
        why("pipe").contains("not a regular file"),
        "{}",
        why("pipe")
    );
    assert!(why("link").contains("a link"), "{}", why("link"));
    assert!(found.iter().any(|(n, why)| n == "m" && why.is_none()));
    std::fs::remove_dir_all(top).unwrap();
}
