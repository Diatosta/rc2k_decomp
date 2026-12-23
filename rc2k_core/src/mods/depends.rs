//! A mod's dependencies (`depends` in `mod.toml`): the mods it needs in force, each at least a
//! version. A mod whose dependency is not in force, is older than asked for or is part of a cycle
//! of dependencies is left out with the reason; the ones that stay are put in an order in which
//! each comes after the mods it needs (so its files are looked in first only where it should be).

use super::id::ModId;
use super::manifest::{Requirement, Version};

/// A mod that is a candidate to be in force.
#[derive(Clone, Copy, Debug)]
pub struct Info<'a> {
    pub id: &'a ModId,
    pub version: Version,
    pub depends: &'a [(ModId, Requirement)],
}

/// The first of `kept` that cannot be in force with the others, and why: a dependency that is not
/// among them (`absent` says why it is not: not installed, off, refused, left out), one that is
/// too old, or a cycle (every mod of the cycle is named, and the first of them is returned).
pub fn problem(kept: &[Info<'_>], absent: &dyn Fn(&ModId) -> String) -> Option<(usize, String)> {
    for (place, info) in kept.iter().enumerate() {
        for (other, need) in info.depends {
            let reason = match kept.iter().find(|k| k.id == other) {
                None => format!("needs the mod {other} ({need}), which {}", absent(other)),
                Some(k) if !need.met_by(k.version) => format!(
                    "needs the mod {other} ({need}), but its version is {}",
                    k.version
                ),
                Some(_) => continue,
            };
            return Some((place, reason));
        }
    }
    cycle(kept).map(|ring| {
        let names: Vec<String> = ring.iter().map(|&n| kept[n].id.to_string()).collect();
        let mut loop_ = names.clone();
        loop_.push(names[0].clone());
        (
            ring[0],
            format!("is in a cycle of dependencies: {}", loop_.join(" -> ")),
        )
    })
}

/// The places of the mods of one cycle of dependencies among `kept`, in the order they need each
/// other, if there is one (the first found, from the first mod in the list).
fn cycle(kept: &[Info<'_>]) -> Option<Vec<usize>> {
    let place = |id: &ModId| kept.iter().position(|k| k.id == id);
    // 0 not seen, 1 on the way, 2 done.
    let mut state = vec![0u8; kept.len()];
    // The walk keeps its own stack (the mods on the way, each with how far its needs are read):
    // a long chain of mods must not use the program's.
    for start in 0..kept.len() {
        if state[start] != 0 {
            continue;
        }
        let mut path: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some(&mut (at, ref mut next_need)) = path.last_mut() {
            let Some((other, _)) = kept[at].depends.get(*next_need) else {
                state[at] = 2;
                path.pop();
                continue;
            };
            *next_need += 1;
            let Some(next) = place(other) else { continue };
            match state[next] {
                1 => {
                    let from = path.iter().position(|&(p, _)| p == next).unwrap_or(0);
                    return Some(path[from..].iter().map(|&(p, _)| p).collect());
                }
                0 => {
                    state[next] = 1;
                    path.push((next, 0));
                }
                _ => {}
            }
        }
    }
    None
}

/// Whether the mod `from` is the mod `target` or needs it, directly or through the mods it needs
/// (`needs_of(id)` gives the ids of the mods `id` depends on). A cycle does not loop.
pub fn is_or_needs(needs_of: &dyn Fn(&str) -> Vec<String>, from: &str, target: &str) -> bool {
    let mut seen: Vec<String> = Vec::new();
    let mut open = vec![from.to_owned()];
    while let Some(id) = open.pop() {
        if id == target {
            return true;
        }
        if seen.contains(&id) {
            continue;
        }
        open.extend(needs_of(&id));
        seen.push(id);
    }
    false
}

/// The places of `kept` in the order they are loaded in: the player's order, except that a mod
/// comes after the mods it needs (the first mod of the list whose needs are all placed goes next).
/// `kept` must have no cycle and no missing dependency (`problem` is none); a mod's need that is
/// not among them is ignored.
pub fn order(kept: &[Info<'_>]) -> Vec<usize> {
    let mut placed: Vec<usize> = Vec::with_capacity(kept.len());
    while placed.len() < kept.len() {
        let ready = (0..kept.len()).find(|n| {
            !placed.contains(n)
                && kept[*n].depends.iter().all(|(other, _)| {
                    kept.iter()
                        .position(|k| k.id == other)
                        .is_none_or(|p| placed.contains(&p))
                })
        });
        // A cycle (which the caller has ruled out) is broken at the first mod left.
        let next = ready
            .or_else(|| (0..kept.len()).find(|n| !placed.contains(n)))
            .expect("a mod is left while the list is not whole");
        placed.push(next);
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    fn need(text: &str) -> Requirement {
        text.parse().unwrap()
    }

    type Deps = Vec<(ModId, Requirement)>;

    fn info<'a>(id: &'a ModId, version: &str, depends: &'a Deps) -> Info<'a> {
        Info {
            id,
            version: version.parse().unwrap(),
            depends,
        }
    }

    fn gone(id: &ModId) -> String {
        format!("is not in force ({id})")
    }

    #[test]
    fn a_mod_is_or_needs_another_through_any_chain() {
        let needs = |id: &str| -> Vec<String> {
            match id {
                "c" => vec!["b".to_owned()],
                "b" => vec!["a".to_owned(), "c".to_owned()],
                _ => Vec::new(),
            }
        };
        assert!(is_or_needs(&needs, "a", "a"));
        assert!(is_or_needs(&needs, "c", "a"));
        assert!(!is_or_needs(&needs, "a", "c"));
        assert!(!is_or_needs(&needs, "c", "z"));
    }

    #[test]
    fn a_mod_without_needs_is_fine_and_the_order_is_the_players() {
        let (a, b) = (id("a"), id("b"));
        let none = Deps::new();
        let kept = [info(&a, "1.0.0", &none), info(&b, "1.0.0", &none)];
        assert_eq!(problem(&kept, &gone), None);
        assert_eq!(order(&kept), [0, 1]);
    }

    #[test]
    fn a_missing_dependency_is_named_with_the_reason_it_is_missing() {
        let (rally, track) = (id("rally"), id("track"));
        let needs = vec![(track.clone(), need(">= 1.0"))];
        let kept = [info(&rally, "1.0.0", &needs)];
        let (place, why) = problem(&kept, &|_| "is off".into()).unwrap();
        assert_eq!(place, 0);
        assert_eq!(why, "needs the mod track (>= 1.0.0), which is off");
    }

    #[test]
    fn an_older_dependency_is_refused_with_both_versions() {
        let (rally, track) = (id("rally"), id("track"));
        let needs = vec![(track.clone(), need(">= 1.2"))];
        let none = Deps::new();
        let kept = [info(&track, "1.1.0", &none), info(&rally, "1.0.0", &needs)];
        let (place, why) = problem(&kept, &gone).unwrap();
        assert_eq!(place, 1);
        assert!(why.contains(">= 1.2.0") && why.contains("1.1.0"), "{why}");
        let kept = [info(&track, "1.2.0", &none), info(&rally, "1.0.0", &needs)];
        assert_eq!(problem(&kept, &gone), None);
    }

    #[test]
    fn a_mod_is_loaded_after_what_it_needs() {
        let (rally, track, other) = (id("rally"), id("track"), id("other"));
        let needs = vec![(track.clone(), need(">= 1.0"))];
        let none = Deps::new();
        // The player has the rally first, then an unrelated mod, then the track.
        let kept = [
            info(&rally, "1.0.0", &needs),
            info(&other, "1.0.0", &none),
            info(&track, "1.0.0", &none),
        ];
        assert_eq!(problem(&kept, &gone), None);
        // The unrelated mod keeps its turn; the rally waits until the track is in.
        assert_eq!(order(&kept), [1, 2, 0]);
    }

    #[test]
    fn a_cycle_is_named() {
        let (a, b, c) = (id("a"), id("b"), id("c"));
        let (a_needs, b_needs) = (
            vec![(b.clone(), need(">= 0"))],
            vec![(a.clone(), need(">= 0"))],
        );
        let none = Deps::new();
        let kept = [
            info(&c, "1.0.0", &none),
            info(&a, "1.0.0", &a_needs),
            info(&b, "1.0.0", &b_needs),
        ];
        let (place, why) = problem(&kept, &gone).unwrap();
        assert_eq!(place, 1);
        assert!(why.contains("a -> b -> a"), "{why}");
    }
}
