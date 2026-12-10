//! Reading a mod out of a `.zip` without unpacking it: the archive's directory (where each
//! file is, how it is packed) and one file's bytes. Entries stored or deflated are read
//! (`miniz_oxide`, as everywhere in the program); an archive that is encrypted, uses another
//! packing, is in several parts or in the 64-bit form, or holds a name that could leave its
//! folder (`..`, a leading `/`, a drive, `\`) is refused with the reason, whole.
//!
//! The reader is given bytes, not a file: the program reads the end of the archive for the
//! directory, then each file's range when it is asked for.

/// The most a file of an archive may hold unpacked (a guard against an archive that inflates
/// to far more than its directory says).
pub const MOST_FILE_BYTES: u64 = 0x1000_0000;

const END_SIGNATURE: u32 = 0x0605_4B50;
const DIRECTORY_SIGNATURE: u32 = 0x0201_4B50;
const LOCAL_SIGNATURE: u32 = 0x0403_4B50;
/// The end record's length without its comment, a directory entry's without its texts, a
/// local header's without its texts.
const END_LEN: usize = 22;
const DIRECTORY_LEN: usize = 46;
/// The bytes of a local header before its name.
pub const LOCAL_LEN: usize = 30;
/// How far from the end of the archive its end record can be (a comment is at most 64 KiB).
pub const MOST_END_SEARCH: usize = END_LEN + 0xFFFF;

const STORED: u16 = 0;
const DEFLATED: u16 = 8;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Where the archive's directory is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct End {
    pub directory_at: u64,
    pub directory_len: u64,
    pub entries: usize,
}

/// The end record in `tail`, the last bytes of the archive (at most `MOST_END_SEARCH`), the
/// archive being `archive_len` long.
pub fn find_end(tail: &[u8], archive_len: u64) -> Result<End, String> {
    let bad = |why: &str| format!("not a usable zip archive: {why}");
    let last = tail
        .len()
        .checked_sub(END_LEN)
        .ok_or_else(|| bad("too short"))?;
    let at = (0..=last)
        .rev()
        .find(|&at| u32_at(tail, at) == Some(END_SIGNATURE))
        .ok_or_else(|| bad("no end record"))?;
    let (disk, directory_disk) = (u16_at(tail, at + 4), u16_at(tail, at + 6));
    if disk != Some(0) || directory_disk != Some(0) {
        return Err(bad("in several parts"));
    }
    let on_disk = u16_at(tail, at + 8).ok_or_else(|| bad("cut short"))?;
    let entries = u16_at(tail, at + 10).ok_or_else(|| bad("cut short"))?;
    let (len, from) = (u32_at(tail, at + 12), u32_at(tail, at + 16));
    let (Some(len), Some(from)) = (len, from) else {
        return Err(bad("cut short"));
    };
    if entries == 0xFFFF || len == u32::MAX || from == u32::MAX || on_disk != entries {
        return Err(bad("in the 64-bit form, which is not read"));
    }
    // The comment ends the archive: an end record inside a comment would show the game another
    // archive than an unzip tool shows.
    let comment = u16_at(tail, at + 20).ok_or_else(|| bad("cut short"))?;
    if usize::from(comment) != tail.len() - at - END_LEN {
        return Err(bad("its end record is not at its end"));
    }
    if u64::from(from) + u64::from(len) > archive_len {
        return Err(bad("its directory is past its end"));
    }
    // The directory ends where its end record begins: a record that is only text in the
    // comment of another one (and says where a directory lies elsewhere) does not.
    let record_at = archive_len
        .checked_sub((tail.len() - at) as u64)
        .ok_or_else(|| bad("its end record is longer than the archive is said to be"))?;
    if u64::from(from) + u64::from(len) != record_at {
        return Err(bad("its directory does not end at its end record"));
    }
    Ok(End {
        directory_at: from.into(),
        directory_len: len.into(),
        entries: entries.into(),
    })
}

/// How a file is packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packing {
    Stored,
    Deflated,
}

/// A file of the archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The name with `/`, as the archive has it.
    pub name: String,
    pub packing: Packing,
    pub crc: u32,
    pub packed_len: u64,
    pub len: u64,
    /// Where the file's local header is.
    pub header_at: u64,
}

/// Whether a name can leave the mod's folder or is not one name of a file: refused.
fn unsafe_name(name: &str) -> Option<&'static str> {
    if name.is_empty() || name.contains('\0') {
        return Some("an empty name");
    }
    if name.contains('\\') {
        return Some("a name with `\\` (archives use `/`)");
    }
    if name.starts_with('/') || name.as_bytes().get(1) == Some(&b':') {
        return Some("an absolute name");
    }
    if name.split('/').any(|part| part == "..") {
        return Some("a name with `..`");
    }
    None
}

/// The files of the archive from its directory (`bytes`, `end.directory_len` long); the
/// folders' entries (names ending in `/`) are left out.
pub fn directory(bytes: &[u8], end: &End) -> Result<Vec<Entry>, String> {
    let bad = |why: &str| format!("not a usable zip archive: {why}");
    let mut files = Vec::new();
    let mut at = 0;
    for _ in 0..end.entries {
        if u32_at(bytes, at) != Some(DIRECTORY_SIGNATURE) {
            return Err(bad("a directory entry is broken"));
        }
        let field = |n: usize| u16_at(bytes, at + n).ok_or_else(|| bad("cut short"));
        let word = |n: usize| u32_at(bytes, at + n).ok_or_else(|| bad("cut short"));
        let (flags, method) = (field(8)?, field(10)?);
        let (crc, packed, len) = (word(16)?, word(20)?, word(24)?);
        let (name_len, extra_len, comment_len) = (field(28)?, field(30)?, field(32)?);
        let header_at = word(42)?;
        let name_at = at + DIRECTORY_LEN;
        let name = bytes
            .get(name_at..name_at + usize::from(name_len))
            .ok_or_else(|| bad("cut short"))?;
        at = name_at + usize::from(name_len) + usize::from(extra_len) + usize::from(comment_len);
        // The name is UTF-8 when flag 11 says so, else the old code page: only plain ASCII
        // names are usable either way (`overlay::key` refuses the rest).
        let name = String::from_utf8_lossy(name).into_owned();
        if let Some(why) = unsafe_name(&name) {
            return Err(format!("the archive holds {why}: {name:?}"));
        }
        if name.ends_with('/') {
            continue;
        }
        if flags & 1 != 0 {
            return Err(format!("the file {name} is encrypted"));
        }
        let packing = match method {
            STORED => Packing::Stored,
            DEFLATED => Packing::Deflated,
            other => {
                return Err(format!(
                    "the file {name} is packed by method {other}, which is not read"
                ));
            }
        };
        if packed == u32::MAX || len == u32::MAX || header_at == u32::MAX {
            return Err(bad("a file is in the 64-bit form, which is not read"));
        }
        if u64::from(len) > MOST_FILE_BYTES {
            return Err(format!(
                "the file {name} is larger than {MOST_FILE_BYTES} bytes unpacked"
            ));
        }
        // The file's header and data lie before the directory: a length that reaches past it
        // would make the reader allocate (and read) what the archive does not hold.
        let data_ends = u64::from(header_at) + LOCAL_LEN as u64 + u64::from(packed);
        if data_ends > end.directory_at {
            return Err(format!(
                "the file {name} reaches into or past the directory"
            ));
        }
        if packing == Packing::Stored && packed != len {
            return Err(format!("the stored file {name} has two lengths"));
        }
        files.push(Entry {
            name,
            packing,
            crc,
            packed_len: packed.into(),
            len: len.into(),
            header_at: header_at.into(),
        });
    }
    Ok(files)
}

/// How many bytes follow the file's local header start before its data, from the header's first
/// `LOCAL_LEN` bytes, after the header is compared with the directory's entry for the file:
/// the method, the sizes and checksum (unless the header leaves them to a data descriptor, bit 3
/// of its flags) and the length of the name. An archive whose local headers say something other
/// than its directory is refused whole: a tool that walks the headers would show other files.
pub fn data_offset(header: &[u8], entry: &Entry) -> Result<u64, String> {
    let mismatch = |what: &str| {
        format!(
            "not a usable zip archive: the local header of {} differs from the directory in its {what}",
            entry.name
        )
    };
    if u32_at(header, 0) != Some(LOCAL_SIGNATURE) {
        return Err("a file's local header is broken".into());
    }
    let (Some(flags), Some(method), Some(name), Some(extra)) = (
        u16_at(header, 6),
        u16_at(header, 8),
        u16_at(header, 26),
        u16_at(header, 28),
    ) else {
        return Err("a file's local header is cut short".into());
    };
    let packing = match method {
        STORED => Packing::Stored,
        DEFLATED => Packing::Deflated,
        _ => return Err(mismatch("method")),
    };
    if packing != entry.packing {
        return Err(mismatch("method"));
    }
    if usize::from(name) != entry.name.len() {
        return Err(mismatch("name"));
    }
    if flags & 8 == 0 {
        if u32_at(header, 14) != Some(entry.crc) {
            return Err(mismatch("checksum"));
        }
        if u64::from(u32_at(header, 18).unwrap_or(u32::MAX)) != entry.packed_len {
            return Err(mismatch("packed size"));
        }
        if u64::from(u32_at(header, 22).unwrap_or(u32::MAX)) != entry.len {
            return Err(mismatch("size"));
        }
    }
    Ok(LOCAL_LEN as u64 + u64::from(name) + u64::from(extra))
}

/// Whether the name read from the local header (`name_bytes`, as long as the header says) is the
/// directory's name of the file.
pub fn check_local_name(name_bytes: &[u8], entry: &Entry) -> Result<(), String> {
    if String::from_utf8_lossy(name_bytes) == entry.name {
        Ok(())
    } else {
        Err(format!(
            "not a usable zip archive: the local header of {} differs from the directory in its name",
            entry.name
        ))
    }
}

pub use crate::checksum::crc32;

/// The file's bytes from its packed bytes, checked against the directory's length and CRC.
pub fn unpack(entry: &Entry, packed: &[u8]) -> Result<Vec<u8>, String> {
    let out = match entry.packing {
        Packing::Stored => packed.to_vec(),
        Packing::Deflated => miniz_oxide::inflate::decompress_to_vec_with_limit(
            packed,
            usize::try_from(entry.len).unwrap_or(usize::MAX),
        )
        .map_err(|e| format!("the file {} cannot be unpacked: {:?}", entry.name, e.status))?,
    };
    if out.len() as u64 != entry.len {
        return Err(format!(
            "the file {} is not the length the directory says",
            entry.name
        ));
    }
    if crc32(&out) != entry.crc {
        return Err(format!("the file {} fails its checksum", entry.name));
    }
    Ok(out)
}

/// The first `limit` bytes of a file from its packed bytes. A file no longer than `limit` is
/// read whole and checked as `unpack` checks it (its length and checksum against the
/// directory's): a caller that asks for a head large enough to hold the file has the file, and
/// must not get one the directory lies about. Of a longer file only the part of the data that
/// makes the head is unpacked, so its checksum cannot be checked.
pub fn unpack_head(entry: &Entry, packed: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress};
    if entry.len <= limit as u64 {
        return unpack(entry, packed);
    }
    let wanted = limit;
    if wanted == 0 {
        return Ok(Vec::new());
    }
    match entry.packing {
        Packing::Stored => Ok(packed[..wanted.min(packed.len())].to_vec()),
        Packing::Deflated => {
            let mut out = vec![0u8; wanted];
            let mut state = DecompressorOxide::new();
            let (status, _, written) = decompress(
                &mut state,
                packed,
                &mut out,
                0,
                TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
            );
            match status {
                TINFLStatus::Done | TINFLStatus::HasMoreOutput => {
                    out.truncate(written);
                    Ok(out)
                }
                other => Err(format!(
                    "the file {} cannot be unpacked: {other:?}",
                    entry.name
                )),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zip of `files` (name, bytes, deflate?), written by the test: local headers, the
    /// directory, the end record.
    pub fn build(files: &[(&str, &[u8], bool)], flags: u16, comment: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut directory = Vec::new();
        for (name, data, deflate) in files {
            let packed = if *deflate {
                miniz_oxide::deflate::compress_to_vec(data, 6)
            } else {
                data.to_vec()
            };
            let method = if *deflate { DEFLATED } else { STORED };
            let at = out.len() as u32;
            let crc = crc32(data);
            out.extend(LOCAL_SIGNATURE.to_le_bytes());
            out.extend([20, 0]);
            out.extend(flags.to_le_bytes());
            out.extend(method.to_le_bytes());
            out.extend([0; 4]);
            out.extend(crc.to_le_bytes());
            out.extend((packed.len() as u32).to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((name.len() as u16).to_le_bytes());
            out.extend([0, 0]);
            out.extend(name.as_bytes());
            out.extend(&packed);
            directory.extend(DIRECTORY_SIGNATURE.to_le_bytes());
            directory.extend([20, 0, 20, 0]);
            directory.extend(flags.to_le_bytes());
            directory.extend(method.to_le_bytes());
            directory.extend([0; 4]);
            directory.extend(crc.to_le_bytes());
            directory.extend((packed.len() as u32).to_le_bytes());
            directory.extend((data.len() as u32).to_le_bytes());
            directory.extend((name.len() as u16).to_le_bytes());
            directory.extend([0; 12]);
            directory.extend(at.to_le_bytes());
            directory.extend(name.as_bytes());
        }
        let from = out.len() as u32;
        out.extend(&directory);
        out.extend(END_SIGNATURE.to_le_bytes());
        out.extend([0; 4]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((directory.len() as u32).to_le_bytes());
        out.extend(from.to_le_bytes());
        out.extend((comment.len() as u16).to_le_bytes());
        out.extend(comment);
        out
    }

    /// Everything a reader does with `zip`: its files and their bytes.
    fn read_all(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
        let tail = &zip[zip.len().saturating_sub(MOST_END_SEARCH)..];
        let end = find_end(tail, zip.len() as u64)?;
        let dir = &zip[end.directory_at as usize..(end.directory_at + end.directory_len) as usize];
        let mut out = Vec::new();
        for entry in directory(dir, &end)? {
            let at = entry.header_at as usize;
            let data = at + data_offset(&zip[at..], &entry)? as usize;
            let name_at = at + LOCAL_LEN;
            check_local_name(&zip[name_at..name_at + entry.name.len()], &entry)?;
            let packed = &zip[data..data + entry.packed_len as usize];
            out.push((entry.name.clone(), unpack(&entry, packed)?));
        }
        Ok(out)
    }

    #[test]
    fn stored_and_deflated_files_are_read_back() {
        let big = vec![7u8; 5000];
        let zip = build(
            &[
                ("mod.toml", b"id = 1", false),
                ("files/a/x.pcx", &big, true),
                ("files/", b"", false),
            ],
            0,
            b"a comment",
        );
        let files = read_all(&zip).unwrap();
        assert_eq!(files.len(), 3 - 1);
        assert_eq!(files[0], ("mod.toml".to_owned(), b"id = 1".to_vec()));
        assert_eq!(files[1], ("files/a/x.pcx".to_owned(), big));
    }

    #[test]
    fn a_head_is_unpacked_without_the_rest() {
        let big: Vec<u8> = (0..20000u32).map(|n| (n * 7 % 251) as u8).collect();
        let zip = build(
            &[("a", &big, true), ("b", &big, false), ("c", b"ab", true)],
            0,
            b"",
        );
        let tail = &zip[zip.len().saturating_sub(MOST_END_SEARCH)..];
        let end = find_end(tail, zip.len() as u64).unwrap();
        let dir = &zip[end.directory_at as usize..(end.directory_at + end.directory_len) as usize];
        for (entry, whole) in directory(dir, &end)
            .unwrap()
            .iter()
            .zip([&big[..], &big, b"ab"])
        {
            let at = entry.header_at as usize;
            let data = at + data_offset(&zip[at..], entry).unwrap() as usize;
            let packed = &zip[data..data + entry.packed_len as usize];
            for limit in [0, 1, 128, 4096, 30000] {
                let head = unpack_head(entry, packed, limit).unwrap();
                assert_eq!(
                    head,
                    whole[..limit.min(whole.len())],
                    "{} {limit}",
                    entry.name
                );
            }
        }
    }

    #[test]
    fn a_local_header_that_differs_from_the_directory_is_refused() {
        let zip = build(&[("a.txt", b"hello", false)], 0, b"");
        let tail = &zip[zip.len().saturating_sub(MOST_END_SEARCH)..];
        let end = find_end(tail, zip.len() as u64).unwrap();
        let dir = &zip[end.directory_at as usize..(end.directory_at + end.directory_len) as usize];
        let entry = directory(dir, &end).unwrap().remove(0);
        assert!(data_offset(&zip[..LOCAL_LEN], &entry).is_ok());
        for (field, value, word) in [
            (8, 8u8, "method"),
            (14, 9, "checksum"),
            (18, 9, "packed size"),
            (22, 9, "size"),
            (26, 9, "name"),
        ] {
            let mut bad = zip.clone();
            bad[field] = value;
            let why = data_offset(&bad[..LOCAL_LEN], &entry).unwrap_err();
            assert!(why.contains("local header") && why.contains(word), "{why}");
        }
        assert!(check_local_name(b"a.txt", &entry).is_ok());
        assert!(check_local_name(b"b.txt", &entry).is_err());
        // A header that leaves its sizes to a data descriptor (bit 3) is not a mismatch.
        let mut later = zip.clone();
        later[6] = 8;
        later[14..26].fill(0);
        assert!(data_offset(&later[..LOCAL_LEN], &entry).is_ok());
    }

    #[test]
    fn a_head_that_holds_the_whole_file_is_checked_like_the_file() {
        let data = vec![7u8; 5000];
        let zip = build(&[("a.dat", &data, true)], 0, b"");
        let tail = &zip[zip.len().saturating_sub(MOST_END_SEARCH)..];
        let end = find_end(tail, zip.len() as u64).unwrap();
        let from = end.directory_at as usize;
        let entry = directory(&zip[from..from + end.directory_len as usize], &end)
            .unwrap()
            .remove(0);
        let at = entry.header_at as usize
            + data_offset(&zip[entry.header_at as usize..], &entry).unwrap() as usize;
        let packed = &zip[at..at + entry.packed_len as usize];
        assert_eq!(unpack_head(&entry, packed, 5000).unwrap(), data);
        assert_eq!(unpack_head(&entry, packed, 100).unwrap(), data[..100]);
        // The directory says less than the data makes, more, or another checksum: a head as
        // long as the file said is refused; the data is never unpacked past what was said.
        let shorter = Entry {
            len: 16,
            ..entry.clone()
        };
        assert!(unpack_head(&shorter, packed, 1 << 20).is_err());
        let longer = Entry {
            len: 100_000,
            ..entry.clone()
        };
        assert!(unpack_head(&longer, packed, 1 << 20).is_err());
        let other = Entry {
            crc: entry.crc ^ 1,
            ..entry.clone()
        };
        assert!(unpack_head(&other, packed, 5000).is_err());
        // A stored file: the same.
        let stored = Entry {
            packing: Packing::Stored,
            packed_len: 4,
            len: 4,
            crc: 0,
            ..entry
        };
        assert!(unpack_head(&stored, b"abcd", 4).is_err());
        assert_eq!(unpack_head(&stored, b"abcd", 2).unwrap(), b"ab");
    }

    #[test]
    fn a_wrong_checksum_or_length_is_refused() {
        let mut zip = build(&[("a", b"hello", false)], 0, b"");
        let at = LOCAL_LEN + 1;
        zip[at] ^= 1;
        assert!(read_all(&zip).unwrap_err().contains("checksum"));
    }

    #[test]
    fn encrypted_and_other_packings_are_refused() {
        let zip = build(&[("a", b"hello", false)], 1, b"");
        assert!(read_all(&zip).unwrap_err().contains("encrypted"));
        let mut zip = build(&[("a", b"hello", false)], 0, b"");
        // The directory's method field.
        let dir = zip.len() - END_LEN - (DIRECTORY_LEN + 1);
        zip[dir + 10] = 12;
        assert!(read_all(&zip).unwrap_err().contains("method 12"));
    }

    #[test]
    fn names_that_leave_the_folder_are_refused() {
        for name in ["../x", "a/../x", "/x", "c:x", "a\\b"] {
            let zip = build(&[(name, b"x", false)], 0, b"");
            assert!(read_all(&zip).is_err(), "{name}");
        }
        assert!(read_all(&build(&[("a/b..c", b"x", false)], 0, b"")).is_ok());
    }

    #[test]
    fn what_is_not_a_zip_is_refused() {
        assert!(find_end(b"short", 5).is_err());
        assert!(find_end(&[0; 100], 100).is_err());
        let mut zip = build(&[("a", b"x", false)], 0, b"");
        let n = zip.len();
        // A directory that claims to lie past the end.
        zip[n - 6] = 0xF0;
        assert!(find_end(&zip, n as u64).is_err());
    }

    #[test]
    fn a_zip_in_the_64_bit_form_is_refused() {
        let mut zip = build(&[("a", b"x", false)], 0, b"");
        let n = zip.len();
        zip[n - 10..n - 8].copy_from_slice(&[0xFF, 0xFF]);
        zip[n - 12..n - 10].copy_from_slice(&[0xFF, 0xFF]);
        assert!(find_end(&zip, n as u64).unwrap_err().contains("64-bit"));
    }

    /// Sets a directory entry's field of the one-file archive `zip` made by `build`.
    fn set_directory_word(zip: &mut [u8], field: usize, value: u32) {
        let dir = zip.len() - END_LEN - (DIRECTORY_LEN + 1);
        zip[dir + field..dir + field + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn a_file_reaching_past_the_directory_is_refused() {
        for packed in [0xFFFF_FFFE, 10_000] {
            let mut zip = build(&[("a", b"hello", true)], 0, b"");
            set_directory_word(&mut zip, 20, packed);
            assert!(
                read_all(&zip).unwrap_err().contains("directory"),
                "{packed}"
            );
        }
        let mut zip = build(&[("a", b"hello", false)], 0, b"");
        set_directory_word(&mut zip, 20, 3);
        assert!(read_all(&zip).unwrap_err().contains("two lengths"));
        let mut zip = build(&[("a", b"hello", false)], 0, b"");
        let n = zip.len();
        // A local header inside the directory.
        set_directory_word(&mut zip, 42, (n - END_LEN - 5) as u32);
        assert!(read_all(&zip).is_err());
    }

    #[test]
    fn an_end_record_inside_the_comment_is_refused() {
        // A whole archive in the comment: its own end record is the last in the tail.
        let inner = build(&[("evil", b"x", false)], 0, b"");
        let zip = build(&[("a", b"hello", false)], 0, &inner);
        assert!(find_end(&zip, zip.len() as u64).is_err());
        assert!(read_all(&zip).is_err());
        // An end record cut short by the end of the archive, and bytes after the comment.
        let mut cut = build(&[("a", b"hello", false)], 0, b"");
        cut.extend(b"trailing");
        assert!(find_end(&cut, cut.len() as u64).is_err());
        let plain = build(&[("a", b"hello", false)], 0, b"a comment");
        assert!(read_all(&plain).is_ok());
    }

    /// A tail said to be longer than the archive it ends is refused, not a subtraction that wraps.
    #[test]
    fn a_tail_longer_than_the_archive_is_said_to_be_is_refused() {
        let empty = build(&[], 0, b"");
        assert!(find_end(&empty, empty.len() as u64).is_ok());
        let why = find_end(&empty, 0).unwrap_err();
        assert!(why.contains("longer than the archive"), "{why}");
    }

    #[test]
    fn the_checksum_is_the_zips() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }
}
