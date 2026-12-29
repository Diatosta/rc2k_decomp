# The connected rally's join editor

*Category: [Modding](Modding)*

The join editor is the mode of the [stage editor](Stage-editor) that the mod `connected` brings: it opens on a connected drive and keeps the changes made to its joins as entries of a document. How the drive's roads are built is on [The connected rally, internals](Connected-rally-internals).

## The connected rally's join editor

`tools/programs/connected_editor` is the mode `connected:joins` of the connected rally's mod (`mods/connected`),
the join editor of the old debug window made a mode of the stage editor. It is opened from the mod's page on the mods
list (one entry for each way of each drive the mod's builder builds, whichever mod's rally it is: "Joins: Connected:
Wales, forwards"), builds the drive's course with the mod's own builder
(`tools/programs/connected_builder`,
10 to 25 s the first time) and opens the stage editor on it.

### What the builder joins

Any list of 2 to 64 stages of the game and of mods, in the order the rally file lists them
([Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds); a mod's own connected rally is a worked
example there). A stage of the game is named by its course number in the documents' joins and reports, a stage of a
mod by its id in the documents (`night`; `night#1` the second time the course drives it) and, for the builder's
reports and labels, by 100 and its place in the course (`stage 103`); a join is named by its first stage and runs to the stage after it
in the course. The builder lists the stages first among the course's sources, in the order driven, which is how the
editor knows the order. With no document of hand work yet the builder lays its automatic joins, and the editor opens
on that course and saves the document when the player does.

### Going to a join

The mode lists the course's joins as its places ([Program editor
modes](Program-editor-modes#places)): "Join 41-42" for each join in the order driven ("Join 41-42 (2)" when the course
takes that join again), seen from the first stage's finish looking 30 m on along the route (`RouteFrame::join_view`),
with the count of the document's entries filed under it (`join_places_of`, as a build applies them). The editor lists
them under "Go to a join" in the Item panel, marks them on its map and goes through them with PageDown and PageUp.

### The documents

A document belongs to a drive and a way, not to its stages: `programs/joins/<name>.toml` in the
mod's files, which is where the editor saves it for a mod in a folder; for a zipped mod the player's own is kept under `var/mods/connected/documents/`. The name is `document` of the drive's `[course]` in the
rally file with `_fwd` or `_back` added; the six drives of the connected rally name `manx`, `scotland`, `wales`,
`ireland`, `kielder` and `jimclark`, so a document saved as `wales_fwd` is still Wales forwards. A drive with no
`document` gets a name made of its mod, rally and place (`my_tour__three_lands_fwd`; a drive of a rally of drives has its number too, `my_tour__three_lands__2_fwd`). The game gives the list of
documents to the mod's page (the builder and the editor read no rally file), so there is one list, the rally files in
force. A replay of the connected rally made before the files named the documents
has no document in its record and is built with the one of the old rally its stages make (`legacy_target_of`), as it
was.

### How a join is named

A course is a list of stages, each driven forwards or reversed, and the same stage may come more than once. A stage
driven forwards is entered at its **start** and left at its **finish**; a reversed one is entered at its finish and left
at its start. A join is named by the two stages and the two ends it joins: `41 finish -> 42 start` (both forwards),
`42 finish -> 41 finish` (42 forwards, then 41 reversed), `41 start -> 42 start` (41 reversed, then 42 forwards),
`41 start -> 42 finish` (both reversed). The same two ends of the same two stages are **one join wherever the course has
them**: a document keeps one set of entries for it, and the builder does them at every place the join comes.

For that to hold the builder lays a join that comes again as a copy of the first (`rc2k_joined::layout::place_stages`):
the two stages of the later one keep the turns of the first one's and are moved by the same whole cells, up or down
alike, so the road between them comes out the same. A stage that comes again is another copy of its own files, so it is
laid at a place of its own, and its faces carry a **tag** that tells the copies apart: the stage's own number the first
time, then 1000 more for each time after (`41`, `1041`, `2041`; `rc2k_joined::course_joins`). A document names a stage by
its own number (a tag is read as the stage it stands for) and the builder puts the tag of the place on the faces it
names. A face named by where it is in the course (`centre`, the places of a face laid, an object, a sculpt) is read at
the first place the join comes and moved to each later one by the shift of the copy (a whole number of 32 m cells, and
metres up); a face named by metres along the road (`at`, `side`, `out`, `up`) and a corner moved by metres are the same
at every place. The second phase measures the shift off the first phase's course (the same stage's faces, one place and
the other). A course of each stage once, all going one way, is built as it always was.

What an entry says it belongs to is in its `join` fields:

| Field | What |
| --- | --- |
| `join` | the first stage's number, for a stage of the game |
| `join_id` | the first stage's id, for a stage of a mod (instead of `join`) |
| `join_to` | the second stage's number (with `join_ends`), for a stage of the game |
| `join_to_id` | the second stage's id, for a stage of a mod (instead of `join_to`) |
| `join_ends` | the ends: `finish_start`, `start_finish`, `finish_finish` or `start_start` (the end the first stage is left at, then the end the second is entered at) |

An entry with only `join` is the join
after that stage in the document's way: in a document driven forwards (`_fwd`) `join = 41` is `41 finish -> 42 start`,
in a document driven backwards (`_back`, each stage turned) it is `41 start -> 42 finish`, the join after the stage's
first place in the course. The editor writes `join` alone for a course of each stage
once going one way, and the three fields for any other, so that its entries hold wherever the course has the join. An
entry whose `join_ends` the course does not have (a join with other ends) is not done anywhere. In a joins file
(`programs/joins.toml`, the editor's block) a `[[join]]` has the same: `stages = [41, 42]` with `ends = "start_start"`,
or with `direction` (not both) for the old two.

### Stages of mods in a document

A mod's stage is named by its id, never by the number the builder gives it
for the run (its place in the course), so reordering the rally file, or adding a stage before it, cannot make saved
hand work point at another stage. An entry has `join` or `join_id` (not both), `join_to` or `join_to_id`, and for the
kinds that act on a stretch of road beside a stage's end `stage` or `stage_id`; a face's name says `stage night face
12` (`stage night#1 face 12` on the stage's second place in the course). The ids are a stage's folder name
(`a-z 0-9 _ -`; none holds a `#`). A document that names a mod stage the course does not have (the stage was renamed
or left out of the rally file) is refused, naming the stage, so the player sees what to change; and the number of a
mod stage (`join = 102`) is not a name any more and is refused the same way. Documents of the game's stages only are
unchanged. A document that was saved with numbers of mod stages (before 2026-12-11) is moved once with
`cargo run -p rc2k_joined --example move_stage_ids -- <document.toml> <the course's stages in the order driven:
the game's number or a mod stage's id> --write`: the old file is kept as `<document>.old`, only the numbers of the
fields `join`, `join_to` and `stage` and the `stage <number>` words of the face names change, and the stage list given
is the course the document was saved against (its places are what the numbers were). Documents of the stages the game
has (all the connected rally's) have nothing to move.

A face of an entry made on a stage that comes again is named by the tag (`stage 1041 face 12`) which the editor shows
and the builder reads as stage 41; the faces' sources are labelled `stage 1041` (`stage 1101 (night)` for a mod's stage), and ` reversed` is added in a course that
needs the ways told (it comes again, or its stages do not all go one way), which is how the editor knows each stage's way.
**Edit a join that comes more than once at its first place**: an entry made on a made face at a later place is named by
that place's own coordinates, which the builder reads as the first place's, so it is not found (the editor lists it as
skipped).

A stage may not come straight after itself: the entries of a join name the stages, not the ends of one stage.

A document is a rally driven one way, of the kinds of entries a rally's joins have:

| Kind | Phase | What it does |
| --- | --- | --- |
| Delete a face (the `[[join.hide]]` table of old files), Delete faces (`[[join.hide_faces]]`), Move a corner, Move corners (`[[join.move_corners]]`), Lay a face, Take a picture, Merge corners, Light of corners, Texture of faces, Switches of faces, Picture over faces, Look of faces (`[[join.faces_look]]`), Opacity of the picture over corners, Face laid by a tool (`[[join.lay]]`), Object put on the course (`[[join.object]]`), Ground sculpted (`[[join.sculpt]]`), Cut faces (`[[join.knife]]`), Split faces off (`[[join.split]]`) | after the build | change the finished course's faces and objects (the second phase) |
| Barrier run, Road's land, Wall of trees, Light of the land | before the build | shape the road and what stands beside it (the first phase; a change shows once the course is built again: **Build the course again** in the Entries section) |


### The entries the course is built from

Each is about a stretch of the road beside a stage's end at a join: the
`stage` whose end it is at (`stage_id` for a mod's stage), the `side` of the route (`left` or `right`, in the
direction driven) and `from` and `to`, metres along the road from that end (written in millimetres in the document).
The Joins section's buttons (and the same commands in the editor's menus) make one for the 20 m of road about the
picked face, or about the camera when no face is picked: at the end of the stage that is nearer, on the side the
place lies, with values to begin from. The entry made is chosen in the Entries section, where its fields are set, and
the course shows it once it is built again. As the document holds them:

<!-- example: toml -->
```toml
[[entry]]
kind = 6     # Barrier run: a barrier, wall or bank along the road's edge
join = 21
stage = 21
side = "right"
from = 0
to = 20000
picture = "barrier"   # the stage's own barrier; or "wall", "terrain", or a texture number
# height = 1200       # optional: how high, and how far from the road's middle
# distance = 6000

[[entry]]
kind = 7     # Road's land: the land beside the road made wider or lower
join = 21
stage = 21
side = "left"
from = 5000
to = 25000
widen = 4000
lower = 0

[[entry]]
kind = 8     # Wall of trees: moved away from the road, or dropped
join = 21
stage = 22
side = "left"
from = 0
to = 20000
action = "drop"       # or "move", with distance
# part = "wall"       # optional, of a drop: "wall", "backdrop" or "both"

[[entry]]
kind = 9     # Light of the land beside the road, 0 dark to 255 full
join = 21
stage = 21
side = "right"
from = 1660
to = 21660
value = 200
```

**Faces cut by the knife** (`[[join.knife]]`: `at`, a place on the cut, x, y, z in metres of the finished course;
`across`, a direction square to the cut; `exact_look = true` when the editor's option *Knife: keep the exact look*
was on, else left out; the faces as `[[join.knife.face]]` tables or `runs`, as *Delete faces* names them; the
editor's **Shift+K**). Not the hand fixes' `[[join.cut]]`, which deletes a stage's faces beyond a
line. Each named face the plane crosses is deleted and laid again at the end of the course as its pieces, cut
edge to edge (`rc2k_program::knife`): into the simplest pieces (a quad cut across is two quads) where the face is flat
and its pictures lie evenly on it (`knife::evenly_laid`), else, and always with `exact_look`, each of the two
triangles the game draws it as on its own, so the pieces look exactly as the face did; a face of the course that shares an edge the cut crosses (welded or not, its corners at the same
places) is laid again too with the new corner on that edge, so no crack opens. Each new corner's light, the
opacity of the picture over the face and the back's bytes are mixed along its edge; the pieces of a face whose
picture is laid by its corners carry picture corners of their own (the course's `FPIC`, given to the game as the
result's `face_pictures`) that show their parts of the face's picture, worked out from the texture's info record
(the course table's own, else the game's record of its kind); a picture laid from the world needs none, and the
picture over a face's own (a fade) gets corners of its own (bit 31 of the face number, `OVER_PICTURE`) where it is
laid otherwise than the pieces' own corners lay it (`knife::piece_pictures`). The entry is left out (red) when its
line crosses none of its faces, a face is crossed twice (bent in) or its texture's record is not known. The pieces are made faces, named by their
centres by later entries.

**Faces split off** (`[[join.split]]`: the faces as `[[join.split.face]]` tables or `runs`; the editor's **Y**):
each corner a named face shares with a face that is not named (and not deleted), as the same point or at the
same place, gets a point of its own that the named faces use (they keep their numbers). The copy stands the least
step the course holds (a 65536th of a metre on each axis) toward the middle of the faces using it: the editor joins
corners by their places when it moves them, so the faces split off then move alone and the others stay; no gap
shows. Left out (red) when the faces share no corner with others.

**An object put on the course** (`[[join.object]]`: `kind`, `at` x, y, z in metres of the finished course, `turn` in
degrees, optional `record`, `skins` and `pictures`; an after-the-build entry, so the editor puts and takes back an
object in a fraction of a second: the second phase puts the objects first, before the document's other entries, taking
the slots and pictures it needs from the first phase's tables and handing the changed tables on with the course). The
entry's `kind` is any object kind of the game (the model's file number), `at` its place and `turn` the way it is
turned; the builder puts a marker there, standing on the ground face under the place (the highest ground not above the
place; where no ground lies there, the highest face of any kind), after the course is made and its edits applied. The
kind takes the slot the stages' objects of that kind have in the course's table, or, when none stands in the rally, a
free one (a slot nothing stands as: the table's 54 and the slots the connected course borrows beyond it,
`rc2k_joined::course::EXTRA_SLOTS`); with none free the object is left out with a note in the report, as an object
with no face under its place is. `record` is the 64 bytes (128 hexadecimal digits) of the record of an object of that
kind in a stage (the editor writes the one it has read); left out, the builder copies the record of an object of the
kind that stands in the course, or makes a plain one. `skins` (`[[18, 311], ...]`: a texture kind and a picture) puts
pictures in the places of the first stage's picture lists that it leaves empty, so that a model of another stage has
pictures where the first stage has none. `pictures` (`[129, 130]`) lists the pictures the model names outright (the
faces whose texture word has bit 16 set take the picture of that number, `TXnnnn`); the builder loads those the course
does not load already, as extra pictures of the course (at most 192 in all). In the document the entry's fields are
`object`, `x`, `y`, `z`, `turn`, `record`, `skins` (words `kind:picture`) and `pictures` (numbers).

**Ground sculpted** (`[[join.sculpt]]`, `data`: the places a stroke of the Sculpt tool moved and how far): the
editor's Sculpt tool (the `MOVE_CORNERS` bit takes it, the call `Sculpted` carries each place in course units and how
far up it went) makes one or more entries for a stroke (one undo step); each holds the places as hundredths of a
metre, each as its distance from the one before, and the distance up or down in course units, as URL-safe base64
(`rc2k_joined::sculpt_edit`, at most 3000 characters an entry, in the fields `data1` .. `data12`). The second phase
puts every point of the course at each place up or down by its distance (the faces that meet there stay joined; the
objects the editor made follow the ground are places of the entry too), then the faces the builder made are named by
their centres as they now are. A place that no point of the course is at leaves the entry out with a note.

### A turn or a scale of a selection

The stage editor's R (and R then S) moves each corner place of the picked faces
by a distance of its own; the call `MovedEach` (the `MOVE_CORNERS` bit) carries each place and its distance, and the
places of the objects among the picked faces with theirs. The program writes it with the entry kinds a move already
has, as one undo step: a *Move a corner* entry (`[[join.corner]]`) for each corner of a drawn face at each
place, the faces named as the entries before them leave them (as a move of a few places is written), and one for each
object (named by where it stands, its turn kept). So "Build the course again" makes the same turn or scale, and no
new entry kind was needed. A step of more than 2046 corners and objects is refused with the reason.

### The stage editor's tools in the mode

All of the stage editor's own tools work in a course the mode builds: what a
tool makes is said to the mode (`editor.translate`) and its program writes it as entries of the document, so the
document stays the one source of the course and a rebuilt first phase keeps the edits. Besides the bits above
(`TEXTURE`, `SWITCHES`, `LIGHT`, `OVER`, `HIDE`, `MOVE_CORNERS`) the mode asks for `ADD_FACES` (any tool that adds
faces, whatever it is: New face, the Lines tool (its walls too); the call `Laid` carries each face's corners (course
units), its record and the kinds of its two pictures, and the faces of the course the tool deleted (the ground a
fence cuts), the objects it put (the poles of a line) and the switches the tool changed on faces beside them; the game
tells a long plan in calls of 64 and joins their steps into one undo step) and `OBJECTS` (the calls `PutObject`,
`ObjectsMoved`, `ObjectsPosed` and `ObjectsAway`: an object put with its kind, place, turn, record (its lean and size
in it), pictures and skins; objects moved and turned; objects leant or sized; objects deleted). A face a tool lays is a *Face laid by a tool* entry (`[[join.lay]]`: `corner` x, y, z
in metres in the engine's corner order, three or four; `record`, the 64 bytes of the face's record (128 hexadecimal
digits) of which the corners and pictures are the builder's to set; `texture` and `over`, the kinds of the table's
entries for its two pictures, 0 for none); each corner is a point of the face's own, as a *Lay a face* entry's are. An
object is named in the document by where it stands (`centre 3008.577 121.838 1137.978 kind 65534`: the kind 65534 says
an object, found within a centimetre of the place, the nearest first), whoever made it (a stage, the builder or an
earlier entry): *Delete a face* with such a name deletes the object, and *Move a corner* (corner 0; its optional
`turn`, the way the object turns to in degrees) moves and turns it, and *An object's stance* (`[[join.stance]]`) leans
and sizes it (below). The object keeps its face number: its record is
set on a point of its own, standing on the ground under its new place, so the editor shows the move in the scene as it
is, without making the scene again. A model or a picture a mod adds is written in the document file as its id (a
`Model` or `Pictures` field of the entry kind), not as the number the game gives it while the mods in force are these.
The entries are applied in the order they were made, whatever their kinds and joins, so that an entry made after
another that moved an object names it where it stood then.

### An object's stance

The stage editor's lean and size (R then X, Z or S; the Item panel's Lean, Lean heading and
Size sliders) make an *An object's stance (turn, lean, size)* entry for each object (`[[join.stance]]`, kind 24, applied
to the finished course as the other entries of objects are, so it shows in place): the object's name, `turn` (degrees
about the vertical), `lean` (0 to 180 degrees from upright), `heading` (degrees, the heading of the level line it leans
about, 0 the course's x axis; a record turns its model about the vertical first, then leans it) and `size` (1 to 255,
sixteenths of its model as it is modelled). The whole stance is written, since a tip of an object that leans already
changes its turn too. The builder sets the object's record so (a record of no lean keeps its heading 0); the object
keeps its place, so later entries still find it by its name. A name no object is at leaves the entry out with the
reason (red in the outliner). For example, the object standing at (3008.577, 121.838, 1137.978) turned 45 degrees,
leant 30 degrees about the course's z axis and drawn one and a half times its model:

<!-- example: toml -->
```toml
[[join.stance]]
centre = [3008.577, 121.838, 1137.978]
kind = 65534
turn = 45.0
lean = 30.0
heading = 90.0
size = 24
```

A face is named in one text: a stage's face by its stage and number (`stage 41 face 40764`, the picture optional), a
face the builder made
by where its centre is (`centre 1524.5 49.9 1375.2 kind 8`) or, as the old editor wrote it, by its place along the
road (`at 12.5 left out 5 up 1.2 kind 3`). The kind is the face's picture when the name was written: a face
is found by its centre (within 0.6 m) among faces of that kind, and, when none of the kind is there, the face whose centre is
within 5 cm, so an entry after one that changed the face's texture still finds it.
Each entry names the join it is filed under by the first stage (`join = 41`: the road between stages 41 and 42).

The commands: **Ctrl+J** merges the picked places (click the first corner in corner mode and Shift+click the second,
or drag a box over the corners, Shift adding to the picks; a place is picked once and the picks are dropped when the
merge is made; a popup asks At first, At last or At middle; every corner of every face at the picked places ends at
one point: at the middle, one entry of a corner from each place works the point out (the middle of the places) and
the entries after it bring the other corners, of different faces in each entry, to a corner that is there already
(`place = "first"`, that corner first), and at the first or the last place every entry is of that second sort
(`connected_editor::merge::merge_steps`); up to 12 places at once, since the places all meet at one and an entry
brings a corner of a face from each, 12 at most (fields `corner1` .. `corner12`; documents written when it held four
read as they were); more picks are refused with that reason, and rows of places merge in pairs instead), **Ctrl+T** (the editor's own key: the face picked last gives its picture to the other selected faces) and the
editor's own **Del** (delete: the picked faces are deleted from the built course, a *Delete a face* entry), the
Item panel's coordinates, G and the handle (move the picked places by a *Move a corner* entry) are the stage editor's
own and the mode takes them over (host edit bits `HIDE` and `MOVE_CORNERS`, calls `Hide`, `Merge`, `MergePairs`,
`Collapse` and `Move` of `editor.translate`; `MOVE_CORNERS` also takes the merge, Ctrl+J, with the menu's choice as
its place). Ctrl+Shift+J (*Merge in pairs*: two rows of picked places, each place of the first row meeting its partner
of the other) and the Edit section's *Collapse the faces* (a strip of picked faces, each shorter edge collapsing to
its top, bottom or middle) make a *Delete a face* entry for each face left with no area and then the *Merge corners*
entries of the faces beyond them, one step of undo; the stage editor's own pairing rule is `rc2k_program::pairing`.
The mode's own commands are in the editor's menus, the command palette and the Joins section's buttons:

![The tool shelf with the join editor open: under Mod modes, Connected rally joins and Close the mode, then the commands Foot to the ground, Join the ends, Barrier run here, Drop the wall of trees here, Widen the road's land here and Light of the land here](images/join-editor-commands.png)

- **Foot to the ground** (Ctrl+G, one picked face): the two lowest corners of the picked wall or fence go straight
  down to the ground under them (the highest lying face not above the corner, within 14 m of the face), as *Move a
  corner* entries for them and for the corners of the faces that meet the wall there. The ground is looked for among
  the faces that have no corner at the foot (those go down with it); a foot nearer than 2 cm to the ground, or with no
  ground under it, is left, and the command says so. The rule is `rc2k_joined::ground_under`.
- **Join the ends** (Ctrl+U, two picked faces): two upright quads (fences, walls) are joined end to end: the tops of
  their nearest ends merge at the middle between them and so do the feet (`join_edit::join_ends` pairs the corners),
  as *Merge corners* entries, with a *Delete a face* entry for a face between them that is left with no area. One step
  of undo.
- **Barrier run here**, **Drop the wall of trees here**, **Widen the road's land here**, **Light of the land here**:
  the entries the course is built from, above, made about the picked face or, with nothing picked, where the camera
  is; the message says which, the stage's end, the side and the metres, and that Ctrl+Z takes the entry back. The place is measured against the route (`join_frame::RouteFrame`),
  which the program asks the game for (`EditorQuery::Route`; the stage of each checkpoint is its marker face's source).
- **Changes not built yet** (an overlay of the mode, on by default; the shelf's Mod overlays): until the course is built
  again, each such entry the game marks as waiting (`EntryRecord::waiting`; the newest 12) is drawn where it will be,
  over the course shown, with a word ("not built: barrier run 32-52 m"): a barrier run's foot and top with posts every
  5 m (orange), a wall of trees as a wall (its line on the ground, its top and tall posts), green where it is moved to and red
  where it is dropped, the
  road's land as the outline of its new edge, widened and lowered as the entry eases in and out (yellow), and lit land
  as a strip filled in the grey of its value. The shapes are measured against the route of checkpoints and their
  heights (`rc2k_joined::build_preview`, at every place of the course that has the entry's join), not against the road
  the builder will lay: where an entry names no distance from the road's middle, the road's edge is taken to be 4 m
  from the route, so they show where and how much, not the exact faces (the real distance is the builder's: the
  barrier's distance and the road's, verge's and land's widths it measures on the two stages' own faces as it builds
  and blends along the road; neither the document nor the built course keeps them, and the course does not mark which
  of its faces are road, verge or land, so they cannot be read back). Drawing them asks no build.

The editor's Light section (**Set**, **Darken**, **Lighten**)
makes a *Light of corners* entry for the corners of the faces at each picked place (a face's own corner: the light 0
dark to 255 full that the corner is drawn with, set `to` a value, or `step`ped by an amount, kept within 0 to 255; the
entry is the table `[[join.corner_light]]` with `to` or `step` and a `[[join.corner_light.corner]]` for each corner,
up to 12 each named on its own; a selection goes in runs, see below); the faces the entry names on their own are
marked "lit". In this mode the stage editor's own Light section
(Set, Darken and Lighten, with the step labelled "Step for Darken / Lighten") makes the same entries for the picked
places, or, with faces picked and no place, for every corner of the faces (the mode takes it over: host edit bit
`LIGHT`, calls `LightTo` and `LightStep` of `editor.translate`), and its texture list and the switches of the Item
section (solid wall, the car does not drive on it, wet surface) act on all the picked faces and are kept as entries: a
texture from the list makes *Texture of faces* entries (`[[join.faces_texture]]` with `texture`, the **kind** of the
entry of the course's table, and a `[[join.faces_texture.face]]` for each face; the builder finds the table's first
entry of that kind, since the numbers of the entries change when the course is built again, and, as entries always
did, gives the face's second picture the same texture when it has one of its own, unless the entry says `first_only =
true`, which the editor's texture list always writes: a click puts the texture on the face's own picture only, as
the stage editor does), and a switch makes *Switches of faces* entries (`[[join.faces_switches]]` with `set` and
`clear`, the switch bits put on and taken off, and the faces). The same *Texture of faces* entry may also carry
`order` and `second_order` (0 to 7: the corner orders of the face's own picture and of the picture over it, the type
bytes' low three bits) and a `record` (256 hexadecimal digits: the texture's info record laid another way); the Item
panel's Picture section makes them (call `Placed` of `editor.translate`, entries for the faces laid alike). A
texture of the game's list that the course's table lacks makes a *Texture added to the course's table* entry
(`[[join.texture_add]]` with `texture`, the kind, and optional `record`; call `TextureAdd`): the builder puts such
textures, and those a `record` makes, in the table after the stage's own 256 (the course's output then has them in its
table and, for the records, in the part `OUT_TEXTURE_RECORDS`, which the game turns into textures of the extended
course with a record of their own; their pictures are loaded with the stage). The texture list's choice **Picture over
it** makes *Picture over faces* entries (`[[join.faces_over]]` with `texture`, the kind of the table's entry, and the
faces; with no `texture` the picture over the faces' own is taken off): the face's second picture, laid as its own is
(the second picture's type byte is the face's own turn), showing whole where it showed none. The Item panel's opacity
controls (**Set**, **Fade along the picked corners**) make *Opacity of the picture over corners* entries
(`[[join.corner_opacity]]`, the fields of a corner light: `to` or `step`, 0 clear to 255 full, and a
`[[join.corner_opacity.corner]]` for each face's own corner; a fade makes entries for each opacity it gives): the opacity is where the game keeps a face's second picture's opacity at its four corners, as
the builder's own fades set it (the fourth corner's byte also holds the face's direction flags, which stay, so its
opacity is within a few of what is asked). The fade runs from 0 at the first place picked to full at the last
(`rc2k_program::editor::fade::along`, the rule the stage editor uses too). The faces the entries name are marked
"picture over" and "faded". Every edit is of the whole selection, however many faces that is, and one step of undo.

### Light shafts

The Face tool's **Light shaft** (the host edit bit `LOOKS`, call `Looks`) makes *Look of faces (a
light shaft)* entries (`[[join.faces_look]]`, kind 25): the faces, and the whole look the editor worked out for them,
as the stage editor gives it in one step: `type_byte` (the face's own picture's type byte: its corner order in the low
three bits, a shaft's bit 8 drawn from both sides), `texture` (the kind of its own picture, 0 for none: a shaft has
none), `over_type_byte` and `over_texture` (the picture over it: the shaft's additive streaks, laid along the face's
height), `switches` (a shaft is not driven on and takes no lamp light) and `opacity`, the picture over's opacity at the
four corners (clear at the foot, three fifths at the top). The faces of one look go in as few entries as hold them, the
whole selection one step of undo; the faces are marked "look". A course whose table lacks the game's shaft texture gets
it by a *Texture added* entry first, and the shafts are made once the course built again has it. For example, a face
of stage 41 made a shaft:

<!-- example: toml -->
```toml
[[join.faces_look]]
type_byte = 11
texture = 0
over_type_byte = 3
over_texture = 11776
switches = 194
opacity = [0, 0, 153, 153]
[[join.faces_look.face]]
stage = 41
face = 40110
kind = 3
```

### Lamp light

In this mode the Light section also has **Set lamp light** (with its field, 1 to 255) and **Clear
lamp light**, and says what lamp light is and how much the picked corners have (host edit bit `LAMP`, call `LampTo` of
`editor.translate`; 0 clears). Lamp light is the light of a night stage's street lamps: a lamp-lit face adds the
stage's two lamp colours to its corners' light by an amount at each corner (see "Lamp light at lit stage ends" on
[The connected rally's internals](Connected-rally-internals)). Each makes *Lamp light of corners* entries (`[[join.corner_lamp]]`, the fields of a corner light: `to` or
`step`, 0 none to 255 full, and a `[[join.corner_lamp.corner]]` for each face's own corner), for the picked places'
corners or, with faces picked and no place, every corner of the faces. The amount is of the first lamp colour (the
game's lamp-lit faces have the second at none, or next to none; a face newly lit has none of it); a face that was not
lamp lit starts with none at its other corners, a face given some at any corner is lamp
lit, and one left with none at any corner is not. A face drawn from both sides refuses the entry (those bytes are its
back's light). The faces the entries name are marked "lamp". Lamp light shows only at night, on a stage whose look has
lamps. For example, two corners of a road face the builder made (named by its centre and picture) given lamp light 150:

<!-- example: toml -->
```toml
[[join.corner_lamp]]
to = 150
[[join.corner_lamp.corner]]
centre = [-15742.5, 61.25, 6203.75]
kind = 31
corner = 0
[[join.corner_lamp.corner]]
centre = [-15742.5, 61.25, 6203.75]
kind = 31
corner = 1
```

and the same entry with `to = 0` takes it off those corners again.

### A selection in few entries

A command is not held to a number of faces: the mode asks the game about all of them
in a handful of questions (the list queries of [Program editor modes](Program-editor-modes)) and keeps them in few
entries. Up to 12 faces (or corners) are named each on its own, as above, so a small edit reads plainly and a
*Delete a face* entry can be taken back alone. More are packed in **runs**: a text that lists faces named the same
way, each as its distance from the one before, as URL-safe base64 (the packing of a sculpt entry). `stage 41 faces
<base64>` lists faces of one stage by their numbers and kinds (two bytes a face that follows another); `made faces
<base64>` lists faces the builder made by their centres in hundredths of a metre and their kinds (about seven bytes
a face of land); `stage 41 corners ..` and `made corners ..` add a byte a face, the corners meant (bit 0 for corner
0 to bit 3 for corner 3). A run is 250 characters at most and an entry holds 12 (its face or corner fields each
hold a name or a run; in the joins text they are the entry's `runs = [".."]` line), so one entry holds some three
hundred faces of land or a thousand of a stage, and four thousand faces of land are about a dozen entries. The
entries that take runs: *Delete faces* (`[[join.hide_faces]]`: what **Del** makes of more than 12 faces),
*Texture of faces*, *Switches of faces*, *Picture over faces*, *Light of corners*, *Opacity of the picture over
corners* and *Move corners* (`[[join.move_corners]]` with `by` and the corners: what a move of more than 12 corners
makes; the builder finds every corner before it moves any, so each is named as the course is before the entry). An
entry of many faces is applied whole or not at all: a face that is no longer there refuses it, with the face in the
reason. The overlay marks the faces named on their own, not those of runs. The faces of a selection that reaches
across joins make entries for each join (a stage's face is filed under its stage's join). What stays one entry a
place is the merge (and so *Merge in pairs* and *Collapse the faces*, two merges a pair of places): a call may add
2048 entries, about a thousand pairs. The edits are applied in the file's
order, so that an entry made after a texture changed names the face by its new picture. The mode asks for this through
the mode's `host_edits` bits (`TEXTURE`, `SWITCHES`, `LIGHT`, `OVER`) and the `editor.translate` call, which gives the
program the faces (and the texture's kind or the bits) and takes back ops like any command. A pole and a word mark the
faces the entries name. Every edit is one step of undo, saved with Ctrl+S.

The second phase (`rc2k_joined::program::second`) is the old editor's way of applying edits, `join_edit`, to the
course the first phase made: it opens the course again from its
own numbers (the origins part names each face's stage and number, the sections the route's stages), applies the
entries and, in a race, packs the course for the loader
(hidden faces deleted, faces and points grouped by cell); in the editor it keeps the numbers (hidden faces marked,
new faces and points after the last). A race is built in the same two phases: the builder
tells the game its document (the plan), the game builds or reads the kept first phase, then runs the second with the
course packed. A build with the entries equals, byte for byte, a build of the same entries
as tables of the joins file (the golden test
`connected_joins_golden`, all twelve targets). On the game's interpreter the second phase of a whole rally's
document of about 1,560 entries (Wales forwards, Isle of Man backwards) takes 6.5 to 7.5 s on a desktop PC whatever the
entry, about 15.7 thousand million instructions; natively it is about 13 times faster (the pictures
are read only for the stages an entry names a face of by its picture, the faces a name needs are looked through when
it first needs them, and the
interpreter keeps the last modules it compiled). A corner or merge entry gives a face a point of its own: the editor's
scene is loaded with room for
2048 such points after the course's own and the second phase's result is shown in place, the faces pointed at the new
points included, so a move,
a merge, a picture over a face or a change of light shows once the second phase has run again (the time above),
with no new load. A new
scene is made only when an entry lays
a face (the scene has no room for a face), when the points added are more than the room, or when a face has moved to
another cell of the course. A document that already has entries when the editor is opened is applied before the stage
loads; the editor then holds that course as the first phase's with the list of what the entries did, and makes its
scene with the room, so the first edit made after opening is shown in place too (and so is the first edit after a
scene made again).
An entry that cannot apply (it names a face the builder no longer makes, a corner a face does not have, a move past
200 m) does not
fail the build: it is left out, the rest apply, the result lists it (`OUT_SKIPPED`: [Editor modes](Program-editor-modes)) and the editor shows it
red in the outliner
(F4: the entries grouped by their kind) with the reason on hover and in the entry's fields, and says in the status line how many entries did not apply;
the player can
delete or edit them, or press **Delete the entries that did not apply** in the Entries section, which deletes them
all from the document in one step of undo (nothing is removed without it: an entry left out today may apply again
when the builder's rules change back). A merge whose face (named by its centre) is no longer made, or finds a face another corner
already named, takes
the corner of a face the builder made, of the same picture, that lies within 0.3 m of the place the merge's other
corners are at (the
report says which corners were found so: `entry N: corner1 of the merge found by the corners' places`). Faces the
builder made can lie on one another (a face and its twin, two slivers between the same two places) and so have one
name; a merge's corner of such a face is written with where the corner is (`centre x y z kind K corner 2 at x y z`,
to the millimetre), and the builder takes, of the faces the name finds, the one whose corner lies nearest that
place (a face the entry has found already is not found again). A merge whose corners are all at one place already
moves nothing and does not apply: it shows red with the reason, as an older entry naming the wrong one of such faces
does. The entries
are applied in the order of the document, each finding its faces in the course the entries before it left: a face a
later entry names by its centre is named as the editor shows it after the earlier merges and moves, so a second merge
on faces an earlier one moved still finds them, and so does a move or a delete of a face that a merge or a move
before it shifted (a face moved twice, moved then deleted, merged then moved). The order is the document's alone: the
tables the builder reads are written entry by entry (a join's `[[join]]` table begun again each time the entries come
back to it) and applied by their lines, not kind by kind.
