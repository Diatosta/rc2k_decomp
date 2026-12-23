//! The game's paths as text. Paths are given without their NUL.

use crate::Invalid;
use crate::strings::format::{Pad, decimal};

/// Whether a byte ends a directory.
pub(crate) fn is_separator(b: u8) -> bool {
    matches!(b, b'/' | b'\\' | b':')
}

/// The last separator's place, searched from the end down to the second byte.
pub(crate) fn last_separator(path: &[u8]) -> Option<usize> {
    (1..path.len()).rev().find(|&k| is_separator(path[k]))
}

/// The directory, up to and with its last separator; `None` without one.
pub fn directory(path: &[u8]) -> Option<&[u8]> {
    last_separator(path).map(|end| &path[..=end])
}

/// The file name, after the last separator (the whole path without one).
pub fn file_name(path: &[u8]) -> &[u8] {
    &path[last_separator(path).map_or(0, |k| k + 1)..]
}

/// The last part of a path (either kind of slash, also a leading one), as text, for a message
/// that names a file.
pub fn shown_file_name(path: &[u8]) -> String {
    let name = path
        .rsplit(|&b| b == b'\\' || b == b'/')
        .next()
        .unwrap_or(path);
    crate::files::ansi::ansi_text(name)
}

/// The template with `number` written over its last `!!`, or if there is none its last `00`:
/// two digits, zero-padded (a larger number's last two). `Ok(None)` without either marker; an
/// empty template is refused.
pub fn numbered(template: &[u8], number: u32) -> Result<Option<Vec<u8>>, Invalid> {
    if template.is_empty() {
        return Err(Invalid(
            "empty template: the original reads before its buffer",
        ));
    }
    let last = |mark: u8| {
        (1..template.len())
            .rev()
            .find(|&at| template[at] == mark && template.get(at + 1) == Some(&mark))
    };
    let Some(at) = last(b'!').or_else(|| last(b'0')) else {
        return Ok(None);
    };
    let mut out = template.to_vec();
    out.push(0);
    out[at..at + 2].copy_from_slice(&decimal(number, Pad::Zeros(2)));
    Ok(Some(out))
}

/// Where the game keeps its files, for `resolve`.
#[derive(Clone, Copy, Debug)]
pub struct Bases<'a> {
    /// How the game was installed (2: the large install, 3 and up: everything on disk).
    pub media_mode: u32,
    /// The CD's folder and the installed one.
    pub a: &'a [u8],
    pub b: &'a [u8],
    /// What `%` stands for (the locale).
    pub percent: &'a [u8],
    /// The files of the mods in force, which stand for the game's own of the same name; `None`
    /// for a path that is written (a mod's files are only read).
    pub mods: Option<&'a crate::mods::overlay::Overlay>,
}

/// A path as the game opens it, with its NUL; `None` for one used as it is (`var\`,
/// `save...` or with a drive). `;3` and `;4` before a path choose the first base and the
/// installed one; otherwise the media mode chooses. Each `%` becomes the locale. A file a mod
/// holds (`Bases::mods`) is looked for in the mod's folder under the same base.
pub fn resolve(path: &[u8], bases: &Bases) -> Option<Vec<u8>> {
    if path.starts_with(b"var\\") || path.starts_with(b"save") || path.get(1) == Some(&b':') {
        return None;
    }
    let (semi3, semi4) = (path.starts_with(b";3"), path.starts_with(b";4"));
    let use_b = !semi4 && (bases.media_mode >= 3 || (!semi3 && bases.media_mode == 2));
    let base = if use_b { bases.b } else { bases.a };
    let rel = if path.first() == Some(&b';') {
        &path[2.min(path.len())..]
    } else {
        path
    };
    let mut expanded = Vec::with_capacity(rel.len());
    for &c in rel {
        if c == b'%' {
            expanded.extend_from_slice(bases.percent);
        } else {
            expanded.push(c);
        }
    }
    let mut out = base.to_vec();
    match bases.mods.and_then(|mods| mods.moved(&expanded)) {
        Some(moved) => out.extend_from_slice(&moved),
        None => out.extend_from_slice(&expanded),
    }
    out.push(0);
    Some(out)
}

/// The ending a path of at least five characters takes when its file is not there: `.pcx`
/// for `.png`, `.mpg` for `.avi` (lower case only).
pub fn missing_partner(path: &[u8]) -> Option<&'static [u8; 4]> {
    const PARTNERS: [(&[u8; 4], &[u8; 4]); 2] = [(b".png", b".pcx"), (b".avi", b".mpg")];
    if path.len() < 5 {
        return None;
    }
    let ending = &path[path.len() - 4..];
    PARTNERS
        .iter()
        .find(|(from, _)| ending == &from[..])
        .map(|(_, to)| *to)
}

/// The root `files::drive_type` asks about: `x:\` with the letter lowered by `lower`, with its
/// NUL; None (the current drive) for a letter of 0.
pub fn drive_root(letter: u8, lower: impl FnOnce(u8) -> u8) -> Option<[u8; 4]> {
    (letter != 0).then(|| [lower(letter), b':', b'\\', 0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves() {
        assert_eq!(directory(b"files\\gfx\\a.png"), Some(&b"files\\gfx\\"[..]));
        assert_eq!(file_name(b"files\\gfx\\a.png"), b"a.png");
        assert_eq!(directory(b"\\a"), None); // the first byte is not looked at
        assert_eq!(file_name(b"c:x"), b"x");
        assert_eq!(file_name(b"plain"), b"plain");
    }

    #[test]
    fn numbers() {
        assert_eq!(
            numbered(b"save!!.dat", 7).unwrap().unwrap(),
            b"save07.dat\0"
        );
        assert_eq!(numbered(b"car00x00", 5).unwrap().unwrap(), b"car00x05\0");
        assert_eq!(numbered(b"a!!", 123).unwrap().unwrap(), b"a23\0");
        assert_eq!(numbered(b"plain", 1).unwrap(), None);
        assert!(numbered(b"", 1).is_err());
    }

    #[test]
    fn resolves() {
        let bases = Bases {
            media_mode: 1,
            a: b"d:\\",
            b: b"c:\\rc\\",
            percent: b"uk",
            mods: None,
        };
        assert_eq!(resolve(b"var\\ral.cfg", &bases), None);
        assert_eq!(resolve(b"c:\\x", &bases), None);
        assert_eq!(
            resolve(b"files\\%\\a.txt", &bases).unwrap(),
            b"d:\\files\\uk\\a.txt\0"
        );
        assert_eq!(resolve(b";4x", &bases).unwrap(), b"d:\\x\0");
        let installed = Bases {
            media_mode: 2,
            ..bases
        };
        assert_eq!(resolve(b"x", &installed).unwrap(), b"c:\\rc\\x\0");
        assert_eq!(resolve(b";3x", &installed).unwrap(), b"d:\\x\0");
        assert_eq!(missing_partner(b"a.png"), Some(b".pcx"));
        assert_eq!(missing_partner(b".png"), None);
        assert_eq!(missing_partner(b"a.PNG"), None);
    }

    #[test]
    fn a_mods_file_is_looked_for_in_its_folder_under_the_same_base() {
        use crate::mods::id::ModId;
        use crate::mods::overlay::Overlay;
        let m = ModId::new("m").unwrap();
        let keys = vec!["files/uk/a.txt".to_owned(), "files/x.pcx".to_owned()];
        let overlay = Overlay::new([(&m, false, keys.as_slice())]);
        let bases = Bases {
            media_mode: 1,
            a: b"d:\\",
            b: b"c:\\rc\\",
            percent: b"uk",
            mods: Some(&overlay),
        };
        // The locale is expanded before the name is looked for.
        assert_eq!(
            resolve(b"files\\%\\A.txt", &bases).unwrap(),
            b"d:\\mods\\m\\files\\uk\\A.txt\0"
        );
        assert_eq!(
            resolve(b";3files\\X.PCX", &bases).unwrap(),
            b"d:\\mods\\m\\files\\X.PCX\0"
        );
        assert_eq!(
            resolve(b"files\\other", &bases).unwrap(),
            b"d:\\files\\other\0"
        );
        // The saves are never a mod's.
        assert_eq!(resolve(b"var\\x", &bases), None);
        let plain = Bases {
            mods: None,
            ..bases
        };
        assert_eq!(
            resolve(b"files\\x.pcx", &plain).unwrap(),
            b"d:\\files\\x.pcx\0"
        );
    }

    #[test]
    fn drive_roots() {
        assert_eq!(
            drive_root(b'D', |b| b.to_ascii_lowercase()),
            Some(*b"d:\\\0")
        );
        assert_eq!(drive_root(0, |_| unreachable!()), None);
    }
}
