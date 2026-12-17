# dash_hud

An interface program that replaces three pieces of the game's own HUD with its own: the rev counter, the gear
and the map. It is the sample to read for pictures in a HUD drawing, a picture a program makes, a font of the
mod, and pieces that stand in for the game's.

## What the player sees

- **Rev counter** (bottom left): a dial whose scale is the car's own. A car whose engine tops at 7000 revs a
  minute has a dial to 7, one that tops at 8500 a dial to 9, and the red zone begins where that car's does. An
  orange needle turns over it.
- **Gear** (bottom left): the game's own gear frame, with the gear written in the mod's font.
- **Map** (bottom right): the road round the car as a white line, turned so that the car points up, the other
  cars as blue dots, inside the game's own map ring.
- The game's own three pieces are not drawn while the mod's are on. On the mods page, under "Dash HUD" > HUD,
  each piece has one row: who sees it. Switched off there, the game's piece is back. The game's own switch for
  the rev counter, the car info or the map (the player's HUD options) switches the mod's piece too.

## Structure

```
dash_hud/
  mod.toml                  the manifest: the program and the three HUD pieces
  programs/dial.png         the dial's face with no scale on it, 256 by 256 pixels
  programs/needle.png       the needle, lying to the right of its pivot, 120 by 16 pixels
  programs/digits.ttf       a small font: the digits and a few letters
  programs/dash_hud.wasm    the program (built, not kept in git)
tools/programs/dash_hud/
  Cargo.toml                a crate that builds a WebAssembly module (cdylib)
  build.sh                  builds it into mods/dash_hud/programs/dash_hud.wasm
  assets/make_assets.py     draws dial.png and needle.png and makes digits.ttf
  src/lib.rs                `init`: which function draws which piece
  src/rev_counter.rs        the rev counter: the made dial and the turned needle
  src/dial.rs               painting a car's scale onto the blank dial
  src/gear.rs               the gear: a picture of the game's and a text in the mod's font
  src/minimap.rs            the map: the route as lines
```

The two pictures and the font are made by `assets/make_assets.py` from nothing but its own code: nothing in
this mod comes from the game. The font, "Dash Digits", is part of this project and under its licence.

## How it works, step by step

### 1. The manifest lists the pieces and what they replace

```toml
[[hud_pieces]]
id = "rev_counter"
name = "Rev counter"
per_player = true
replaces = "rev_counter"
```

`replaces` names one of the game's own pieces. While this piece is switched on for a player, the game does not
draw its rev counter in that player's view. `per_player = true` makes the game ask for the piece once for each
player of a split screen, so each has the dial of their own car. The manifest says nothing of what the piece
is told: that is the program's to say.

### 2. `init` gives a function for each piece, and names its inputs

```rust
handlers.hud_frame("rev_counter", &[HudInput::Engine], rev_counter::draw);
handlers.hud_frame("gear", &[HudInput::Engine], gear::draw);
handlers.hud_frame("minimap", &[HudInput::Map], minimap::draw);
```

Each line reads: "to draw the piece with this id, call this function, and tell it these parts of the race".
`HudInput::Engine` fills in `car.engine` for every car: the revs now, the gear, and the figures of the engine
(idle revs, red line, top revs). `HudInput::Map` fills in `frame.map`: the route and every car on the map. A
piece is told nothing it does not list, so the copy the game makes for each call stays small.

### 3. The gear: a picture of the game's and a text in the mod's font (`src/gear.rs`)

The function returns a list of drawing commands. Coordinates are in units: a view is 600 units high at every
resolution. The game keeps its gear to the bottom left corner, so the list starts with an anchor at that corner
and uses the game's own place and size (9 units in, 67 up, 46 by 60: the table of `rc2k_program::hud::GamePiece`
has every piece's).

- `DrawCmd::Picture { picture: PictureRef::Game(GamePicture::GearFrame), .. }` draws the game's own frame.
- `DrawCmd::Text { font: Font::File("programs/digits.ttf".into()), .. }` writes the gear in the mod's font.
  The game reads and checks the font file the first time, and draws the text itself: the program does no
  pixel work for it.

### 4. The rev counter: a picture the program makes (`src/rev_counter.rs`, `src/dial.rs`)

The dial's face is a file, `programs/dial.png`, with no scale on it. The scale depends on the car, so the
program paints it:

1. `guest::read_picture("programs/dial.png")` gives the file's pixels (`Pixels`: a width, a height, four
   bytes a pixel). The program reads it once and keeps it.
2. `dial::paint` copies the blank dial and paints on the copy: the red zone as a band along the rim from the
   car's `red_line_rpm` to its `max_rpm`, a tick at each thousand revs, and the numbers. A number is asked from
   the game as pixels in the mod's font, `guest::text_pixels("programs/digits.ttf", "8", 26)`, and painted on
   with `Pixels::draw`.
3. `guest::make_picture(&painted)` hands the pixels to the game, which gives back an id. The drawing names the
   id: `PictureRef::Made(id)`.

The program keeps, for each view, the id and the scale it painted. On every call it compares the car's scale
with the one it kept. They differ when a race starts with another car and when a replay's view goes to another
car: then it paints again and calls `guest::replace_picture(id, &painted)`, which keeps the id.

Painting a dial is more work than a HUD call may usually do (`HUD_FUEL_PER_CALL` instructions). A program has
a reserve for such a call once in a while (`HUD_FUEL_RESERVE`), which the short calls fill up again.

The needle is the second picture, `programs/needle.png`, drawn over the dial with `turn` set to the angle of
the revs and `pivot` at the dial's centre. The file shows the needle lying to the right, which is angle 0, so
the turn is the scale's angle itself (`Scale::angle`, the same function the painting uses for the marks).

### 5. The map: lines from the route (`src/minimap.rs`)

`frame.map.route` is the middle of the road as points in map pixels (a pixel is about ten metres), and
`frame.map.cars` has each car's place and heading. `on_screen` moves a place so that the viewed car is in the
middle and turns it against the car's heading, so that what is ahead is up; a place off the round map is left
out. The route is drawn as `DrawCmd::Line`s between the points that are near, over a dark disc (a
`DrawCmd::Arc` from the centre all the way round), and the game's own ring (`GamePicture::MapFrame`) is drawn
over it. A drawing may cost 512 vertices and a line costs 4, so the function counts its lines.

## Make your own

1. One-time setup: `rustup toolchain install 1.100.0 --target wasm32-unknown-unknown`.
2. Build this mod's program: `tools/programs/dash_hud/build.sh`. Copy `mods/dash_hud` into the game's `mods`
   folder, switch the mod on at options, mods, and start a race.
3. Change a picture: edit `tools/programs/dash_hud/assets/make_assets.py` and run it
   (`python3 make_assets.py ../../../mods/dash_hud/programs`; it needs Pillow and fontTools), or put any PNG
   of 8 bits a channel, not interlaced, in `programs/`. A picture is at most 1024 pixels a side.
4. Watch `rc2k.log` in the game's folder: a picture or a font the game refuses is named there with the reason.
5. The program's own tests run on your machine: `cargo test` in `tools/programs/dash_hud`.

## Wiki

- [Interface programs, HUD pieces](../../wiki/Program-interface.md): the inputs, the drawing commands, the
  pictures, the pieces of the game's HUD
- [The manifest](../../wiki/Mod-manifest.md): `[[hud_pieces]]`
- [Mod programs](../../wiki/Mod-programs.md), [Testing a mod](../../wiki/Testing-a-mod.md)
- [`damage_hud`](../damage_hud/README.md): a piece that adds to the HUD instead of replacing
