# The connected rally, internals

*Category: [Modding](Modding)*

How the largest mod program is made: the road builder of the connected rally (`mods/connected`, a course
builder) and its join editor (a mode of the stage editor). This page is for those who work on that mod or
want to see what a big program does. Writing a program of your own starts at [Mod programs](Mod-programs);
the interfaces this one uses are on [Course builders](Program-course-builders) and
[Editor modes](Program-editor-modes).

## Player-facing features

- **The connected mod has a "Damage" setting** (mod settings: as a stage, a sixth of a stage's wear at each step; a third, which is the default; a half; or full): the car lasts the six stages as it lasts one, or wears faster. The records, replays and saved games of each value are kept apart: [Mods](Mod-rallies-and-cars#drive-a-rally-of-six-drives).
- **A rally may have six stages that are each a course a mod's program builds** (the connected mod's "Connected" rally: six countries, each joined whole, forwards in the simulation and backwards in the arcade, the arcade giving each drive a level of its own, "Connected 1" to "Connected 6", in the reverse order as the game's own rallies are; each stage with its own records and a map of its whole route, built when the stage is chosen if no build is kept): [Mods](Mod-rallies-and-cars#drive-a-rally-of-six-drives).

## The connected rally's builder

`tools/programs/connected_builder/` is the road builder of the connected rally (`rc2k_joined`) as a course builder
program: the input names a rally's stages (the game's course numbers) and the way they are driven, the program reads
their files, the texture info, the object models and the joins file of its mod (`programs/joins.toml`) through `read`,
and answers with one course in which the stages are joined by generated road. It is the same code the game
ran natively: the golden test (`tools/programs/connected_goldens/connected_golden.rs`) builds all six rallies, both ways, natively and in
the program, and the two output blocks are the same bytes. A build takes 36 to 73 s in the interpreter (up to 391 000
million instructions) and
up to 502 MB of the 768 MB; the module is 1.6 MB.

The builder lays each stage's preferences as the loader does, for what the course's looks are made of: the stage's own
file, the source folder's over it, and, for the three stages the game fixes (courses 21, 62 and 54), the cars'
headlight colour set to full white (the game does it when it loads those stages; without it the first Isle of Man
stage's headlights, whose own file gives none, would light nothing in the joined course).

A joined stage is cut at its timed lines. A stage's route runs on before its start line and after its finish line
(some 60 m of run-in and run-out in most stages, up to 290 m in Kielder's), which the game only shows; the stage is
made to look right between the lines. At each end of a stage that a road joins, the route's checkpoints beyond the
line (the first and the last checkpoint the stage marks as timed; a stage with fewer than two keeps its whole route)
are taken out, with the objects within the road's clearance of the part left out, and everything the stage has beyond
the line goes: ground, walls, fences, barriers (a face that crosses the line is cut on it; one with a single corner beyond it is left as a quad and a triangle,
so that no wedge of it is lost). The road begins on the
line. The ends of a rally that no road joins (the first stage's start, the last one's finish) are whole. Inside the
lines nothing of a stage is trimmed.

Besides the course, banks, sections, places and report, the result may carry (all optional, `rc2k_program::built`):
the course's one texture table of up to 1024 entries (`0x0187`), the preferences the race loads (`0x0186`), the object
slots and pictures beyond the stage table's (`0x0188`, `0x0189`), fade sheets (`0x018A`, the game renders
them from its own pictures; the connected rally's builder makes none), the texture info records of the sheets
(`0x018B`), the route's map (`0x018C`) and the
timed places with their stages (`0x018D`). Each is checked as strictly as the rest (numbers against what they number,
the texture table against the faces, sheet rows inside the sheet, map places on the route). The tables of checkpoints
(sections, places) name the route that is driven, the forwards one.

The road's land ends at the road's wall: from the ground's edge to the wall's foot it is one row of faces, one face
across (its picture is laid once over the whole face, as over the floor behind the wall; cut into 8 m faces it was
repeated
too often and made many needless triangles) while the shoulder is no wider than twice the stages' faces (16 m). Wider
than
that, one face would stretch the picture into streaks (a shoulder of 30 m), so it is the fewest equal faces none wider
than
16 m (never narrower than the stages' 8 m), the stations not needed meeting at the wall's foot, each as high as the
stage's
land is at that distance. After the roads and the cut ends are made, a
land corner of the builder's own that lies at the foot of a wall (the road's own, or the stage's wall or fence it
meets) but up to a metre off its height is laid on the foot's line (`rc2k_joined::foot`; the wall never moves, the
stages'
own land is left as the original has it). Without that a thin strip showed between the land and the wall, and the
editor's gaps view marked it in red.

Where the stage's land goes on behind its fence up to a tree wall, the road's land behind its own fence is made in
faces as wide as the stage's (8 m, up to five more stations between the wall and the backdrop), and the backdrop stands
on the height of the stage's tree wall's foot at the join (it eases to the road's own foot as the stage's land does),
not
on the road's wall's foot below it. The stations of that floor stay a face's width apart (the stage's own width at the
join) as the
backdrop closes on the wall, and the ones it has overtaken meet at its foot with no face: squeezed over the narrowing
floor they
would be streaks of the picture, a metre across and eight long. Behind a stage's tree wall (one that is no fence's) the
floor lies from the
first row, before the road's backdrop that stands behind it from the first metre: left out as far as the
stage's own wall
stands, it would leave a hole behind the wall through which the void shows. Where the stage the road is nearer has a dense layer behind its tree wall (`Profile::dense`: the tall one-sided faces, kind without
the two-sided bit, at the wall's place or behind it, at least 7 m tall and at least five of them; their commonest picture
and its variants), the backdrop is the layer's own height of those faces (the variants going round the columns as a
wall's do) with the crown the stage stacks over it at that end (the see-through rows whose foot lies at the top of the
layer's face beside them along the route, within 8 m of route and 6 m of distance, grouped in rows by how far over that top
the foot lies: measured from the route's height alone, a wall on rising land gave two rows of one; none where that end
has none), instead of the wall's own rows stacked over the layer: an end with one row
of tree wall gives one row, an end with two gives two, and across a join a row only one end has is whole for that end's half
of the road and absent after it. The backdrop is the second tree wall: each stage end's tree walls are counted (`tree_walls`: in each 20 m stretch the tall upright faces, grouped by their distance from the road with at most 6 m between neighbours, each group of three or more faces being a wall; a side has two walls when at least 35% of its stretches with a wall have two; the build's look line shows the count), and the backdrop stands only where an end has a second wall (`Profile::back_wall`): where two were counted, and where the one counted is see-through faces (the two-sided kind) with a dense layer found, the two standing too close to count as two (stage 41's finish: without the layer the land beyond shows between the trunks). It is whole for the half of the road that is that end's when only one end has it, and absent when neither has (the first wall, the stage's own, is always built).

The layer's pictures are those lit as its commonest is (the brighter faces' light of each picture within 48 of 255 of the layer's): a stage has more than one kind of opaque tree wall along 1.5 km (stage 42's start has the dark depth of the wood between the trunks, lit 40, and a bright line of pines elsewhere, lit about 170, of the same kind and switches), and a picture of the other kind laid as a variant with the layer's light and flags was a dark pine silhouette with an opaque strip of sky colour over it. A wall's style (its rows, the layer and its crown) is taken from the faces with no second picture over them where there are any: a face with one is where the stage turns one wall into another along the face, and a wall of copies of it showed the other picture all along. A layer with a crown over it is no taller than the first row (the trunks) of the wall before it at that place, the crown standing on it there: the wall's height wanders by the stage's measure and the dark layer showed as a band over a low stretch; the rule holds at both ends of every row laid in such a layer. A layer with no crown (a line of trees of its own) keeps its height.

At a join the backdrop begins 0.5 m behind the wall and opens to its 6 m over 24 m, so that the stage's wall and the two that go on from it meet at one place. Where the stage ends in a fence with its tree wall behind, that wall is carried on behind the road's fence whatever the count: with a second wall it eases to the backdrop's place, without one it comes in to where the fence closes on the road's wall (a metre behind it) and ends there. Where the stage's usual wall is no wall of trees (a hedge, a low wall), that tall wall is another kind of wall than the road's: it goes on behind the road's fence in its own picture, one face as tall as its own faces stand (`Barrier::face`), and ends upright where the fence closes; and such an end has no backdrop at the join (a hedge's picture laid as tall as a wood, or as a backdrop behind the hedge, is a sheet of streaks). Those faces stand where the stage's own land may run on under them, and `over_stage::drop_on_stage_land` leaves them (the feet the road names, `RoadMade::stage_walls`): deleted with the builder's other walls on a stage's land, they left the stage's tree wall ending in the open some 20 m before the road's began (stage 41's finish, the fence's side). Where the backdrop is at least 7 m tall at both ends of a
row no floor, hill or land is made beyond it: it is opaque. A stage end with a tree wall and no dense layer found keeps the
wall's rows for the backdrop and the land beyond it, and the build's log says so on that end's look line.
Behind the one backdrop the land rises in two
stretches that close the view; there
is no second backdrop. The land beyond the backdrop's foot (the 6 m behind it and the two 40 m stretches that rise) is made of large
faces, and a face's picture is stretched over the whole face, which would make those pictures huge. Their pictures are
laid from the world instead: each such face names a texture entry of its own (after the stage's own 256, one for each picture
and tint) whose record, a copy of the picture's own in the game's texture info, is laid from above at the scale that gives
**8 m to a picture** (the stages' land is made of faces 8 m across with one picture over each: measured over the 36
stages, the median side is 7.98 m; every picture is 128 pixels, so 16 pixels a metre) with the picture's own place as its
window, and repeats **mirrored** (each copy flipped against its neighbour on both axes), because a mirrored repeat shows
no seam whatever the picture is where a plain one shows one wherever the picture does not tile, and the stages' land
already shows its pictures turned and flipped (`rc2k_roadkit::land_repeat`, `rc2k_joined::land_pictures`). The faces keep
their corners; a picture that is animated, has no record in the game's info, is laid from the world already, or does not
divide the texture page evenly (the copies of one face and the next would not meet) stays as it was (the build's report
counts the faces of each kind). The faces near the road, the shoulder, the walls and the floor between the wall and the
backdrop are as they were. After the roads are made the builder's land
that the car does not drive on is laid on
the stage's own land (`rc2k_joined::stitch`): land of it that the stage's land covers ends on the stage land's front
edge (a face wholly under it, by the plan and up to 3 m below it, is left out, and a corner under it is moved along the
face's edge to where it enters the stage's land), a point of it that still lies under the stage's land (by the plan,
up to 3 m
below it) is raised to 10 cm under its surface, and a strip of faces is laid between each open edge of the stage's such
land (or of its ground at the edge of what the cut left; an edge a wall stands on is open, a level face covers an
edge, an upright one does not)
and the builder's open edge that runs along it (up to 16 m off on the plan and 3.5 m in height, in up to three
passes so that a strip's own edge is met in turn; a builder's land that laps over the stage's by up to 2 m, with its
edge hanging
above or under the stage's, gets one too, and a strip stopping within a metre of the end of an edge goes on to it; two
edges on one place on the plan but 10 cm or more apart in height, where the builder's edge was moved onto the stage's,
get an upright strip, seen from both sides and not driven on, and a strip with one end like that is laid as two faces,
a flat triangle and an upright one, since the game draws a quad with such an end as a bow-tie and leaves half of it
undrawn), with the stage's edge's
own points on one side. The stage's land is never moved. Without that the road's floor ran on below the stage's land
and its edge was a step with the sky showing through at its ends. Last, a point of the builder's that lies within 2 cm
of another
point of the course (a stage's, which never moves, else the builder's of the lowest number) is given up for it, except
where a face
would fold on itself, and the strips' ends within 2 cm of an end of the edge they lie on are that end: the editor
takes points a
millimetre apart as two places, so points a centimetre apart were several places on one spot.

No two drawn faces of the builder's lie on each other (`rc2k_roadkit::twins`): a face with the same corner places as
another (in any
order) is a twin, which the game draws on the same pixels and which a face's name (its centre) cannot tell from the
other. The
strips are never laid on a face the course already has (a strip that covers no edge, an upright one, met the same open
edge in each of the
three passes and was laid three times: Wales forwards had 40 such groups, 71 faces too many, and the other rallies'
courses 27 to 99 groups), and after the
walls' shade is cut, of two faces of the builder's with the same corners (the later strip, or a face two welded points
made a twin of)
the later is deleted. A face that has collapsed to a line or a point (a merged corner) is drawn as nothing and is
no twin. The stages' own twins (the
original's doubled faces: stage 56 has 552 groups, stage 53 a few) are the stages' data and stay.

The ends of the road's walls meet the stages': after the roads are made, an end of the builder's wall (a tall upright
face, 4 m or more)
that no other wall ends at, and that lies within 4.5 m on the plan and 3 m in height of an end of a stage's wall that
goes on the way back
along it, is moved onto that end (`rc2k_joined::wall_ends`: the wall's points at the end, and a land corner at its
foot, go to the stage's
end, at its foot's height). The road's wall stands on the line the stage's measured at the route's end, not where the
stage's last face
stands, and the two ends lay a metre or three apart, with the sky showing through between them. The stage's wall never
moves.

Where that leaves the road's wall apart from the stage's (the stage's end pieces turn in and stand further in than the
road's wall), `wall_ends::join_walls`
joins them: a road's wall
that starts inside a stage's wall and goes out across it (within 8 m) is cut short at the crossing; the faces of the
road's wall that only
double the stage's wall (both ends within 0.8 m of it, or one end on it and the other within 3 m on a face of 5 m or
less) are left out; a
free end of the road's wall within 3 m of a stage's wall, or within 10 m where the wall's way turns by less than 60
degrees, is laid on the
nearest point of the stage's wall; and a free end of the road's wall within 14 m of a free end of a stage's wall it
goes on from is drawn
out to it; a join that would put the road's wall across the route's line (the road's own or a stage's) is not made.
The stage's walls never move.

Where a stage ends in a fence, the fence runs on from the join and angles out to close on the road's tree wall; the
fence and the tree wall
each keep their own height. The fence's last face ends at the fence's height, the tree wall's first face begins where
the fence closes on
it, upright at its full height (before, the tree wall grew from the fence's height over the whole meeting and its end
slanted down into the
fence); the two share their foot corners only. The same where a tree wall ends in a fence at the second end. The
backdrop behind keeps its
growth, and its tree-top strip (the crown rows) all along, also where the fence stands in front of it.

A stage's walls and fences end at its line, where the road's own walls meet them, and its land beyond
is deleted for the road's land to lie over. Where the road turns away from the end's line its land does not
reach the
stage's walls that stay, and they hung in the air over a hole. After the roads are laid (`rc2k_joined::floating`), the
walls the cut
left in the strip across a joined end (the 12 m before it) that have no land within 2 m of their
foot, from 4 m
under it to 1 m over it, and no wall that stays right under them (a face whose foot lies on the corners of a face
that reaches down under it stands on that one: a tree wall's crowns on its trunks, which went while the trunks
stayed, flat-topped with the sky over them), are deleted. The report counts them.

The road's height runs from the first end's to the second's in an eased curve, and the route a stage ends on may be
climbing: a
road that began level from the end of a 10 % climb made a crest the car jumped from at speed. The road leaves the
first stage
with the grade the route has over its last four checkpoints and arrives at the second with the grade its first four
have (at most
25 %), each easing to the level over 80 m (`road::road_height`), so that the crest is no tighter than a car at about
150 km/h
stays on the road for.

A stage's land is darkened at its corners beside its tree wall (the wall's shadow). Where the road is joined the
stage's walls are cut
off and the road's stand elsewhere, so a stage's land near the join could keep dark corners with no wall beside them,
a band of
shadow across open land. Corners of the stage's land that are shaded (light below 0x80), that lie within 25 m of one
of the road's
walls and have no wall's foot within 3.5 m, are given the light of the brightest corner of their face
(`rc2k_joined::shade`); shade
beside a wall stays. The same shade is laid on the road's own land: a stage's land carries it at the corners that are
the foot of its walls
and fences (seven in ten of those corners are dark, the rest as open land; the corners a metre or more
off the foot are as bright as the open land, and by four metres or so the shade is gone), so the corner of the road's
land at the foot of
every wall of the road's (each side's own: the open land's where the stages have no walls on a side) takes the dark
part of the distribution
measured at the feet of the stage's walls (`sides::FootShade`, a fixed place in it, so that no foot is left bright by
a draw; blended from
the two stages' by how far along the road the row is, eased from the stage's own light beside a join), and one more
station four metres
before the wall's foot lets the shade end where the stage's does. That station is laid only where the land's last
face before the wall is wider than a face of the stages' (8 m): narrower land (a bank between the road and a
fence) is one face across, as the stages lay it, lit from the open land's light to the foot's shade across the
face; the station then lies at the foot. Two faces there showed the land's picture twice over a bank the stage
covers with one, and were slivers where the land is a hand wide.

Last of all, whatever walls the finished course has (the stages' kept ones, the road's, a second row's, those at the
joins), the
builder's land at their feet is shaded the way the stages' is, as a band (`rc2k_joined::shade`, `shade_feet`): the
builder's land faces
(the ground, or the floor behind a wall) have their corners within 4 m of the foot of a tall tree wall or solid wall
(on the plan, at
the foot's level within 1.5 m) darkened: on the foot (0.3 m) to the dark the course has at its feet there (the 35th
percentile of the
dark corners standing on feet within about 200 m, the whole course's where none are near), and in between by the
distance, from that
dark to the corner's own light at 4 m, where that is darker. The stages' own land is left as it is. A land face that
has a corner on
the foot and runs on lit beyond 20 m (open land: a face too wide to have a corner at the fade's end) is cut along the
line 4 m from the
foot, the cut's corners given the face's open light, never into a piece narrower than 1 m; narrower land (the ground
between two rows of
walls, the strips beside one) stays one face whose corners carry the shade, so the faces a document's entries name by
place are not
cut under them; a face a foot crosses with no corner within 3.5 m of it is cut along the foot's line
(faces up to 60 m on a side, at most three cuts to a face, while the course has room for the faces). The build's
report says how many
corners were darkened and faces cut.

**Lamp light at lit stage ends.** A night stage's faces under its street lamps are *lamp lit*: switch bit 4 of the
face, and at each corner two amounts, 0 to 255, of the stage's two lamp colours (bytes 0x28 to 0x2B and 0x2C to 0x2F,
where a face drawn from both sides keeps its back's light and fog instead, so it has no lamp light), added to the
corner's own light at night. The amounts are baked for the place the face stands at, so the faces the builder copies
from a stage leave the bit off; a road leaving a stage's lamp-lit end used to start black against the stage's bright
road. After every other rule (`rc2k_joined::lamp_fade`, `carry`) the builder reads the light across each joined end's
line, a metre into the stage, every half metre up to 60 m either side (of the stage's faces over each place, the one
nearest the end's height, within 15 m; none where the faces there are not lamp lit), and gives each corner of its own
faces within 20 m of the line (`LAMP_FADE_LENGTH`; the faces drawn from both sides left out) the light across from it,
eased out along the road to none at 20 m (all of it at the line and behind it). The amounts are per corner, so the
light fades over the faces with no edge; a face with any is lamp lit. A face near two ends takes the more of each.
Nothing changes at an end whose stage's faces there are not lamp lit. The build's report says how many faces were
given lamp light.

Four more rules keep the road's look close to the stages': the floor behind the road's walls takes the land's own
light (the middle of
the stage's land light at no curvature, eased from the stage's measured light beside a join), where it had the one
flat light of the
land beside the road, which is dark where that land is shaded by trees and left a dark field beside a bright one; the
last row of the
road, which lies over the second stage's first faces, ends the road's own ground where the stage's ground begins under
it (within
half a metre of its surface; none is laid where the stage's lies under all of it), so the two roads do not lie one on
the other; a stage's other pictures of its land lie as patches that fade
out (a vertex of the land draws one, and the faces round it show it as their second picture, opaque at that corner and
clear at the
others) instead of whole faces with hard edges, and a stage's road that alternates between two pictures (those that a
quarter of the
faces under its checkpoints each have) alternates between them on the road too (every picture that 15% of the
checkpoints of a stretch stand on is the road's, never the land's; where each picture is mostly followed by another
and the pictures come round, as a track's ruts drawn over two pictures that only join one another, the road lays them
in that turn, counted from the stage's own face at each join); and the fades of the textures (over
the road's middle for 400 m, and from a stage's own pictures at a join, which are those of the last 150 m of its
route (not the road's where that picture does not follow itself there: a picture between two others, such as a track
narrowing, repeated along the road would show every face's end, so the road keeps its own from the join; and the
land's picture is its own alone where the stage's face blends a second picture across it, clear at some corners and
opaque at others, as a strip fading into the road does: on face beside face of the land it would show every face's
edge), for up to 160 m beyond the first metres the road still eases from the stage's width) are a blend along the road
with no step in it and no picture made for it: a face of the road, the land or an edge strip that has no second
picture of its own shows the nearer stage's picture as its own and the other stage's laid over it as its second
picture, with an opacity at each end of the face that follows the road's length (the renderer blends it across the
face; the other stage's picture is laid on the face as that stage lays it, so it runs along the road as in its own
stage), rising from none to all over the fade; the wheels' surface follows the face's own picture, so it changes at
the fade's middle (at a join it is the road's from the first metre). A face holds two pictures, so a style that
already has a second picture of its own (a blend the stage lays: grass down the middle of a track, a verge fading into
the road) fades in legs: over the first quarter of the fade the first style's second picture fades out over its own,
then the two first pictures fade one into the other, and over the last quarter the last style's second picture fades
in. A face that still cannot show both pictures (the far picture has none, or its corners cannot be laid as the far
stage lays them) changes at once from one picture to the other, and the build's
report counts these faces for each road and `rc2k_joined`'s `time_build` example (`MISSES=1`) lists them with where
they are and why. The wall's pieces are not faded: one kind of wall stands at any place, the nearer stage's. Where a
stage lays the land beside its edge strip in a cycle of pictures (the places of one picture, a face each, in turn
along the route), the land's first face on that side near a join goes on in that cycle in the order the stage has it,
the join's row with the picture before the stage's first and each further row with the one before that, with fewer of
its faces in the cycle (the rest the fade's) as the fade goes on. A fade at a road's finish begins in the stage's own
pictures at the join, as the one at its start does. A row of a wall that has no height at one end (a crown that is
gone from one row to the next) has no face there: such a face would be a triangle with a picture cut and out of its
shape.

The replay's cameras are the faces of two sets of markers (the game gives each checkpoint the nearest camera of each
set, and the
replay's fixed views stand there and look at the car); the stages have them all along their routes and the roads had
none, so the
checkpoints of a road took a camera of a stage far off (the picture zoomed in, with the car lost in a blur), and a
stage's camera
near a join could stand under the road's land (a slanted ground face across the view). After the roads are made
(`rc2k_joined::camera`) both sets are laid along each road as the stages lay theirs (measured on the six rallies'
stages: the first set
every 78 m, 2.5 to 8 m to either side of the route and 1 to 3 m over the land, the second every 118 m on the route and
6 cm over the land),
on the road's ground and off every wall, each seeing the checkpoints it is given (the line to the car is clear of
every face, as each
of the views raises the camera by the bias the game gives it). The same holds for the stages' checkpoints within 150 m
of a road's end:
a checkpoint whose nearest camera is more than 52 m (the first set) or 78 m (the second) away, or cannot see it, is
given a camera of
its own, and a stage's camera that is under the road's land or behind a face the builder made, and for which there is
no place for
another, is deleted. The report counts the cameras laid, those deleted and the checkpoints left with none that
sees them. Both
sets keep to the game's list of 2048 faces (the game drops the rest without a word, and Kielder's stages alone hold
more than that in the first set): a set over it gives up first the cameras no checkpoint looks through, then those the
fewest do.

### The road's ground is the stage's own rows

The pictures of a road's ground (the road, its edge strips, the verge and the land out to the backdrop) are not
worked out from counts of a stage's faces: each stage gives a **strip**, a stretch of its own ground near the join,
row by row (`rc2k_roadkit::strip`). The builder reads each picture's four surfaces from the game's texture kind records
(the ones the wheels use) and takes as the road's surfaces those under at least 15% of the stage's checkpoints; a face
is road, edge (road and land in one picture) or land by that alone, with no list of stages or pictures. The ground
within 60 m of the route is put in rows of 8 m, and a row is clean when its road is of the usual width on both sides,
no face of the road's surface lies beside the road (a lay-by, a side road, a yard), there is ground beyond both
edges, and the route does not bend much. The strip is the clean run of at least 12 rows nearest the end (at most 48,
within 2100 m), cut where it can be so that its first row follows its last with the same picture under the route
(it then goes round with no seam). A row that holds, on the road or within 12 m of its usual edge, a picture that
fewer than 20% of the rows looked at hold (a field beside the road for a few rows, a patch) is taken only where the
stage gives no stretch without such rows. A stage whose road is walled in at its edges all along gives its road alone, and
the land beside it comes from the other stage of the join.

Each face of the road's ground takes the style of the stage's face at the same place across its road, in the row
that comes round to it: the first stage's rows go on from its end in the order driven, the second's lead up to its
start, so each stage's pattern and cycle of pictures run on unbroken. A face of the road's band takes a road or edge
face only and a face of the land a land face only (the nearest of its kind on the same side), so no land lies in a
road picture and no road picture on the land, whatever the two roads' widths; a face wider than the stage's takes the
face that covers the most of it, so a narrow strip's picture is not stretched over a wide verge. The land farther out
(behind the walls, to the backdrop) is the stage's **open land**: the picture most of its land on that side is laid in,
by the metres across over all the rows (its own at that place may be a strip along its road, a wood's floor or a field
behind walls that are not built here). Of a land face only the picture is taken, the rest is the measured land's (a
face the car does not drive on is lit and drawn by other rules). The light is the band's measured one,
not the row's (a row's own may be a tree's shade). The 400 m fade at the road's middle cross-fades the two stages'
strips face by face as before, and the fades at the ends and the cycles of the older method are not used where a
strip was given (they remain for a stage that gives none, which the build's report says: "no strip of its own
ground", with the count of rows by fault). The road's geometry is as before, so the join editor's entries and the
corrections file, which name faces by their place, apply unchanged on top of the strips.

A look that fewer than 15% of a strip's rows have at a place across (a face's picture together with the picture laid
over it: a puddle, a patch, a lone tile of another verge) is a one-off of the stage's and is not replayed: the row
takes the same picture with nothing odd over it where rows enough have that, else the look of the strip at that place
that most of the stage's rows hold (counted over every row looked at, within 2100 m of the end: a strip of a dozen
rows may hold a puddle's picture as often as the plain road's, and by the strip's own count the puddle was laid in
every row a one-off was taken from), from the nearest row that has it. A cycle of pictures (each in 15% of the rows or more) is kept.
A look whose second picture is graded along the road (opaque at one end of the face and clear at the other: how a
stage turns one ground into another, once) is a transition and is treated as a one-off however many rows have it:
laid face beside face it was a band of repeated fades. The row takes a plain look of the rows that have one; where
none has, the look's first picture alone. The open land beyond the rows is the widest look that is no transition.
A side's walls keep the stage's cycle of pictures as the ground does: each row keeps its own wall where it is the
side's usual one (as many faces one over another, about as tall, standing no more than twice as far out as usual), and a
row that has none takes the wall of the nearest row at the same place of the cycle (a line of trees of several
pictures goes on as the stage draws it, not as one picture repeated); each wall's distance is smoothed on its own.
A wall the stage has beside its last row that no copied wall stands for (the stage ends in a wood, its usual rows
have open land) goes on from the line where it stands, in its own pictures, and sinks into the ground at a metre in
three (48 m at most), as the walls handed over at a road's middle do: it does not end as a cut slab. The land beyond the
backdrop, which rises away from the road, begins at a join as the stage's own land lies there and eases into its
rise over the meeting. A face of the road
or of its edge is the band's own kind of face with the band's switches, in the row's picture, turn and second
picture: a row's own kind may be one the game draws by other rules (a face at full light among shaded ones).
`rc2k_joined`'s `transition_probe` example with `AUDIT=1` prints each join's ground as a map of surfaces, and with
`STAGES=21b,54f,43b` builds a course of any stages (a number and `f` or `b` for the way); `FACES="join from to
[reach]"` lists every face beside a stretch of a join's road (its place, kind, pictures, switches, light), `PIC=number`
every face in a picture, `TABLE=1` the course's texture entries and `AT="join metres name"` the two views' camera
lines of a place.

Land more than half a metre clear of the built road's edge never takes a picture the stage lays only as the land
right beside its road while it has other land beyond (`Strip::land_beyond`, `rim_pictures`: a kerb's, with the
road's rim drawn in it): such a face is wide in some rows, and the land farther out took it tile by tile. Nor
does the land that begins at the built road's edge, where the stage's face of that picture lies under the road's
edge strip too and ends within the land's face (a road built wider than the stage's): the strip shows the kerb
already, and the land beside it showed its line a second time. (Where the row has no other land before its wall
the picture stays.)

A land face copied from a row keeps the verge's kind and switches and takes the row's face's whole look
(`pictured`): its picture, the way the picture is turned on the face (the corners' order and the turn bits of the
kind, which go together: with the verge's own turn a kerb's line drawn in a picture ran across the road at the row
lines) and the picture the stage's face lays over it, with its opacities.

Over the road's middle, where the two stages' looks fade into each other, a face's two pictures are the two
stages', so a row's own blend of two of its stage's pictures cannot be shown: there the land and the road's edge
strip take, at each place across, the picture most of the strip's rows lay there (`Strip::usual_land`,
`usual_over`), and not the row's own, whose looks without their blends met in straight seams across the road.
The road itself keeps its rows' pictures, which the stages lay in turn.

The land beside the built road lies before the road's wall, so it takes no face the stage has behind its own
wall of that row (one that begins less than half a metre before the wall: a forest's floor, pictured and lit as
what lies under the trees). A stage with no land before its wall has its road's edge run to the wall, and the
built road's land beyond its own edge strip goes on in the look the stage's edge has at its far side: the picture
laid over it as opaque all over as it is there (snow that fades into a forest's floor is the floor from there
on).

The land's light is drawn from the measure of all the stage's land, but beside the road it is the light of the
road's edge strip, eased into the land's own over 16 m from the strip (`beside_road`): the stages light the land
at the road's side as the road's edge and shade it away from it (a forest's snow is bright at the road and dark
under the trees, and the measure alone laid it flat grey). The edge strip itself is lit across as the stage
lights its own (`Strip::usual_lights`, `edge_slope`: the usual lights of its faces' two sides about the strip's
light, bright where it meets the road and in shade at the trees' feet; one flat light made the snow at a forest
road's side grey), and the land begins in the light of the strip's far side. The floor behind a copied wall is lit as the stage's
own land usually is at that place across (`Strip::usual_light`: the middle one of the rows' land faces' lights
there), by the measure only where the stages gave no rows.

The land's light is worked out at each row line from that line's own stations (`land_lights`): where the wall
stands, how wide the land before it is and how far a station lies from the road differ from line to line (a wall
stands further out at a join). The land before a wall takes the stages' shade at the walls' feet only near the
foot: the foot's light at the foot itself, fading into the open land's over 4 m from it (`foot_shade`,
`FOOT_SHADE_REACH`), so a strip of land a hand wide at a wall's foot is as dark as the foot at all its corners
and the land further from the trees is lit as the stage's open land. The shade is a wall of trees': it is
measured from the foot of the side's first wall taller than a fence (the wall, or the one behind it), and the land
before a fence or a hedge alone takes none.

The road's **edge strip** takes the stage's face that lies at its place, driven on or not (a stage may keep the car
off its verge), and where none lies there the nearest one driven on that is not the road's alone: an edge strip in
the road's own picture was a second lane beside the road. At a join the strip **begins as the face the stage has
beside its road** in its last row (`Strip::end_edge`: the face half a metre beyond the road's edge, whatever its
picture's surface; only where the strip's rows usually have such a face within 1.5 m as wide, since the strip is
laid in the rows' pictures and a last row unlike them, a bank the stage ends at, is no place for those): as wide as that face, up to the stage's wall where the face runs to its foot, and rising as the
stage's land rises there (a bank from the road's edge up to a fence is one face in one picture, as the stage's is;
laid as a level strip with a bank beyond it, the picture lay twice at another scale). It eases to the road's own
level strip as the wall eases to the road's own, and no land is left between the strip and the wall while the
strip reaches it.

The **level ground beyond the edge strip** (out to the profile's ground width) is a face of its own only where the
stage ends a face there: where half its rows or more have a face on that side that ends half a metre or more beyond
the edge strip and no more than a metre beyond the level ground's end (`Strip::has_verge_face`). Else the stage's face
beyond its edge runs on (up a bank, to its wall) and the road's land begins at the edge strip, one face in that
face's picture: cut in two at the level ground's end, a patch picture of the stage's cycle lay twice across, the
far side of the one meeting the near side of the other in a straight seam. The two stages' answers ease into each
other over the road's middle. The join's road is as wide as the stage's road under its
line's checkpoint: only faces the checkpoint stands on are measured (`profile::centre_half`), and a chain marker
whose named ground face the cut removed takes the named face of the nearest checkpoint left
(`course::remap_links`). At each join the look of the stage's **last row** (`Strip::end_style`: mud, a puddle, a
darker road) is laid over the road's first two rows and fades out across them, so the stage's ground does not end
in a straight line. After the points are welded the builder's land is **lit alike where its faces meet**
(`shade::even_lights`): every corner takes the mean light of the builder's corners at its place, or the stage's
own light where a stage's land has a corner there (a joined end's line), so two rows or bands styled on
differently lit faces do not meet in a step, and a stage that ends in the shade goes on in it and comes out of it
over the road's first faces. A strip of land laid from one stage's edge to another (`stitch::lay_on_land`) is not
laid over any driven ground that lies at or below it: it was a roof over the road between two walls' tops.

The open land behind the walls fades too: over the road's middle the first stage's open land has the second's laid
over it with the opacity of the ground's fade (it changed at once at the middle, a straight seam across the view),
and elsewhere the land right behind a wall's foot begins in the picture of the land before the wall and fades
across its one face into the open land's (the second picture opaque at the foot's two corners and clear at the
others), so the two pictures do not meet in a straight seam along a wall that is low or seen through.

### The road's walls are the stage's own rows too

A strip also holds the stage's **walls** beside each of its rows, per side (`Strip::walls`). A face stands when it is
not driven on, leans less than about 24 degrees, rises more than 0.8 m, runs at least 6 m along the route within
30 m of it on one side (a face of 2 m or more counts too where an end of its foot lies within half a metre of
such a face's: a wall's last face, cut short at the stage's line, is still the wall), and runs along the road (its foot moves across the route by at most half of what it runs
along it: a hedge between two fields does not count). The faces of a row within 1.5 m of the nearest one's distance are
one wall, stacked from the lowest up (a face standing in another's height is the same wall drawn twice and is left
out; six faces at the most); the next behind them are the second wall (a wood behind a fence, a hedge's far side); no
more than two are kept. A side has as many walls as most of its rows have (none: the side is open and the wall is made
by the measured rules below), each within 3 m or 35% of the distance and within one and a half times the height most
rows have it at; a row with other walls (a gate, a face longer than a row, a clump of trees, a hedge running off)
or a wall of fewer or more faces one over another than most rows' has (a tree wall whose crowns were not seen)
takes those of the nearest row that has the usual ones, and a wall's distance changes by at most 1.5 m from one row
to the next (also where the rows go round). All faces of one picture along a side take the style of the one lit
as most of them are (one under a lamp or in a tree's shade, replayed, would be a pattern of bright or dark faces).

Where the stage of a road's half gave walls for a side, the road's wall there and the one behind it are copies of
them, row by row with the ground's rows: each face as tall as the stage's own and in its own picture, kind and light,
the stack's faces one on another (a cap stays on its wall), nothing stretched, scaled or eased in height, with no
variants drawn. The wall stands as far out as the stage's (the two stages' distances eased into one another along
the road, and the stage's barrier's distance at the join eased to it over the meeting), and the level ground ends half
a metre before it. A row's faces end as tall as the next row's begin where the same wall goes on (the same stage, as
many walls, the same pictures from the foot up), as the stage's own faces do; where the wall changes (another
picture, the road's middle where the second stage's walls begin) each row's faces keep their own height and the wall
ends upright. At a join the stage's own barrier ends where it ends and the copied wall begins there at once: no fence
is run on. A side with no second wall has no backdrop.

A wall never ends or begins as a cut slab where the two stages meet (`road::lay_sunk_walls`). At the road's middle,
where the copies change from the first stage's to the second's, each stage's walls go on past the change right
behind the other's (0.3 m, leaving the other's line over their first row) and **sink into the ground**: the first
stage's after the change, the second's before it, rising towards it. A sunk face stays whole and upright, as tall as
the stage's own, its top and its foot sloping down together by a metre in three along the road (faster for a wall
taller than 16 m, so that every wall is under the land within 48 m); the picture is neither cut nor squeezed, a line
of trees seems to stand on falling ground, and the taller of the two walls is seen over the other and comes down
behind it. A face whose top is under the land at both ends is not laid. Where the other stage has no wall on that
side, the sinking wall keeps its place across the road and stands on the land as it lies there. At a join each
copied wall taller than a fence (3.5 m) that stands more than a metre over the stage's own tall wall there (its
barrier, or the tree wall behind its fence; none: over the ground) begins as tall as that wall and **rises** the
same way from the place the stage's own wall ends, the side's wall and the one behind it each by its own depth
(`Terrain::risen`): a stage's rows are copied from where its road is usual, and its wall where it ends is often
lower. The stage's own wall counts only where it stands beside the last of the stage's road, its nearest face
there beginning no more than 4 m inwards of the stage's end (`Barrier::short`, `WALL_MEETS`): a wall measured
from faces further in, or from faces beyond the end alone (which the road's ground replaces), is no wall for
the road's to go on from. Nor is the wall of a stage whose gate face at its end (the measure moves the wall
in to the gate) is much lower than the wall itself. A wall no taller than a fence begins
upright, as the stages' do. A wall made by the measured rules (a side whose stage gave no walls in its rows)
**rises** out of the ground the same way (`Terrain::measured_depth`) in the two places it would begin as an
upright slab: at the road's middle, where the other half's walls are copied, and at a join where the stage has
no such wall beside the last of its road. Its faces are whole, lowered by the depth at each row line, and not
laid while their tops are under the land.

A copied wall **goes on from the stage's own** where there is one to go on from (`Terrain::risen`, `WALL_GOES_ON`):
it begins as tall as the tallest wall the stage has at the join within 8 m of its own distance from the road (the
barrier measured there, or what stands beside the stage's last row, `Strip::end_walls`), and out of the ground
only where none stands there; a wall the stage has far behind it is another wall and is not counted. At the join
the copy stands where that wall of the stage stands and eases out to its own distance over the meeting (it eased
from the stage's barrier, which may be another wall: a low one before a wood, and the wood's copy then began as a
slab beside the road while the stage's wood ended cut, 15 m further out). A stage's
own tall wall at its end that no copied wall stands for (**a wood the stage ends in, where its usual rows have a
fence or open land**) is **carried on** (`Terrain::ended`): each wall beside the stage's last row, and each barrier
measured at the join that ends within 48 m of the line, is laid from the join where it stands as far as the road's
middle at its full height and sinks only from there, as a handed-over wall does. A barrier that ends short of
the line comes up out of the ground at the join; it is stacked as the stage stacks a wall of that picture in its
rows (`Strip::stack_like`: the face heights and pictures one over another, never one picture stretched over the
whole height), and is not laid where the rows have no wall of that picture. A stage's tall wall (3.5 m or more)
that the cut left ending on the line with no wall of the builder's within 3 m to go on from it is brought down to
its foot there (`cut::taper_ends`: its corners on the line, the faces stacked on it with them, are laid on the
lowest one), so no wall stands as a slab cut through.

A wall carried on **comes in to the other half's wall of trees**. It begins at the join where the stage has it (a
wood may stand 50 m behind the stage's fence), and where the other half of the road has a wall taller than a fence
(its first wall, else the one behind it; copied or made by the measured rules) the carried wall comes across to
that wall's line, 3 m along the road for each metre across (`JOINED_RUN`; over the whole half of the road where
that is shorter), reaches it at the road's middle and sinks right behind it (`lay_sunk_walls`, `carried_to`).
Ended where it stood, the two walls of trees stood one behind the other with the sky between them. Where the
other half has only a fence or a hedge, or its wall stands further out than the carried one, the carried wall stays
at its distance and sinks there.

A **see-through wall of trees always has a dense layer behind it** (`Strip::back_see_through`): where a side's rows
(or the end's last row) have one wall alone, taller than a fence and drawn from both sides, the stage's dense layer
(its picture, height and crown, as the profile measured them) is stood 6 m behind it as the second wall, on both
sides alike. A wall of trees that is not seen through (7 m or taller, drawn from one side) **has no land behind
it**: the floor and the land beyond it are not laid in the rows where it stands whole (`Terrain::hides`; they are
laid where the wall rises out of the ground at a join, and where the joins file drops the wall). They are left
out only within a stretch of such rows (`Terrain::hides_about`: the row and two on either side): where a stage's
wood changes between kinds of faces from row to row the land lay in strips with the sky between them.

**Every wall the builder lays is drawn from both sides** (`face_toward`), the back lit as the front. A copied wall
wanders as its stage's does, beside a road that does not bend as the stage's did, so a stretch of it may turn its
back to the eye some way up the road: drawn from one side it left holes in the wall, single faces and tops
hanging in the sky.

The land behind an opaque wall is laid all the same wherever the wall **may be seen over**
(`Terrain::seen_over`): in the rows where a wall comes up out of the ground, at the road's two ends (the stage's
own wall there may be lower) and at its middle, with three rows about each.

What a stage has **beside its last row** is looked for out to 60 m from the route (a row's own walls within 30 m):
a wood the stage ends in may stand well back from its road. A tall barrier measured at the join where a few of its
faces stand nearest the road may be measured well inwards of the line and metres off the place the wall has at the
line (a wall that wanders); where a tall wall stands beside the last row within 8 m of such a barrier, the barrier
is that wall (`road::settle_barriers`): it stands where that wall stands and reaches the line, so the road's wall
goes on from it at once, at its full height and at its place, and does not come up out of the ground beside it.

After the walls are laid, their ends are **closed on the real faces** (`wall_ends`): a free end of the builder's
wall (the walls that end there all go on the one way: a wall and the one stood behind it that begin at one place
are one end) is moved onto the end of the stage's wall it continues, laid on a stage's wall it begins beside (on
the wall's own end where it lies within half a metre of it) or drawn out to a stage's free end.

**No gap a car could drive through** is left in the line of walls beside a built road (`barrier_line`). Every
metre along the road, and 16 m into the stages at its two ends, the nearest standing face on each side is looked
for (a face stands where its top is 0.8 m or more over the land: a wall that comes up out of the ground holds
nothing until then). Where that nearest face is suddenly another one, more than 1.5 m nearer or farther, and the
stretch between the two places has nothing standing within 0.9 m of it for 1.8 m or more (a car's width), the
builder's wall that stands at one end of the stretch (the lower one where the builder's stand at both) is laid
across it, its stack of faces standing on the land at full height, drawn and lit from both sides, in pieces no
longer than its own faces: a wood's corner, a fence turned in. A
hole in a line (the line goes out to what stands behind and comes back within 32 m) is closed along the line, not
out to what stands behind. A stretch wider than 24 m is left (a wall that far across the land would be a wall of
its own), and so is a gap between two walls of a stage's own. The build's report counts the gaps closed, and
`transition_probe` with `GAPS=1` lists those left (`SLITS=1`: the ends of the stages' tall walls at the lines with
how far the nearest wall of the builder's stands from each).

A wall that would **come up out of the ground beside something the stage has standing** at the join (a fence, a
barrier that meets the join, a wall beside its last row; within 24 m across of the wall's own place,
`JOINED_MOST`) begins on that thing's end instead, at its full height, and comes to its own place gently along
the road, 3 m along for each metre across (`JOINED_RUN`, `Joined::ease`): the stage's wall is seen to carry on and
draw near (run out over one row it turned a corner at the line and stood as a dark block beside the road). It
goes on from the stage's tall wall where there is one (the nearest; also a tall wall measured at the join that
begins up to 24 m into the stage, a wood behind the fence at the line), else from the low thing. It begins at
that thing's foot (`Strip::end_wall_feet`, a barrier's `foot`: a wall on a bank stands above the road; on the land
at the line for a wall that begins further in), stands on the road's land from there on, and its first face stays
though its end stands on the stage's land. The **land behind a wall begins at a join as the stage's lies there**
(`SideLand::land_across`: the stage's land of every kind that far out, taken to run on between two stretches of measured land,
a fence's foot and the bank behind it) and eases into the road's over the meeting, as the land before the wall
does: level with the wall's foot it lay metres under the stage's bank, with the sky between. A gap left between a stage's fence that ends at the line and the wall
is closed by `barrier_line` with the lower of the two ends' walls, the stage's included: the fence goes on to the
wood as the fence it is, not as a slab of the wood across the land. Two walls that end at one place are one end
(`wall_ends`, `ONE_END`) also where one runs in to it from further out, up to about 75 degrees off the other's
line (a wood's corner at a join): the end is then free to be laid on the stage's wall's end beside it, where a
slit of sky was left between the two. Where a stage's wall has two faces back to back (a wood's wall with a
plain face behind it, drawn from one side and seen only from the land behind), the face seen from the road is
the wall the builder measures (`strip`, `BACK_TO_BACK`); the other stands for a wall only where it stands alone.

The **land behind an opaque wall** is laid wherever a wall stands part of its height in the ground, with three
rows about it: where one comes up at a join and all along the stretch where the one stage's walls are handed
over to the other's at the road's middle (`Terrain::comes_up`), behind a dense layer's backdrop too. Without it
the land ended at the middle as an edge against the sky, seen over the sinking wall, and a stage's objects
beyond a line hung over nothing.

A **dark wall is lit as one** (`stack_lights`): where the lowest faces of a wall's stack are flatly lit and dark
(under 96: a dense layer, the depth of a wood), every row of the stack is lit from that light at the foot and 3
lighter with each metre up, each row beginning as light as the one under it ends. The stages light such a layer
flatly dark and its crown flatly bright, which they hide behind the trunks before it; laid as a backdrop or
sinking at a handover they showed as a dark band under a bright one.

**The seam at a line** (`seam`). The stage's land is cut at its line and the road's land begins there, but the two
are not the same shape: the stage's has kinks (a bank's top) between the places where the road's rows have their
points. Left alone, the sky shows through upright slits under the stage's bank, and the road's land runs a row
past the line over or under the stage's. Two passes at each line, after the land is laid: the builder's points
more than half a metre behind the line that lie over the stage's land (by 3 m at the most) are laid 0.1 m under
it (`seam::sink_behind`); and along every open edge of the stage's land near the line (an edge only one of its
level faces has, facing out of the stage) the builder's land's height is read every half metre, just before the
line, and where the two differ by more than 5 cm (4 m at the most) an upright face in the stage's face's picture
is laid between them, drawn from both sides and not driven on (`seam::close`). An edge of a layer the stage has
lying on its own land (a line painted on the road) gets none. The report counts both.
A face of the builder's sunk behind a line may still lie over the stage's land between its corners, where that
land is hollow (a bank's foot): its corners that may move go further down, 3 m at the most, until the middles of
its triangles and of their sides are under the stage's land too (it was a slab over the stage's road just behind
the line).

**What stands** (`strip::judge`, `profile`): a face is a wall's, a fence's or a hedge's where its normal's
height share is under 0.25 (`STANDING`, `WALL_STEEPNESS`: the stages' walls stand upright or lean a little). A
steeper slope than land lies at that leans more is a hillside or a cliff, the land itself: stood up as a wall
it was a sheet of grass against the sky, tens of metres tall. (An upright bank, the side of a step in the land,
is still taken for a wall; telling it by the land lying on from its top deleted the woods' walls as well, whose
crowns lie the same way.)

**Things that stood beyond a line** (`set_down`): a stage's objects (trees, people) beyond a joined end stay, but
its land there is cut and the road's lies at another height. Before the cut each object standing within 3 m of the
stage's land is noted with its height over it; after the build it is moved to the land that now lies nearest that
height (0.05 .. 12 m away), so nothing floats over the road's land or stands sunk in it.

**The stage's land goes on beyond its own edges near a line** (`outland::extend`). A stage's land ends where its
makers knew the eye would not reach (behind its walls, a little beyond its fences); from a road that comes at the
stage from outside, and from above, the eye sees past those ends, and the land stopped against the sky. After the
roads are laid, every open edge of the stage's land within 200 m behind a joined line (an edge only one level face
has, the stage's own or ground the builder laid wholly behind the line; looking away from the route; with no land
of any kind 1.5 m beyond it; not an edge along a wall's top, which is a hedge's cap or a wood's crown, nor of a
face that lies a metre or more over other land) has land laid on from it straight out across the route, each end of the edge at its
own height, as far as 140 m from the route or to a metre before any land in its way (the stage's own further out,
a road, another stage; looked for every 2 m from the edge's middle and from half a metre within its ends). The
land is made like the builder's land beyond a road's wall on that side (the nearest such face: its picture is
laid from the world at the stages' size, so one face runs out from each edge and the road's land goes on round
the stage's corner); with no such face near, like the face it goes on from, in faces of 8 m. It is not driven on,
takes no lamps' light, and the seams at the line are closed against it as against the stage's own land
(`seam::close`, to 150 m either side). The report counts the faces.

For the two lands to meet at the line, a join's profile also holds the stage's **land of every kind** beside its
end (`SideLand::beyond`: every level face drawn from one side that does not lie along a wall's top, driven on or not, followed outwards from the route
metre by metre at the height nearest the last, a step of more than a metre from one metre to the next passed by (a
hedge's top, a wood's crown; half a metre more for each metre across that had no land); the middle of the
rows 0, 4 and 8 m in). The road's land behind its wall and the land rising beyond begin at a join at those heights
(`SideLand::land_across`), and beyond the stage's farthest land at the height that land ends at
(`SideLand::outermost`), which is where the land laid on lies.

A stage's **own ground right behind its line stays** whatever of the builder's lies under it: the builder's land
runs a row past each line, under the stage's, and the pass that deletes a stage's face lying as a slab over
the builder's land (`over_stage::drop_slabs`) took the stage's verge beside its road's first row where that verge
rises (blue wedges of sky beside the road at the line). Faces within 16 m behind a joined end's line are left.

A hedge's **top** is copied too: a face of the stage that lies (not driven on, not the land's by its picture's
surfaces) from the top of a row's first wall to the top of the wall behind it, within 1.5 m of each and a metre of
the first's top, is the first wall's cap (`Stack::cap`); a side whose rows mostly have one has it beside every row.
The road lays it from the one copied top to the other, where the two are within 2 m in height and the road's own
wall stands (not in the rows the stage's own wall still covers, nor on a wall that rises at a join). Without it a
hedge seen from above was two thin lines.

No face the builder makes keeps the switch bit that adds the stage's lamps' light (4): the lamp bytes of a face
are baked for the place it stands at in its stage (and are the back's light on a two-sided face), so a copy laid
where a look with lamps is drawn (a night stage's) shone at full light.

Where a stage gives no walls for a side (no strip, or the side open in most rows) the wall is made as before from
what the profile measured. Its distance and height wander along the road as the stage's wall does, measured on
the faces in the wall's own pictures alone (its foot's picture, its rows' and their variants): another wall the
stage has elsewhere along its route (a wood where its hedge stops) is not the hedge grown as tall as a wood.
Further: a wall that has no rows of other pictures above its own is at most one and a half times as
tall as its own faces, and the barrier a stage has at a join is as tall as its own faces (a fence's 3.5 m at the
most), whatever stands stacked on them.

## The stages the builder reads

The builder reads each stage's `srclvls/level<NN>/cdat00c` through the host, which gives it the course with the edit
lists of the mods in force applied (a Wales stage another mod edited is built with that edit), the same course a
single-stage race of the stage would load. The stage page says so (`Built with the edits of: ...`), the join editor's
Item panel and status line too. Another mod's edit list therefore changes the connected course and the keys of its
kept build; the connected goldens run with no other mod on and are unchanged
([Course builders](Program-course-builders#the-stages-as-they-will-be-raced)).

## The co-driver's calls

The co-driver calls the whole drive (`rc2k_joined::calls`). A stage's calls are the codes in its route markers' eight
slots ([Course files](Course-files#checkpoints-the-route)); the markers come into the joined course with the stage's
faces, and a stage driven backwards brings its backwards route's markers, so the joined route carries the calls of
the way it is driven. A mod's stage with a `pacenotes.toml` has the file's notes placed on its routes first, by the
same placer the game uses when the stage is driven alone ([Pace notes](Mod-stages#pace-notes)); a file the route
cannot take refuses the build with its direction and note (`stages/<id>/pacenotes.toml: forward note 3: ...`).

What the builder changes, by rule (no stage has a case of its own):

- **Finish calls.** Every stage ends with a call at its finish line ("finish"). Only the drive's last finish is an
  end, so each finish call of the other stages is taken out, wherever it is (most stages say it alone at the line,
  some after a word of the note before, "through gate, finish").
- **Notes cut at a finish.** A note whose end lay in the run-out after the line, which the joined course leaves out,
  is ended where the road begins: it is said as the stage alone says it, and does not swallow the road's first call.
  Its `auto` corner is graded to the road's first link, so it can be a grade off what the stage alone says (two notes
  in the twelve drives).
- **Before a stage's walk.** A stage alone says nothing of its start line's checkpoint and the next (its walk of the
  notes begins two checkpoints after the line); in the joined route the walk runs on through them, so their slots
  are cleared.
- **The roads.** Each road between two stages gets the calls the road kit's finder suggests from its shape (bends as
  `auto` corners the game grades itself, squares, hairpins, crests), placed as a pace file's notes are, from the
  road's third checkpoint to the next stage's start line. The joins file's `road_calls` chooses: `"shape"`, the
  default, or `"none"`, silent from a stage's finish to the next start. The default is `"shape"` because a road of
  a few hundred metres to a few kilometres driven blind at rally speed is where a call helps most, and the finder's
  calls are the ones the stage editor offers for a new stage; most roads are gentle and get none (0 to 5 a drive).
- **Room.** The game's tables hold 4094 notes and 65536 bytes of their words for a course. The stages' own notes
  that do not fit refuse the build (`the stages' co-driver calls are <n> notes and up to <b> bytes of words along the joined route; the game's tables hold 4094 notes and 65536 bytes`); the roads' calls are laid only while
  they fit, and those left out are named in the report. The twelve drives have 358 to 1617 notes (Kielder
  backwards the most) and under 5000 bytes, well within both.

The build's report says what was done: the files placed, the codes cleared, the notes ended at a finish, each road's
calls (what and where, and any left out with why), and the drive's total against the tables' room.

A check (`src/race/pace_notes_check.rs`, `connected_rallies_say_each_stages_calls`, ignored: it needs a game
install) builds the twelve drives and compares, stage by stage, what the co-driver says along the joined course
(`rc2k_core::race::pace_said`) with what the stage says alone: the same notes, in the same order, at the same
checkpoints, the finish calls and the first note's distance word aside. All 72 stage stretches agree, but for the
cut notes' grades above.

One bug of the game showed only here: past checkpoint 12 500 every `auto` corner was graded from that checkpoint
([Fixed bugs](Fixed-bugs)); eight of the twelve drives are longer (Kielder's 22 400 checkpoints).

## The connected rally's join editor

`tools/programs/connected_editor` is the mode `connected:joins` of the connected rally's mod (`mods/connected`),
the join editor of the old debug window made a mode of the stage editor. It is opened from the mod's page on the mods
list (one entry for each way of each drive the mod's builder builds, whichever mod's rally it is: "Joins: Connected:
Wales, forwards"), builds the drive's course with the mod's own builder
(`tools/programs/connected_builder`,
10 to 25 s the first time) and opens the stage editor on it.

**What the builder joins.** Any list of 2 to 64 stages of the game and of mods, in the order the rally file lists them
([Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds); a mod's own connected rally is a worked
example there). A stage of the game is named by its course number in the documents' joins and reports, a stage of a
mod by its id in the documents (`night`; `night#1` the second time the course drives it) and, for the builder's
reports and labels, by 100 and its place in the course (`stage 103`); a join is named by its first stage and runs to the stage after it
in the course. The builder lists the stages first among the course's sources, in the order driven, which is how the
editor knows the order. With no document of hand work yet the builder lays its automatic joins, and the editor opens
on that course and saves the document when the player does.

**Going to a join.** The mode lists the course's joins as its places ([Program editor
modes](Program-editor-modes#places)): "Join 41-42" for each join in the order driven ("Join 41-42 (2)" when the course
takes that join again), seen from the first stage's finish looking 30 m on along the route (`RouteFrame::join_view`),
with the count of the document's entries filed under it (`join_places_of`, as a build applies them). The editor lists
them under "Go to a join" in the Item panel, marks them on its map and goes through them with PageDown and PageUp.

**The documents.** A document belongs to a drive and a way, not to its stages: `programs/joins/<name>.toml` in the
mod's files, which is where the editor saves it for a mod in a folder; for a zipped mod the player's own is kept under `var/mods/connected/documents/`. The name is `document` of the drive's `[course]` in the
rally file with `_fwd` or `_back` added; the six drives of the connected rally name `manx`, `scotland`, `wales`,
`ireland`, `kielder` and `jimclark`, so a document saved as `wales_fwd` is still Wales forwards. A drive with no
`document` gets a name made of its mod, rally and place (`my_tour__three_lands_fwd`). The game gives the list of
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

An entry with only `join` (every entry the documents had before a course could go both ways or come again) is the join
after that stage in the document's way: in a document driven forwards (`_fwd`) `join = 41` is `41 finish -> 42 start`,
in a document driven backwards (`_back`, each stage turned) it is `41 start -> 42 finish`, the join after the stage's
first place in the course. Every saved document reads as it did. The editor writes `join` alone for a course of each stage
once going one way, and the three fields for any other, so that its entries hold wherever the course has the join. An
entry whose `join_ends` the course does not have (a join with other ends) is not done anywhere. In a joins file
(`programs/joins.toml`, the editor's block) a `[[join]]` has the same: `stages = [41, 42]` with `ends = "start_start"`,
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


**The entries the course is built from.** Each is about a stretch of the road beside a stage's end at a join: the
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

**A turn or a scale of a selection.** The stage editor's R (and R then S) moves each corner place of the picked faces
by a distance of its own; the call `MovedEach` (the `MOVE_CORNERS` bit) carries each place and its distance, and the
places of the objects among the picked faces with theirs. The program writes it with the entry kinds a move already
has, as one undo step: a *Move a corner* entry (`[[join.corner]]`) for each corner of a drawn face at each
place, the faces named as the entries before them leave them (as a move of a few places is written), and one for each
object (named by where it stands, its turn kept). So "Build the course again" makes the same turn or scale, and no
new entry kind was needed. A step of more than 2046 corners and objects is refused with the reason.

**The stage editor's tools in the mode.** All of the stage editor's own tools work in a course the mode builds: what a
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

**An object's stance.** The stage editor's lean and size (R then X, Z or S; the Item panel's Lean, Lean heading and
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

**Light shafts.** The Face tool's **Light shaft** (the host edit bit `LOOKS`, call `Looks`) makes *Look of faces (a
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

**Lamp light.** In this mode the Light section also has **Set lamp light** (with its field, 1 to 255) and **Clear
lamp light**, and says what lamp light is and how much the picked corners have (host edit bit `LAMP`, call `LampTo` of
`editor.translate`; 0 clears). Lamp light is the light of a night stage's street lamps: a lamp-lit face adds the
stage's two lamp colours to its corners' light by an amount at each corner (see "Lamp light at lit stage ends"
above). Each makes *Lamp light of corners* entries (`[[join.corner_lamp]]`, the fields of a corner light: `to` or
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

**A selection in few entries.** A command is not held to a number of faces: the mode asks the game about all of them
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
new faces and points after the last). A race builds both phases
in one call from the rally's document, and a build with the entries equals, byte for byte, a build of the same entries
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

