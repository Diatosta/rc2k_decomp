//! Mods in a network game: what the host says of its mods, what a joining machine does about it,
//! and the rules for sending a mod from one machine to the other.
//!
//! The host's play set is the session's: every mod in force on the host that changes how the game
//! plays (`ModRecord::changes_play`), in the host's order, with the values of its play settings.
//! Mods of looks only are each player's own and never leave a machine. A joining machine
//! compares the host's list (`Offer`) with its own mods (`plan`): a mod it has with the same
//! behaviour files is switched in for the session; one it lacks, or has with other behaviour
//! files, can be sent by the host if the player agrees. What is sent is a bundle of the mod's
//! files (`encode_bundle`, `decode_bundle`), in pieces (`Receiving`), under these limits, which
//! hold whatever the host says: a host cannot make a machine hold or write more than they allow.

use super::protocol::{R, W};
use crate::mods::fingerprint::{Area, Fingerprint};
use crate::mods::id::{self, ModId};
use crate::mods::manifest::Version;
use crate::mods::overlay;
use crate::mods::record::{self, ModRecord, Standing};

/// The most mods of a host's play set (a mod's own checks already limit rallies and cars).
pub const MODS_MOST: usize = 16;
/// The most values of play settings a mod offers (the mod's page has room for five).
pub const SETTINGS_MOST: usize = 8;
/// The most bytes of one mod a machine takes (all its files, as the bundle holds them).
pub const BUNDLE_BYTES_MOST: u32 = 32 << 20;
/// The most bytes of mods a machine takes from one host in one joining.
pub const RECEIVED_BYTES_MOST: u64 = 96 << 20;
/// The most files of one mod a machine takes.
pub const FILES_MOST: usize = 2048;
/// The bytes of a piece a mod is sent in (a frame of the session's wire holds far more).
pub const PIECE_BYTES: usize = 32 << 10;
/// What the host says a mod's size is when the mod is too big to send: a machine that lacks it
/// cannot join.
pub const TOO_BIG: u32 = u32::MAX;
/// The longest text of a setting's value.
const VALUE_LEN_MOST: usize = 48;
/// The offer's own mark: its layout's version.
const OFFER_VERSION: u8 = 1;
/// The longest offer a machine reads (a frame holds far more).
pub const OFFER_BYTES_MOST: usize = 16 * 1024;

/// A mod of the host's play set, as it is told to the machines that join.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    /// The mod as a replay keeps it: id, version, fingerprint, areas and the values of the
    /// settings that change play.
    pub record: ModRecord,
    /// The bytes of the bundle that would be sent, or `TOO_BIG`.
    pub bytes: u32,
    /// How many files the bundle holds.
    pub files: u32,
}

/// The host's play set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    pub mods: Vec<Offered>,
}

fn plain_value(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= VALUE_LEN_MOST
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

impl Offer {
    /// The mods' records, in the host's order.
    pub fn records(&self) -> Vec<ModRecord> {
        self.mods.iter().map(|m| m.record.clone()).collect()
    }

    /// The offer as it goes in a frame.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W::default().u8(OFFER_VERSION).u32(self.mods.len() as u32);
        for m in &self.mods {
            let r = &m.record;
            w = w
                .str(r.id.as_str())
                .u32(r.version.major)
                .u32(r.version.minor)
                .u32(r.version.patch)
                .raw(&r.fingerprint.0.to_le_bytes())
                .u32(r.areas)
                .u32(m.bytes)
                .u32(m.files)
                .u32(r.settings.len() as u32);
            for (setting, value) in &r.settings {
                w = w.str(setting).str(value);
            }
        }
        w.0
    }

    /// The offer `bytes` hold; why not when they are not a well made one (a host of this game
    /// makes none such).
    pub fn decode(bytes: &[u8]) -> Result<Offer, String> {
        let bad = |why: &str| format!("the host's list of mods is not understood: {why}");
        if bytes.len() > OFFER_BYTES_MOST {
            return Err(bad("it is too long"));
        }
        let mut r = R(bytes);
        if r.u8() != Some(OFFER_VERSION) {
            return Err(bad("another version of it"));
        }
        let count = r.u32().ok_or_else(|| bad("cut short"))? as usize;
        if count > MODS_MOST {
            return Err(bad("too many mods"));
        }
        let all_areas = Area::ALL.iter().fold(0, |bits, a| bits | a.bit());
        let mut mods: Vec<Offered> = Vec::with_capacity(count);
        for _ in 0..count {
            let cut = || bad("cut short");
            let id = r.str().ok_or_else(cut)?;
            let id = ModId::new(&id).map_err(|e| bad(&format!("a mod's id: {e}")))?;
            let version = Version {
                major: r.u32().ok_or_else(cut)?,
                minor: r.u32().ok_or_else(cut)?,
                patch: r.u32().ok_or_else(cut)?,
            };
            let fingerprint = Fingerprint(u64::from_le_bytes(r.raw().ok_or_else(cut)?));
            let areas = r.u32().ok_or_else(cut)?;
            if areas & !all_areas != 0 {
                return Err(bad("an area that is none"));
            }
            let (size, files) = (r.u32().ok_or_else(cut)?, r.u32().ok_or_else(cut)?);
            let settings_count = r.u32().ok_or_else(cut)? as usize;
            if settings_count > SETTINGS_MOST {
                return Err(bad("too many settings"));
            }
            let mut settings = Vec::with_capacity(settings_count);
            for _ in 0..settings_count {
                let setting = r.str().ok_or_else(cut)?;
                let value = r.str().ok_or_else(cut)?;
                id::check_name(&setting).map_err(|e| bad(&format!("a setting's id: {e}")))?;
                if !plain_value(&value) || settings.iter().any(|(s, _)| *s == setting) {
                    return Err(bad("a value of a setting"));
                }
                settings.push((setting, value));
            }
            if mods.iter().any(|m| m.record.id == id) {
                return Err(bad("a mod twice"));
            }
            mods.push(Offered {
                record: ModRecord {
                    id,
                    version,
                    fingerprint,
                    areas,
                    settings,
                },
                bytes: size,
                files,
            });
        }
        if !r.0.is_empty() {
            return Err(bad("more than it says"));
        }
        Ok(Offer { mods })
    }
}

/// What a joining machine has to do to play with the host's mods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The mods the machine has as the host does (the host's version of the files, or a version
    /// that plays the same): switched in for the session.
    pub have: Vec<ModId>,
    /// The mods the host would have to send: not here, or here with other behaviour files.
    pub send: Vec<Offered>,
}

/// The host's mods against `installed`, every mod this machine can switch in (its own and those
/// received from this host before).
pub fn plan(offer: &Offer, installed: &[ModRecord]) -> Plan {
    let report = record::check(&offer.records(), installed);
    let mut plan = Plan {
        have: Vec::new(),
        send: Vec::new(),
    };
    for (line, offered) in report.lines.iter().zip(&offer.mods) {
        match line.standing {
            // Every mod of a session is weighed (`record::check`): none is passed over as unused
            // or stood for by a kept course.
            Standing::Same
            | Standing::Differs { .. }
            | Standing::Unused { .. }
            | Standing::ByCourse { .. } => {
                plan.have.push(line.record.id.clone());
            }
            Standing::Missing | Standing::Changed { .. } => plan.send.push(offered.clone()),
        }
    }
    plan
}

/// Why the mods of `send` cannot be taken whatever the player says. The program words it in the
/// player's language; `Display` is the log's English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TooMuch {
    /// The named mod is too big to send (more than `BUNDLE_BYTES_MOST` or `FILES_MOST`).
    Mod(ModId),
    /// The mods are more in all than `RECEIVED_BYTES_MOST`: their size, as `size_text` says it.
    Total(String),
}

impl std::fmt::Display for TooMuch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TooMuch::Mod(id) => write!(
                f,
                "the mod `{id}` is bigger than the host can send (at most {} MB and {FILES_MOST} files a mod)",
                BUNDLE_BYTES_MOST >> 20
            ),
            TooMuch::Total(size) => write!(
                f,
                "the mods are {size} in all, more than the {} MB taken from one host",
                RECEIVED_BYTES_MOST >> 20
            ),
        }
    }
}

/// Why the mods of `send` cannot be taken: one is too big to send, or they are more than a
/// machine takes in all.
pub fn too_much(send: &[Offered]) -> Option<TooMuch> {
    for m in send {
        if m.bytes == TOO_BIG || m.bytes > BUNDLE_BYTES_MOST || m.files as usize > FILES_MOST {
            return Some(TooMuch::Mod(m.record.id.clone()));
        }
    }
    let total = total_bytes(send);
    (total > RECEIVED_BYTES_MOST).then(|| TooMuch::Total(total_size_text(send)))
}

/// The bytes of the mods of `send` in all.
fn total_bytes(send: &[Offered]) -> u64 {
    send.iter().map(|m| u64::from(m.bytes)).sum()
}

/// A size as the notice says it.
pub fn size_text(bytes: u32) -> String {
    if bytes >= 1 << 20 {
        format!("{:.1} MB", f64::from(bytes) / f64::from(1u32 << 20))
    } else {
        format!("{} KB", bytes.div_ceil(1024).max(1))
    }
}

/// The lines of the notice that asks for the player's consent: each mod to be sent with its
/// version and size.
pub fn consent_lines(send: &[Offered]) -> Vec<String> {
    send.iter()
        .map(|m| {
            format!(
                "{} {} ({})",
                m.record.id,
                m.record.version,
                size_text(m.bytes)
            )
        })
        .collect()
}

/// The size of the mods of `send` in all, as the notice says it under their lines.
pub fn total_size_text(send: &[Offered]) -> String {
    size_text(total_bytes(send).min(u64::from(u32::MAX)) as u32)
}

/// The mods in force for the session on a machine that joined: the host's play mods (switched
/// in by id, their files being the host's or the same behaviour), then the machine's own mods of
/// looks only that are in force, which stay each player's own. `own` are the records of the mods
/// in force before the session, in their order.
pub fn session_records(offer: &Offer, own: &[ModRecord]) -> Vec<ModRecord> {
    let mut records = offer.records();
    for r in own {
        if !r.changes_play() && !records.iter().any(|h| h.id == r.id) {
            records.push(r.clone());
        }
    }
    records
}

/// The path a file of a mod keeps in a bundle: as the mod's folder has it, `/` between its
/// parts. Why a path is refused: it is a name the game could not ask for, a hidden file, or it
/// holds a `\`.
fn checked_path(path: &str) -> Result<(), String> {
    use crate::mods::{MOST_FOLDER_DEPTH, MOST_SENT_PATH_BYTES, clip};
    // Before anything is written: a path as long or as deep as the bundle has room for would
    // only fail on the disk, half written.
    if path.len() > MOST_SENT_PATH_BYTES {
        return Err(format!(
            "the file name `{}` is longer than {MOST_SENT_PATH_BYTES} bytes",
            clip(path)
        ));
    }
    if path.split('/').count() > MOST_FOLDER_DEPTH + 1 {
        return Err(format!(
            "the file `{}` is in folders more than {MOST_FOLDER_DEPTH} deep",
            clip(path)
        ));
    }
    if path.contains('\\') || path.split('/').any(|part| part.starts_with('.')) {
        return Err(format!(
            "the file name `{}` is not one a mod holds",
            clip(path)
        ));
    }
    overlay::checked_key(path)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A mod's files as they are sent: a count, then each file's path and bytes.
pub fn encode_bundle(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut w = W::default().u32(files.len() as u32);
    for (path, bytes) in files {
        w = w.str(path).bytes(bytes);
    }
    w.0
}

/// The files `bytes` hold, each checked: at most `FILES_MOST` and `BUNDLE_BYTES_MOST`, names a
/// mod's folder can hold (no two of one name whatever their case) and the manifest among them.
pub fn decode_bundle(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let bad = |why: String| format!("the mod sent is not usable: {why}");
    if bytes.len() > BUNDLE_BYTES_MOST as usize + FILES_MOST * 0x200 {
        return Err(bad("it is too long".into()));
    }
    let mut r = R(bytes);
    let count = r.u32().ok_or_else(|| bad("cut short".into()))? as usize;
    if count > FILES_MOST {
        return Err(bad(format!("more than {FILES_MOST} files")));
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::with_capacity(count);
    let mut keys = std::collections::HashSet::new();
    let mut total: usize = 0;
    for _ in 0..count {
        let path = r.str().ok_or_else(|| bad("cut short".into()))?;
        let body = r.bytes().ok_or_else(|| bad("cut short".into()))?;
        checked_path(&path).map_err(bad)?;
        let key = overlay::key(path.as_bytes()).unwrap_or_default();
        if !keys.insert(key) {
            return Err(bad(format!("the file `{path}` is in it twice")));
        }
        total += body.len();
        if total > BUNDLE_BYTES_MOST as usize {
            return Err(bad(format!("more than {} MB", BUNDLE_BYTES_MOST >> 20)));
        }
        files.push((path, body));
    }
    if !r.0.is_empty() {
        return Err(bad("more than it says".into()));
    }
    if !files.iter().any(|(p, _)| p == "mod.toml") {
        return Err(bad("it has no mod.toml".into()));
    }
    Ok(files)
}

/// Why a mod's pieces are not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadPiece(pub String);

/// A mod's pieces as far as they have come.
#[derive(Debug)]
struct Coming {
    /// The bundle's size, as the first piece announced it.
    total: u32,
    bytes: Vec<u8>,
}

/// The pieces of the mods a machine asked for, put together as they come. Only a mod asked for
/// is taken, in order, never past the size its first piece announced or the limits; whatever
/// else comes is refused.
#[derive(Debug, Default)]
pub struct Receiving {
    /// The mods asked for and what has come of each.
    wanted: Vec<(String, Option<Coming>)>,
    /// The bytes announced so far, of all mods.
    announced: u64,
    /// The bytes taken so far, of all mods.
    taken: u64,
}

impl Receiving {
    /// Asks for the mods `ids`, as many as the limits allow; a mod asked twice is asked once.
    pub fn ask(&mut self, ids: &[String]) {
        for id in ids {
            if self.wanted.len() < MODS_MOST && !self.wanted.iter().any(|(w, _)| w == id) {
                self.wanted.push((id.clone(), None));
            }
        }
    }

    /// A piece of the mod `id`: `total` bytes in all, `offset` where `piece` goes.
    pub fn piece(
        &mut self,
        id: &str,
        total: u32,
        offset: u32,
        piece: &[u8],
    ) -> Result<(), BadPiece> {
        let bad = |why: &str| BadPiece(format!("a piece of the mod `{id}`: {why}"));
        let slot = self
            .wanted
            .iter_mut()
            .find(|(w, _)| w == id)
            .ok_or_else(|| bad("it was not asked for"))?;
        if piece.len() > PIECE_BYTES {
            return Err(bad("it is longer than a piece"));
        }
        if slot.1.is_none() {
            if offset != 0 {
                return Err(bad("the first piece does not start at the start"));
            }
            if total > BUNDLE_BYTES_MOST {
                return Err(bad("the mod is bigger than a machine takes"));
            }
            if self.announced + u64::from(total) > RECEIVED_BYTES_MOST {
                return Err(bad("the mods are more than a machine takes in all"));
            }
            self.announced += u64::from(total);
            slot.1 = Some(Coming {
                total,
                bytes: Vec::with_capacity(piece.len().min(total as usize)),
            });
        }
        let coming = slot.1.as_mut().expect("set above");
        if coming.total != total {
            return Err(bad("the size changed"));
        }
        if offset as usize != coming.bytes.len() {
            return Err(bad("it is out of order"));
        }
        if coming.bytes.len() + piece.len() > coming.total as usize {
            return Err(bad("it goes past the size announced"));
        }
        coming.bytes.extend_from_slice(piece);
        self.taken += piece.len() as u64;
        Ok(())
    }

    /// The mod `id`, when all its bytes have come; it is no longer asked for.
    pub fn take(&mut self, id: &str) -> Option<Vec<u8>> {
        let at = self.wanted.iter().position(|(w, _)| w == id)?;
        let whole = matches!(&self.wanted[at].1, Some(c) if c.bytes.len() == c.total as usize);
        if !whole {
            return None;
        }
        self.wanted.remove(at).1.map(|c| c.bytes)
    }

    /// The bytes that have come, and those announced so far.
    pub fn progress(&self) -> (u64, u64) {
        (self.taken, self.announced)
    }
}

/// The pieces a bundle of `len` bytes is sent in: each one's offset and length.
pub fn pieces(len: usize) -> impl Iterator<Item = (usize, usize)> {
    // An empty bundle is still one (empty) piece, which announces it.
    let count = len.div_ceil(PIECE_BYTES).max(1);
    (0..count).map(move |n| {
        let at = n * PIECE_BYTES;
        (at, PIECE_BYTES.min(len - at))
    })
}

/// The folder of the game's mods folder that holds the hosts' folders of received mods.
pub const RECEIVED_ROOT: &str = ".received";

/// The folder a host's received mods are kept in, from the game's mods folder: named by the
/// host (`host_key`, a text of the host's address or Steam account) so that what one host sent never stands for
/// what another did.
pub fn received_folder(host_key: &str) -> String {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for b in host_key.bytes() {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3);
    }
    format!("{RECEIVED_ROOT}/h{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    fn record(name: &str, fingerprint: u64, areas: &[Area]) -> ModRecord {
        ModRecord {
            id: id(name),
            version: Version {
                major: 1,
                minor: 2,
                patch: 3,
            },
            fingerprint: Fingerprint(fingerprint),
            areas: ModRecord::area_bits(areas.iter().copied()),
            settings: Vec::new(),
        }
    }

    fn offered(record: ModRecord, bytes: u32) -> Offered {
        Offered {
            record,
            bytes,
            files: 3,
        }
    }

    fn offer() -> Offer {
        let mut grip = record("grip", 9, &[Area::Tables]);
        grip.settings = vec![("wet".into(), "true".into()), ("level".into(), "7".into())];
        Offer {
            mods: vec![
                offered(record("cars", 5, &[Area::CarModels, Area::Pictures]), 4000),
                offered(grip, 300_000),
            ],
        }
    }

    /// The largest offer a host of this game can make is one a machine reads: the limit is
    /// made from what the encoder can write.
    #[test]
    fn the_largest_offer_is_within_the_limit_a_machine_reads() {
        let long = |n: usize, c: char| c.to_string().repeat(n);
        let mods = (0..MODS_MOST)
            .map(|n| {
                let mut r = record(&format!("{}{n:02}", long(id::MOST_ID_LEN - 2, 'm')), 1, &[]);
                r.settings = (0..SETTINGS_MOST)
                    .map(|k| {
                        (
                            format!("{}{k}", long(id::MOST_NAME_LEN - 1, 's')),
                            long(VALUE_LEN_MOST, 'v'),
                        )
                    })
                    .collect();
                offered(r, 1)
            })
            .collect();
        let bytes = Offer { mods }.encode();
        assert!(bytes.len() <= OFFER_BYTES_MOST, "{} bytes", bytes.len());
        assert!(Offer::decode(&bytes).is_ok());
    }

    #[test]
    fn an_offer_round_trips() {
        let offer = offer();
        assert_eq!(Offer::decode(&offer.encode()), Ok(offer));
        assert_eq!(
            Offer::decode(&Offer::default().encode()),
            Ok(Offer::default())
        );
    }

    #[test]
    fn a_badly_made_offer_is_refused_with_a_reason() {
        let good = offer().encode();
        // Every cut of it is refused, none panics.
        for len in 0..good.len() {
            assert!(Offer::decode(&good[..len]).is_err(), "{len}");
        }
        let mut more = good.clone();
        more.push(0);
        assert!(
            Offer::decode(&more)
                .unwrap_err()
                .contains("more than it says")
        );
        let mut other_version = good.clone();
        other_version[0] = 2;
        assert!(Offer::decode(&other_version).is_err());
        // Too many mods, a mod twice, an area that is none, a value with a space.
        let too_many = W::default().u8(OFFER_VERSION).u32(17).0;
        assert!(Offer::decode(&too_many).unwrap_err().contains("too many"));
        let twice = Offer {
            mods: vec![offer().mods[0].clone(), offer().mods[0].clone()],
        };
        assert!(
            Offer::decode(&twice.encode())
                .unwrap_err()
                .contains("twice")
        );
        let mut area = offer();
        area.mods[0].record.areas = 1 << 20;
        assert!(Offer::decode(&area.encode()).unwrap_err().contains("area"));
        let mut value = offer();
        value.mods[1].record.settings[0].1 = "a b".into();
        assert!(
            Offer::decode(&value.encode())
                .unwrap_err()
                .contains("value")
        );
        assert!(Offer::decode(&vec![1; OFFER_BYTES_MOST + 1]).is_err());
    }

    #[test]
    fn a_mod_the_machine_has_is_switched_in_and_the_others_are_to_be_sent() {
        let offer = offer();
        // `cars` is here with the same files; `grip` is here with other files.
        let installed = [
            record("cars", 5, &[Area::CarModels, Area::Pictures]),
            record("grip", 8, &[Area::Tables]),
            record("extra", 1, &[Area::Tables]),
        ];
        let plan = plan(&offer, &installed);
        assert_eq!(plan.have, vec![id("cars")]);
        assert_eq!(plan.send, vec![offer.mods[1].clone()]);
        // Another version with the same files plays the same.
        let mut newer = installed[0].clone();
        newer.version.minor = 9;
        assert_eq!(super::plan(&offer, &[newer]).have, vec![id("cars")]);
        // Nothing installed: both are to be sent.
        assert_eq!(super::plan(&offer, &[]).send.len(), 2);
        assert!(super::plan(&Offer::default(), &installed).send.is_empty());
    }

    #[test]
    fn the_machines_own_looks_mods_stay_and_its_other_play_mods_go() {
        let offer = offer();
        let skins = record("skins", 0xCBF2_9CE4_8422_2325, &[Area::Pictures]);
        let own_play = record("mine", 4, &[Area::Tables]);
        let own = [own_play, skins.clone(), offer.mods[0].record.clone()];
        let session = session_records(&offer, &own);
        let ids: Vec<&str> = session.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["cars", "grip", "skins"]);
    }

    #[test]
    fn what_cannot_be_sent_is_said_before_the_player_is_asked() {
        let ok = offer();
        assert_eq!(too_much(&ok.mods), None);
        let mut big = ok.mods.clone();
        big[0].bytes = TOO_BIG;
        let cars = Some(TooMuch::Mod(id("cars")));
        assert_eq!(too_much(&big), cars);
        assert!(
            cars.as_ref()
                .unwrap()
                .to_string()
                .contains("`cars` is bigger")
        );
        big[0].bytes = BUNDLE_BYTES_MOST + 1;
        assert_eq!(too_much(&big), cars);
        big[0].bytes = 1;
        big[0].files = FILES_MOST as u32 + 1;
        assert_eq!(too_much(&big), cars);
        // Each fits, together they do not.
        let many: Vec<Offered> = (0..4)
            .map(|n| {
                offered(
                    record(&format!("m{n}"), 1, &[Area::Tables]),
                    BUNDLE_BYTES_MOST,
                )
            })
            .collect();
        let all = too_much(&many).unwrap();
        assert_eq!(all, TooMuch::Total("128.0 MB".into()));
        assert!(
            all.to_string()
                .contains("128.0 MB in all, more than the 96 MB")
        );
    }

    #[test]
    fn the_notice_names_each_mod_and_its_size() {
        let lines = consent_lines(&offer().mods);
        assert_eq!(lines[0], "cars 1.2.3 (4 KB)");
        assert_eq!(lines[1], "grip 1.2.3 (293 KB)");
        assert_eq!(lines.len(), 2);
        assert_eq!(total_size_text(&offer().mods), "297 KB");
        assert_eq!(size_text(5 << 20), "5.0 MB");
        assert_eq!(size_text(0), "1 KB");
    }

    fn files() -> Vec<(String, Vec<u8>)> {
        vec![
            ("mod.toml".into(), b"id = \"x\"".to_vec()),
            ("files/a/textinfo".into(), vec![1, 2, 3]),
            ("stages/flat/cdat00c".into(), Vec::new()),
        ]
    }

    #[test]
    fn a_bundle_round_trips() {
        assert_eq!(decode_bundle(&encode_bundle(&files())), Ok(files()));
    }

    #[test]
    fn a_bundle_with_a_name_a_mod_cannot_hold_is_refused() {
        for path in [
            "../x",
            "files/../x",
            "/abs",
            "a\\b",
            ".hidden/x",
            "files/.x",
            "c:/x",
            "var/rc2k.toml",
            "files//x",
            "",
            "files/caf\u{e9}",
        ] {
            let mut list = files();
            list.push((path.to_owned(), vec![0]));
            assert!(decode_bundle(&encode_bundle(&list)).is_err(), "{path}");
        }
        // Paths longer or deeper than any mod's, refused before the disk is.
        for path in [
            format!("files/{}", "x".repeat(300)),
            format!("{}x", "a/".repeat(17)),
            format!("{}x", "a/".repeat(100_000)),
        ] {
            let mut list = files();
            list.push((path, vec![0]));
            let why = decode_bundle(&encode_bundle(&list)).unwrap_err();
            assert!(why.len() < 300, "{}", why.len());
        }
        let mut list = files();
        list.push((format!("{}x", "a/".repeat(16)), vec![0]));
        assert!(decode_bundle(&encode_bundle(&list)).is_ok());
        // A name with a line break is quoted on one line.
        let mut list = files();
        list.push(("files/x\ny".into(), vec![0]));
        let why = decode_bundle(&encode_bundle(&list)).unwrap_err();
        assert!(!why.contains('\n'), "{why}");
        // The same file twice, whatever the case.
        let mut list = files();
        list.push(("Files/A/TextInfo".into(), vec![0]));
        assert!(
            decode_bundle(&encode_bundle(&list))
                .unwrap_err()
                .contains("twice")
        );
        // No manifest.
        let list = files()[1..].to_vec();
        assert!(
            decode_bundle(&encode_bundle(&list))
                .unwrap_err()
                .contains("mod.toml")
        );
        // Cuts and extras.
        let bytes = encode_bundle(&files());
        for len in 0..bytes.len() {
            assert!(decode_bundle(&bytes[..len]).is_err(), "{len}");
        }
        let mut more = bytes;
        more.push(7);
        assert!(decode_bundle(&more).is_err());
    }

    #[test]
    fn a_bundle_past_the_limits_is_refused() {
        let mut list = files();
        list.push(("files/big".into(), vec![0; BUNDLE_BYTES_MOST as usize]));
        assert!(decode_bundle(&encode_bundle(&list)).is_err());
        let many: Vec<(String, Vec<u8>)> = (0..=FILES_MOST)
            .map(|n| (format!("files/f{n}"), Vec::new()))
            .collect();
        assert!(
            decode_bundle(&encode_bundle(&many))
                .unwrap_err()
                .contains("files")
        );
        // The count says more than the bytes hold.
        let claim = W::default().u32(2).str("mod.toml").bytes(b"x").0;
        assert!(decode_bundle(&claim).is_err());
    }

    #[test]
    fn pieces_cover_the_bundle_once() {
        for len in [
            0,
            1,
            PIECE_BYTES - 1,
            PIECE_BYTES,
            PIECE_BYTES + 1,
            3 * PIECE_BYTES + 5,
        ] {
            let all: Vec<_> = pieces(len).collect();
            let mut at = 0;
            for &(offset, n) in &all {
                assert_eq!(offset, at);
                assert!(n <= PIECE_BYTES);
                at += n;
            }
            assert_eq!(at, len);
            assert_eq!(all.len(), len.div_ceil(PIECE_BYTES).max(1));
        }
    }

    fn send_all(receiving: &mut Receiving, id: &str, bytes: &[u8]) -> Result<(), BadPiece> {
        for (at, n) in pieces(bytes.len()) {
            receiving.piece(id, bytes.len() as u32, at as u32, &bytes[at..at + n])?;
        }
        Ok(())
    }

    #[test]
    fn pieces_put_the_mod_together() {
        let bundle = encode_bundle(&files());
        let mut receiving = Receiving::default();
        receiving.ask(&["a".into(), "a".into(), "b".into()]);
        send_all(&mut receiving, "a", &bundle).unwrap();
        assert_eq!(
            receiving.progress(),
            (bundle.len() as u64, bundle.len() as u64)
        );
        assert_eq!(receiving.take("b"), None);
        assert_eq!(receiving.take("a"), Some(bundle));
        // Taken once.
        assert_eq!(receiving.take("a"), None);
        // A big one in several pieces.
        let big = vec![7u8; 3 * PIECE_BYTES + 9];
        receiving.ask(&["c".into()]);
        send_all(&mut receiving, "c", &big).unwrap();
        assert_eq!(receiving.take("c"), Some(big));
    }

    #[test]
    fn pieces_that_are_not_what_was_asked_for_are_refused() {
        let mut r = Receiving::default();
        r.ask(&["a".into()]);
        // Not asked for.
        assert!(r.piece("z", 1, 0, &[1]).is_err());
        // The first does not start at the start; too big; longer than a piece.
        assert!(r.piece("a", 4, 1, &[1]).is_err());
        assert!(r.piece("a", BUNDLE_BYTES_MOST + 1, 0, &[1]).is_err());
        assert!(
            r.piece("a", 4 * PIECE_BYTES as u32, 0, &vec![0; PIECE_BYTES + 1])
                .is_err()
        );
        r.piece("a", 4, 0, &[1, 2]).unwrap();
        // The size changes; out of order; past the end.
        assert!(r.piece("a", 5, 2, &[3]).is_err());
        assert!(r.piece("a", 4, 3, &[3]).is_err());
        assert!(r.piece("a", 4, 2, &[3, 4, 5]).is_err());
        assert_eq!(r.take("a"), None);
        r.piece("a", 4, 2, &[3, 4]).unwrap();
        assert_eq!(r.take("a"), Some(vec![1, 2, 3, 4]));
    }

    #[test]
    fn all_the_mods_together_stay_under_the_limit() {
        let mut r = Receiving::default();
        let ids: Vec<String> = (0..5).map(|n| format!("m{n}")).collect();
        r.ask(&ids);
        for id in &ids[..3] {
            r.piece(id, BUNDLE_BYTES_MOST, 0, &[0]).unwrap();
        }
        // The fourth would pass 96 MB announced.
        assert!(r.piece(&ids[3], 1, 0, &[0]).is_err());
    }

    #[test]
    fn no_more_mods_are_asked_for_than_a_host_may_have() {
        let mut r = Receiving::default();
        let ids: Vec<String> = (0..40).map(|n| format!("m{n}")).collect();
        r.ask(&ids);
        assert!(r.piece("m15", 1, 0, &[0]).is_ok());
        assert!(r.piece("m16", 1, 0, &[0]).is_err());
    }

    #[test]
    fn a_host_has_a_folder_of_its_own_for_what_it_sent() {
        let a = received_folder("192.168.1.5:47624");
        assert!(a.starts_with(".received/h") && a.len() == ".received/h".len() + 16);
        assert_eq!(a, received_folder("192.168.1.5:47624"));
        assert_ne!(a, received_folder("192.168.1.6:47624"));
    }
}
