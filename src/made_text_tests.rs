//! The made texts' places in the installer's and the menus' stores: where each id's text lives,
//! held against the original's table of places (the stores are the game's, so the tests are here
//! and not in the foundation that holds the lookup).

use rc2k_base::strings::string_table::{
    MADE_TEXT_IDS, MadeText, MadeTextBuffers, made_place, made_text,
};

/// How many ids `the_installers_made_texts_read_as_before` resolves, and their hash.
const INSTALL_TEXTS_COUNT: usize = 47;
const INSTALL_TEXTS_HASH: u64 = 0xa852_4ba6_54d7_42e9;

/// Where each made text, ids 0x1000 .. 0x103F, lives: the holder (N the notice text, B the
/// screens' text buffers, D the drive rows, M the installer's names, V its variables) and the
/// text's offset in the holder.
const IMAGE_PLACES: [(char, usize); 64] = [
    ('N', 0x0),
    ('N', 0x4e),
    ('N', 0x84),
    ('B', 0x200),
    ('B', 0x300),
    ('B', 0x400),
    ('B', 0x500),
    ('B', 0x604),
    ('B', 0x608),
    ('B', 0x60c),
    ('B', 0x610),
    ('B', 0x614),
    ('B', 0x618),
    ('B', 0x61c),
    ('B', 0x620),
    ('B', 0x624),
    ('B', 0x628),
    ('D', 0x0),
    ('D', 0x10),
    ('D', 0x20),
    ('D', 0x30),
    ('D', 0x40),
    ('D', 0x50),
    ('D', 0x60),
    ('D', 0x70),
    ('D', 0x80),
    ('D', 0x90),
    ('D', 0xa0),
    ('D', 0xb0),
    ('D', 0xc0),
    ('D', 0xd0),
    ('D', 0xe0),
    ('D', 0xf0),
    ('D', 0x100),
    ('D', 0x110),
    ('D', 0x120),
    ('D', 0x130),
    ('D', 0x140),
    ('D', 0x150),
    ('D', 0x160),
    ('D', 0x170),
    ('D', 0x180),
    ('D', 0x190),
    ('M', 0x38e),
    ('M', 0x40e),
    ('M', 0x48e),
    ('M', 0x50e),
    ('M', 0x58e),
    ('M', 0x60e),
    ('M', 0x68e),
    ('M', 0x70e),
    ('M', 0x78e),
    ('V', 0x13c),
    ('V', 0x13e),
    ('V', 0x145),
    ('V', 0x147),
    ('V', 0x157),
    ('V', 0x179),
    ('V', 0x30b),
    ('V', 0x172),
    ('V', 0x19a),
    ('V', 0x337),
    ('V', 0x1a5),
    ('V', 0x348),
];

/// The holder and offset `made_place` gives the menus' made text `id`, in the table's terms (the
/// offset in the variable: the chain counts from the buffer `first_byte` bytes into it).
fn place_of(id: u32) -> (char, usize) {
    let o = crate::test_support::own::owners();
    let place = made_place(id).unwrap();
    let (holder, first_byte) = match place {
        MadeText::Notice(_) => ('N', 0),
        MadeText::StageHeading(_) | MadeText::PageNumber(_) => ('B', 0x200),
        _ => panic!("{id:#X} is not a menus' text"),
    };
    let chain = o.menus.chain(place).unwrap();
    (holder, first_byte + place.offset(&chain).unwrap())
}

#[test]
fn made_texts_are_where_the_images_pointers_named() {
    for (n, &place) in IMAGE_PLACES.iter().enumerate() {
        let id = MADE_TEXT_IDS.start + n as u32;
        // The installer's texts (D, M, V) are values of their own: the next test holds them.
        if matches!(place.0, 'N' | 'B') {
            assert_eq!(place_of(id), place, "{id:#X}");
        }
    }
    let o = crate::test_support::own::owners();
    let (menus, install) = (o.menus, o.install);
    assert!(made_text(menus, install, 0x1040).is_err());
    assert!(made_text(menus, install, 0x1FFF).is_err());
}

#[test]
fn caption_is_id_0x1004() {
    let o = crate::test_support::own::owners();
    let place = made_place(0x1004).unwrap();
    assert_eq!(place, MadeText::StageHeading(1));
    let chain = o.menus.chain(place).unwrap();
    assert_eq!(place.offset(&chain), Some(chain[0].len()));
    assert!(std::ptr::addr_eq(
        chain[1],
        &raw const o.menus.text_buffers.caption
    ));
}

/// Every made text of the installer (the drive rows, the languages, the credits), resolved on
/// its starting values: a hash of the ids' texts, held against the build before the installer's
/// texts were plain values (`RC2K_PRINT=1` prints it).
#[test]
fn the_installers_made_texts_read_as_before() {
    let _lock = crate::test_support::test_lock();
    let o = crate::test_support::own::owners();
    let mut hash = rc2k_core::checksum::FNV1A_START;
    let mut lines = Vec::new();
    for id in MADE_TEXT_IDS.start + 17..MADE_TEXT_IDS.end {
        let line = match made_text(o.menus, o.install, id) {
            Ok(text) => format!("{id:#x}: {text:?}"),
            Err(e) => format!("{id:#x}: refused {e:?}"),
        };
        hash = rc2k_core::checksum::fnv1a_continue(hash, format!("{line}\n").as_bytes());
        lines.push(line);
    }
    if std::env::var_os("RC2K_PRINT").is_some() {
        eprintln!("INSTALL_TEXTS_HASH {hash:016x} over {} ids", lines.len());
    }
    assert_eq!(
        (lines.len(), hash),
        (INSTALL_TEXTS_COUNT, INSTALL_TEXTS_HASH),
        "{lines:?}"
    );
}
