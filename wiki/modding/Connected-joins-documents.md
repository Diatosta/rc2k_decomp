# The connected rally's joins documents

*Category: [Modding](Modding)*

The connected rally's builder (`mods/connected`, [The connected rally, internals](Connected-rally-internals)) lays
the roads between the stages of a drive by itself. A **joins document** holds corrections made by hand to one drive,
one way: faces deleted, corners moved and merged, light and pictures changed, barriers, the road's land and the walls
of trees beside the road. The join editor that wrote these documents is gone with the game's stage editor
([Making a stage](Making-a-stage)); the builder reads them as before, and they are now changed in a text editor. This
page is the reference of what a document holds.

**What the builder joins.** Any list of 2 to 64 stages of the game and of mods, in the order the rally file lists them
([Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds); a mod's own connected rally is a worked
example there). A stage of the game is named by its course number in the documents' joins and reports, a stage of a
mod by its id in the documents (`night`; `night#1` the second time the course drives it) and, for the builder's
reports and labels, by 100 and its place in the course (`stage 103`); a join is named by its first stage and runs to the stage after it
in the course. With no document of hand work the builder lays its automatic joins.

**The documents.** A document belongs to a drive and a way, not to its stages: `programs/joins/<name>.toml` in the
mod's files; a copy under `var/mods/connected/documents/` (where the removed editor saved the document of a zipped mod) is read in its place. The name is `document` of the drive's `[course]` in the
rally file with `_fwd` or `_back` added; the six drives of the connected rally name `manx`, `scotland`, `wales`,
`ireland`, `kielder` and `jimclark`, so a document saved as `wales_fwd` is still Wales forwards. A drive with no
`document` gets a name made of its mod, rally and place (`my_tour__three_lands_fwd`). The builder reads no rally file: the game gives it the drive's document. A replay of the connected rally made before the files named the documents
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
first place in the course. Write `join` alone for a course of each stage
once going one way, and the three fields for any other, so that the entries hold wherever the course has the join. An
entry whose `join_ends` the course does not have (a join with other ends) is not done anywhere. In a joins file
(`programs/joins.toml`) a `[[join]]` has the same: `stages = [41, 42]` with `ends = "start_start"`,
or with `direction` (not both) for the old two.

**Stages of mods in a document.** A mod's stage is named by its id, never by the number the builder gives it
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

A face of an entry made on a stage that comes again is named by the tag (`stage 1041 face 12`), which
the builder reads as stage 41; the faces' sources are labelled `stage 1041` (`stage 1101 (night)` for a mod's stage), and ` reversed` is added in a course that
needs the ways told (it comes again, or its stages do not all go one way).
**Name a made face of a join that comes more than once by its first place**: the builder reads the coordinates of
an entry as the first place's, so a face named by a later place's own is not found (the entry is left out).

A stage may not come straight after itself: the entries of a join name the stages, not the ends of one stage.

A document is a rally driven one way, of the kinds of entries a rally's joins have:

| Kind | Phase | What it does |
| --- | --- | --- |
| Delete a face (the `[[join.hide]]` table of old files), Delete faces (`[[join.hide_faces]]`), Move a corner, Move corners (`[[join.move_corners]]`), Lay a face, Take a picture, Merge corners, Light of corners, Texture of faces, Switches of faces, Picture over faces, Look of faces (`[[join.faces_look]]`), Opacity of the picture over corners, Face laid by a tool (`[[join.lay]]`), Object put on the course (`[[join.object]]`), Ground sculpted (`[[join.sculpt]]`), Cut faces (`[[join.knife]]`), Split faces off (`[[join.split]]`) | after the build | change the finished course's faces and objects (the second phase) |
| Barrier run, Road's land, Wall of trees, Light of the land | before the build | shape the road and what stands beside it (the first phase; a change shows once the course is built again: **Build the course again** in the Entries section) |


**The entries the course is built from.** Each is about a stretch of the road beside a stage's end at a join: the
`stage` whose end it is at (`stage_id` for a mod's stage), the `side` of the route (`left` or `right`, in the
direction driven) and `from` and `to`, metres along the road from that end (written in millimetres in the document).
As the document holds them:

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
`across`, a direction square to the cut; `exact_look = true` to keep the exact look, else left out; the faces as `[[join.knife.face]]` tables or `runs`, as *Delete faces* names them). Not the hand fixes' `[[join.cut]]`, which deletes a stage's faces beyond a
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

**Faces split off** (`[[join.split]]`: the faces as `[[join.split.face]]` tables or `runs`):
each corner a named face shares with a face that is not named (and not deleted), as the same point or at the
same place, gets a point of its own that the named faces use (they keep their numbers). The copy stands the least
step the course holds (a 65536th of a metre on each axis) toward the middle of the faces using it, so that the faces split off can be moved alone; no gap shows. Left out (red) when the faces share no corner with others.

**An object put on the course** (`[[join.object]]`: `kind`, `at` x, y, z in metres of the finished course, `turn` in
degrees, optional `record`, `skins` and `pictures`: an after-the-build entry; the second phase puts the objects first, before the document's other entries, taking
the slots and pictures it needs from the first phase's tables and handing the changed tables on with the course). The
entry's `kind` is any object kind of the game (the model's file number), `at` its place and `turn` the way it is
turned; the builder puts a marker there, standing on the ground face under the place (the highest ground not above the
place; where no ground lies there, the highest face of any kind), after the course is made and its edits applied. The
kind takes the slot the stages' objects of that kind have in the course's table, or, when none stands in the rally, a
free one (a slot nothing stands as: the table's 54 and the slots the connected course borrows beyond it,
`rc2k_joined::course::EXTRA_SLOTS`); with none free the object is left out with a note in the report, as an object
with no face under its place is. `record` is the 64 bytes (128 hexadecimal digits) of the record of an object of that
kind in a stage; left out, the builder copies the record of an object of the
kind that stands in the course, or makes a plain one. `skins` (`[[18, 311], ...]`: a texture kind and a picture) puts
pictures in the places of the first stage's picture lists that it leaves empty, so that a model of another stage has
pictures where the first stage has none. `pictures` (`[129, 130]`) lists the pictures the model names outright (the
faces whose texture word has bit 16 set take the picture of that number, `TXnnnn`); the builder loads those the course
does not load already, as extra pictures of the course (at most 192 in all). In the document the entry's fields are
`object`, `x`, `y`, `z`, `turn`, `record`, `skins` (words `kind:picture`) and `pictures` (numbers).

**Ground sculpted** (`[[join.sculpt]]`, `data`: places moved up or down, and how far): each entry holds the places as hundredths of a
metre, each as its distance from the one before, and the distance up or down in course units, as URL-safe base64
(`rc2k_joined::sculpt_edit`, at most 3000 characters an entry, in the fields `data1` .. `data12`). The second phase
puts every point of the course at each place up or down by its distance (the faces that meet there stay joined; the
objects that follow the ground are places of the entry too), then the faces the builder made are named by
their centres as they now are. A place that no point of the course is at leaves the entry out with a note.

**An object's stance.** An *An object's stance (turn, lean, size)* entry (`[[join.stance]]`, kind 24, applied to
the finished course as the other entries of objects are): the object's name, `turn` (degrees about the vertical),
`lean` (0 to 180 degrees from upright), `heading` (degrees, the heading of the level line it leans about, 0 the
course's x axis; a record turns its model about the vertical first, then leans it) and `size` (1 to 255, sixteenths
of its model as it is modelled). The whole stance is written, since a tip of an object that leans already
changes its turn too. The builder sets the object's record so (a record of no lean keeps its heading 0); the object
keeps its place, so later entries still find it by its name. A name no object is at leaves the entry out with the
reason. For example, the object standing at (3008.577, 121.838, 1137.978) turned 45 degrees,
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
by where its centre is (`centre 1524.5 49.9 1375.2 kind 8`) or, in old documents, by its place along the
road (`at 12.5 left out 5 up 1.2 kind 3`). The kind is the face's picture when the name was written: a face
is found by its centre (within 0.6 m) among faces of that kind, and, when none of the kind is there, the face whose centre is
within 5 cm, so an entry after one that changed the face's texture still finds it.
Each entry names the join it is filed under by the first stage (`join = 41`: the road between stages 41 and 42).

**Light shafts.** A *Look of faces (a light shaft)* entry (`[[join.faces_look]]`, kind 25) holds the faces and the
whole look they get: `type_byte` (the face's own picture's type byte: its corner order in the low
three bits, a shaft's bit 8 drawn from both sides), `texture` (the kind of its own picture, 0 for none: a shaft has
none), `over_type_byte` and `over_texture` (the picture over it: the shaft's additive streaks, laid along the face's
height), `switches` (a shaft is not driven on and takes no lamp light) and `opacity`, the picture over's opacity at the
four corners (clear at the foot, three fifths at the top). A course whose table lacks the game's shaft texture gets
it by a *Texture added* entry first. For example, a face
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

**Lamp light.** Lamp light is the light of a night stage's street lamps: a lamp-lit face adds the
stage's two lamp colours to its corners' light by an amount at each corner (see "Lamp light at lit stage ends"
above). A *Lamp light of corners* entry (`[[join.corner_lamp]]`, the fields of a corner light: `to` or
`step`, 0 none to 255 full, and a `[[join.corner_lamp.corner]]` for each face's own corner) gives corners an amount of it. The amount is of the first lamp colour (the
game's lamp-lit faces have the second at none, or next to none; a face newly lit has none of it); a face that was not
lamp lit starts with none at its other corners, a face given some at any corner is lamp
lit, and one left with none at any corner is not. A face drawn from both sides refuses the entry (those bytes are its
back's light). Lamp light shows only at night, on a stage whose look has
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

**Many faces in few entries.** Up to 12 faces (or corners) are named each on its own, as above. More are packed in **runs**: a text that lists faces named the same
way, each as its distance from the one before, as URL-safe base64 (the packing of a sculpt entry). `stage 41 faces
<base64>` lists faces of one stage by their numbers and kinds (two bytes a face that follows another); `made faces
<base64>` lists faces the builder made by their centres in hundredths of a metre and their kinds (about seven bytes
a face of land); `stage 41 corners ..` and `made corners ..` add a byte a face, the corners meant (bit 0 for corner
0 to bit 3 for corner 3). A run is 250 characters at most and an entry holds 12 (its face or corner fields each
hold a name or a run; in the joins text they are the entry's `runs = [".."]` line), so one entry holds some three
hundred faces of land or a thousand of a stage, and four thousand faces of land are about a dozen entries. The
entries that take runs: *Delete faces* (`[[join.hide_faces]]`),
*Texture of faces*, *Switches of faces*, *Picture over faces*, *Light of corners*, *Opacity of the picture over
corners* and *Move corners* (`[[join.move_corners]]` with `by` and the corners: the builder finds every corner before it moves any, so each is named as the course is before the entry). An
entry of many faces is applied whole or not at all: a face that is no longer there refuses it, with the face in the
reason. The edits are applied in the file's
order, so that an entry made after a texture changed names the face by its new picture.

**Entries that cannot apply.** An entry that names a face the builder no longer makes, a corner a face does not
have, or a move past 200 m does not fail the build: it is left out, the rest apply, and `rc2k.log` says which and why
(`race::program_course: <rally>: entry <n> of the rally's document did not apply and was left out: <reason>`). The entries are applied in the order of the document,
each finding its faces in the course the entries before it left.
