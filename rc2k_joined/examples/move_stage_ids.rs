//! Moves a saved document of the connected rally from the numbers its mod stages had (their place in
//! the course) to their ids (a one-time move: see `rc2k_joined::stage_move`).
//! usage: move_stage_ids <document.toml> <the course's stages in the order driven, each the game's
//! number or a mod stage's id> [--write]
//! e.g. `move_stage_ids wales_fwd.toml 41 night 43 lake`. Without `--write` the moved text is
//! printed; with it the old file is kept as `<document>.old` and the moved one written in its place.
//! A document with nothing to move is left as it is.
#![allow(
    clippy::disallowed_methods,
    reason = "a developer's tool run by hand, not the game's code"
)]
use rc2k_joined::stage_move;
use rc2k_joined::stage_names::StageNames;

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let write = args.last().is_some_and(|a| a == "--write");
    if write {
        args.pop();
    }
    let Some((file, stages)) = args.split_first() else {
        return Err("usage: move_stage_ids <document.toml> <stages...> [--write]".into());
    };
    let course: Vec<Option<&str>> = stages
        .iter()
        .map(|s| (!s.bytes().all(|b| b.is_ascii_digit())).then_some(s.as_str()))
        .collect();
    let names = StageNames::of_course(&course)?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    match stage_move::to_stage_ids(&text, &names).map_err(|e| format!("{file}: {e}"))? {
        None => eprintln!("{file}: nothing to move"),
        Some(moved) if write => {
            std::fs::copy(file, format!("{file}.old")).map_err(|e| format!("{file}.old: {e}"))?;
            std::fs::write(file, moved).map_err(|e| format!("{file}: {e}"))?;
            eprintln!("{file}: moved (the old one is {file}.old)");
        }
        Some(moved) => print!("{moved}"),
    }
    Ok(())
}
