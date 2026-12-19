# damage_hud: the program

The source of the sample mod [damage_hud](../../../mods/damage_hud/README.md): one piece of HUD, a car seen from
above whose parts are coloured by its damage. That page says what the player sees and how to try it; this one
walks through the mod's files and the program's code.

## The files

The mod has two halves: what the game loads, in `mods/damage_hud/`, and the program's source, here in
`tools/programs/damage_hud/`. The code names the files of the first half: the piece's id of `mod.toml` and the labels'
keys of `lang/`.

| File | What it is for |
| --- | --- |
| `mods/damage_hud/mod.toml` | the manifest: the program, and the piece of HUD `id = "damage"` that `DAMAGE_PIECE` names |
| `mods/damage_hud/lang/en.toml` | the English words of the three labels the code names as `text:engine`, `text:gearbox`, `text:body` (`engine = "ENG"`, ...) |
| `mods/damage_hud/lang/de.toml`, `es.toml`, `fr.toml`, `it.toml`, `pt.toml` | the same three keys in German, Spanish, French, Italian and Portuguese, for a player who plays the game in that language |
| `mods/damage_hud/programs/damage_hud.wasm` | the built program (made by the build, not kept in git) |
| `mods/damage_hud/README.md` | what the player sees and how to turn the piece on and off |
| `tools/programs/damage_hud/Cargo.toml` | the crate: its name, its one dependency (the API crate `rc2k_program`) and the features `demo`, `demo_zero`, `demo_full`, `over_allowance` |
| `tools/programs/damage_hud/src/lib.rs` | the program: `init` and the function that draws the piece |
| `tools/programs/damage_hud/src/layout.rs` | where the labels' backing plate goes: arithmetic, with tests |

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

### `lib.rs`, top to bottom

The file begins with constants, all in **units**: a view is 600 units high whatever the screen's size, and up is
negative. `CAR_X` and `CAR_Y` are the middle of the drawn car, measured from the bottom left corner of the view;
every other place is measured from it. `BODY_EDGE` and `BODY` are the corners of the body and of the dark edge
round it. `PARTS` is a table of the parts drawn as one rectangle each (left edge, top edge, width, height and the
damage gauge that colours it). `WHEELS` is the side and the top edge of each of the four wheels, in the order of
the game's gauges (front left, front right, rear left, rear right). `LABELS` is the three labels beside the car
(text keys of the mod's `lang/` files, a top edge and the gauge whose figure follows).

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
cars (`HudFrameIn`). The answer is a list of `DrawCmd`s, drawn in the list's order. The function goes through
these steps, each under its comment:

- `DrawCmd::Meta { valid: Valid::UntilChange(..Damage..) }`: the game keeps the drawing and calls again only
  when a damage gauge changes, a few times a race. Between those calls the piece costs nothing.
- `DrawCmd::Anchor { Left, Bottom }`: what follows is measured from the bottom left corner of the view. The same
  numbers are right at 4:3, on a wide screen and in a split screen. The program never learns the pixels.
- `frame.viewed_car()`: the car the view follows. Its `damage` holds one figure for each of the game's gauges,
  0 (whole) to 100 (gone); `rc2k_program::hud::gauge` names their places (`gauge::ENGINE`, `gauge::TYRE` and the
  three after it for the four wheels, ...). A car with no gauges is not drawn: the answer is the two commands
  above.
- `guest::text_widths`: a question to the game, how wide the three labels and the figure `100` are in its font.
  The labels are keys (`text:engine`), so the answer is for the words of the player's language. The game's
  letters are not all as wide, so only the game can tell.
- The plate behind the labels (`DrawCmd::Rect`), as wide as `layout::plate` says for those widths.
- The body: a dark `DrawCmd::Poly` for the edge, a `DrawCmd::Poly` in the colour of the body's gauge, and a
  dark `DrawCmd::Rect` for the cabin. A `Poly` is a convex polygon.
- A `DrawCmd::Rect` for each of the four `PARTS`, coloured by `damage_colour` from the part's gauge.
- For each wheel: a rectangle for the wheel (the worse of its tyre's wear and the hits it took), one for its
  suspension, one for its light (the front wheels' at the nose, the rear wheels' at the tail) and a
  `DrawCmd::Text` with the wheel's figure.
- A `DrawCmd::Text` for each of the three labels and its part's figure. `Font::Game(1)` is one of the game's own
  HUD fonts, which has capital letters, digits and punctuation.

A view may cost 512 vertices and 256 commands ([Interface programs](../../../wiki/modding/Program-interface.md) has the
limits).

**3. `damage_colour`** turns a gauge (0 to 100) into a colour: green at 0, yellow at 50, red at 100.

**4. `demo_damage`** is for looking at the piece without crashing a car. It answers none in the mod as shipped.
A test build gives it a made-up damage: `tools/programs/build_mods.sh -p damage_hud --features demo` draws every
colour, `--features demo_zero` no damage and `--features demo_full` all of it. `--features over_allowance` draws the
piece every frame and makes each call run about a tenth over a HUD call's allowance of instructions: the game's log
warns that the piece is steadily over, and a few seconds later the piece is switched off and the rest goes on
([HUD pieces at the limit](../../../wiki/modding/Program-interface.md#hud-pieces-at-the-limit)).

### `layout.rs`

Arithmetic with no game in it, with tests that run on your machine (`cargo test -p damage_hud --target <your
machine's target>` in `tools/programs`; `rustc -vV` prints the target as `host`). Its constants are where the
labels start (`LABEL_X`), where the wheels' figures end (`WHEEL_FIGURE_END`), the plate's margin, its least reach
left and right of the car, and its top and height.

- `figure_x(widest_label)`: where the figures after the labels start, from the car's centre: past the widest
  label.
- `plate(widest_label, figure)`: the plate's left edge and width, from the car's centre. It holds the labels with
  their figures and the wheels' figures with a margin on each side, and is never smaller than the car with its
  parts.
- Two tests: the plate holds the widest label with a margin on each side, and a wider text makes a wider plate
  while a short one leaves the car inside.

### The texts

`lang/en.toml` holds `engine = "ENG"` and so on, one file for each language. The program writes `text:engine`
and the game puts the words in.

## Building this sample

`tools/programs/build_mods.sh` builds the program with the other samples and copies it to
`mods/damage_hud/programs/damage_hud.wasm`. Its `Cargo.toml` names the API crate by its path, as every sample of
the repository does.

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

- [Interface programs](../../../wiki/modding/Program-interface.md): HUD pieces, the draw commands, the limits
- [Mod programs](../../../wiki/modding/Mod-programs.md)
- [The API](../../../wiki/modding/Program-API.md)
- [Mod texts](../../../wiki/modding/Mod-texts.md)
- [Testing a mod](../../../wiki/modding/Testing-a-mod.md)
