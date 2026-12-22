//! A network race on a course a mod's program builds: what the host tells of it (`Order`), and
//! the rule that starts the race only when every machine built the same course (`verdict`).
//!
//! The host tells the order in the lobby (with the session's stage); every machine builds the
//! course from it itself, at the race's load, and then tells the others the hash of what it built.
//! The race starts when every player's hash is the host's; one that differs calls it off.

use crate::mods::fingerprint::Fingerprint;
use crate::programs::key::Digest;
use crate::programs::record::ProgramRecord;

/// The order's version: an order of another is not read.
const VERSION: u8 = 1;

/// The longest order a machine takes or sends (a rally of many stages, each a few dozen bytes,
/// is a few kilobytes).
pub const ORDER_MOST: usize = 32 << 10;

/// The course of a network race, as the host tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    /// Which stage of the rally (from 0) the course is.
    pub drive: u32,
    /// The fingerprint of the building mod in force on the host: its files that change play and
    /// the values of its settings that do.
    pub fingerprint: Fingerprint,
    /// The program and its inputs (the stages with their way, the arguments, the document, the
    /// rules of play); its course hash is not known yet and is left as zeros.
    pub record: ProgramRecord,
}

impl Order {
    /// The order as the session's frame carries it.
    pub fn to_bytes(&self) -> Vec<u8> {
        let record = self.record.to_bytes();
        let mut out = vec![VERSION];
        out.extend(self.drive.to_le_bytes());
        out.extend(self.fingerprint.0.to_le_bytes());
        out.extend((record.len() as u32).to_le_bytes());
        out.extend(record);
        out
    }

    /// The order in `bytes`; none when they are not one this game reads (another version, cut
    /// short, bytes left over, too long, a stage past the most a rally has).
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > ORDER_MOST {
            return None;
        }
        let (&version, rest) = bytes.split_first()?;
        if version != VERSION {
            return None;
        }
        let (drive, rest) = rest.split_first_chunk::<4>()?;
        let (fingerprint, rest) = rest.split_first_chunk::<8>()?;
        let (len, rest) = rest.split_first_chunk::<4>()?;
        if rest.len() != u32::from_le_bytes(*len) as usize {
            return None;
        }
        let drive = u32::from_le_bytes(*drive);
        if drive as usize >= crate::mods::rally::STAGES {
            return None;
        }
        // The length above is the frame's word; the record itself must end where it does.
        let (record, after) = ProgramRecord::read(rest)?;
        if !after.is_empty() {
            return None;
        }
        Some(Order {
            drive,
            fingerprint: Fingerprint(u64::from_le_bytes(*fingerprint)),
            record,
        })
    }

    /// Whether this machine builds the course the host's order names: its building mod in force
    /// with the host's fingerprint, the program's module the host's. `Err` is the reason.
    pub fn check(&self, fingerprint: Option<Fingerprint>, module: &Digest) -> Result<(), String> {
        let mod_id = &self.record.mod_id;
        match fingerprint {
            None => return Err(format!("the mod {mod_id} is not in force on this machine")),
            Some(own) if own != self.fingerprint => {
                return Err(format!(
                    "the mod {mod_id} differs on this machine (fingerprint {own}, the host's {})",
                    self.fingerprint
                ));
            }
            Some(_) => {}
        }
        self.record
            .check_program(module)
            .map_err(|why| format!("the host's course {why}"))
    }
}

/// What a machine that cannot build the host's course tells as its hash (and what the order's
/// record holds before the host has built): no course hashes to it.
pub const NOT_BUILT: Digest = Digest([0; 32]);

/// Whether the race may start, from the course hashes heard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A machine (the host included) has not told its hash yet.
    Wait,
    /// Every player built the host's course.
    Go,
    /// The race is called off, and why.
    Refuse(Refusal),
}

/// Why the host called a race off. It goes to every machine as it is (`to_bytes`), and each words
/// it in its own language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The host could not build the course.
    HostNotBuilt,
    /// The named player could not build it.
    NotBuilt { name: String },
    /// The named player built another course: its hash, then the host's.
    Differs {
        name: String,
        course: Digest,
        host: Digest,
    },
    /// The course reaches farther from the world's centre than a car's place in a race message
    /// may be (`net::race::POSITION_MOST`): the other cars would stop being seen there.
    TooFar,
}

/// The kinds of `Refusal` on the wire.
const HOST_NOT_BUILT: u8 = 1;
const NOT_BUILT_BY: u8 = 2;
const DIFFERS: u8 = 3;
const TOO_FAR: u8 = 4;

/// The most bytes of a player's name a refusal carries (a name is far shorter; a longer one is cut
/// at a character's start).
pub const REFUSAL_NAME_MOST: usize = 64;

impl Refusal {
    /// The kind, then for a player the name's length (one byte) and its UTF-8, then for a
    /// difference the two hashes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let named = |kind: u8, name: &str| {
            let mut cut = name.len().min(REFUSAL_NAME_MOST);
            while !name.is_char_boundary(cut) {
                cut -= 1;
            }
            let mut out = vec![kind, cut as u8];
            out.extend_from_slice(&name.as_bytes()[..cut]);
            out
        };
        match self {
            Refusal::HostNotBuilt => vec![HOST_NOT_BUILT],
            Refusal::TooFar => vec![TOO_FAR],
            Refusal::NotBuilt { name } => named(NOT_BUILT_BY, name),
            Refusal::Differs { name, course, host } => {
                let mut out = named(DIFFERS, name);
                out.extend_from_slice(&course.0);
                out.extend_from_slice(&host.0);
                out
            }
        }
    }

    /// The refusal `to_bytes` wrote; None for any other bytes (an unknown kind, a cut or
    /// lengthened refusal, a name that is not UTF-8).
    pub fn from_bytes(bytes: &[u8]) -> Option<Refusal> {
        let (&kind, rest) = bytes.split_first()?;
        match kind {
            HOST_NOT_BUILT => return rest.is_empty().then_some(Refusal::HostNotBuilt),
            TOO_FAR => return rest.is_empty().then_some(Refusal::TooFar),
            _ => {}
        }
        let (&length, rest) = rest.split_first()?;
        let length = usize::from(length);
        if length > REFUSAL_NAME_MOST || rest.len() < length {
            return None;
        }
        let name = std::str::from_utf8(&rest[..length]).ok()?.to_owned();
        let rest = &rest[length..];
        let digest = |at: usize| Some(Digest(rest.get(at..at + 32)?.try_into().ok()?));
        match kind {
            NOT_BUILT_BY => rest.is_empty().then_some(Refusal::NotBuilt { name }),
            DIFFERS if rest.len() == 64 => Some(Refusal::Differs {
                name,
                course: digest(0)?,
                host: digest(32)?,
            }),
            _ => None,
        }
    }
}

impl std::fmt::Display for Refusal {
    /// The refusal in the program's English, for the log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::HostNotBuilt => write!(f, "the host could not build the course"),
            Refusal::TooFar => write!(
                f,
                "the course reaches farther from its centre than a network race carries"
            ),
            Refusal::NotBuilt { name } => write!(f, "{name} could not build the course"),
            Refusal::Differs { name, course, host } => write!(
                f,
                "{name} built another course than the host's (course {}, the host's {})",
                course.prefix(8),
                host.prefix(8)
            ),
        }
    }
}

/// Whether a course reaching `farthest` (its largest coordinate, 16.16, `CourseSummary::farthest`)
/// can be raced over the network: every car's place on it fits a race message.
pub fn within_reach(farthest: u32) -> Result<(), Refusal> {
    if farthest > crate::net::race::POSITION_MOST {
        return Err(Refusal::TooFar);
    }
    Ok(())
}

/// The verdict from the host's hash (none while it builds) and each other player's, by name (none
/// while that machine builds). A machine that could not build (`NOT_BUILT`), or a hash that differs,
/// refuses at once, whatever is still awaited.
pub fn verdict(host: Option<&Digest>, players: &[(String, Option<Digest>)]) -> Verdict {
    if host == Some(&NOT_BUILT) {
        return Verdict::Refuse(Refusal::HostNotBuilt);
    }
    let mut waiting = host.is_none();
    for (name, hash) in players {
        match (host, hash) {
            (_, Some(hash)) if *hash == NOT_BUILT => {
                return Verdict::Refuse(Refusal::NotBuilt { name: name.clone() });
            }
            (Some(host), Some(hash)) if hash != host => {
                return Verdict::Refuse(Refusal::Differs {
                    name: name.clone(),
                    course: *hash,
                    host: *host,
                });
            }
            (_, None) => waiting = true,
            _ => {}
        }
    }
    if waiting { Verdict::Wait } else { Verdict::Go }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::rally::{Damage, ResolvedRules};
    use crate::programs::output::StageInput;

    fn order() -> Order {
        Order {
            drive: 2,
            fingerprint: Fingerprint(0x5bc9_f916_2c9f_080a),
            record: ProgramRecord {
                mod_id: "roads".into(),
                rally: "roads:joined".into(),
                module: Digest::of(b"module"),
                api: 1,
                host_revision: crate::programs::key::HOST_REVISION,
                args: vec![("width".into(), 7)],
                stages: vec![
                    StageInput {
                        place: 3,
                        backwards: true,
                        mod_stage: None,
                    },
                    StageInput {
                        place: 4,
                        backwards: false,
                        mod_stage: Some("ridge".into()),
                    },
                ],
                document: Some("programs/joins/a_back.toml".into()),
                course: Digest([0; 32]),
                rules: ResolvedRules {
                    damage: Damage::Third,
                    tyres: true,
                },
            },
        }
    }

    #[test]
    fn an_order_reads_back_as_it_was() {
        let order = order();
        assert_eq!(Order::from_bytes(&order.to_bytes()), Some(order));
    }

    #[test]
    fn a_cut_lengthened_or_foreign_order_is_not_read() {
        let bytes = order().to_bytes();
        for n in 0..bytes.len() {
            assert_eq!(Order::from_bytes(&bytes[..n]), None, "cut at {n}");
        }
        assert_eq!(Order::from_bytes(&[bytes.clone(), vec![0]].concat()), None);
        let mut other = bytes.clone();
        other[0] = VERSION + 1;
        assert_eq!(Order::from_bytes(&other), None);
        assert_eq!(Order::from_bytes(&vec![VERSION; ORDER_MOST + 1]), None);
    }

    /// What only another program would send: bytes after the record that its length counts in,
    /// and a stage no rally has.
    #[test]
    fn bytes_after_the_record_and_a_stage_past_a_rallys_are_not_read() {
        let mut longer = order().to_bytes();
        longer.push(0);
        let len_at = 1 + 4 + 8;
        let len = u32::from_le_bytes(longer[len_at..len_at + 4].try_into().unwrap()) + 1;
        longer[len_at..len_at + 4].copy_from_slice(&len.to_le_bytes());
        assert_eq!(Order::from_bytes(&longer), None);
        let last = crate::mods::rally::STAGES as u32 - 1;
        for (drive, read) in [(last, true), (last + 1, false), (u32::MAX, false)] {
            let mut bytes = order().to_bytes();
            bytes[1..5].copy_from_slice(&drive.to_le_bytes());
            assert_eq!(Order::from_bytes(&bytes).is_some(), read, "stage {drive}");
        }
    }

    #[test]
    fn the_check_names_what_differs() {
        let order = order();
        let module = Digest::of(b"module");
        assert_eq!(order.check(Some(order.fingerprint), &module), Ok(()));
        let missing = order.check(None, &module).unwrap_err();
        assert!(missing.contains("not in force"), "{missing}");
        let other = order.check(Some(Fingerprint(1)), &module).unwrap_err();
        assert!(other.contains("differs"), "{other}");
        let program = order
            .check(Some(order.fingerprint), &Digest::of(b"other"))
            .unwrap_err();
        assert!(
            program.contains("another version of the program"),
            "{program}"
        );
    }

    #[test]
    fn the_race_starts_only_on_one_course() {
        let a = Digest::of(b"a");
        let b = Digest::of(b"b");
        let named = |hash: Option<Digest>| vec![("Sam".to_owned(), hash)];
        assert_eq!(verdict(None, &named(Some(a))), Verdict::Wait);
        assert_eq!(verdict(Some(&a), &named(None)), Verdict::Wait);
        assert_eq!(verdict(Some(&a), &named(Some(a))), Verdict::Go);
        assert_eq!(verdict(Some(&a), &[]), Verdict::Go);
        assert_eq!(
            verdict(Some(&a), &named(Some(b))),
            Verdict::Refuse(Refusal::Differs {
                name: "Sam".into(),
                course: b,
                host: a
            })
        );
        assert_eq!(
            verdict(Some(&a), &named(Some(NOT_BUILT))),
            Verdict::Refuse(Refusal::NotBuilt { name: "Sam".into() })
        );
        assert!(matches!(verdict(Some(&NOT_BUILT), &[]), Verdict::Refuse(_)));
        // Even before the host has built, a machine that could not refuses.
        assert!(matches!(
            verdict(None, &named(Some(NOT_BUILT))),
            Verdict::Refuse(_)
        ));
        // A difference is not held back by a player still building.
        let mixed = vec![("Ann".to_owned(), None), ("Sam".to_owned(), Some(b))];
        assert!(matches!(verdict(Some(&a), &mixed), Verdict::Refuse(_)));
    }

    #[test]
    fn refusals_round_trip_and_odd_bytes_are_not_read() {
        let differs = Refusal::Differs {
            name: "Sám".into(),
            course: Digest::of(b"a"),
            host: Digest::of(b"b"),
        };
        for refusal in [
            Refusal::HostNotBuilt,
            Refusal::TooFar,
            Refusal::NotBuilt { name: "Ann".into() },
            differs.clone(),
        ] {
            assert_eq!(Refusal::from_bytes(&refusal.to_bytes()), Some(refusal));
        }
        let bytes = differs.to_bytes();
        assert_eq!(Refusal::from_bytes(&bytes[..bytes.len() - 1]), None);
        assert_eq!(
            Refusal::from_bytes(&[bytes.clone(), vec![0]].concat()),
            None
        );
        assert_eq!(Refusal::from_bytes(&[9]), None);
        assert_eq!(Refusal::from_bytes(&[TOO_FAR, 0]), None);
        assert_eq!(Refusal::from_bytes(&[]), None);
        assert_eq!(Refusal::from_bytes(&[NOT_BUILT_BY, 2, 0xFF, 0xFE]), None);
        // A long name is cut at a character's start and still fits a message.
        let long = Refusal::NotBuilt {
            name: "é".repeat(40),
        };
        let Some(Refusal::NotBuilt { name }) = Refusal::from_bytes(&long.to_bytes()) else {
            panic!("a long name must still be read");
        };
        assert_eq!(name, "é".repeat(32));
        assert!(differs.to_bytes().len() <= crate::net::message::COURSE_REASON_MOST);
        assert_eq!(
            differs.to_string(),
            format!(
                "Sám built another course than the host's (course {}, the host's {})",
                Digest::of(b"a").prefix(8),
                Digest::of(b"b").prefix(8)
            )
        );
    }

    #[test]
    fn a_course_past_the_messages_reach_is_refused() {
        let most = crate::net::race::POSITION_MOST;
        assert_eq!(within_reach(0), Ok(()));
        assert_eq!(within_reach(most), Ok(()));
        assert_eq!(within_reach(most + 1), Err(Refusal::TooFar));
    }
}
