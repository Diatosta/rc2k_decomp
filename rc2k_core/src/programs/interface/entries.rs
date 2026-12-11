//! The answer to `menu.entries`: entries to add to a place, base entries to hide, base entries to
//! replace.

use super::text::{check_id, check_text};
use super::{open_block, read_record, too_many};
use crate::programs::Refusal;
use rc2k_program::limits::{
    MAX_ENTRIES_PER_CALL, MAX_ID_BYTES, MAX_INTERFACE_OUTPUT_BYTES, MAX_KEY_BYTES, MAX_LABEL_CHARS,
    MAX_REASON_CHARS,
};
use rc2k_program::menu::{EntriesOut, Entry, Order, Place, Replacement, Visibility, is_protected};
use rc2k_program::tags::interface as tag;
use std::collections::HashSet;

fn check_entry(entry: &Entry) -> Result<(), Refusal> {
    check_id("an entry key", &entry.key, MAX_KEY_BYTES)?;
    check_text("entry label", &entry.label, MAX_LABEL_CHARS, false, false)?;
    match &entry.order {
        Order::Last => {}
        Order::Before(key) | Order::After(key) => {
            check_id("an ordering key", key, MAX_ID_BYTES)?;
            if *key == entry.key {
                return Err(Refusal::new(format!(
                    "puts entry {} before or after itself",
                    entry.key
                )));
            }
        }
    }
    if let Visibility::Locked(reason) = &entry.visibility {
        check_text("lock reason", reason, MAX_REASON_CHARS, false, false)?;
    }
    Ok(())
}

/// Checks a program's answer to `menu.entries` for `place`. Refused: more than the limits, odd keys
/// or labels, an entry key twice, an entry ordered against itself, a base entry hidden or replaced
/// twice (or both), a base entry the game keeps out of reach (`is_protected`).
pub fn decode_entries(bytes: &[u8], place: Place) -> Result<EntriesOut, Refusal> {
    decode_entries_with(bytes, &|key| is_protected(place, key))
}

/// `decode_entries` with the rule of which base entries may not be hidden or replaced given.
fn decode_entries_with(
    bytes: &[u8],
    protected: &dyn Fn(&str) -> bool,
) -> Result<EntriesOut, Refusal> {
    let block = open_block(bytes, MAX_INTERFACE_OUTPUT_BYTES, tag::ENTRIES_TAGS)?;
    let mut out = EntriesOut::default();
    let mut keys = HashSet::new();
    let mut targets = HashSet::new();
    for data in block.all(tag::OUT_ENTRY_ADD) {
        if out.add.len() == MAX_ENTRIES_PER_CALL {
            return Err(too_many("entries to add", MAX_ENTRIES_PER_CALL));
        }
        let entry = read_record(tag::OUT_ENTRY_ADD, data, 1, Entry::read)?;
        check_entry(&entry)?;
        if !keys.insert(entry.key.clone()) {
            return Err(Refusal::new(format!(
                "has the entry key {} twice",
                entry.key
            )));
        }
        out.add.push(entry);
    }
    let mut target = |key: &str| -> Result<(), Refusal> {
        check_id("a base entry key", key, MAX_ID_BYTES)?;
        if protected(key) {
            return Err(Refusal::new(format!(
                "hides or replaces the base entry {key}, which the game keeps"
            )));
        }
        if !targets.insert(key.to_string()) {
            return Err(Refusal::new(format!(
                "hides or replaces the base entry {key} twice"
            )));
        }
        Ok(())
    };
    for data in block.all(tag::OUT_ENTRY_HIDE) {
        if out.hide.len() == MAX_ENTRIES_PER_CALL {
            return Err(too_many("entries to hide", MAX_ENTRIES_PER_CALL));
        }
        let key = read_record(tag::OUT_ENTRY_HIDE, data, 1, |f| f.text().map(String::from))?;
        target(&key)?;
        out.hide.push(key);
    }
    for data in block.all(tag::OUT_ENTRY_REPLACE) {
        if out.replace.len() == MAX_ENTRIES_PER_CALL {
            return Err(too_many("entries to replace", MAX_ENTRIES_PER_CALL));
        }
        let replacement = read_record(tag::OUT_ENTRY_REPLACE, data, 1, |f| {
            Some(Replacement {
                target: String::from(f.text()?),
                entry: Entry::read(f)?,
            })
        })?;
        target(&replacement.target)?;
        check_entry(&replacement.entry)?;
        if !keys.insert(replacement.entry.key.clone()) {
            return Err(Refusal::new(format!(
                "has the entry key {} twice",
                replacement.entry.key
            )));
        }
        out.replace.push(replacement);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::block::BlockWriter;
    use rc2k_program::wire::Out;

    fn entry(key: &str) -> Entry {
        Entry {
            key: key.into(),
            label: "A rally".into(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
        }
    }

    fn build(out: &EntriesOut) -> Vec<u8> {
        out.block().unwrap()
    }

    /// The answer decoded where a program may hide and replace any base entry.
    fn open(bytes: &[u8]) -> Result<EntriesOut, Refusal> {
        decode_entries_with(bytes, &|_| false)
    }

    #[test]
    fn a_good_answer_passes_in_full() {
        let out = EntriesOut {
            add: vec![
                entry("joined:game:1"),
                Entry {
                    order: Order::Before("game:2".into()),
                    visibility: Visibility::Locked("Win Wales".into()),
                    ..entry("joined:game:2")
                },
            ],
            hide: vec!["game:5".into()],
            replace: vec![Replacement {
                target: "game:6".into(),
                entry: entry("new6"),
            }],
        };
        assert_eq!(open(&build(&out)).unwrap(), out);
        assert_eq!(
            open(&build(&EntriesOut::default())).unwrap(),
            EntriesOut::default()
        );
    }

    #[test]
    fn repeats_and_odd_entries_are_refused() {
        let twice = EntriesOut {
            add: vec![entry("a"), entry("a")],
            ..Default::default()
        };
        assert!(open(&build(&twice)).is_err());
        let against_itself = EntriesOut {
            add: vec![Entry {
                order: Order::After("a".into()),
                ..entry("a")
            }],
            ..Default::default()
        };
        assert!(open(&build(&against_itself)).is_err());
        let hidden_and_replaced = EntriesOut {
            hide: vec!["g".into()],
            replace: vec![Replacement {
                target: "g".into(),
                entry: entry("h"),
            }],
            ..Default::default()
        };
        assert!(open(&build(&hidden_and_replaced)).is_err());
        let replaced_key_clash = EntriesOut {
            add: vec![entry("h")],
            replace: vec![Replacement {
                target: "g".into(),
                entry: entry("h"),
            }],
            ..Default::default()
        };
        assert!(open(&build(&replaced_key_clash)).is_err());
        for bad in [
            Entry {
                label: "a\u{202E}b".into(),
                ..entry("a")
            },
            Entry {
                label: String::new(),
                ..entry("a")
            },
            Entry {
                key: "Bad Key".into(),
                ..entry("a")
            },
            Entry {
                visibility: Visibility::Locked("x".repeat(MAX_REASON_CHARS + 1)),
                ..entry("a")
            },
        ] {
            let out = EntriesOut {
                add: vec![bad],
                ..Default::default()
            };
            assert!(open(&build(&out)).is_err());
        }
    }

    #[test]
    fn the_rows_of_the_games_places_cannot_be_touched() {
        let hide = |key: &str| EntriesOut {
            hide: vec![key.into()],
            ..Default::default()
        };
        let replace = EntriesOut {
            replace: vec![Replacement {
                target: "rally.arcade".into(),
                entry: entry("x"),
            }],
            ..Default::default()
        };
        for place in Place::ALL {
            assert!(decode_entries(&build(&hide("anything")), place).is_err());
            assert!(decode_entries(&build(&replace), place).is_err());
            assert!(decode_entries(&build(&entry_only()), place).is_ok());
        }
        // The rule is the caller's: a row it does not protect can be hidden.
        assert!(open(&build(&hide("anything"))).is_ok());
    }

    fn entry_only() -> EntriesOut {
        EntriesOut {
            add: vec![entry("x")],
            ..Default::default()
        }
    }

    #[test]
    fn counts_are_limited_and_foreign_tags_refused() {
        let many = EntriesOut {
            add: (0..=MAX_ENTRIES_PER_CALL)
                .map(|n| entry(&format!("k{n}")))
                .collect(),
            ..Default::default()
        };
        assert!(open(&build(&many)).is_err());
        let many = EntriesOut {
            hide: (0..=MAX_ENTRIES_PER_CALL)
                .map(|n| format!("g{n}"))
                .collect(),
            ..Default::default()
        };
        assert!(open(&build(&many)).is_err());
        let mut block = BlockWriter::new();
        block.record(tag::OUT_ACTION, &[1, 0, 0]).unwrap();
        assert!(open(&block.finish()).is_err());
        let mut block = BlockWriter::new();
        block.record(tag::OUT_ENTRY_ADD, &[1, 0, 1]).unwrap();
        assert!(open(&block.finish()).is_err());
        let mut o = Out::new(1);
        entry("a").write(&mut o);
        let mut bytes = o.finish().unwrap();
        bytes.push(0);
        let mut block = BlockWriter::new();
        block.record(tag::OUT_ENTRY_ADD, &bytes).unwrap();
        assert!(open(&block.finish()).is_err(), "trailing byte");
    }

    /// A fixed-seed stand-in for the fuzz target: bytes cut and flipped from valid answers are
    /// refused or give entries inside the limits that leave the game's rows alone, and what is
    /// let through puts on a list without a panic.
    #[test]
    fn mutated_answers_are_refused_or_safe_to_put_on_a_list() {
        use crate::menu::places::{Contribution, base_list, resolve};
        let valid = EntriesOut {
            add: vec![entry("a"), entry("b")],
            hide: vec!["g".into()],
            replace: vec![Replacement {
                target: "h".into(),
                entry: entry("c"),
            }],
        };
        let seed_bytes = build(&valid);
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut accepted = 0;
        for round in 0..20_000 {
            let mut bytes = seed_bytes.clone();
            for _ in 0..1 + next() % 4 {
                let at = (next() as usize) % bytes.len();
                match next() % 3 {
                    0 => bytes[at] ^= 1 << (next() % 8),
                    1 => bytes[at] = next() as u8,
                    _ => bytes.truncate(at.max(1)),
                }
            }
            let place = Place::ALL[round % Place::ALL.len()];
            let Ok(out) = decode_entries_with(&bytes, &|k| k == "g") else {
                continue;
            };
            accepted += 1;
            assert!(out.add.len() <= MAX_ENTRIES_PER_CALL);
            assert!(out.hide.iter().all(|k| k != "g"));
            assert!(out.replace.iter().all(|r| r.target != "g"));
            let base = base_list(place, str::to_owned);
            let contribution = Contribution {
                mod_id: "m".into(),
                mod_name: "M".into(),
                out,
            };
            let resolved = resolve(place, &base, &[contribution]);
            assert!(resolved.rows.len() <= base.len() + 2 * MAX_ENTRIES_PER_CALL);
        }
        assert!(
            accepted > 0,
            "no mutation was accepted: the test tests nothing"
        );
    }
}
