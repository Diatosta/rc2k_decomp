# dash_hud: the program

The source of the sample mod [dash_hud](../../../mods/dash_hud/README.md): an interface program that draws its own
rev counter, gear and map in place of the game's. That page says what the player sees and how to try it; this one
walks through the mod's files and the program's code.

## The files

The mod has two halves: what the game loads, in `mods/dash_hud/`, and the program's source, here in
`tools/programs/dash_hud/`. The code names the files of the first half by their place in the mod's folder
(`"programs/dial.png"`), and the pieces of HUD by their `id` in `mod.toml`.

| File | What it is for |
| --- | --- |
| `mods/dash_hud/mod.toml` | the manifest: the setting `show_computer_cars`, the program, and the three pieces of HUD whose ids `init` names (`rev_counter`, `gear`, `minimap`) |
| `mods/dash_hud/programs/dial.png` | the dial's face with no scale on it, 256 by 256 pixels: `dial::DIAL_FILE`, read and painted with the car's scale |
| `mods/dash_hud/programs/needle.png` | the needle, lying to the right of its pivot, 120 by 16 pixels: `rev_counter`'s `NEEDLE_FILE`, drawn turned |
| `mods/dash_hud/programs/digits.ttf` | a small font of the digits and a few letters: `FONT_FILE`, for the gear and the dial's numbers |
| `mods/dash_hud/programs/dash_hud.wasm` | the built program (made by the build, not kept in git) |
| `mods/dash_hud/README.md` | what the player sees and how to switch the pieces |
| `tools/programs/dash_hud/Cargo.toml` | the crate: its name and its one dependency, the API crate `rc2k_program` |
| `tools/programs/dash_hud/assets/make_assets.py` | draws `dial.png` and `needle.png` and makes `digits.ttf` |
| `tools/programs/dash_hud/src/lib.rs` | `init`: which function draws which piece; `FONT_FILE` |
| `tools/programs/dash_hud/src/rev_counter.rs` | the rev counter: the made dial and the turned needle |
| `tools/programs/dash_hud/src/dial.rs` | painting a car's scale onto the blank dial |
| `tools/programs/dash_hud/src/gear.rs` | the gear: a picture of the game's and a text in the mod's font |
| `tools/programs/dash_hud/src/minimap.rs` | the map: the route as lines, cut to a circle, and the other cars as dots |

The two pictures and the font are made by `assets/make_assets.py` from nothing but its own code: nothing in
this mod comes from the game. The font, "Dash Digits", is part of this project and under its licence.

## How it works

A **HUD piece** is one part of what is drawn over the race: the rev counter is a piece, the gear is another. A
mod lists its pieces in `mod.toml`, and its program gives one function for each. Each time the game draws the
race it calls the function, and the function answers a list of drawing commands (`Vec<DrawCmd>`). The program
never draws on the screen: the game checks the list and draws it.

Coordinates in a list are in **units**: a view is 600 units high at every resolution, and 800 wide at 4:3. They
are measured from an **anchor**: a corner, the middle of an edge or the centre of the view.

### The manifest (`mods/dash_hud/mod.toml`)

```toml
[[hud_pieces]]
id = "rev_counter"
name = "Rev counter"
per_player = true
replaces = "rev_counter"
```

- `id` is the name the program gives a function for (below, in `init`).
- `replaces` names one of the game's own pieces. While this piece is switched on for a player, the game does
  not draw its own rev counter in that player's view.
- `per_player = true` makes the game ask for the piece once for each player of a split screen, so each has
  the dial of their own car.

The manifest has three such tables: `rev_counter`, `gear` and `minimap`. Before them it declares one setting,
a switch the player finds on the mod's page of the Mods list:

```toml
[[settings]]
id = "show_computer_cars"
label = "Show the computer's cars on the map"
kind = "switch"
default = true
```

The map piece reads it by its `id` (below, in `src/minimap.rs`). No `[[files_if]]` and no rally uses it, so it
changes only what is drawn: records, replays and network races do not depend on it.

### `src/lib.rs`

**`init`** is called once, when the game starts the program. It answers the program's handlers:

```rust
handlers.hud_frame("rev_counter", &[HudInput::Engine], rev_counter::draw);
handlers.hud_frame("gear", &[HudInput::Engine], gear::draw);
handlers.hud_frame("minimap", &[HudInput::Map], minimap::draw);
```

Each line reads: "to draw the piece with this id, call this function, and tell it these parts of the race".
`HudInput::Engine` fills in `car.engine` for every car: the revs now, the gear, and the figures of the engine
(idle revs, red line, top revs). `HudInput::Map` fills in `frame.map`: the route and every car on the map. A
piece is told nothing it does not list.

`rc2k_program::interface_program!(init)` connects `init` to the game. `FONT_FILE` is the font's path in the
mod, which two of the pieces use.

### `src/gear.rs`: a picture of the game's and a text in the mod's font

**`draw`** is the handler of the piece `gear`. It answers three commands:

1. `DrawCmd::Anchor` at the bottom left corner of the view: the game keeps its gear to that corner. What
   follows is measured from there, so y is negative (above the bottom edge).
2. `DrawCmd::Picture` with `PictureRef::Game(GamePicture::GearFrame)`: the game's own frame, at the game's own
   place and size (`FRAME`: 9 units in, 67 up, 46 by 60; the table of `rc2k_program::hud::GamePiece` has every
   piece's place).
3. `DrawCmd::Text` with `Font::File("programs/digits.ttf")`: the gear's letter (`R`, `N` or the gear's number)
   in the mod's font. The game reads and checks the font file the first time, and draws the text itself.

The letter is centred in the frame's window. `WINDOW` is that window: the game puts its own gear picture 8
units in from the frame's left and top edges, 30 units wide and 44 high.

A text is placed by its **line**: a box as high as the command's `size` and as wide as the letters' advance
widths. A letter does not fill its line, so `draw` asks the game where in the line the letter is:

```rust
let ink = guest::text_box(FONT_FILE, &letter)?.at_size(LINE_HEIGHT);
let ink_middle = Point {
    x: (ink.left + ink.right) / 2.0,
    y: (ink.top + ink.bottom) / 2.0,
};
```

`guest::text_box` answers a `TextBox`: the line's width and the box round what the letters cover (the ink
box), measured from the line's left end and top edge, in line heights. `at_size(LINE_HEIGHT)` makes that units
for a line `LINE_HEIGHT` units high. The text command then puts the line's left end and top edge
(`TextAlign::Left`) where the ink's middle falls on the window's middle:

```rust
at: Point {
    x: WINDOW_MIDDLE.x - ink_middle.x,
    y: WINDOW_MIDDLE.y - ink_middle.y,
},
```

### `src/rev_counter.rs`: a picture the program makes, and a turned picture

The dial's face is a file, `programs/dial.png`, with no scale on it. The scale depends on the car, so the
program paints it and hands the result to the game as a picture of its own making.

**`dial_for(player, scale)`** gives the id of the dial picture for one view:

1. If the view has a dial and its scale is the one asked for, it answers that dial's id.
2. Else it reads the blank dial once (`guest::read_picture("programs/dial.png")` gives a `Pixels`: a width, a
   height, four bytes a pixel) and keeps the pixels.
3. It paints the scale on a copy (`dial::paint_dial`).
4. It hands the pixels to the game: `guest::make_picture(&painted)` for a view's first dial, which answers an
   id, or `guest::replace_picture(id, &painted)` for a view that had one, which keeps the id.

The program's memory stays between the game's calls. `BLANK_DIAL` and `DIALS` are `thread_local` values that
hold the blank dial's pixels and, for each view, the id and the scale of the dial made for it.

**`draw`** is the handler of the piece `rev_counter`. It takes the engine of the car the view follows, makes
its `Scale`, asks `dial_for` for the picture and answers three commands: the anchor (bottom left), the dial
(`PictureRef::Made(id)`, 128 by 128 units where the game's own dial was) and the needle. The needle is
`programs/needle.png` (`PictureRef::File`), with `turn` set to the angle of the revs and `pivot` at the dial's
centre. The file shows the needle lying to the right, which is angle 0, so the turn is the scale's angle
itself.

The scale differs from the kept one when a race starts with another car and when a replay's view goes to
another car: only then is a dial painted. Painting is more work than a HUD call may usually do
(`HUD_FUEL_PER_CALL` instructions). A program has a reserve for such a call once in a while
(`HUD_FUEL_RESERVE`), which the short calls fill up again.

### `src/dial.rs`: painting on pixels

Places on the dial are in pixels of the dial picture, measured from its top left corner. The pixel in column
3 of row 5 covers the places from (3.0, 5.0) to (4.0, 6.0), and its middle is at (3.5, 5.5). Angles are in
radians, 0 to the right and growing clockwise.

- **`Scale`** holds the figures of an engine that show on its dial: the last number, the red line and the top
  revs. **`Scale::of(engine)`** makes it. **`Scale::angle(rpm)`** is where `rpm` lies on the scale, from
  `SCALE_START` (0 revs, down and to the left) over `SCALE_SWEEP` (three quarters of a turn). The painting and
  the needle both use it.
- **`at(angle, radius)`** is the place `radius` pixels from the dial's centre at `angle`.
- **`cover(outside)`** is how much of a pixel a shape covers, 0.0 to 1.0, when the pixel's middle is `outside`
  pixels outside the shape's edge. A pixel well inside is covered whole, one well outside not at all, and a
  pixel the edge runs through in part. Painting such a pixel in part is what makes a slanted edge smooth.
- **`paint_pixel(dial, x, y, color, cover)`** paints `color` over one pixel as much as `cover` says, with
  `Pixels::blend_pixel`, which mixes a colour with what the pixel holds by the colour's alpha.
- **`pixels_between(low, high)`** is the columns (or rows) of the pixels that a stretch of places touches,
  with one more on each side for the smoothed edge.
- **`radial_mark(dial, angle, inner, outer, width, color)`** paints a tick: a rectangle along the radius. It
  looks at each pixel round the rectangle once, works out how far the pixel's middle is past the rectangle's
  ends and past its sides, and paints the pixel by `cover` of the larger.
- **`red_zone(dial, scale)`** paints the red band along the rim, from the car's red line to its top revs, the
  same way: for each pixel round the band, how far it is past the band's inner or outer edge, and how far
  round it is before the band's start or past its end.
- **`number(dial, scale, number)`** paints one number of the scale. `guest::text_pixels(FONT_FILE, "8", 26)`
  asks the game for the text as pixels: white letters whose alpha is how much of each pixel a letter covers.
  The picture is the whole line, with room round the digits, so `guest::text_box(FONT_FILE, "8")?.at_size(26.0)`
  gives the digits' own box in that picture's pixels, and the picture is placed so that the middle of the
  digits is on the number's place. `Pixels::draw` paints it in white, or in red for a number of the red zone.
- **`paint_dial(blank, scale)`** makes the dial: a copy of the blank dial, then the red zone, then for each
  thousand a long tick and its number and a short tick half way to the next.

A mark is painted once for each pixel it touches. Painting the same half-covered pixel twice would mix the
colour in twice and leave a darker or lighter dot there.

### `src/minimap.rs`: lines cut to a circle

`frame.map.route` is the middle of the road as points in **map pixels** (a pixel of the game's big map is
about ten metres of ground), and `frame.map.cars` has each car's place and heading, who drives it
(`car.driver`: a player of this computer, a player of a network race, or the computer) and the colour the
game's own map marks it in (`car.marker_color`; `None` for the computer's cars, which the game's map does not
show). `frame.settings` holds the mod's settings with the player's values.

- **`TurnedMap::round(car)`** keeps what turning the map takes: the car's place, and the sine and cosine of
  its heading, worked out once for a drawing.
- **`on_screen(map, x, y)`** is where a map place is drawn, in units: moved so that the viewed car is in the
  middle of the map, and turned against the car's heading so that what is ahead of the car is up.
- **`reaches_map(at, reach)`** says whether something `reach` units across drawn at `at` shows on the round
  map: whether any of it is within `RADIUS` of the middle.
- **`road(from, to)`** is one line of the route. It reaches half its width past both ends, so that two lines
  that meet at a bend leave no notch on the bend's outer side.
- **`dot(at, color)`** is a small square for another car.
- **`draw`** is the handler of the piece `minimap`. Its list, in order:
  1. the anchor: the bottom right corner of the view;
  2. a dark disc: a `DrawCmd::Arc` from the centre (inner radius 0) all the way round;
  3. `DrawCmd::ClipCircle { centre, radius }`: from here to `DrawCmd::EndClip` the game draws only what is
     inside the circle, and cuts a line or a dot that crosses it;
  4. the route: a `road` from each point to the next, when either end is on the map. The clip cuts off what
     lies outside, so a stretch of road slides in under the ring as the car nears it;
  5. the other cars that are near, as dots. `frame.settings.switch("show_computer_cars")` is the player's
     choice (`None` only if the manifest had no such switch; the map then keeps the default, on). A car whose
     driver is not a person (`!car.driver.is_human()`) is left out while the switch is off. A dot has the car's
     `marker_color`, or the mod's own blue (`COMPUTER_CAR`) for a computer's car;
  6. `DrawCmd::EndClip`;
  7. the game's own ring (`GamePicture::MapFrame`) over the map's edge, drawn whole.

A drawing may cost 512 vertices (`MAX_VERTICES_PER_VIEW`): a line costs 4 and the disc 98. `draw` counts its
lines and, when more points of the route are near than `MOST_ROUTE_LINES`, uses every second (or third, ...)
point. A clip costs no vertices.

### `assets/make_assets.py`: the pictures and the font

The script draws `dial.png` and `needle.png` four times as large and scales them down (`scaled_down`), which
smooths their edges. A clear pixel that touches the shape is given the colour of the shape beside it and stays
clear: the game smooths a picture it draws larger or turned by mixing neighbouring pixels, and would mix the
shape's edge with whatever colour a clear pixel held.

The font's glyphs are lists of straight strokes on a grid 6 wide and 10 high (`GLYPHS`). The grid sits in the
middle of the glyph's width (`LEFT`), so the strokes lie inside the glyph's own box: the game draws nothing of
a letter outside its line.

## Building this sample

`tools/programs/build_mods.sh` builds the program with the other samples and copies it to
`mods/dash_hud/programs/dash_hud.wasm`. One program alone: `tools/programs/build_mods.sh -p dash_hud`.

To change a picture or the font, edit `assets/make_assets.py` and run it from its folder
(`python3 make_assets.py ../../../../mods/dash_hud/programs`; it needs Pillow and fontTools).

The program's own tests run on your machine: `cargo test -p dash_hud --target <your machine's target>` in
`tools/programs` (`rustc -vV` prints the target as `host`).

## Make your own

1. In the game's folder run `rc2k --new-mod my_dash --mod-name "My dash" --program`. It makes the mod
   (`mods/my_dash/`, with a piece of HUD in its `mod.toml`) and a Rust project for its program
   (`mod_sources/my_dash/`), which draws one line of text.
2. Build with the project's script: `./build.sh` (Linux, macOS, Steam Deck) or `build.cmd` (Windows). Do not use
   `cargo build`: cargo only compiles. The script also copies the program into the mod and has the game check it.
3. To replace a piece of the game's HUD, add `replaces = "gear"` (or another piece) to the `[[hud_pieces]]`
   table of the mod's `mod.toml`, and ask for the inputs the piece needs in the project's `init`, as `init`
   does here.
4. Put pictures and fonts in the mod's `programs/` folder: any PNG of 8 bits a channel, not interlaced, at most
   1024 pixels a side; a TrueType font of at most 2 MiB. A picture or a font the game refuses is named in
   `rc2k.log`, in the game's folder, with the reason.

## Wiki

- [Interface programs, HUD pieces](../../../wiki/modding/Program-interface.md): the inputs, the drawing commands, round
  clips, measuring a text, the pictures, the pieces of the game's HUD
- [The manifest](../../../wiki/modding/Mod-manifest.md): `[[hud_pieces]]`
- [Mod programs](../../../wiki/modding/Mod-programs.md), [Testing a mod](../../../wiki/modding/Testing-a-mod.md)
- [`damage_hud`](../damage_hud/README.md): a piece that adds to the HUD instead of replacing
