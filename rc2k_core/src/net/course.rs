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
    /// short, bytes left over, too long).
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
        Some(Order {
            drive: u32::from_le_bytes(*drive),
            fingerprint: Fingerprint(u64::from_le_bytes(*fingerprint)),
            record: ProgramRecord::from_bytes(rest)?,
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
    /// A player built another course: the reason, naming the player.
    Refuse(String),
}

/// The verdict from the host's hash (none while it builds) and each other player's, by name (none
/// while that machine builds). A machine that could not build (`NOT_BUILT`), or a hash that differs,
/// refuses at once, whatever is still awaited.
pub fn verdict(host: Option<&Digest>, players: &[(String, Option<Digest>)]) -> Verdict {
    if host == Some(&NOT_BUILT) {
        return Verdict::Refuse("the host could not build the course".to_owned());
    }
    let mut waiting = host.is_none();
    for (name, hash) in players {
        match (host, hash) {
            (_, Some(hash)) if *hash == NOT_BUILT => {
                return Verdict::Refuse(format!("{name} could not build the course"));
            }
            (Some(host), Some(hash)) if hash != host => {
                return Verdict::Refuse(format!(
                    "{name} built another course than the host's (course {}, the host's {})",
                    hash.prefix(8),
                    host.prefix(8)
                ));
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
        let Verdict::Refuse(why) = verdict(Some(&a), &named(Some(b))) else {
            panic!("a different course must refuse");
        };
        assert!(why.starts_with("Sam built another course"), "{why}");
        let not_built = verdict(Some(&a), &named(Some(NOT_BUILT)));
        assert_eq!(
            not_built,
            Verdict::Refuse("Sam could not build the course".to_owned())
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
}
