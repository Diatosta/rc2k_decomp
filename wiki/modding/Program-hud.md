# Interface programs: drawing and HUD pieces

*Category: [Modding](Modding)*

What an [interface program](Program-interface) draws over a race: the draw commands, HUD pieces of its own and in place of the game's, and the pictures it may use.

## Drawing

`hud.frame` answers with a draw list: commands in HUD units, one record each, drawn in order (a later command is
drawn over an earlier one). The whole list is checked before anything is drawn.

| Command | Does |
| --- | --- |
| `Anchor` | The origin of what follows: `HAnchor` left, centre, right; `VAnchor` top, middle, bottom of the view. |
| `Blend` | `Alpha` or `Add` (added to what is behind) for what follows. |
| `Rect` | A filled rectangle: corner, size, colour `[r, g, b, a]`. |
| `Line` | A line with a width. |
| `Poly` | A filled convex polygon, 3 to 16 points. A polygon that is not convex is refused. |
| `Arc` | A ring segment: centre, two radii, two angles (radians, 0 along +x, growing downwards). |
| `Text` | A line of text: font (`Font::Game(n)` or `Font::File(path)`), text, point, height, alignment, colour. |
| `Picture` | A picture, or a part of one, stretched over a rectangle and turned ([Pictures](#pictures)). |
| `Clip`, `EndClip` | Cut what is between them to a rectangle. Clips nest 4 deep. |
| `ClipCircle`, `EndClip` | Cut what is between them to a circle: a centre and a radius in units. A shape, a line, a picture or a text in a font file of the mod that crosses the circle is cut at it ([Round clips](#round-clips)). Counts towards the same depth of 4. |
| `Meta` | How long the list is good for and the rate; at most one. |

Limits of a list:

- Coordinates and sizes are finite numbers within 65536 either way (the widest screen the game runs on, 16384 x 240 pixels, is 40960 units wide).
- At most 256 commands and 512 vertices a view (a rectangle, a line or a picture costs 4, a text 4 a letter, a polygon
  its points, a ring segment two for each of its steps plus two; a full turn is 48 steps).
- The output is at most 16 KB.
- A list ends with every clip closed.

### Texts and shapes

- `Text` has a height of 6 to 200 units and at most 64 characters, in one of two kinds of font.
  - **`Font::Game(n)`**: one of the game's own fonts. `n` is 0, the race's notice letters in their own colours, or 1,
    the same letters in a brighter palette; another number refuses the drawing. The fonts have capitals, digits and
    punctuation: a letter is drawn as a capital, an accented one as its capital too (`é` as `É`; `ß` and `ÿ` as
    themselves). The characters that can be drawn are those of ASCII (printable, and the space) and of Latin-1 (`¡`
    to `ÿ`, with the no-break space drawn as a space), which covers Portuguese, Spanish, French, German, Italian and
    the other western European languages; in a Polish game the Polish letters (`ą ć ę ł ń ś ź ż`) can be drawn too, and
    a player's name may have them; text in UTF-8 as usual, each accented letter as one character (`é`, not `e`
    and a combining accent). A text with any other character (a letter outside Latin-1 such as `ž` or `ő`, a Cyrillic
    or Greek letter, the euro sign, a combining mark, a control character) is refused with the character's code,
    never drawn with a stand-in glyph; the same holds for a `TextWidth` text. The letters take the colour and its
    alpha; the outline stays dark. These texts are cut to the view's part and its clips and are drawn after the rest
    of the piece, over its shapes and pictures and over the shapes of every piece, under the game's own notices.
  - **`Font::File(path)`**: a TrueType or OpenType font of the mod (`.ttf`, `.otf`) in the mod's `programs/` folder,
    for example `programs/digits.ttf`. The game reads and checks the file the first time a drawing names it, and
    draws the text with it in the order of the list, like a shape, in the colour given. Any character the font has is
    drawn; one it has none for shows the font's own "missing" box. A font file is at most 2 MB, and a mod's drawings
    and text pictures name at most 4 font files while the program runs. A file that is not there or is not a font the
    game can read refuses the drawing, and the reason is in `rc2k.log`.
- Shapes are drawn as flat colour with alpha, in order, cut to the player's part of the view.
- A text that starts with `text:` is a key of the mod's `lang/` files and is shown in the player's language
  ([Texts of a program](Program-pages#texts-of-a-program)).

### Measuring a text

A `Text` command puts a **line**: a box as high as the command's `size` and as wide as the letters' advance widths
together. `align` places that box: `at` is its left end, its middle or its right end, and always its top edge. The
letters cover less than the line (a font leaves room above and below its digits, and beside them), so a letter
centred by its line may not look centred.

`guest::text_box(font_file, text)` measures a line in a font file of the mod and answers a `TextBox`:

| Field | Is |
| --- | --- |
| `width` | The line's width: what `TextAlign::Centre` and `TextAlign::Right` align by, and the width of a `text_pixels` picture. |
| `left`, `top`, `right`, `bottom` | The **ink box**: the smallest box round what the letters cover, measured from the line's left end and top edge (x to the right, y downwards). `left` is negative when the first letter reaches left of the line's start. |

The numbers are in line heights (1.0 is the height of the line), so one measure holds for every size.
`TextBox::at_size(size)` multiplies them: by a `Text` command's `size` for units, by a `text_pixels` `height` for pixels
of that picture. A text of spaces has an empty ink box at the line's start. The text is 1 to 64 characters with no
control character, and the font file is checked as a `Text` command's is.

A letter centred in a window by its ink:

```rust
use rc2k_program::draw::{DrawCmd, Font, Point, RectF, TextAlign};
use rc2k_program::guest;

// The window to centre in, in units, and the height of the line.
let window = RectF { x: 17.0, y: 541.0, w: 30.0, h: 44.0 };
let size = 36.0;
// The letter's box at that size, in units from the line's left end and top edge.
let ink = guest::text_box("programs/digits.ttf", "3")?.at_size(size);
let text = DrawCmd::Text {
    font: Font::File("programs/digits.ttf".into()),
    text: "3".into(),
    // The line's left end and top edge, placed so that the ink's middle is the window's middle.
    at: Point {
        x: window.x + window.w / 2.0 - (ink.left + ink.right) / 2.0,
        y: window.y + window.h / 2.0 - (ink.top + ink.bottom) / 2.0,
    },
    size,
    align: TextAlign::Left,
    color: [255, 70, 50, 255],
};
```

What a letter draws outside its line's box (left of the line's start, right of its end, above or below it) is not
drawn, in a `Text` command and in a `text_pixels` picture alike: a font whose letters overhang needs a space before or
after the text. The texts of the game's own fonts are measured by `guest::text_widths(font, &texts)` (the width only).

### Round clips

`ClipCircle { centre, radius }` cuts everything up to its `EndClip` to a circle, for a round map or a round gauge whose
contents move under its rim:

```rust
use rc2k_program::draw::{Anchor, DrawCmd, HAnchor, Point, VAnchor};

// The middle of a round map, in units from the bottom right corner of the view.
let centre = Point { x: -95.0, y: -96.0 };
let drawing = vec![
    DrawCmd::Anchor(Anchor { h: HAnchor::Right, v: VAnchor::Bottom }),
    // From here on, only what is within 61 units of the centre is drawn.
    DrawCmd::ClipCircle { centre, radius: 61.0 },
    // A road that runs off the map: it is cut where it meets the circle.
    DrawCmd::Line {
        from: centre,
        to: Point { x: -95.0, y: -300.0 },
        width: 3.0,
        color: [235, 235, 235, 255],
    },
    DrawCmd::EndClip,
    // After the clip: a ring over the map's edge, drawn whole.
];
```

- It nests with `Clip` and with itself, 4 deep together; what is inside two clips shows only where both allow.
- A radius of 0 hides everything inside the clip. The player's scale and shift for the piece move the circle with the
  rest of the drawing.
- The cut edge is as sharp as a shape's own edge: draw a ring over it (an `Arc`, or a picture) for a clean rim.
- A text in one of the game's own fonts (`Font::Game`) inside a round clip refuses the drawing: those texts are drawn
  last, by the game's own text code, which cuts to rectangles only. Put such a text after the `EndClip`, or write it
  in a font file of the mod, which is cut like a picture.
- It costs no vertices.

## HUD pieces

![Three HUD pieces of a sample mod in a race: a rev counter with a needle, the gear in a frame beside it, and a round map with the road and the car's arrow](images/hud-pieces-sample.png)

A mod lists its pieces in `mod.toml` and gives one `hud_frame` function for each, naming the parts of the race the
function draws from. A piece without a handler, or a handler for a piece the manifest does not list, stops the program
at its start.

| Key of `[[hud_pieces]]` | Meaning |
| --- | --- |
| `id` | The piece's id: 1 to 32 lower-case letters, digits and `_ . : / -`. The same rule holds for the id the program gives `hud_frame`. |
| `name` | The name on the HUD page. |
| `per_player` | `true`: called for each view the piece is on for; `false` (the default): once, over the whole screen. |
| `default_on` | Whether the piece is on until the player says otherwise (default `true`). |
| `replaces` | The piece of the game's HUD this one is drawn instead of: one of the fifteen below. |
| `races` | `"all"` (the default): every race and replay. `"own"`: only races on a course the mod's own program built, or a program of a mod that depends on it. |
| `options` | The rows on the HUD page, from `players`, `scale`, `x`, `y`. All four when left out. |

A piece with `replaces` has the `players` row alone when `options` is left out. A mod has at most 12 pieces, and their
rows together at most 12 (the HUD page has 12 rows: a piece with all four takes four, a piece that replaces one of the
game's takes one), and no two pieces of one mod replace the same piece of the game. The manifest's keys are
on [mod.toml](Mod-manifest#hud_pieces).

The program gives the piece's function and the inputs it draws from in one call:

```rust
handlers.hud_frame("speed", &[HudInput::Speed], draw_speed);
```

Read it as: "to draw the piece `speed`, call `draw_speed`, and tell it the speed of each car". `&[]` is a piece that
draws from the view alone. A manifest has no key for the inputs.

### What a frame is told

Each frame of a race or a replay, after the game's own HUD and before the cars' notice strips, the game calls each
piece, on the game's thread. The function is given a `HudFrameIn`, which holds:

| Part | Holds |
| --- | --- |
| `view` (`HudView`) | Player (0 to 3), view size in units, the player's part, safe inset, aspect, frame number. |
| | Milliseconds since the piece was last called, race or replay (`ViewMode`: race or replay), camera, weather (0 clear, 1 rain, 2 snow). |
| | `metric`: whether the speed is in kilometres an hour (`true`) or miles an hour, the player's own choice. |
| `viewed` | The slot of the car the view follows. |
| `screen` (`HudScreen`) | Where the whole screen lies, in the view's units: `left`, `top`, `width`, `height`. |
| `bar` (`HudBar`) | Where the game's progress bar's parts lie: `left` and `right`, from the view's left edge. |
| `cars` (`CarState`) | One record for each car of the race (up to 8), with the parts asked for. |
| | Always: `slot`, `driver` and `marker_color` (below). |
| `course` | With the `Course` input: the timed places and each car's way along them. |
| `map` | With the `Map` input: the route and the cars on the map. `None` when the stage has no map. |
| `settings` | Always: the mod's own settings with the player's values, read by id (`frame.settings.switch("id")`; [reading a setting](Mod-settings#reading-a-setting-from-a-program)). Reading one never counts as changing play. |

Each car, in `cars` and on the map, says who drives it and how the game's own HUD marks it:

| Field | Holds |
| --- | --- |
| `driver` (`Driver`) | `Player(n)`: a player at this computer, `n` from 0 (in a split screen the player whose view follows the car; in a replay the player who drove it). `Network`: a player at another computer of a network race. `Computer`: an opponent or another car the game drives. `driver.is_human()` is `true` for the first two. |
| `marker_color` | The colour, red, green, blue and alpha, the game's own map and progress bar mark the car in. A split screen's players: white, red, orange, yellow, by the player's number. A network race: white for this computer's player, the others by their car's number from red, orange, yellow, green, blue, cyan, violet. A race driven alone: white. `None` for the computer's cars, which the game's HUD does not mark. |

`screen.left` and `screen.top` are zero or less, measured from the view's left and top edge (whatever the `Anchor`: with
a centre anchor, take half the view's width off); `width` and `height` reach at least over the view.

The game copies the race into the program's memory for every call, so a piece asks for the parts it draws from and gets
those alone. The view, `viewed`, `screen`, `bar`, `settings` and each car's `slot`, `driver` and `marker_color` are
always given. A field whose input was not
asked for is 0, empty or `None`. Ask for what the piece draws and no more.

| Input | Fills in | Changes |
| --- | --- | --- |
| `Speed` | `CarState`: `speed`, `rpm`, `gear`, `steering`, `throttle`, `brake` ([fields](#the-fields-of-the-larger-inputs)) | every frame while the car moves |
| `Engine` | `CarState::engine`: `rpm`, `gear`, `idle_rpm`, `red_line_rpm`, `max_rpm`, `gears`, `car` ([fields](#the-fields-of-the-larger-inputs)) | the revs every frame; the rest when the view shows another car |
| `Times` | `stage_ms`, `penalty_ms`, `splits`, `ahead`, `behind` ([fields](#the-fields-of-the-larger-inputs)) | the clock every frame of the stage; the rest at a timed place |
| `Position` | `position` (1 for the first, 0 when the race has no places), `lap` (always 0, a stage has no laps), `checkpoint` (from 0 at the start line) | when the car passes a checkpoint or a rival |
| `Damage` | `damage`: the 51 gauges as whole numbers, 0 (whole) towards 100 (gone); `rc2k_program::hud::gauge` names the places | when a part wears or is hit |
| `Course` | `course` (`CourseIn`: the places and each car's `along` and `figures`), and each car's `checkpoint` | when a car passes a checkpoint |
| `Map` | `map` (`RaceMap`): `pixels_per_metre`, `width`, `height`, `window`, `route`, `cars` ([fields](#the-fields-of-the-larger-inputs)) | the cars every frame; the route never during a race |
| `PaceNotes` | `notes`: the signs of the notes the co-driver has called, the nearest first, at most 4, each 0 to 15 (the number of the game's picture `PaceNote`) | when the co-driver calls a note or one is passed |
| `StartLights` | `start_lights`: the lights lit in the countdown, 0 to 5; `None` before the countdown, after the start and after a false start | during the countdown |
| `Messages` | `message`: the message the game shows the car's driver now, in the game's language, at most 128 characters; `None` when there is none (in a replay also while the viewer's HUD of the player's view has its message display off). Not the pause notice and the question to retire, which have inputs of their own | when the game shows or takes away a message |
| `Pause` | `pause`: the words of the notice a paused race shows, in the game's language; `None` when the race is not paused | when the race is paused or goes on |
| `QuitQuestion` | `quit_question`: the words of the question whether to retire ("Retire? (y/n)"), in the game's language; `None` when it is not asked | when the question is asked or answered |
| `TyreChange` | `tyre_change` (`TyreChange`): `wheel`, `progress`, `stage`, `time_ms`; `None` when the car is under no change ([fields](#the-fields-of-the-larger-inputs)) | every frame of a change |

#### The fields of the larger inputs

| Input | Field | What it holds |
| --- | --- | --- |
| `Speed` | `speed` | The figure the game's own HUD shows: whole miles or kilometres an hour, by `view.metric`. |
| | `rpm` | Revolutions a minute. |
| | `gear` | -1 reverse, 0 neutral, 1 to 7. |
| | `steering` | -1 left to 1 right. |
| | `throttle`, `brake` | 0 to 1. |
| `Engine` | `rpm` | Revolutions a minute, never below `idle_rpm`. |
| | `gear`, `idle_rpm` | The gear; the revs at idle. |
| | `red_line_rpm` | Where the game's gearbox changes up. |
| | `max_rpm` | 1000 and up. |
| | `gears` | 3 to 7. |
| | `car` | The car's number, 0 to 255, counting the cars the mods add. |
| `Times` | `stage_ms` | Milliseconds, 0 before the start. |
| | `penalty_ms` | Always 0: the game adds penalties to the stage time. |
| | `splits` | The stage time at each timed place passed, milliseconds, at most 64. |
| | `ahead`, `behind` | The rival at the last timed place: `number`, its place in the field, and `gap_ms`, the time between it and the car in milliseconds, positive when the rival was there first. `None` when there is none. |
| `Map` | `pixels_per_metre` | 0.096 on the game's maps. |
| | `width`, `height` | Map pixels, 2048 on the game's. |
| | `window` | The part of the map the game's picture `Map` holds now: 128 by 128 map pixels round the viewed car, north up. |
| | `route` | The middle of the road in map pixels, at most 512 points, thinned evenly when longer. |
| | `cars` | Each with `slot`, `x` and `y` in map pixels from the map's top left corner, `heading` in radians (0 up the map, growing clockwise), and `driver` and `marker_color` as above. |
| `TyreChange` | `wheel` | The first wheel the change is for: 0 front left, 1 front right, 2 rear left, 3 rear right. `None` once the wheels are on and the time is shown. |
| | `progress` | 0 to 1: how far the wheel has turned, 0 with its mark straight up. |
| | `stage` | `Waiting`, `Turning`, `Done`. |
| | `time_ms` | The time of the change once it is `Done`; 0 before. |

A `CoursePlace` role is start (1), split (2) or finish (3). A car's `figures` are the figure it made at each place it
crossed after the first (the place in the field, as the game's split colours are made). None of it depends on a mod: a
course a program built, a stage of the game and a course of sections give the same. A list that is `UntilChange` of
`Course` is called again when a car passes a checkpoint.

An engine's `car`, `idle_rpm`, `red_line_rpm`, `max_rpm` and `gears` stay the same while the view shows that car. A piece
that prepares something for the car (a dial with its scale) does it again when `car` or `max_rpm` changes: when a race
starts, and when a replay's view goes to another car.

### Where things are

The program never learns the real resolution. Each view (the whole screen, or a player's part of a split screen) is
600 units high; its width follows the part's shape inside the HUD box the player chose (800 at 4:3, about 1067 at
16:9) and inside the area a phone's notch leaves free. `Anchor` says whether coordinates are measured from the left,
centre or right and the top, middle or bottom of the view, so a piece keeps to its corner at any width. Nothing is
drawn outside the player's part. The view may be narrower than the screen (a centred 4:3 box on a 32:9 window):
`screen` says where the screen lies. A record whose numbers are not finite, or that leave part of the view outside the
screen, is refused.

### How often

A list says how long it is good for with `Meta`:

| `Valid` | The game calls again |
| --- | --- |
| `Static` | never, until the view's size, the player's choices or the mods change: the list is kept from one race to the next too, so a piece that draws anything of the race is not `Static` |
| `UntilChange(HudInputs::of(&[..]))` | when one of the inputs named changes, for any car (the table above says when each does) |
| `Frames(n)` | after `n` frames (1 to 3600) |
| `Every` | every frame |

`UntilChange` names inputs the piece asked for in `hud_frame` and no others: an input it was not told of never changes
for it. A drawing that waits for one it did not ask for, or for none (`HudInputs::NONE`), is refused ("which its piece
did not ask for"), and the frame is skipped ([What stops a program](Program-limits#what-stops-a-program)).

- `rate_divisor` (1 to 8) asks to be called every that many frames.
- **The soft cap.** The game keeps the average time of a mod's HUD calls over 60 frames, in processor time of the
  game's thread (the time the game waited for the system is not counted). Past 1.5 ms it halves the rate the mod is
  called at (every 2nd, then 4th, then 8th frame) and tells the player each time: "The mod *name*'s HUD takes long:
  it is drawn every *n* frames now."
- The rate holds for the rest of the race. The next race starts at the full rate again and is judged anew.
- A call that ran on into its piece's reserve, and a call that was stopped (the program is made again), are left
  out of the average.

### The soft cap and the player's choices

The player's choices are on the mod's page in the Mods list (Enter on a mod with pieces, then the row "HUD pieces"): who sees
the piece (off, all players, or one player), its size (50 to 200 percent) and how far it is moved across and down (up
to 400 units either way). They are kept in the mod's own `var/mods/<mod id>/hud.toml`, a table for each piece the
player changed; nothing of them is in a replay. This is `var/mods/night/hud.toml` with the piece `damage` drawn for the
second player only, larger and moved:

<!-- example: hud_choices -->
```toml
format = 1

[piece.damage]
players = "2"     # "off", "all", or "1" to "4": the one player it is drawn for
scale = 150       # percent, 50 to 200
x = -20           # across and down, in HUD units, up to 400 either way
y = 30
```

A file that is not choices (a value outside its range, a key the game does not know, another `format`) is kept beside
it as `hud.toml.bad` and every piece of that mod has its defaults; a mod whose pieces all have their defaults has no
file.

### Replays

The HUD is presentation only: it is not in a replay. A replay is watched with the HUD of the mods the list has on,
whether or not it was made with them. A video made of a replay (`--render-replay`, the viewer's "render to video")
shows the same pieces as the viewer; `--no-mod-hud` leaves them out of that video (in the game itself a
piece is switched off on the mod's HUD page).

### Replacing a piece of the game's HUD

`replaces = "<id>"` makes the piece be drawn instead of one of the game's own. The game has fifteen that a mod may
replace.

| `replaces` | Place (x, y) | Size | Kept to | Shows | Input that carries it |
| --- | --- | --- | --- | --- | --- |
| `progress_bar` | 0, 0 | the view's width by 32 | top, full width | the stage as a bar, the cars' markers | `Course`; `bar` |
| `splits` | 20, 1 and 700, 1 | 96 by 30 each | top left, top right | the rival behind (left cap) and ahead (right cap), with the gap | `Times` |
| `driver_panel` | 14, 51 | 150 by 42 | top left | the car's picture and its place | `Position`, `Engine` (`car`) |
| `stage_clock` | 15, 88 | 170 by 34 | top left | the stopwatch and the stage time | `Times` |
| `pace_notes` | 272, 54 | 256 by 58 | top centre | up to four signs of the co-driver's notes | `PaceNotes` |
| `start_lights` | 336, 200 | 128 by 64 | centre | the lights of the countdown | `StartLights` |
| `messages` | 220, 132 | 360 by 25 | centre | the message for the driver | `Messages` |
| `rev_counter` | 33, 440 | 128 by 128 | bottom left | the dial and its needle | `Engine` |
| `gear` | 9, 533 | 46 by 60 | bottom left | the gear in its frame | `Engine` |
| `speed` | 67, 575 | 60 by 15 | bottom left | the speed in figures | `Speed` |
| `minimap` | 642, 440 | 126 by 128 | bottom right | the map round the car, turning with it, and the other players' cars | `Map` |
| `pause` | 220, 132 | 360 by 25 | centre | the notice of a paused race, while it lasts | `Pause` |
| `quit_question` | 220, 132 | 360 by 25 | centre | the question whether to retire, while it is asked | `QuitQuestion` |
| `tyre_change` | 0, 0 | the whole view | the whole view | the screen of a roadside tyre change: the wheel turning, what is written round it, the time | `TyreChange` |
| `overview_map` | the free quarter | the quarter | the quarter no player has | the whole course's map, with a marker for each player | `Map` |

The places are those of the game's piece with one player on the screen, in the units a drawing is made in (a view 600
units high and 800 wide at 4:3), measured from the view's top left corner. The game keeps the pieces of the left to the
view's left edge, those of the right to its right edge and the bar to its top, so in a wider view (`view.width` is more
than 800) add `view.width - 800` to the `x` of the pieces kept to the right, and half of it to those kept to the centre;
an `Anchor` at that edge does it without arithmetic. With the progress bar switched off ("flat"), the pieces at the top
sit 32 units higher. `splits` is two pieces in one: the clock on each end cap of the bar. The game has no damage diagram
of its own: damage is shown as messages. The rear mirror is a view of the scene, not a piece of the HUD, and cannot be
replaced.

With two players the game draws each piece once for each player, smaller and in that player's half; with three or four,
in that player's part. A piece of the mod that replaces one should be `per_player = true`, so that it is drawn for each
player in the player's own view, whose units are again 600 high.

The rules:

- **Where it is drawn.** Where the piece is on for the player, its program has not stopped and the mods' HUD is shown,
  the game does not draw its own piece (the bar: the strip, its parts and the markers on it) and the mod's piece is
  drawn in its place. With `races = "all"` that is every race and replay; with `races = "own"` only a race on a course
  a program builds, of the mod itself or of a mod that `depends` on it, never on the game's own stages.
- **The player's own switch.** The game's HUD options (the player's choice of the progress bar, the rev counter, the car
  info, the driver info, the map, the messages, the pace notes) go on working: a piece the player has switched off there
  is not drawn, and neither is the piece that stands in for it. One switch covers more than one piece: the progress bar's
  covers `progress_bar` and `splits`, the car info's `gear` and `speed`, the driver info's `stage_clock` and
  `driver_panel`. The start lights have no switch.
- **Two mods.** Only one mod can replace a piece of the game's in every race: of two mods in force that replace the same
  piece with `races = "all"`, the later is refused on the Mods page ([Why a mod is refused](Mod-refusals)). A piece with
  `races = "own"` takes the place on its own course: there it is drawn, and another mod's piece for the same game piece
  is not.
- **The bar.** A piece that replaces `progress_bar` should read `bar` to draw between the same two places as the game's
  bar; the game's bar keeps its end caps at their size and stretches its middle.
- An id that is none of the fifteen is refused with the list.
- **Pieces of a moment.** The last four are drawn for a moment only, and the game calls the program for them only while
  it lasts, so a piece need not look for it: `pause` while the race is paused, `quit_question` while the question is
  asked, `tyre_change` while a change is under way, `overview_map` in a race of three players. A piece that replaces one
  of them has no switch of the player's in the game's HUD options.
- **Notices.** The pause notice and the question to retire are two of the game's notices (the strips `messages`
  replaces): each notice is drawn by one piece. A mod that replaces `messages` and not `pause` or `quit_question` leaves
  the game to draw those two, and `message` never holds their words (`pause` and `quit_question` do). The question's
  keys, and the pictures of the controller's buttons the game draws beside it, are the game's: a piece that replaces
  `quit_question` draws the question and the game's own hint and buttons are not drawn (the keys answer as ever).
- **The tyre change.** The game's screen is a whole-screen drawing (the dark backdrop, the title, the turning wheel and
  the prompt); the piece replaces all of it, so it draws a backdrop of its own. The change itself, its timing and its
  result are the game's and a replay shows no different. The change follows a lost wheel once the car has stood still
  for a while, in a race driven alone: the first car's view.
- **The overview map.** In a race of three players the screen's fourth quarter is free, and the game shows the whole
  course there. The piece is drawn once for the race (`per_player = false`; a manifest that says `true` is refused), and
  its view is that quarter: `view.width` and `view.height` are the quarter's, 600 units high as ever, measured from its
  top left corner. It is told `Map`: `map.route` in map pixels from the map's top left corner (the whole course, at most
  512 points) and every car's place, so a piece fits the route's box into the quarter and moves the markers each frame.

#### Example: the pieces of a moment and the overview map

`mod.toml` of a mod that replaces the pause notice, the question to retire, the tyre change and the overview map (the
sample [dash_hud](Sample-mods) has them all, drawn):

<!-- example: manifest -->
```toml
id = "moments"
name = "Moments"
version = "1.0.0"
author = "Your name"
description = "Its own pause notice, question to retire, tyre change and overview map."
game = ">= 0.1"

[[programs]]
file = "programs/moments.wasm"
api = 1
kind = "interface"

[[hud_pieces]]
id = "pause"
name = "Pause notice"
per_player = true
replaces = "pause"

[[hud_pieces]]
id = "quit_question"
name = "Question to retire"
per_player = true
replaces = "quit_question"

[[hud_pieces]]
id = "tyre_change"
name = "Tyre change"
per_player = true
replaces = "tyre_change"

[[hud_pieces]]
id = "overview_map"
name = "Overview map"
per_player = false
replaces = "overview_map"
```

The program asks for the input that carries each, and the handler is called only while its moment lasts:

```rust
handlers.hud_frame("pause", &[HudInput::Pause], draw_pause);
handlers.hud_frame("tyre_change", &[HudInput::TyreChange], draw_tyre_change);
handlers.hud_frame("overview_map", &[HudInput::Map], draw_overview);

fn draw_pause(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    // The game's words in the player's language; `None` for a car that shows no pause.
    let Some(words) = frame.viewed_car().and_then(|car| car.pause.clone()) else {
        return Ok(Vec::new());
    };
    Ok(vec![
        DrawCmd::Anchor(Anchor { h: HAnchor::Centre, v: VAnchor::Top }),
        DrawCmd::Rect {
            rect: RectF { x: -180.0, y: 124.0, w: 360.0, h: 50.0 },
            color: [12, 18, 56, 235],
        },
        DrawCmd::Text {
            font: Font::Game(1),
            text: words,
            at: Point { x: 0.0, y: 136.0 },
            size: 26.0,
            align: TextAlign::Centre,
            color: [255, 255, 255, 255],
        },
    ])
}

fn draw_tyre_change(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let Some(change) = frame.viewed_car().and_then(|car| car.tyre_change) else {
        return Ok(Vec::new());
    };
    // `progress` is 0 with the wheel's mark straight up and 1 after a whole turn clockwise.
    let angle = change.progress * core::f32::consts::TAU - core::f32::consts::FRAC_PI_2;
    let (sin, cos) = angle.sin_cos();
    Ok(vec![
        DrawCmd::Anchor(Anchor { h: HAnchor::Centre, v: VAnchor::Middle }),
        DrawCmd::Line {
            from: Point { x: 0.0, y: 0.0 },
            to: Point { x: 100.0 * cos, y: 100.0 * sin },
            width: 8.0,
            color: [255, 140, 30, 255],
        },
    ])
}

fn draw_overview(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    // `frame.view` is the free quarter: draw the route from its top left corner, fitted to the quarter.
    let Some(map) = &frame.map else {
        return Ok(Vec::new());
    };
    let (width, height) = (frame.view.width, frame.view.height);
    let scale = width.min(height) * 0.9 / map.width.max(map.height);
    let place = |x: f32, y: f32| Point { x: x * scale, y: y * scale };
    let mut drawing = vec![DrawCmd::Anchor(Anchor { h: HAnchor::Left, v: VAnchor::Top })];
    // Every sixth point of the route: at most 86 lines of 4 vertices.
    let points: Vec<Point> = map.route.iter().step_by(6).map(|p| place(p.x, p.y)).collect();
    for pair in points.windows(2) {
        drawing.push(DrawCmd::Line {
            from: pair[0],
            to: pair[1],
            width: 3.0,
            color: [200, 205, 220, 255],
        });
    }
    Ok(drawing)
}
```

Each list must stay in the vertex budget (512 vertices, a line 4), so the overview thins a route of up to 512 points. The
question to retire is drawn in the same way from `car.quit_question`.

A piece that replaces one of the game's pictures a piece uses (the dial, the gear frame, the digits) can draw the game's
own picture ([Pictures](#pictures)), so that only what changes is the mod's.

## Pictures

A piece draws a picture with `DrawCmd::Picture`:

| Field | Meaning |
| --- | --- |
| `picture` | Which picture: a `PictureRef`, below. |
| `rect` | Where it goes before it is turned, in units from the anchor: the picture is stretched to fill the rectangle. |
| `part` | The part of the picture to show, in the picture's own pixels from its top left corner (a `RectF`), or `None` for the whole picture. For a sheet of several small pictures in one file. A part that is not inside the picture refuses the drawing. |
| `turn` | How far it is turned about `pivot`, in radians, clockwise on the screen; 0 for a picture that is not turned. |
| `pivot` | The point it is turned about, in units from the anchor (not from the picture's corner). It may lie outside `rect`. Not used when `turn` is 0. |
| `color` | The colour the picture's pixels are multiplied by: `[255, 255, 255, 255]` draws it as it is, a lower alpha makes it see-through, a colour tints it (a white picture takes the colour whole). |

A picture costs 4 vertices. A needle on a dial is a picture of a needle lying to the right of its pivot, turned about the
dial's centre:

```rust
DrawCmd::Picture {
    picture: PictureRef::File("programs/needle.png".into()),
    // 60 units long and 8 thick, from the centre to the right, as it lies before it is turned.
    rect: RectF { x: 100.0, y: 496.0, w: 60.0, h: 8.0 },
    part: None,
    // Half a turn about the dial's centre: it now points left.
    turn: core::f32::consts::PI,
    pivot: Point { x: 100.0, y: 500.0 },
    color: [255, 255, 255, 255],
}
```

### The three kinds of picture

| `PictureRef` | Is |
| --- | --- |
| `File(path)` | A PNG in the mod's `programs/` folder, by its path in the mod (`programs/dial.png`; lower-case letters, digits and `_ - .`, with `/` between folders). The game reads it the first time a drawing names it and keeps it: a file is read once, not once a frame. A file that is not there or is no picture refuses the drawing, with the reason in `rc2k.log`. |
| `Game(picture)` | One of the game's own HUD pictures, below. |
| `Made(id)` | A picture the program made: pixels it handed the game, for a picture that depends on the race (a dial with the scale of the car in use). A drawing that names an id the program does not hold (never made, or dropped) is refused. |

The game's own pictures (`GamePicture`). The sizes are the pictures' own, in pixels of the game's HUD sheets; a `Picture`
whose `rect` has the same numbers as units draws the picture at the size the game draws it with one player on the screen.

| `GamePicture` | Pixels (w by h) | Is |
| --- | --- | --- |
| `RevDial` | 128 by 128 | the face of the rev counter |
| `RevDialLow` | 128 by 128 | the face the game gives a car whose engine tops at 7000 revs a minute or less |
| `MapFrame` | 126 by 128 | the ring round the map |
| `MapMarker` | 14 by 14 | the round marker of another car on the map (white: tint it with `color`) |
| `Map` | 128 by 128 | the map round the viewed car, north up (`map.window` says which part of the map it is; ask for the `Map` input; only in a piece that is `per_player` or drawn for one player; nothing is drawn when the view has no map) |
| `GearFrame` | 46 by 60 | the frame the gear sits in |
| `Gear(n)` | 30 by 44 | the red digit or letter of a gear: -1 is `R`, 0 is `N`, 1 to 7 the digits |
| `Stopwatch` | 24 by 34 | the stopwatch beside the stage time |
| `Digit(n)` | 19 by 15 | a digit 0 to 9 of the stage time and the speed |
| `DigitColon`, `DigitPoint` | 8 by 15 | the `:` and the `.` of the stage time |
| `PaceNote(n)` | 32 to 56 by 58 | the sign of a pace note, 0 to 15 as `notes` gives it (8 to 15 are the mirror images of 0 to 7: the same bend the other way) |

A number outside the ones given (a gear past 7, a digit past 9, a note past 15) refuses the drawing. The game's needle is
not a picture: the game draws it as a white shape. A piece that wants one draws a `Poly` or a turned picture of its own.

### Pictures a program makes

A made picture is `Pixels`: a width, a height and four bytes for each pixel (red, green, blue, alpha; rows from the top,
colours not multiplied by their alpha), so `rgba` is `width * height * 4` bytes long and the pixel at (x, y) begins at
`(y * width + x) * 4`. A program builds one from nothing (`Pixels::new`, all clear) or starts from a PNG of the mod, paints
on it and hands it over:

| Function | Does |
| --- | --- |
| `guest::read_picture("programs/dial.png")` | The PNG as `Pixels`. The game decodes it, with the checks it makes on every picture it reads; the work costs the handler none of its instructions, but the pixels are copied into the program's memory, so read a picture once and keep it. |
| `Pixels::new(w, h)`, `pixel`, `set_pixel`, `blend_pixel`, `draw` | Paint on the pixels in the program: `blend_pixel` puts a colour over a pixel as paint goes over paper, `draw(&other, x, y, tint)` paints another picture over this one with its top left corner at (x, y), its colour and alpha first multiplied by `tint`. Outside the picture nothing happens. |
| `guest::text_pixels("programs/digits.ttf", "8", 26)` | One line of text in a font file of the mod as `Pixels`: `height` pixels high (4 to 256), as wide as the line, white with the letters' cover as alpha, so `Pixels::draw` paints it in any colour. At most 64 characters, no control character. A text that is only drawn needs no pixels: a `Text` command names the font file itself. |
| `guest::text_box("programs/digits.ttf", "8")` | Where the letters are in that line ([Measuring a text](#measuring-a-text)): `.at_size(26.0)` gives the ink box in the pixels of the 26 pixel picture, to place the picture by what is seen of it. |
| `guest::make_picture(&pixels)` | Hands the game a copy of the pixels and gives the picture's `PictureId`. Draw it with `PictureRef::Made(id)`. |
| `guest::replace_picture(id, &pixels)` | New pixels for the picture; the id stays, so the drawings that name it show the new picture, and the size may change. Handing the same pixels again costs only the copy: the game sees they did not change. |
| `guest::drop_picture(id)` | Lets go of the picture. Its room is free at once, and a drawing that still names it is refused. |

```rust
// The mod's own dial, as pixels, with a red dot in its middle.
let mut dial = guest::read_picture("programs/dial.png")?;
dial.set_pixel(dial.width as i32 / 2, dial.height as i32 / 2, [255, 0, 0, 255]);
// The game keeps a copy and gives the id.
let id = guest::make_picture(&dial)?;
// A drawing names it like any other picture.
let picture = PictureRef::Made(id);
```

A program may make, replace and drop pictures in any handler, a HUD handler during a race too. An id
means nothing after its picture is dropped or when the program is started anew (its `init` runs again: it makes its
pictures again). The bounds below are on what is held at once, so a program may make and drop as many as it likes over
time.

**The time painting takes.** The instructions a program spends painting count as the handler's own. A HUD call has
`HUD_FUEL_PER_CALL` instructions and, on top, what its piece's reserve holds (`HUD_FUEL_RESERVE` when full): a call that
runs longer takes the rest from the reserve, and a call that runs shorter puts back what it left (never above the full
reserve). So a piece may do a larger job once in a while (painting a dial when the car changes) while its calls average
no more than the allowance. A call that needs more than the allowance and the reserve together runs the reserve dry
([HUD pieces at the limit](Program-limits#hud-pieces-at-the-limit)).

**What reaches the screen.** The game brings at most 1 MB of new pixels of a mod's made pictures to the screen's memory
in one frame. A picture past that waits for the next frame (one picture always goes, however large): until then a
replaced picture shows as it was and a new one is not drawn.

**The errors** of the functions are `Error::BadPath` (not a `.png` path of the `programs/` folder, or not a `.ttf` or
`.otf` one for a font), `NotFound` (no such file in the mod), `TooBig`, `BadArgument` (a file the game cannot decode, a
height or a text outside the limits, pixels that are not valid), `QuotaUsed` (too many pictures held or font files
used), `NotKept` (an id the program does not hold) and `NotAllowed` (called by a course builder). The
game's log (`rc2k.log`) says in words why: `the game refused a picture: ...` ([the messages](Mod-refusals#pictures-and-fonts-of-a-hud-program)).

A file of a mod is only data to the game. It is read with the checks of every picture the game reads.

### The limits of pictures

| Limit | Value |
| --- | --- |
| A picture's side, read or made | 1 to 1024 pixels |
| A PNG file | 4 MB (4 194 304 bytes) |
| Different PNG files the drawings of a mod name | 16 |
| Made pictures held at once | 32 |
| Bytes of pixels of the made pictures held at once | 16 MB (16 777 216 bytes) |
| New pixels brought to the screen's memory in a frame | 1 MB (1 048 576 bytes) |
| A font file | 2 MB (2 097 152 bytes) |
| Different font files the drawings and text pictures of a mod name | 4 |
| A `text_pixels` line | 4 to 256 pixels high, 1 to 64 characters |
| The game's fonts, `Font::Game(n)` | 0 and 1 |
| Reserve of instructions of a HUD piece | 8 000 000; 2 000 000 at least after a restart ([at the limit](Program-limits#hud-pieces-at-the-limit)) |
| Route points, pace notes, message characters a HUD call is told of | 512, 4, 128 |

The sample `dash_hud` (the mod in `mods/dash_hud`, and the program's source in `tools/programs/dash_hud` with a README
that walks through it) is the piece to read for all of this: seven pieces (the rev counter, the gear and the map, and the four
pieces of a moment: pause, the question to retire, the tyre change, the overview map), with a PNG, a font of the mod, a dial the program paints for the car in use, a letter centred by its
measure, a map cut to a circle and the game's own pictures.
