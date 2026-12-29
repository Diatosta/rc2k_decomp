# Line files

*Category: [Modding](Modding)*

The stage editor the game used to have ([Making a stage](Making-a-stage)) kept what its Lines tool drew as
**lines**: walls, rows of poles, streams and roads, each a list of points on the ground and the settings the faces
were made from. A line was saved as a `[[line]]` table of an [edit list](Mod-stages#the-edit-list)
(`srclvls/level<NN>/cdat00c.edit.toml` for a game stage). Mods made with that editor hold such tables, and the game
still reads them: **it builds nothing from a line** (what a line made is in plain `[[add_face]]` entries), but it
checks every key, and a list with a wrong line is refused. Nothing writes a line any more; this page is the reference
for reading and checking a file. Where it says "the editor", it means that removed editor, and what it did with a key.

**Where the lines were saved** (paths in the mod's folder):

| Stage | File | Its shape |
| --- | --- | --- |
| A stage of the game | `srclvls/level<NN>/cdat00c.edit.toml` | the stage's edit list |
| A stage of a mod | `stage_lines/<stage>/lines.toml`, beside `lines.base` and `lines.laid` | a first line `# check <number>` (the check number of the stage's course), then an edit list |
| A mode's document (the connected rally's lines) | `programs/lines/<target>.toml` | `format = 1`, `edits = "<the edit list's text as one string>"` and `[[built]]` rows (`line`, `entries`) |

A list is at most 32 MB of text.

**Units and refusals.** Every length is in **whole millimetres** and every angle in degrees unless a key says
otherwise.

- **Refused when the file is read**, with the line's name (`Wall line 1: the height is 70000 mm, it must be 1 to
  60000`): `id`, more than 256 lines, more than 4096 points, a point more than 32 000 000 mm from the origin on either
  axis, `spacing`, a wall's `reach` (with `snap`), `height`, `thickness`, a layer's height, a pole line's `offset`, a
  road's first section's `half_width` and `verge_width`, `land_step`, `land_reach`, `split_every`, a stream's `width`,
  `depth`, `bank` and `sink`, a bridge's `headroom`, a tie's `from` and `to`, a `run` longer than 7, `drawn_edges` over
  40.
- **Refused at Apply**: every other range of this page. The file is read, and the line is refused with the reason when
  it is built.
- **A key that is not listed** is refused (`unknown field`) in a road line's own keys, a stream's, a section and its
  tables, a point's `land`, a ford, a bridge, a pattern and every look. In a wall or pole line's own keys, a point, a
  `tie`, a `board`, `attach`, `attach_end` and `closed` it is passed over without a word: check the spelling there.

## The line

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `id` | 0 to 16 777 216, once per list | needed | The line's number. A list holds at most 256 lines. |
| `kind` | `"wall"`, `"poles"`, `"road"`, `"stream"` | needed | Picks the keys of the kind (below). |
| `points` | 0 to 4096 `[[line.points]]` tables | needed | The line's points, in order. A line needs 2 to be applied. |
| `owned` | runs `[first, count]` | none | The added faces the line made. |
| `hashes` | 8 hexadecimal digits for each owned face | none | The check number of each owned face, in order. |
| `kept` | face numbers | none | Owned faces edited by hand and kept. |
| `replaced` | face numbers of the stage's own file | none | Faces of the stage's file the line cut and deleted. |
| `pieces` | pairs `[face, cut face]` | none | Owned faces that are pieces of ground the line cut, each with the face of `replaced` it is a piece of (below). |
| `made_for` | a number | none | A check number of the points and settings the faces were made from; the line is "built" while it matches. |
| `built_from` | `{ points, road }` | none | A road line: what its stage was last made from. |
| `tie` | a table, below | none | A wall or pole line tied to a road. |

- A line with no `made_for`, or whose `made_for` no longer matches its points and settings, is shown as "(not
  applied)" and makes its faces at the next Apply.
- When `hashes` do not match the faces named, the editor takes those faces for edited by hand and keeps them.
- `pieces`: deleting the line puts each cut face back, but keeps a face away, with all its pieces, when one of them was
  edited by hand. Each piece must be owned and named once, and each cut face must be in `replaced`. A list without
  `pieces` puts every cut face back.

## A point (`[[line.points]]`)

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `x`, `z` | whole millimetres, -32 000 000 to 32 000 000 | needed | The place on the ground. |
| `height` | -32 000 000 to 32 000 000 | none: the ground's | The height the point fixes: a road line's, a wall or pole line's. A stream's point may not fix one. |
| `bump` | true / false | false | The fixed height is a bump that eases back (over the reaches) instead of a slope the road runs on through. |
| `reach_before`, `reach_after` | 1000 to 1 000 000 | 30 000 | A bump's reach before and after it. |
| `smooth` | true / false | false | The line curves through the point (else a corner). |
| `radius` | up to 1 000 000 (a bend of 1000 m) | none | The radius of the bend made through the point; not on an end. |
| `corner` | kerb radius, 0 to 60 000 in the editor (a file is held to 1 000 000) | none | A road's square junction corner (a T); not with `radius`, not on an end. On the **first or last point of a secondary road** it is the radius of the kerbs where that end meets another road (0 is a sharp corner), 3000 unless set. |
| `junction_blend` | 1000 to 60 000 | none (8000) | On the **first or last point of a road line**: the metres (in millimetres) over which the road eases between a junction's straight run and its drawn curve at that end, and, the longer of the two ends, the room it keeps free between two near junctions. Each end has its own. |
| `gap` | true / false | false | The line is cut before this point. Not on a stream. |
| `free` | true / false | false | A wall line with `snap`: this point is not taken to a ground corner but stays where it is, and the stretches to and from it are laid as a wall that does not snap (straight, cutting the faces they cross). |
| `split` | true / false | false | The main road: a timed place here, besides the ones `split_every` makes. Not on an end; at least 100 000 from the start line, the finish line and any other placed split. A stage has 16 timed places at most (start, splits, finish). |
| `route_end` | `"start"` or `"finish"` | none | The main road with `ends = "at_points"`: the start line (or the finish line) is at this point, in place of a run-up's length after the first point (a run-out's before the last). One of each on a road, not on a split point. |
| `attach` | `{ road, point, from }` | none | A road's first or last point only: attached to the road line `road` (its `id`), anchored to that road's point number `point` (counted from 0 in its line) and `from` millimetres along the road from that point (negative: back from it; 0 is exactly on the point). The point is put on that road's middle at its height there each time the lines change, so it follows the anchor point when that is moved; the `x`, `z` and `height` are what it was last put at. Both ends of a line may be attached, to one road or to two. |
| `attach_end` | `{ line, end, gap }` | none | A wall line's first or last point only, not on a line with a `tie`: attached to an end of the wall line `line` (its `id`). `end` is `"start"` or `"end"`: that line's first or last point. With `gap` (counted from 0 along that line's points with `gap = true`) it is the end at that cut instead: `"end"` is where the line stops before it, `"start"` where it goes on after it. The point is put where that end stands each time the lines change, so the `x`, `z` and `height` are what it was last put at. Not in a ring. |
| `closed` | `{ from_edge, cones }` | none | A secondary road's first or last point that is attached to another road: the road is closed to cars there, with a Road Closed barrier about `from_edge` millimetres (0 to 100 000; 9000 when left out) beyond the edge of the road it meets (on the road's nearest cut across it), and a row of cones in front when `cones` is true (false when left out). Not on the main road. |
| `section` | a table, below | none | A road: the section that starts here. |
| `ford` | a table, below | none | A road: a ford centred on the point. |
| `land` | a table, below | none | A road: how the land beside the road looks from this point on. |

## A look

A **look** is `{ kind, texture, switches, second_kind, second_texture }`, all five numbers needed: `kind` is the face's
type byte (its low three bits say how the picture lies), `texture` a number of the stage's texture table (0: none yet),
`switches` the face's switches word, and `second_*` the picture over it. See [Mod stages](Mod-stages#the-edit-list)
for the bits. Every key below named *look* is such a table:

<!-- example: part -->
```toml
road = { kind = 4, texture = 30, switches = 0, second_kind = 0, second_texture = 0 }
```

## Keys of each kind

### Wall (`kind = "wall"`)

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `texture` | a texture number | needed | The first layer's picture. |
| `height` | 1 to 60 000 | needed | The first layer's height. |
| `spacing` | 500 to 200 000 | needed | The length of a piece between posts. |
| `solid` | true / false | needed | The car meets a wall there (the ground faces it crosses are cut). |
| `snap` | true / false | false | The points are taken to the ground's corners and the line follows the ground's edges. |
| `reach` | 100 to 20 000 (checked with `snap`) | 3000 | How far a point is taken to a corner. |
| `thickness` | 0 to 20 000 | 0 | 0: upright two-sided faces; above 0 a block along the line. |
| `top_texture` | a texture number | 0 | The block's top; 0: the sides' picture. |
| `one_sided` | true / false | false | A thin wall drawn from one side only, as the game's own walls are. A block has no such choice. |
| `turned` | true / false | false | The side a one-sided wall is seen from: the right of the way the line runs, or with `turned` the left. |
| `board` | `{ front, back, order, height, length, at }` | none | A block only: the wall is a bar with one board on it, as the game's Road Closed barriers (below). |
| `stands` | `"Centred"`, `"Left"`, `"Right"` | `"Centred"` | Where a block stands in relation to the line. |
| `more` | exactly three `{ height, texture }` | none | Layers above the first, from the ground up; the first with no height ends the list. |
| `pattern` | `{ columns, across, orders }` | none | Pictures repeating along the wall: `columns` 0 to 4 (more refuses the wall), `across` the textures of columns 2 to 4 by layer (3 lists of 4 texture numbers), `orders` how each picture lies (0 to 7) by column and layer (4 lists of 4). |

A `board`:

- The bar is one straight block from the line's first point to its last (the points between are passed over), its foot
  at the two ends' heights and straight between, with a skirt of its first picture going down below the lowest ground
  under it.
- One board stands on its far edge (its left as the line runs; turned with `turned`).
- `front` and `back` are the textures of its two faces, `order` how the pictures lie (0 to 7), `height` and `length` in
  millimetres, never stretched.
- `at` is the board's middle in millimetres along the bar from its first point (its middle when left out).

### Poles (`kind = "poles"`)

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `object` | an object kind | needed | The model of each pole. A line with no object refuses Apply ("choose the object first"). |
| `spacing` | 500 to 200 000 | needed | The distance between poles. |
| `offset` | -100 000 to 100 000 | needed | How far to the left of the way the line goes (negative: right). |
| `turn` | degrees (the editor's slider: -180 to 180) | needed | Turn added to the way the line goes. |
| `across` | true / false | needed | The object faces across the line rather than along it. |

### Stream (`kind = "stream"`)

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `width` | 300 to 30 000 | needed | The water's width (the bed's sides slope, so the width is at least twice the depth plus 100). |
| `depth` | 100 to 3000 | needed | How far the bed lies below the water. |
| `bank` | 0 to 30 000 | needed | The bank each side, from the water's edge to the ground; the narrower, the steeper (0 is an upright side). |
| `sink` | 50 to 2000 | needed | How far the water lies below the lowest ground beside it. |
| `water` | a look | needed | The water's picture (texture 0: not yet chosen, the line cannot be applied). |
| `bed` | a look | needed | The bed's picture; texture 0 takes the picture of the ground under it. |
| `banks` | a look | the bed's | The banks' picture, texture 0 the ground's under each; left out, the banks have the bed's. |
| `water_run`, `bed_run`, `banks_run` | list of textures | none | Pictures laid after the look's own one after another along the stream, cell by cell (two metres), round again: up to 7 more (a run of 1 to 8 pictures with the look's own). A run needs the look's own picture (texture 0 of the bed or banks has none). |
| `[line.bridge]` | a table | none | A small bridge where the line passes under a road line's road: without it a road near the line needs a ford. Its three keys are all needed: `headroom` (600 to 4000: how far above the water the road lies under it, in mm; a new bridge of the editor has 1500), `arch` (a look: the picture over the opening of each mouth, whose arch is see-through) and `stone` (a look: the stone beside the opening). Any bank width passes under a bridge. |

A wall or pole line cannot be tied to a stream, and a stream's point with a `height` or a `gap` refuses Apply.

### Road (`kind = "road"`)

A road line's looks are all in its **sections**: its **first point's `section` is the road's first section** (every road line has one: the
road and verge pictures, the widths, the sidewalks, the ground's widths, the turns and fades from point 1), and further points may start
more. The line itself holds what is the whole line's:

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `ground` | a look | needed | The ground's picture beyond the verge, the whole line's (a section sets the ground's widths, fade and turn). |
| `split_every` | at least 100 000 | needed | The spacing of the timed places along the main road. |
| `junctions`, `corner_fill` | (retired) | | Earlier files chose between two junction builders with `junctions` (`"hubs"` or `"patch"`) and, for one of them, what a rounded corner showed with `corner_fill` (`"mirrored"` or `"arc"`). There is one builder now : both keys are read and passed over, the editor says so when it opens the file, and the next save writes the line without them. A stage whose main road had either is to be applied again: its junctions are laid as the builder lays them now. |
| `main` | true / false | true | The stage's main road (the route, the timed places, the cameras and the map are its); false: a secondary road that joins the roads it meets. |
| `gates` | true / false | true | The main road stands the game's posts at the start line, the splits and the finish. |
| `ends` | `"past_points"` or `"at_points"` | `"past_points"` | The main road: `"at_points"`, the road ends at its first and last points and the run-up and run-out (7 checkpoints each) are inside the line, the start line a run-up after the first point and the finish a run-out before the last unless a point's `route_end` places them; `"past_points"`, the start line is on the first point, the finish on the last, and the road goes on straight past them for the run-up and run-out (how every road line was built before the choice; a file that does not say is this). A new road line of the editor is `"at_points"`. Not written when it is `"past_points"`. |
| `land_step` | 16 000, 8000, 4000, 2000 or 1000 | 16 000 | The size, in millimetres, of the faces the land beside the roads is laid in; the **main road's** value is the stage's. 16 000 is the land as it was always laid (16 m squares, smaller where the land bends; a file that does not say is this); a smaller size lays the roads' own ground and the land past it out to `land_reach` in faces no larger, so the Sculpt tool and its bumps can shape it finely. Each halving takes about four times the faces. Not written when it is 16 000. |
| `land_reach` | 0 to 200 000 | 50 000 | How far past the roads' edges (where the verge ends), in millimetres, the land is laid at `land_step`; past it the land is laid as at 16 000, joined with no gap. 200 000 is all the land. The main road's value is the stage's. Not written when it is 50 000. |
| `section` | a section, below | none | Only on a road line with **no points**: its first section, which a first point would hold (with points it is refused: the first point holds it). |

`ends`:

- `"at_points"`: the road ends at its first and last points, and the run-up and run-out (7 checkpoints each) are
  inside the line. The start line is a run-up after the first point and the finish a run-out before the last, unless a
  point's `route_end` places them. A new road line of the editor is this.
- `"past_points"`: the start line is on the first point, the finish on the last, and the road goes on straight past
  them for the run-up and run-out. A file that does not say is this.

`land_step`: 16 000 lays the land in 16 m squares, smaller where the land bends. A smaller size lays the roads' own
ground and the land past it out to `land_reach` in faces no larger, so the Sculpt tool and its bumps can shape it
finely. Each halving takes about four times the faces.

**The older shape.** A file written before every road line had a first section has the looks on the line: `road` and `verge` (looks),
`half_width` (500 to 10 000), `verge_width` (500 to 10 000), and `turns` and `fades` (as a section's). They are read as the road's first
section when the first point has none, so the line builds the same course, and as nothing when the first point has a section of its own (the
road was made with that; the editor names the line). The four that were needed come together: some of them without the others refuse the file.
The editor writes the new shape at its next save and says so; `made_for` is carried over, so a line that was applied stays applied.

A file written before the picture blend, the kerb radius and the junction blend were a section's and an end's has them on the line: `blend`
(`{ on, length }`), `kerb_radius` and `blend_length`. They are read as the `blend` of every section after the first, and as the `corner`
(a secondary road's kerb radius) and the `junction_blend` of both end points (an end that has its own keeps it), so the line builds the same
stage; the editor says so and writes the new keys at its next save, and `made_for` is carried over as above.

A **section** (`[line.points.section]`) starts at a point (the first point's is the road's first section) and sets
the keys below from there on. The driver's right and left are as one drives along the line from its first point
towards its last.

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `road`, `verge` | a look | needed | The pictures from here on. |
| `run` | a list of 0 to 7 texture numbers | none | More pictures for the road after `road`'s, laid one after another along the road (the road's face 1 from the section's start has `road`'s texture, face 2 the first of `run`, and so on, round again after the last). A section with none lays `road`'s picture on every face. A longer list, or a 0 in it, refuses the file or the section. |
| `drawn_edges` | `{ left, right }`, 0 to 40 each | none: measured at the next Apply | How much of the picture's width is an edge drawn in it (grass, dirt, a painted line), in percent, on the driver's left and right: `drawn_edges = { left = 19, right = 28 }`. At a junction the drawn edge goes round the corners and the mouth of a side road shows the road beside it. 0 on both sides: no drawn edge. |
| `half_width`, `verge_width` | 500 to 10 000, 500 to 10 000 | needed | Half the road's width and the verge's width from here on (the first section's are checked when the file is read). On the main road a half width under 2000 (a road narrower than 4 m) builds with a warning: the computer drivers leave the road. |
| `sidewalks` | a table | needed | The sidewalks, below. |
| `ground_right`, `ground_left` | 0 to 48 000 | needed | The ground beyond the verge on the driver's right and left (0: none; 32 000 is the usual). |
| `land_right`, `land_left` | `{ width }` or `{ height, from, ease, width }`, below | none: the land follows the road, 48 000 wide | The land beyond the verge on the driver's right and left from here on: following the road, or set to a height. Not written for a side that follows the road with the default width. |
| `turns` | `{ verge, sidewalk, ground, kerb }`, all four when the table is there | `along` each | How each strip's picture is turned against the road from here on: `along`, `across`, `along_mirrored`, `across_mirrored`. |
| `fades` | `{ road, verge, sidewalk, ground }` | none | How the picture over a strip fades from here on: each is `{ inner, outer }` (both needed), 0 (clear) to 255 (whole), 255 each. |
| `blend` | `{ on, length }`, both needed | off, 6000 | Where this section gives the road, the verge or a sidewalk a different picture from the section before's, the new picture fades in over `length` mm (500 to 40 000) before this section's start (no further back than the section before starts): it is laid over the faces' own with more of it at each cut across the road. A face with a picture over its own keeps it. Not used by the first section, which has nothing before it. Not written when it is off at 6000. |

`sidewalks`:

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `sides` | `"none"`, `"left"`, `"right"`, `"both"` | needed | Where there is a sidewalk. |
| `kerb` | 20 to 400 | needed | The kerb's height. |
| `kerb_angle` | 90 to 180 | 127 | The angle between the road and the kerb's face (90: an upright step, 180: lying flat). |
| `width` | 500 to 8000 | needed | The sidewalk's width. |
| `look` | a look | needed | The sidewalk's top. |
| `kerb_look` | a look | the top's | The kerb's face. |
| `left` | `{ kerb, kerb_angle, width, look, kerb_look, fade, turn, kerb_turn }` | none | The left side's own sidewalk when the sides differ (then the keys above, with the section's fade and turn, are the right side's). |

`land_right`, `land_left`: a side that **follows the road** (`width` alone) holds the height of the road's
edge straight out to `width`; a side **set to a height** (`height` and `ease`) goes from the road's height at
the verge's edge to the height over `ease`, and holds the height from there out to `width`. Either way the
land ends there: an open edge, with no slope back to the flat height and nothing laid beyond it. Where the
next section has other values the heights, the slope widths and the land widths ease into them over the run
the widths ease over. A table with
`height` but no `ease`, `ease` but no `height`, or `from` but neither is refused:

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `height` | -100 000 to 100 000 from `"road"`; any height a point may have from `"stage"` | none: the land follows the road | The height the land goes to: over the road where the land is (under it when negative), or the level itself. |
| `from` | `"road"` or `"stage"` | `"road"` | What `height` is measured from: the road's own height at the place (the land follows the road up and down), or the stage (a fixed level on the scale of the points' `height`: the flat ground is 10 000). Not written when it is `"road"`; only with `height`. |
| `ease` | 1000 to 200 000 | needed with `height` | How far from the verge's edge the land reaches the height (the editor's **Slope width**); past it the height holds. Only with `height`. |
| `width` | 1000 to 200 000, not less than `ease` | 48 000, or `ease` where that is more | How far from the verge's edge the land ends (the editor's **Land width**). The section's own ground (`ground`) is laid whole however short this is. Always written. |

A road cut into a hillside (the land 6 m over the road on the left within 12 m, ending 40 m from the
verge, and 6 m under it on the right within 20 m, ending at the default 48 m), a side kept at the
level 18 m, and a side that follows the road ending 20 m from the verge:

<!-- example: toml -->
```toml
[line.points.section.land_left]
height = 6000
ease = 12000
width = 40000

[line.points.section.land_right]
height = -6000
ease = 20000
```

<!-- example: toml -->
```toml
[line.points.section.land_left]
height = 18000
from = "stage"
ease = 30000
```

<!-- example: toml -->
```toml
[line.points.section.land_right]
width = 20000
```

A section without them has land that follows the road on both sides, 48 m wide.

**Retired keys.** Four keys of earlier files are read and passed over: a line of `rc2k.log` names the file, the line
and the key.

| Key | Where | It was |
| --- | --- | --- |
| `junctions` | a road line | `"hubs"` or `"patch"`: the choice between two junction builders. There is one builder |
| `corner_fill` | a road line | `"mirrored"` or `"arc"`: what a rounded corner showed |
| `land` | a road line | `"banked"` or `"eased"`: every stage's land is one surface with its roads |
| `ease` | a point's `land` | the distance to the flat ground: the land does not go down to the flat ground |

A stage whose main road had `junctions`, `corner_fill` or `land = "banked"` is to be applied again. A line built with
`land = "eased"` stays built.

The **land** (`[line.points.land]`) from a point on (the settings ease straight to the next point that has them):

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `shape` | `"smooth"`, `"linear"`, `"steep_first"`, `"gentle_first"` | `"smooth"` | The curve of the slope of a side set to a height: level at both ends; an even slope; steep by the road, then flat; flat by the road, then steep. Not written when it is `"smooth"`. |
| `offset` | -20 000 to 20 000 | 0 | The land's height at the verge's edge over the road's (negative: a ditch). Not written when it is 0. |

<!-- example: toml -->
```toml
[line.points.land]
shape = "steep_first"
offset = -500
```

A **ford** (`[line.points.ford]`) is centred on the point:

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `bottom` | 2000 to 60 000 | needed | The length of the flat bottom (the ramps make the water longer). |
| `depth` | 200 to 2000 | needed | How far the bed is below the water's level. |
| `bank` | 1000 to 10 000 | needed | The width of the bank from the verge's edge to the water's edge. |
| `water` | a look | needed | The water's picture. |

A new ford of the editor has a bottom of 8000, a depth of 800 and a bank of 3000.

### A tie (`tie`)

A wall or pole line **tied** to a road follows it: its points are worked out from the road again at every Apply.

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `road` | a road line's `id` | needed | The road. |
| `side` | `"right"`, `"left"` or `"both"` | needed | The side of the road (right and left as the road is driven); `"both"` lays the line along the right and then along the left, a gap between them. |
| `from`, `to` | 0 to 100 000 000, `to` at least 1000 past `from` | needed | The stretch along the road. |
| `distance` | 0 to 100 000 | needed | From the road's edge (from the sidewalk's outer edge where it has one). |
| `round` | true / false | false | The line goes round the corners of the junctions on its side; left out, it stops where each corner begins to turn. A tie the editor makes along a whole road has it true. |

A road line or a stream cannot have a `tie`. `from` and `to` past their range refuse the file; a stretch shorter than
1000 and a `distance` past its range refuse Apply.

A wall along both sides of a whole road of 300 m (road line 1), 4 m from its edges, is a wall line with this table (its
points are the editor's, worked out at the next Apply):

<!-- example: part -->

```toml
[line.tie]
road = 1
side = "both"
from = 0
to = 300000
distance = 4000
```

### A place told which road runs through it (`[[junction]]`)

Where two side roads cross, one of them runs through and the other is laid as its arm (the older line, the lower
number, unless told). The editor's Road network overlay could tell a place which
road runs through it; that is a `[[junction]]` table of the edit list, beside the `[[line]]` tables. It is kept
through edits of other lines.

| Key | Range | Default | Meaning |
| --- | --- | --- | --- |
| `road` | a line number | needed | With `way_mm`, names the place: the lowest line number of the roads that meet there. |
| `way_mm` | millimetres along that road | needed | Where the place is along it (a place within 2 m of it is the same place). |
| `runs_through` | a road line's `id` | needed | The road that runs through the place. |

A place is named once (a second table for the same place is refused). Only a road that goes on past the place can be
named, and not where the main road is (it always runs through); an entry no place takes (the roads were changed, the
road is gone) builds nothing and is shown in the overlay with a ring where the road was, with a button to forget it.

<!-- example: edits -->

```toml
format = 1
stage = 42

[[junction]]
road = 2
way_mm = 100000
runs_through = 3
```

## Examples

A wall line and a row of poles, each with its points, a wall tied to a road, and a stream. The numbers are invented; a
list is only good for the course file it was made for.

<!-- example: edits -->

```toml
format = 1
stage = 42
file_faces = 5000
file_points = 4000

[[line]]
id = 1
kind = "wall"
texture = 30
height = 1500
spacing = 4000
solid = true
snap = false
thickness = 300
stands = "Left"

[[line.points]]
x = 105000
z = 210000
smooth = true

[[line.points]]
x = 107000
z = 210000
smooth = true

[[line]]
id = 2
kind = "poles"
object = 205
spacing = 30000
offset = -3000
turn = 0
across = false

[[line.points]]
x = 105000
z = 214000

[[line.points]]
x = 160000
z = 214000

[[line]]
id = 3
kind = "stream"
width = 4000
depth = 600
bank = 4000
sink = 300

[line.water]
kind = 4
texture = 77
switches = 0
second_kind = 0
second_texture = 0

[line.bed]
kind = 4
texture = 0
switches = 0
second_kind = 0
second_texture = 0

[[line.points]]
x = 105000
z = 230000
smooth = true

[[line.points]]
x = 140000
z = 240000
smooth = true
```

A road line whose first section (at its first point) has sidewalks on both sides, a kerb that leans, a run of road
pictures, a fade over the verge and the ground turned across, with a ford, a wall tied to the road and a stream. The road is the stage's main road, so its first and last points are its start and finish; its land follows the roads, laid in 2 m faces out to 40 m past the roads' edges.

<!-- example: edits -->

```toml
format = 1
stage = 42
file_faces = 5000
file_points = 4000

[[line]]
id = 1
kind = "road"
split_every = 240000
gates = true
land_step = 2000
land_reach = 40000

[line.ground]
kind = 6
texture = 39
switches = 0
second_kind = 0
second_texture = 0

[[line.points]]
x = 0
z = 0
smooth = true

[line.points.section]
half_width = 4000
verge_width = 4000
ground_right = 32000
ground_left = 32000
run = [162, 163, 164]

[line.points.section.turns]
verge = "along"
sidewalk = "along"
ground = "across_mirrored"
kerb = "along"

[line.points.section.fades.verge]
inner = 255
outer = 0

[line.points.section.road]
kind = 4
texture = 161
switches = 0
second_kind = 0
second_texture = 0

[line.points.section.verge]
kind = 6
texture = 39
switches = 0
second_kind = 0
second_texture = 0

[line.points.section.sidewalks]
sides = "both"
kerb = 150
kerb_angle = 127
width = 2000

[line.points.section.sidewalks.look]
kind = 4
texture = 82
switches = 0
second_kind = 0
second_texture = 39

[[line.points]]
x = 120000
z = 0
smooth = true
height = 3000
bump = true
reach_before = 20000
reach_after = 20000

[[line.points]]
x = 240000
z = 30000
smooth = true

[line.points.ford]
bottom = 8000
depth = 800
bank = 3000

[line.points.ford.water]
kind = 4
texture = 77
switches = 0
second_kind = 0
second_texture = 0

[[line.points]]
x = 360000
z = 30000
smooth = true

[[line]]
id = 2
kind = "wall"
texture = 30
height = 1500
spacing = 4000
solid = true
snap = true
reach = 5000

[line.tie]
road = 1
side = "right"
from = 0
to = 300000
distance = 6000

[[line.points]]
x = 0
z = -8000

[[line.points]]
x = 300000
z = -8000
```

The check numbers (`hashes`, `made_for`) are the editor's; a file written by hand leaves them out, and the editor builds
the faces at the next Apply.
