# damage_hud

An interface program that draws a piece of HUD. A small top-down car sits above the rev dial. Its parts go
from green to yellow to red as the car's damage grows.

## What the player sees

- A car seen from above at the bottom left of the race view, above the rev dial.
- Engine, gearbox, steering axle, electrics, body, the four wheels, the four suspensions and the four lights
  are coloured by their damage gauge: green is whole, red is gone.
- The main parts have a short label (ENG, GBX, BODY) and a figure. The labels are in the player's language.
- On the mods page, under "Damage HUD", the player chooses who sees it, its size and its place.

## Structure

```
damage_hud/
  mod.toml                  the manifest: the program and the HUD piece
  lang/en.toml              the labels (also de, es, fr, it, pt)
  programs/damage_hud.wasm  the program (built, not kept in git)
tools/programs/damage_hud/
  Cargo.toml                a crate that builds a WebAssembly module (cdylib)
  build.sh                  builds it into mods/damage_hud/programs/damage_hud.wasm
  NOTES.md                  the author's longer notes on how the program is made
  src/lib.rs                the crate's root
  src/program.rs            the program: `init` and the draw list (WebAssembly only)
  src/layout.rs             the plate's width rule, with tests that run on the host
```

## How it works

**The manifest** names the program and the piece it draws:

```toml
[[programs]]
file = "programs/damage_hud.wasm"
api = 1
kind = "interface"

[[hud_pieces]]
id = "damage"
name = "Car damage"
per_player = true
default_on = true
```

`per_player = true` means the piece is drawn once for each view, so a split screen gets one for each player. The
manifest says nothing of what the piece is told of the race: the program says it, as below.

**The program** gives one function for the piece, for the event that comes every frame:

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "While a race is on the screen, call `draw_damage` to draw the piece damage, and tell it
    // the damage gauges of each car."
    handlers.hud_frame(PIECE, &[HudInput::Damage], draw_damage);
    Ok(handlers)
}
```

`PIECE` is `"damage"`, the same word as `id` in `mod.toml`. `&[HudInput::Damage]` asks the game to copy only the
damage gauges into each call. A piece with no handler, or a handler for a piece the
manifest does not list, stops the program at its start.

When the game calls the handler, the program reads the car's gauges and answers with a **draw list**: rectangles,
polygons and text, in units from the bottom left of the view. The view is 600 units high at any screen size, so
the same list is right at 4:3, wide and in split screens. The list says it is valid until a damage gauge changes,
so the game calls the program a few times in a race, not every frame.

**The texts** are keys. `lang/en.toml` holds `engine = "ENG"` and so on, and the program asks for `text:engine`.
The game puts the player's language in. The program asks the game how wide each text is and makes the plate
behind the labels as wide as they are.

## What it teaches

- An interface program is a WebAssembly module plus entries in `mod.toml`. It never touches the screen: it returns
  a list of shapes and the game draws them.
- A HUD piece is declared in the manifest and given its function in the program, under one id.
- Resolution does not matter: you draw in the view's own units.
- A draw list can be kept (`Valid`) so it costs nothing between changes.
- Texts are keys of the mod's `lang/` files, so a mod can speak the player's language.
- Pure rules (`layout.rs`) are kept apart from the glue, so `cargo test` can run them on the host.

## Make your own

1. One-time setup: `rustup toolchain install 1.100.0 --target wasm32-unknown-unknown`.
2. Make `tools/programs/my_hud/` (or any folder) with a `Cargo.toml` like this mod's: `crate-type = ["cdylib"]` and
   a path dependency on `rc2k_program` (`rc2k_program = { path = "../../../rc2k_program" }`; a program outside this
   repository says `rc2k_program = "0.1"`). Copy `build.sh` and change the names.
3. In `src/lib.rs`, use the `interface_program!` macro with an `init` function, as `src/program.rs`
   here does. In `init`, call `handlers.hud_frame("my_piece", &[HudInput::Speed], draw_my_piece)` for your piece's id and the parts of
   the race it draws from; the function is given a `HudFrameIn` and returns the draw list.
4. Make `mods/my_hud/mod.toml` with a `[[programs]]` table (`kind = "interface"`) and a `[[hud_pieces]]` table.
5. Build it: `tools/programs/my_hud/build.sh`. For this mod: `tools/programs/damage_hud/build.sh`.
   `tools/programs/build_mods.sh` builds the programs of every mod in `mods/`.
6. Switch the mod on at options, mods, and start a race. Watch `rc2k.log` for the program's start line and
   any refusal. With the debug window the Console tab shows the program's log.
7. `build.sh OUT demo` builds this program with a made-up damage pattern, to see every colour without wrecking a car.

## Wiki

- [Mod programs](../../wiki/Mod-programs.md)
- [The API](../../wiki/Program-API.md)
- [Interface programs, HUD pieces](../../wiki/Program-interface.md)
- [Mod texts](../../wiki/Mod-texts.md)
- [Packaging and sharing](../../wiki/Packaging-a-mod.md), [Testing a mod](../../wiki/Testing-a-mod.md)
- [`dash_hud`](../dash_hud/README.md): pieces that replace the game's, with pictures and a font of the mod
- The author's notes: `tools/programs/damage_hud/NOTES.md`
