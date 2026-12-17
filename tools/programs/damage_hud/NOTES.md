# Damage HUD: notes for mod authors

A small top-down car above the rev dial (bottom left). Engine, gearbox, steering axle, electrics, body,
four wheels (the worse of the tyre and the wheel's hits), four suspensions and four lights are coloured green
(whole) - yellow - red (gone) by the car's damage gauges; the main parts carry a short label and the figure.
The size and the place are the player's (Mods page > Damage HUD > HUD: who sees it, size 50-200 %, shifts).

## Layout of the mod
- `mod.toml`: one `[[programs]]` entry (`kind = "interface"`, `api = 1`) and one `[[hud_pieces]]` entry (`per_player`, `default_on`).
- `programs/damage_hud.wasm`: built from this folder (`build.sh`; `wasm32-unknown-unknown`, the game's
  pinned toolchain). `build.sh OUT demo` builds a test variant with a made-up damage pattern (`demo_zero`, `demo_full`: no damage, all of it).

## How the program is built (`src/lib.rs`)
- `rc2k_program::interface_program!(init)` exports the five functions for the game. `init` returns the
  program's `Handlers`: one handler, `handlers.hud_frame("damage", &[HudInput::Damage], draw_damage)` (the list names the parts of the race the
  piece is told of: only the damage gauges are copied into the call; a piece
  without a handler, or a handler for a piece the manifest does not list, stops the program at its start).
- `draw_damage(frame: HudFrameIn)` is given the view and the cars (with the parts asked for in
  `hud_frame`'s list); the viewed car is the one whose `slot` is `viewed`. `rc2k_program::hud::gauge::*` are the places
  of the gauges in `car.damage` (a wheel's four gauges follow each other: front left, front right, rear left,
  rear right).
- The answer is the draw list, a `Vec<DrawCmd>`:
  - `Meta { valid: UntilChange(HudInputs::of(&[HudInput::Damage])) }`: the game keeps the checked list and calls the program again only
    when a damage gauge changes (a few times a race), so the program costs nothing between. The list is one
    unit: the outline and the colours are made together (a list cannot be split in a cached part and a live one).
  - `Anchor { Left, Bottom }`: every coordinate is units from the bottom left corner of the view (the view or the
    player's part of a split screen is 600 units high; the program never learns the pixels). The same list is right
    at 4:3, wide and in 2 to 4 player splits.
  - `Rect` and convex `Poly` for the parts; `Text { font: Font::Game(1), size: 14, align, color }` for labels (keys `text:engine` etc. of the mod's `lang/`, put in the player's language by the game) and figures. Game fonts (`Font::Game(n)`): 0 the
    race's notice font, 1 the same letters, brighter (a font file of the mod is `Font::File`); letters are capitals (accented ones too: ASCII and Latin-1 text; a character the font has not is refused).
- The plate behind the labels is as wide as the labels are: the program asks the game how wide its texts are
  (`rc2k_program::guest::text_widths(font, texts)`, the `text_width` topic of `query`; the answer is a share of the
  line's height, `TextWidthRecord::units(size)` makes it units) for each label key (measured as the words of the player's
  language) and for the widest figure, and `layout::plate` gives the plate's left edge and width with a margin each side; the figures after the labels start past the widest label. The
  game's font is not monospaced, and the labels can be in another language: only the measured width is right.
  The pure rule is in `src/layout.rs` (tests run on the host: `cargo test`); `src/program.rs` is the wasm part.
- Budget: about 100 vertices of rectangles and polygons and about 60 letters (4 vertices each) of the 512 a view
  may cost; 40 commands of 256.

## What the game does with it
Shapes go into the HUD's own batch after the game's HUD; texts are drawn in the game's font after the 3D scene,
over every mod shape, under the game's notices (so a text is never under a mod rectangle). A picture
(`DrawCmd::Picture`) is drawn in the order of the list; this mod uses none (`mods/dash_hud` does).
