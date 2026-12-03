#![no_main]

use rc2k_core::content::registry::{GameCar, GameContent, GameStage, ModRows, Registry};
use rc2k_core::programs::answers::{Progress, QueryService, Sources};
use rc2k_core::programs::control::Control;
use rc2k_core::programs::host::{FileError, Files, Host, output_at};
use rc2k_program::event::Class;
use rc2k_program::kind::Kind;
use std::sync::{Arc, OnceLock};

/// What the queries are answered from: the game's tables as the registry makes them.
fn sources() -> Arc<Sources> {
    static SOURCES: OnceLock<Arc<Sources>> = OnceLock::new();
    SOURCES
        .get_or_init(|| {
            let game = GameContent {
                rally_names: (0..6).map(|n| format!("Rally {n}")).collect(),
                stages: (0..36)
                    .map(|n| GameStage {
                        name: format!("Stage {n}"),
                        length_hundredth_miles: 500,
                    })
                    .collect(),
                cars: (0..34)
                    .map(|n| GameCar {
                        name: format!("Car {n}"),
                        class: 1,
                        drive_kind: 0,
                        power_tenths_bhp: 3000,
                        weight_tenths_lb: 22_000,
                    })
                    .collect(),
            };
            let registry = Registry::build(&game, &ModRows::default()).unwrap();
            Arc::new(Sources::new(registry, Vec::new(), Progress::default()))
        })
        .clone()
}

/// A game that has a few files, whatever the path (the host checks the path first).
struct Few;

impl Files for Few {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        match key.len() % 3 {
            0 => Err(FileError::NotFound),
            1 => Ok((0..key.len() as u8).collect()),
            _ if most < 100 => Err(FileError::TooBig),
            _ => Ok(vec![7; 1000]),
        }
    }
}

// The calls a program can make, with arguments from the data: any pointers, lengths, offsets,
// levels and paths. Nothing panics, nothing reaches outside the memory lent, and an answer that
// is a count is never more than what was asked for.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let kind = match first % 3 {
        0 => None,
        1 => Some(Kind::Interface),
        _ => Some(Kind::CourseBuilder),
    };
    let size = (rest.len() / 2).min(1 << 16);
    let (memory_seed, script) = rest.split_at(size);
    let mut memory = memory_seed.to_vec();
    // The memory starts with some game-looking paths half of the time.
    if first & 0x80 != 0 && memory.len() > 40 {
        memory[..30].copy_from_slice(b"files/levels/level41/localdat\0");
    }
    let mut host = Host::new(Box::new(Few), Arc::new(Control::new()));
    // Half of the runs have an answerer for `query`, of either class.
    if first & 0x40 != 0 {
        let class = if first & 0x20 != 0 {
            Class::Play
        } else {
            Class::Presentation
        };
        host.set_queries(Box::new(QueryService::new(sources(), class)));
    }
    host.begin_call(kind);
    let words: Vec<u32> = script
        .chunks(4)
        .map(|c| {
            let mut b = [0u8; 4];
            b[..c.len()].copy_from_slice(c);
            u32::from_le_bytes(b)
        })
        .collect();
    let at = std::cell::Cell::new(0usize);
    let next = || {
        let v = words.get(at.get()).copied().unwrap_or(0);
        at.set(at.get() + 1);
        v
    };
    // Arguments tend to be near the memory's size, where the mistakes are.
    let near = |v: u32, len: usize| match v >> 30 {
        0 => v % (len as u32 + 4),
        1 => (len as u32).wrapping_sub(v % 8),
        2 => u32::MAX - (v % 8),
        _ => v,
    };
    while at.get() < words.len() {
        let op = next();
        let len = memory.len();
        let arg = || near(next(), len);
        match op % 9 {
            0 | 1 => {
                let (p, pl, d, dl) = (arg(), arg(), arg(), arg());
                let offset = u64::from(next()) << (op % 3 * 16);
                let before = memory.clone();
                let n = host.read(&mut memory, (p, pl), offset, (d, dl));
                if n >= 0 {
                    assert!(n as u32 <= dl);
                } else {
                    assert_eq!(memory, before, "a failed read changed the memory");
                }
            }
            2 => {
                let (p, pl) = (arg(), arg());
                let n = host.size(&memory, (p, pl));
                assert!(n >= -7);
            }
            3 => {
                let level = next() % 6;
                let (p, l) = (arg(), arg());
                assert!(host.log(&memory, level, (p, l)) <= 0);
            }
            4 => {
                let (a, b) = (next(), next());
                assert!(host.progress(a, b) <= 1);
            }
            5 => {
                let (p, l) = (arg(), arg());
                assert!(host.fail(&memory, (p, l)) <= 0);
            }
            6 => {
                let at = arg();
                let most = (next() % 100_000) as usize;
                if let Ok((range, (ptr, len))) = output_at(&memory, at, most) {
                    assert!(range.end <= memory.len());
                    assert_eq!((ptr as usize, len as usize), (range.start, range.len()));
                    assert!(range.len() <= most);
                }
            }
            7 => {
                let (topic, version) = (next() % 20, next() % 4);
                let (a, al, d, dl) = (arg(), arg(), arg(), arg());
                let before = memory.clone();
                let n = host.query(&mut memory, topic, version, (a, al), (d, dl));
                if n >= 0 {
                    assert!(n as u32 <= dl);
                    let (d, n) = (d as usize, n as usize);
                    // Nothing outside the room given was written.
                    assert_eq!(memory[..d], before[..d]);
                    assert_eq!(memory[d + n..], before[d + n..]);
                } else {
                    assert!(n >= -8);
                    assert_eq!(memory, before, "a refused query changed the memory");
                }
            }
            _ => host.begin_call(if next() & 1 == 0 {
                None
            } else {
                Some(Kind::Interface)
            }),
        }
    }
    host.take_log();
    host.take_failure();
});
