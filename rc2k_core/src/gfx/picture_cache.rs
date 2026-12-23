//! The cache of the game's own copies of replacement pictures: a big picture takes time to read
//! and shrink, so what the game keeps of it (the picture shrunk to its own size) is saved
//! beside the options and read back the next time, as long as the file is the one it was made
//! from.
//!
//! An entry is the shrunk picture's pixels and the big picture's own size, behind a head that
//! names the file it was made from (its path, size and time of last change), the picture it
//! was shrunk to, and the second picture whose alpha it took, if any. Whoever reads an entry
//! asks with the key it would have made, and an entry made from anything else is not taken.

/// The version of the cache's making: what changes how a copy is made (the shrinking, the keying)
/// raises it, and every earlier entry is then made again.
pub const VERSION: u32 = 1;

const MAGIC: [u8; 4] = *b"RHC\x01";

/// A file as the cache knows it: its place, its size, and when it last changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub path: String,
    pub bytes: u64,
    pub seconds: u64,
    pub nanos: u32,
}

/// What a cached copy was made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// The big picture's file.
    pub file: Identity,
    /// The second picture whose alpha the picture took (a PNG of a texture whose transparency
    /// is a second picture, with no alpha of its own).
    pub mask: Option<Identity>,
    /// The size the picture was shrunk to.
    pub target: (u32, u32),
}

/// A cached copy: the big picture's size and its shrunk pixels (0xAARRGGBB).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copy {
    pub size: (u32, u32),
    pub pixels: Vec<u32>,
}

fn put_identity(out: &mut Vec<u8>, identity: &Identity) {
    out.extend_from_slice(&(identity.path.len() as u32).to_le_bytes());
    out.extend_from_slice(identity.path.as_bytes());
    out.extend_from_slice(&identity.bytes.to_le_bytes());
    out.extend_from_slice(&identity.seconds.to_le_bytes());
    out.extend_from_slice(&identity.nanos.to_le_bytes());
}

/// The key as bytes: what the head of an entry holds, and what is compared.
fn key_bytes(key: &Key) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&VERSION.to_le_bytes());
    put_identity(&mut out, &key.file);
    match &key.mask {
        Some(mask) => {
            out.push(1);
            put_identity(&mut out, mask);
        }
        None => out.push(0),
    }
    out.extend_from_slice(&key.target.0.to_le_bytes());
    out.extend_from_slice(&key.target.1.to_le_bytes());
    out
}

/// The name of the key's entry (without its folder): a hash of the picture's place and its
/// size, so that the entries of one picture at two sizes are two files.
pub fn entry_name(key: &Key) -> String {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    };
    feed(key.file.path.as_bytes());
    feed(&key.target.0.to_le_bytes());
    feed(&key.target.1.to_le_bytes());
    format!("{hash:016x}.rhc")
}

/// An entry for `key` holding `copy`.
pub fn encode(key: &Key, copy: &Copy) -> Vec<u8> {
    let head = key_bytes(key);
    let mut out = Vec::with_capacity(24 + head.len() + copy.pixels.len() * 4);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&(head.len() as u32).to_le_bytes());
    out.extend_from_slice(&head);
    out.extend_from_slice(&copy.size.0.to_le_bytes());
    out.extend_from_slice(&copy.size.1.to_le_bytes());
    out.extend_from_slice(&(copy.pixels.len() as u32).to_le_bytes());
    for p in &copy.pixels {
        out.extend_from_slice(&p.to_le_bytes());
    }
    out
}

/// The copy in `entry`, when it is an entry for `key` and whole; `None` for anything else.
pub fn decode(entry: &[u8], key: &Key) -> Option<Copy> {
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(entry.get(at..at + 4)?.try_into().ok()?))
    };
    if entry.get(..4)? != MAGIC {
        return None;
    }
    let head = key_bytes(key);
    let head_len = word(4)? as usize;
    if head_len != head.len() || entry.get(8..8 + head_len)? != head {
        return None;
    }
    let at = 8 + head_len;
    let size = (word(at)?, word(at + 4)?);
    // The size is the picture's own: a damaged entry must not make a size no picture has.
    if size.0 == 0
        || size.1 == 0
        || u64::from(size.0) * u64::from(size.1) > super::big_picture::MOST_PIXELS
    {
        return None;
    }
    let count = usize::try_from(word(at + 8)?).ok()?;
    if u64::try_from(count).ok()? != u64::from(key.target.0) * u64::from(key.target.1) {
        return None;
    }
    let body = entry.get(at + 12..)?;
    if body.len() != count.checked_mul(4)? {
        return None;
    }
    Some(Copy {
        size,
        pixels: body
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect(),
    })
}

/// The picture files to make copies of ahead of the game asking: among the names of a folder,
/// each PNG with a PCX of the same name beside it (names told apart without regard to case), as
/// (the PNG's index, the PCX's index).
pub fn pairs(names: &[&str]) -> Vec<(usize, usize)> {
    let stem = |name: &str, ending: &str| -> Option<String> {
        let cut = name.len().checked_sub(ending.len())?;
        name.get(cut..)
            .filter(|tail| tail.eq_ignore_ascii_case(ending))
            .map(|_| name[..cut].to_ascii_lowercase())
    };
    let mut found = Vec::new();
    for (png, name) in names.iter().enumerate() {
        let Some(stem) = stem(name, ".png") else {
            continue;
        };
        if let Some(pcx) = names.iter().position(|other| stem_matches(other, &stem)) {
            found.push((png, pcx));
        }
    }
    found
}

fn stem_matches(name: &str, stem: &str) -> bool {
    name.len() == stem.len() + 4
        && name[..stem.len()].eq_ignore_ascii_case(stem)
        && name[stem.len()..].eq_ignore_ascii_case(".pcx")
}

/// The order to make copies in: what the front end loads first (its own pictures, numbered from
/// 2000, then the cars', from 1000), then the rest by number, the files with no number last.
/// `name` is a file's name; a smaller result goes first.
pub fn order(name: &str) -> (u8, u32) {
    let digits = name
        .strip_prefix("TX")
        .or_else(|| name.strip_prefix("tx"))
        .and_then(|rest| rest.get(..4))
        .and_then(|d| d.parse::<u32>().ok());
    match digits {
        Some(number @ 2000..3000) => (0, number),
        Some(number @ 1000..2000) => (1, number),
        Some(number) => (2, number),
        None => (3, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(path: &str) -> Identity {
        Identity {
            path: path.to_string(),
            bytes: 3_000_000,
            seconds: 1_700_000_000,
            nanos: 5,
        }
    }

    fn key() -> Key {
        Key {
            file: identity("files/a/TX0005.png"),
            mask: None,
            target: (2, 2),
        }
    }

    fn copy() -> Copy {
        Copy {
            size: (2048, 2048),
            pixels: vec![1, 2, 3, 0xFF00_0000],
        }
    }

    #[test]
    fn an_entry_comes_back_for_its_own_key_only() {
        let entry = encode(&key(), &copy());
        assert_eq!(decode(&entry, &key()), Some(copy()));
        let mut changed = key();
        changed.file.seconds += 1;
        assert_eq!(decode(&entry, &changed), None);
        let mut longer = key();
        longer.file.bytes += 1;
        assert_eq!(decode(&entry, &longer), None);
        let mut masked = key();
        masked.mask = Some(identity("files/a/TX0006.PCX"));
        assert_eq!(decode(&entry, &masked), None);
        let mut smaller = key();
        smaller.target = (1, 1);
        assert_eq!(decode(&entry, &smaller), None);
    }

    #[test]
    fn a_damaged_or_short_entry_is_not_taken() {
        let entry = encode(&key(), &copy());
        for cut in [0, 3, 8, 30, entry.len() - 1] {
            assert_eq!(decode(&entry[..cut], &key()), None, "cut at {cut}");
        }
        let mut extra = entry.clone();
        extra.push(0);
        assert_eq!(decode(&extra, &key()), None);
        let mut other = entry;
        other[0] = b'X';
        assert_eq!(decode(&other, &key()), None);
    }

    #[test]
    fn an_entry_with_a_size_no_picture_has_is_not_taken() {
        for size in [(u32::MAX, u32::MAX), (0, 5), (5, 0), (1 << 20, 1 << 20)] {
            let entry = encode(&key(), &Copy { size, ..copy() });
            assert_eq!(decode(&entry, &key()), None, "{size:?}");
        }
    }

    #[test]
    fn entries_are_named_by_place_and_size() {
        let mut other = key();
        other.target = (4, 4);
        assert_ne!(entry_name(&key()), entry_name(&other));
        let mut later = key();
        later.file.seconds = 1;
        assert_eq!(entry_name(&key()), entry_name(&later));
        assert!(entry_name(&key()).ends_with(".rhc"));
    }

    #[test]
    fn a_png_is_paired_with_the_pcx_of_its_name() {
        let names = [
            "TX0005.PCX",
            "TX0005.png",
            "tx0006.png",
            "TX0007.pcx",
            "TX0007.PNG",
            "x.txt",
        ];
        assert_eq!(pairs(&names), vec![(1, 0), (4, 3)]);
    }

    #[test]
    fn the_front_ends_pictures_come_first() {
        assert!(order("TX2001.png") < order("TX1000.png"));
        assert!(order("TX1999.png") < order("TX0005.png"));
        assert!(order("TX0005.png") < order("TX0006.png"));
        assert!(order("TX0006.png") < order("TX3001.png"));
        assert!(order("TX3001.png") < order("Rcldm.png"));
    }
}
