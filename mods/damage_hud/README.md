# damage_hud

A mod with one program that draws a piece of HUD: a small car seen from above, above the rev dial, whose parts
go from green through yellow to red as the car is damaged.

## What the player sees

- A car seen from above at the bottom left of the race screen, above the rev dial.
- The engine, the gearbox, the steering axle, the electrics, the body, the four wheels, their suspensions and
  the four lights, each coloured by its damage: green is whole, red is gone.
- A short label and a figure for the engine, the gearbox and the body (ENG, GBX, BODY in English; the labels
  follow the player's language), and a figure beside each wheel.
- On the mods page, under "Damage HUD", the player chooses who sees the piece, its size and its place.

## The files

```
mods/damage_hud/                    the mod: what the game loads
  mod.toml                          the manifest: the program and the piece of HUD
  lang/en.toml                      the labels (also de, es, fr, it, pt)
  programs/damage_hud.wasm          the program (built; not kept in git)
tools/programs/damage_hud/          the program's source
  Cargo.toml                        the crate: its name and its one dependency, the API crate rc2k_program
  src/lib.rs                        the program: `init` and the function that draws the piece
  src/layout.rs                     where the labels' backing plate goes: arithmetic, with tests
```

## How it works

### The manifest

`mod.toml` names the program and the piece it draws:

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

A `[[hud_pieces]]` table gives the piece its row on the mods page (the name, the size and place the player
chooses) before any program runs. `per_player = true`: the piece is drawn once for each view, so each player
of a split screen has one. `default_on = true`: it shows until the player switches it off.

### The program, top to bottom

**1. `init`: which function draws the piece.** The game calls `init` once, when it starts the program:

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "While a race is on the screen, call `draw_damage` to draw the piece damage, and tell it
    // the damage of each car." A piece is told only the inputs it lists here.
    handlers.hud_frame(DAMAGE_PIECE, &[HudInput::Damage], draw_damage);
    Ok(handlers)
}
```

`DAMAGE_PIECE` is `"damage"`, the `id` of the piece in `mod.toml`. `&[HudInput::Damage]` is what the piece asks
to be told of the race: the damage gauges, and nothing else, are copied into each call. Every piece of the
manifest needs a handler, and a handler names a piece of the manifest: the game stops a program that has one
without the other, with the reason on the mods page.

**2. `draw_damage`: the drawing.** The game calls it for each view that shows the piece, with the view and the
cars. The answer is a list of `DrawCmd`s, drawn in the list's order. The function goes through these steps,
each under its comment:

- `DrawCmd::Meta { valid: Valid::UntilChange(..Damage..) }`: the game keeps the drawing and calls again only
  when a damage gauge changes, a few times a race. Between those calls the piece costs nothing.
- `DrawCmd::Anchor { Left, Bottom }`: what follows is measured from the bottom left corner of the view. A view
  is 600 units high whatever the screen's size, so the same numbers are right at 4:3, on a wide screen and in a
  split screen. The program never learns the pixels.
- `frame.viewed_car()`: the car the view follows. Its `damage` holds one figure for each of the game's gauges,
  0 (whole) to 100 (gone); `rc2k_program::hud::gauge` names their places (`gauge::ENGINE`, `gauge::TYRE` and the
  three after it for the four wheels, ...).
- `guest::text_widths`: a question to the game, how wide the three labels and the figure `100` are in its font.
  The labels are keys (`text:engine`), so the answer is for the words of the player's language. The game's
  letters are not all as wide, so only the game can tell.
- The plate behind the labels (`DrawCmd::Rect`), as wide as `layout::plate` says for those widths.
- The body (`DrawCmd::Poly`, a convex polygon), then a `DrawCmd::Rect` for each part, coloured by
  `damage_colour` from the part's gauge. The parts are a table at the top of the file (`PARTS`, `WHEELS`): a
  place, a size and a gauge.
- A `DrawCmd::Text` for each label and figure. `Font::Game(1)` is one of the game's own HUD fonts, which has
  capital letters, digits and punctuation.

The whole drawing is about 100 vertices of shapes and 60 letters; a view may cost 512 vertices and 256 commands
([Interface programs](../../wiki/Program-interface.md) has the limits).

**3. `damage_colour`** turns a gauge into a colour: green at 0, yellow at 50, red at 100.

**4. `demo_damage`** is for looking at the piece without crashing a car: a test build
(`tools/programs/build_mods.sh -p damage_hud --features demo`) draws a made-up damage in every colour. The mod
as shipped has none.

### The texts

`lang/en.toml` holds `engine = "ENG"` and so on, one file for each language. The program writes `text:engine`
and the game puts the words in.

## Building this sample

The sample is part of the game's repository: its `Cargo.toml` names the API crate by its path, and
`tools/programs/build_mods.sh` builds it with the other samples and copies it to
`mods/damage_hud/programs/damage_hud.wasm`. Then copy `mods/damage_hud` into the game's `mods` folder (a built
game has it already) and switch it on at options, mods.

## Make your own

1. In the game's folder run `rc2k --new-mod my_hud --mod-name "My HUD" --program`. It makes the mod
   (`mods/my_hud/`, with a piece of HUD in its `mod.toml`) and a Rust project for its program
   (`mod_sources/my_hud/`), which draws one line of text: the car's speed.
2. Build with the project's script: `./build.sh` (Linux, macOS, Steam Deck) or `build.cmd` (Windows). Do not use
   `cargo build`: cargo only compiles. The script also copies the program into the mod and has the game check it.
3. Start the game with `--mod-dev --only-mod my_hud`, switch the mod on and start a race. Leave the game
   running: after each change run the build script again, and the game loads the new program in about a second.
4. Change the drawing in the project's `src/lib.rs`: add `HudInput::Damage` to the piece's inputs and take
   shapes from `draw_damage` here.

## Wiki

- [Interface programs](../../wiki/Program-interface.md): HUD pieces, the draw commands, the limits
- [Mod programs](../../wiki/Mod-programs.md)
- [The API](../../wiki/Program-API.md)
- [Mod texts](../../wiki/Mod-texts.md)
- [Testing a mod](../../wiki/Testing-a-mod.md)
