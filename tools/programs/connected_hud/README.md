# connected_hud: the connected rally's route bar

The interface program of the mod [connected](../../../mods/connected/README.md): the HUD piece `route_bar`, which
replaces the game's progress bar on the courses the mod's builder makes
([connected_builder](../connected_builder/README.md)), and the mod's section of the debug window.

## The files

| File | What it is for |
| --- | --- |
| `mods/connected/mod.toml` | the manifest: names this program (`programs/connected_hud.wasm`, kind `interface`) and the piece `route_bar` |
| `mods/connected/programs/connected_hud.wasm` | this program, built (made by the build, not kept in git) |
| `tools/programs/connected_hud/Cargo.toml` | the crate: its name and its one dependency, the API crate `rc2k_program` |
| `tools/programs/connected_hud/src/lib.rs` | `init`: the piece's handler and the debug section's |
| `tools/programs/connected_hud/src/route.rs` | the route bar and the debug window's section |

## How it works

### `lib.rs`

`init` answers the program's handlers: `route::draw_route_bar` for the piece `route_bar`, told the course's timed
places and each car's way along it (`HudInput::Course`), in the raw form (the game's block in, the drawing's
block out) so that the parts of the bar kept from call to call are put in as they were written; and
`route::debug_section` for the debug window.

### `route.rs`

The route bar replaces the game's progress bar. It uses only what any course gives a HUD call
(`rc2k_program::course`): the course's timed places (start, split and finish lines, with how far along each
lies) and each car's way along it.

The main bar is a window of 21.6 km of the course (`WINDOW_METRES`) with the car a third of the way in
(`CAR_SHARE`), drawn as the game draws its stage bar: a frame, parts with their borders, colours by how the car
did at the place that ends each, a line between parts. A stage's start is marked by two white lines and its
finish by a chequer; a road (a finish line to the next start line) is striped. A thin bar under it shows the
whole course.

The other players' cars are marked as the game's progress bar marks them: a triangle over the band in the colour
the game gives each (`marker_color` of `CarState`, which every HUD call is told), the viewed car's own over them. A
computer's car has no such colour and is not marked. A car outside the window has no triangle; the thin bar has a
mark for every one.

A call may cost `MAX_RECTS` rectangles of the view's 512 vertices, and `MARK_RECTS` of them are kept for the viewed
car's mark on the thin bar, which is always drawn. Each other car takes a rectangle and a triangle (`Shares` works
out what is left for the rest). What does not fit is simplified before it is left out: the road stripes go first, then the thin bar's edges between parts, then the thin bar's narrowest parts are
merged into their neighbours (the bar has `THIN_BUDGET` rectangles however many parts the course has), and last
the band's rightmost stretches are cut.

The bar is drawn again whenever a car's way along the course changes, so its calls must stay well within a HUD
call's instructions on the longest course (see "How instructions are counted" in the wiki's Program interface
page): what follows from the places alone is worked out once and kept until the course changes, the frame and
the thin bar are written once and put into each drawing as written, a call looks only at the places in the
window, and the rectangles are written straight into the drawing's block. The test `connected_route_bar`
(`tools/programs/connected_goldens/`) measures the calls on the longest courses and fails one past half a HUD
call's instructions.

- `Span` is where the bar's parts lie across the strip. `Span::of` takes the game's bar of the view, `right` its
  right end and `pixel` a place across it (`round` rounds as `f64::round` does, in fewer instructions).
- `alpha` and `alpha_of` give a colour an alpha.
- `Route` is the course's timed places, the course's parts (`Part`, a stage or a road), the parts the thin bar
  draws (`drawn`: the parts, or those merged by `merged`, and whether they have edges) and how many rectangles
  the thin bar has. `Route::of` makes it from the course and answers none for a course with fewer than two places
  or places out of order; `fit` places the parts across a bar's width and `shape_thin` chooses what the thin bar
  draws there, within its budget (`THIN_BUDGET`, less when many cars are marked). `length` is the course's length,
  `road_after(i)` says whether the stretch after place `i` is a road, and `window(at)` is the window with the car
  a third in, held inside the course.
- `Kept` (in the thread-local `KEPT`) is what a call keeps for the next: the route, the frame (a `Piece`) and the
  thin bar (a `ThinBar`). A `Piece` is rectangles written once, of which a drawing takes as many as it has room
  for. A `ThinBar` writes its parts only as far as the drawings have needed them, and writes a part's fill again
  in its place when the car passes the part's end.
- `Canvas` writes rectangles into a block (or only counts them), with the rectangles the drawing has cost and
  the most it may have (`limit`: `Shares::body` until the marks, then `Shares::most`): `Canvas::rect` adds one, `put`
  puts a piece in, and `room` and `full` say whether more fit.
- `kind(figures, i)` gives the colour of the stretch that ends at place `i + 1`, from the figures the car made
  there (the game's split colours).
- `frame` draws the strip's frame, with its end pieces and the black line under it reaching the screen's edges;
  `screen_edges` gives those edges.
- `line_mark` draws a start line's two white lines or a finish line's chequer.
- `main_band` draws the main bar's quads for the window (`stretch` one stretch between places) and answers the
  car's place across the bar.
- `thin_tab`, `thin_part` and `thin_fill` draw the thin bar under the strip: its tab and borders, and a part for
  each stage and each road, driven ones coloured; `thin_marks` the window's two ends and the viewed car's
  mark; `other_thin_mark` another car's.
- `car_of` is the viewed car's course, or the first car's; `others` the other marked cars (`Other`), with the
  colours `color_of` finds; `marker` a car's triangle.
- `draw_route_bar` is the handler of the HUD piece. It answers a `DrawCmd::Meta` that keeps the drawing until the
  course input changes, anchors at the top centre, puts in the frame, draws the band (without the stripes when,
  counted first, they do not fit), puts in the thin bar, draws its marks and a triangle over the band at each
  marked car's place. A course with no usable places answers only the first command.
- `debug_section` is the handler of the debug window's section "Stages and joins": a button and a mark for the
  start of each stage and for the middle of each join (a finish line and the start line after it); the button
  puts the car there.

## Building this sample

`tools/programs/build_mods.sh` builds both programs of the mod with the other samples and copies them to
`mods/connected/programs/`. The tests of `route` run on your machine: `cargo test -p connected_hud --target
<your machine's target>` in `tools/programs` (`rustc -vV` prints the target as `host`).
