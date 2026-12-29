# Stage editor: roads

*Category: [Modding](Modding)*

The road line of the Lines tool: the stage's road, its heights, the land beside it, its sections and looks, fords, and what Apply does. The tool itself and the other lines are on [Lines, walls and streams](Stage-editor-lines); where roads meet is on [Junctions](Stage-editor-junctions). Part of the manual of the [stage editor](Stage-editor).

## The road line

In a stage made with **New stage** (flat ground, a straight road), press **New line: Road** and lay a line of points. The line is the middle of the stage's road. It lies on the stage's plane and may go beyond the ground the new stage has, which is only a strip. The tool draws the road's edge and the verge's edge along the line.

**Apply makes the whole stage again around the line**: the road and its ground, the route, the gates, the replay cameras and the route map.

### The road, the verges and the ground

- The **road** is laid as faces a few metres long across the whole road, with a **verge** each side and the road's own **ground** beyond, out to 32 m past the verge, at the road's height.
- The pictures are the road and verge pictures of the line's sections and the line's ground picture. Each is any texture of the stage's list, or is taken from the stage with "Take the looks from the stage as it is now" in the Section tab. Taken looks count only ground a car drives on, never a fence's or a wall's faces, and a road's picture is turned to run along the road.

Where there is no room for the full ground, it is narrower:

| Where | What is laid |
| --- | --- |
| The inside of a bend, or two legs of a corner facing each other | The two grounds meet along the line halfway between them, with no face on another and no gap. A bend made by a bend radius has its ground end exactly at the arc's centre. |
| Two roads that do not meet but pass near each other (side by side, or one passing the other's end) | Their grounds meet along the line halfway between the two roads' outer edges (road, kerb and sidewalk). Where the verges themselves would overlap, the verge is cut back to that line. |
| A hairpin (the road coming back beside itself) | The legs' grounds meet halfway between them right up to the bend. The narrow holes this leaves (a slit along that line, the eye at the bend's centre, a strip under a metre wide) are laid with ground at the land's height, so the inside of a hairpin is one surface. Land that a loop of road closes round, wider than 8 m across, stays as it was laid. |

- Two roads whose surfaces (with their sidewalks) come within 0.25 m of each other without a junction are built with their faces overlapping there, and told by a **warning** that names the two roads and how far along each the place is: draw them further apart, or join them.
- Where two such roads are at different heights, the land between them goes from one road's height to the other's with no step (see [Where the land of two roads meets](#where-the-land-of-two-roads-meets)).
- Where the halfway line curves, the two grounds' edges may lie a little over each other; the earlier road's face stays and the other's is cut to what it leaves, so no place has two faces. Beside the end of a road a narrow sliver of the ground may be left open.
- Near a junction the junction's own rules hold (see [Junctions](Stage-editor-junctions)).

### The route

- **Checkpoints** lie about 8 m apart, both ways.
- A **run-up** of seven checkpoints (about 56 m) lies before the start line and a **run-out** of seven after the finish line. A car of a race starts up to seven checkpoints before the start line, as on any stage, and slows down after the finish.
- **Splits** are laid at the spacing set, 14 at most (the game has 16 timed places, with the start and the finish).

**Road ends at its points** (in the main road's settings; ticked for every new road line) says where the road ends:

| The box | The road | The start and finish lines |
| --- | --- | --- |
| Ticked | The road you draw is the whole road, and its ends curve as drawn. The route's first checkpoint is on the first point and its last on the last. | The start line is a run-up's length after the first point and the finish line a run-out's length before the last, unless a point is marked (below). |
| Off | The road goes on straight past the first and last points for the run-up and the run-out. | The start line is on the first point and the finish line on the last. No point can be marked. |

With the box ticked, a point of the main road can be marked **Start line here** or **Finish line here** (the Point tab, with one point chosen). There is one of each on a road: marking another point moves the mark. The view draws the start line across the road in green and the finish line in red where Apply will lay them.

Refused, with the length or the metres to move:

- a line too short: it needs at least 22 checkpoints (176 m), and at least 8 checkpoints between the start and the finish;
- a start line with less than the run-up's length before it, or a finish line with less than the run-out's after it;
- a start line after the finish line;
- a split before the start line or after the finish line.

### The gates

The game's own posts stand each side of the road at the start line, at every split and at the finish line, as on the game's stages: a pair of start posts on the start line, a pair of split posts on each split, and the start pair again on the finish line, turned to face the cars coming to it. Each post stands 0.5 m beyond the road's edge at the road's level, turned along the road.

- The **Gate posts** checkbox of the main road's settings turns them off.
- The posts are the road line's own: Apply lays them again at the timed places, wherever the splits are now.
- A post you moved stays where you put it, and one you deleted is not put back (see [Hand work kept by Apply](#hand-work-kept-by-apply)).
- The stage's table of objects takes a slot for a kind it does not hold, as the New object tool does.

### The replay cameras and the route map

- **Replay cameras** are laid by the rule measured on the game's own stages: a first set every 78 m or so, 2 to 8 m to either side of the route and 1 to 3 m over the land, and a second set every 118 m or so on the route, just over the land. Every camera stands on the stage's ground, off every wall, and sees the checkpoints the replay gives it. A replay camera you placed by hand is kept by Apply as an object is; the road line's own are laid again.
- The **route map** is made in the game's map format at its scale: the route in orange with the start, splits and finish marked. It is saved with the stage as `map.sq` and read in place of the base stage's map while the stage is selected.

## Settings and limits of a road line

Road lines are only for stages made with New stage. On a stage of the game, or a copy of one, a road line is refused with the reason; fences and poles are used there. In a course a mod's program builds, a road line is not applied either.

| Setting | Range |
| --- | --- |
| The road's half width | 0.5 to 10 m (a road 1 to 20 m wide) |
| The verge | 0.5 to 10 m |
| The spacing of the splits | at least 100 m |
| The main road between the start and the finish line | 64 m to 32 km (the checkpoints a stage holds). With *Road ends at its points* ticked (every new road) the line holds the run-up and the run-out too, 112 m more: 176 m to 32.1 km between its points |
| Every point | Inside the stage's world box, 32 km from the origin on either axis. A click or a drag is held inside it; a file with a point outside is refused. |

**Narrow roads.** A road as narrow as 1 m makes a path or a track, as a secondary road or the main road. Junctions of every kind are laid with it. The computer drivers keep to a main road 4 m wide or more: on a narrower one they drive with wheels off it on the straights and wholly off it in the bends, so a main road narrower than 4 m is built with a warning where it begins.

A secondary road may be any length the course can hold: about 40,000 cuts across one road (a cut every 8 m at the most, so about 320 km) and 524,287 faces in all. A road that would need more is refused at once, before it is worked out, naming the road and what it needs.

**A split of its own.** A point of the main road, other than its two ends, may be a split: the **Split here** checkbox in the Item panel and in the point's box makes it a timed place, kept besides the spaced ones.

- The spacing fills the road around the placed splits: a spaced split nearer than 100 m to a placed one is left out.
- A placed split nearer than 100 m to the start, the finish or another placed split is refused, saying how many metres to move it.
- A stage has at most 16 timed places (the start, the splits and the finish).
- The mark is saved with the point (`split = true` in `lines.toml`).

**Refused by Apply**, naming the line and the place: more splits than the game's timed places allow; a route wider than the map's 19.7 km each way; a course with more faces than the game holds.

**Built, with a warning** at the place: a line that bends with a radius smaller than the road's half width plus its verge (9.5 m for a road as it starts), or that comes within about twice that of another part of itself (a hairpin's two arms need about 18 m between them). The verge is narrowed there and the ground is none; a road that crosses itself has faces on faces.

## What Apply does, and undo

- **Building.** The roads are built on a thread of their own, and so is everything after them: the stage laid on the new roads, the new course written, the other lines built again. The editor goes on drawing meanwhile and shows the new stage once, when all of it is made. Apply shows a window "Building the road" with how far it has come, then what it is doing ("laying the stage on the new roads", "writing the new stage", "the other lines built again, 2 of 5"); the build status line of the Item panel says the same. Its Cancel button, or Escape, cancels at any of these steps: nothing is applied then. The preview is built in the background, the panel showing the percentage while the last picture stays.
- **The same everywhere.** The maths is the same on every machine, so a line makes the same stage everywhere, and replays and network races agree.
- **Hand work** is kept (see [Hand work kept by Apply](#hand-work-kept-by-apply)).
- **The other lines are built again** on the new ground by the same Apply (walls, fences, poles, streams), in the order they were last built, then those never built. A line built after another can so stand on what it made (a fence on a stream's banks). A line that cannot be built on the new ground (its ground is gone, say) is not lost: it stays a line, unbuilt, and the message names it in red with the reason ("NOT BUILT AGAIN, kept as lines: ..."), in the Messages window too.
- **Save** keeps the lines with the stage (`stage_lines`) and writes `map.sq` beside the course.

**Apply is one undo step.** Ctrl+Z gives back the stage as it was before the Apply, with all its edits and the lines as they were. Further Ctrl+Z undo the edits made before the Apply one by one; Ctrl+Y does them again and then the Apply.

The stages kept for this take memory, since each is a whole stage with its history of edits. The editor keeps up to 256 MB of them and then lets the oldest go, saying in the message line and in the road line's panel how many Applies cannot be taken back. The Apply just made can always be taken back.

## How the pictures lie against the road: Picture turn

The verge, the sidewalk and the ground beside a road lie as the game's own stages lay their verge: each face's picture has its right along the road and its edge on the road's side, on both sides of the road and round every bend.

A **Picture turn** changes that for a stretch of road. There is one for the verge, the sidewalk, the ground and the kerb's face each:

| Turn | How the picture lies |
| --- | --- |
| **along** (the default) | Its right along the road. |
| **across** | Turned a quarter, its right across the road. |
| **along mirrored** | As along, reversed along the road. |
| **across mirrored** | As across, reversed. |

The kerb's default lays its picture upright with its edge on the road.

Where to set it:

- in the Item panel's Section tab, in the turn row of each band (section 1 is the whole line's until another section starts: **Start a section here**);
- in the box at the chosen point, under a "Picture turn" header.

Setting a turn at a point starts a section there from the road as it is just before. The turn holds from that point to the next section that sets another. The faces of a junction in the stretch follow it.

The turns are saved with the line: `turns` of the section, with `verge`, `sidewalk`, `ground` and `kerb`, each `along`, `across`, `along_mirrored` or `across_mirrored` (left out: along).

**At a junction** the faces are laid the same way:

- The bands round a rounded corner are rings of faces, each with its picture's edge on the nearest piece of the road's edge; the ground beyond them is a fan from the corner.
- The pieces a junction cuts a road's verge and ground into keep the turn of the face they were cut from. The picture is laid over each face's own corners, so a small or odd-shaped face shows the whole picture squeezed into it, as at the game's own junctions.
- The road pieces a junction cuts (where one road's faces end on another's edge, as in the throat of a fork) are laid again as a ladder of four-cornered faces between rungs across the road, so the road's picture runs along the road there and no crack opens. Where no ladder fits, the pieces are laid as well-shaped triangles.

## Bends: the bend radius

A road line always **curves smoothly through its points**. (*Corners* and *Curves*, which are for fences and poles, are not shown for a road line.)

To make a corner, or a bend of a set shape, choose the point and give it a **Bend radius** in the Item panel. The slider goes to 100 m; Ctrl+click it to type a number, which may be larger; 0 is none.

The road then runs straight from the point before to where an arc of that radius touches the line, round the arc, and straight on to the point after. The point itself stays where it was: it is the corner the arc rounds. So a 90 degree corner is two straights and an arc.

| Rule | |
| --- | --- |
| Least radius | The road's half width plus 1 m (5 m for the defaults; the panel states it). A smaller one is built, with the inner edge squeezed, and told by a warning at the point. |
| Room needed | A straight of the arc's tangent length (the radius times the tangent of half the turn) each side of the point. The refusal states what is missing. Two bends next to each other share the straight between them. |
| Inside a tight bend | The verge ends, and the ground is none, where the grounds of the two legs meet, as at a street corner of the game's stages. The inner kerb corner keeps a small arc and no face lies on another. |
| A hairpin | Needs more room: its ground between the legs may show a gap at the least radius. |

The bend radius is saved in the line's document (`radius` of the point, in millimetres).

## Choosing a line

A click on a point or the curve of any line chooses that line (and the point), whichever line was edited last. So does its row in the [outliner](Stage-editor-windows#the-outliner) (F4). A box over empty ground chooses the points of the first line with some in it.

## Heights

A road line is flat unless its points fix heights. The stage's flat ground is 10 m.

To fix a point's height, choose the point (or several) and do one of these:

- type a **Fixed height (m)** in the Item panel;
- hold **Alt** or **Ctrl** and drag the point up or down (a drag without the key moves it along the ground);
- grab it with **G** and then **Y**;
- drag its square in **Height along the road (side-on)** (below).

"Clear height" lets go of a fixed height.

What the view shows, before Apply and in every view:

- The line's curve and its points are drawn at the height the road will be built at, with a stem from the ground to each point and its height. The ground's own line is drawn faint beneath. All of it follows a drag, a grab or a typed height.
- A point that fixes no height stands at the height the slope gives it, labelled "(slope)". The Item panel says "Height: ... (follows the slope)" and has a **Fix at** button.

**Height along the road (side-on)**, in the Item panel's point block, is a small strip with the road's height from its start (left) to its end (right):

| On the strip | Means |
| --- | --- |
| A square | A point that fixes a height (the chosen point's is red). Drag it up or down to change the height (one undo step); click to choose the point. |
| A bar under the strip | A bump's reach. |
| A small circle | A point that fixes no height, at the height the road works out for it. Click to choose it. |

### Bumps and slopes

A fixed height is one of two kinds, chosen for each point with the **Part of the road's long slope** checkbox (in the Item panel and in the point's box).

**A bump** (the box off; what a newly fixed height is) lifts or sinks the road at the point and eases back to the height the road would have without it.

- It eases over its **reach** each side: **Reach before (m)** and **Reach after (m)**, 30 m each unless set, 1 to 1000 m. The road beyond the reach is as it was. So fixing one point at 12 m makes a local hump, not a road that climbs from the start to it.
- Bump points **next to each other** (no point between them that fixes nothing or slopes) make **one raised stretch**: the road runs smoothly from one to the next however far apart they are, and eases back at the stretch's ends. A box of points lifted together with G Y is a raised stretch.
- Where one stretch's reach runs into the next stretch's, the road runs smoothly from the one to the other. Overlapping bumps are never added up: the road never goes higher than the highest bump or lower than the lowest.
- A bump at an end of the line eases only inward.
- A point put into a road line between two bump points takes the height the road has there, as a bump of the same stretch.

**A slope** (the box on) runs the road smoothly through its height to the next points that fix one.

- Between two slope points the height is a smooth curve, level at every crest and dip, that never overshoots. A 15 m climb followed by a dip is a hill and a valley without kinks.
- The main road's first and last points are at the flat ground (10 m) unless they slope to a height, so one slope point lifts the whole road between the line's ends.
- A secondary road's end with no height of its own is not held to the flat ground: the road runs level to it from its nearest point that fixes a height. A side road made from a point starts at the road's height there.
- The bumps lie over this curve.

Before the first point and after the last the road is level (the run-up and the run-out). A line with no heights is flat.

### What follows the heights, and the limits

- The road and its verge are level across. The land beyond follows the road (see [The land beside the roads](#the-land-beside-the-roads)), and so do the route, the replay cameras and the map.
- **A road may climb or fall at any grade**: the road, verges, sidewalks and junctions are built the same at 50%, 100% or 500%. Whether the car can climb it is yours to judge.
- A road's heights go as far as the stage's world box, 32 km up or down, which is the limit of the course's format. The camera and the sky were not tried that high.
- Two points that fix different heights at the very same place along the road are refused (a road's height cannot step). The message gives both points and heights: move one a little along the road.
- A road passing over another is not meant: two parts of road that come near each other at different heights have their grounds meet at one height each.

**A junction on a road that is not level.** A junction stands on a road at any height and at any grade (see [A junction on a slope](Stage-editor-junctions#a-junction-on-a-slope) and [Forks](Stage-editor-junctions#forks)). 

## The land beside the roads

The land beside every road, main and secondary, at junctions too, is one surface with the roads. Each side of each section of a road has its own land, set in the Section tab with **Land on the right** and **Land on the left**:

| The side's land | What it does |
| --- | --- |
| **follows the road** (what a section has unless you choose otherwise) | Keeps the height of the road's edge (the verge's edge, or the sidewalk's top) straight out to the side's **Land width**, however the road climbs or falls. A road raised 25 m runs along a shelf of land at its own height, not on a hill down to the flat ground. |
| **set height** | Goes from the road's edge to a height you give: see [A side set to a height](#a-side-set-to-a-height). |

The **Land width** is 1 to 200 m from the verge's edge, 48 m unless you type another. The land **ends there** in an open edge, in the air or under the flat ground, with no slope down to the flat height and nothing laid beyond, as a stage's land may end where the player does not see it.

**The flat ground** is the stage's floor. A stage with no road lines is all flat ground, and past the end of every road's land the flat ground is what lies there. Land is laid only where a road's land reaches and stands off the flat height.

### How the land is laid

- Each road lays its own ground as wide as its section says (narrower where a bend or another road leaves less room), in faces no wider than 16 m across where the land is not flat. A flat road keeps its two faces each side.
- Past the roads' ground the land is laid in squares of 16 m (halved, down to 4 m, where the land bends more than half a metre off a square's two triangles), out to the sides' Land widths. The places the roads' faces cover are cut out of the squares, so the land fills between roads near each other, beyond a road's end and round a junction, and meets every road's face along its edge at that face's height: no step, no slit.
- Each square takes the ground picture of the road whose ground is nearest, and every piece cut from it shows its part of that picture, so the picture runs on across the pieces.
- The land is worked out the same on every machine.

### Where the land of two roads meets

Two legs of one road (a hairpin) count as two roads here.

- Where the land of two roads overlaps it is **one surface**: the land is the one whose road's edge is nearer, and the two blend where the distances to their roads' edges differ by less than 16 m. So a road high above another never lays its land over the lower one, and the land between them goes from one height to the other with no step, never above the higher nor below the lower.
- Where roads at very different heights lie near each other, the land between them is as steep as the 16 m blend makes it. Give the sides a shorter Land width there to have the lands end in the air instead.
- Between two roads farther apart than their two Land widths, the land of each ends open short of the other and what is under it shows through. Give those sections a wider Land width to close the gap.
- **Past a road's end** the land goes on round the end at the road's height out to the Land width, the two sides blending into each other. At a junction the road met is the nearer one over its own land, so the ending road's land does not lie across it.

### Land set at a point

A chosen point's **Land set here** (the Point tab) changes the land from that point on. The settings ease straight to the next point that sets them; a point before the first that sets them has the first's, one after the last the last's.

| Setting | What it is |
| --- | --- |
| **Curve** | The shape of the slope of a side *set to a height*, from the road's edge to its height: *smooth* (the default: level at both ends), *even slope*, *steep, then flat* (a bank with a long foot) or *flat, then steep* (a shelf by the road). A side that follows the road has no slope. |
| **Land at the edge (m)** | -20 to 20 m: the land's height at the verge's edge over the road's (negative: a ditch beside the road). A side that follows the road holds that height out to its Land width; a set side's slope starts from it. |

Each change is one step for Ctrl+Z and kept in the lines file (`land` on the point).

The ground of a ford keeps its banks (the water's edge is on them). Sculpted ground and hand work are kept through Apply: the sculpted height over what the lines laid is laid on the new land.

## A side set to a height

In the Section tab, **Land on the right** or **Land on the left** with *set height* makes cuttings, embankments and roads along a hillside.

The land on that side goes from the road's height at the verge's edge to the height you give, over the **Slope width**, and holds that height out to the **Land width**, where it ends in an open edge.

| Setting | Range | To start with | Notes |
| --- | --- | --- | --- |
| Slope width | 1 to 200 m | 12 m | The slope's shape is the points' **Curve** (smooth unless a point says otherwise). |
| Land width | 1 to 200 m from the verge's edge | 48 m | Never less than the Slope width: typing one past the other moves the other with it. |

The height is one of two kinds:

| Kind | The number | Example |
| --- | --- | --- |
| **over the road** | Metres above the road where the land is, -100 to 100 m (negative: below it). The land follows the road up and down. | +6 m on both sides is a cutting 6 m deep all along a climbing road; -6 m on both an embankment; +6 m on the left and -6 m on the right a road cut into a hillside. 0 m is land that follows the road. |
| **a fixed level** | A level of the stage, on the scale of the points' heights (the flat ground is at 10 m). The land keeps it however the road climbs. | A road that climbs out of a hollow between banks of one height. |

Changing the kind keeps the number as the same height beside a road at the flat ground's height (6 m over the road becomes the level 16 m).

How a set side meets what is around it:

- **Where the next section sets another height** (or follows the road), the height, the slope width and the land width ease from one section's to the other's along the road, over 12 m from the section's start (less where the next section starts sooner). The land has no step where a section changes.
- **Past the road's end** the held height goes on round the end, the two sides blending into each other.
- **Another road's land**: as for any land, the nearer road's wins and the two blend over 16 m (see [Where the land of two roads meets](#where-the-land-of-two-roads-meets)). At a junction of a road in a cutting and a road on an embankment the land goes from one to the other with no step. Past the end of a side's land its height still counts for 40 m, less and less, so another road's land laid there goes over to its own smoothly. Where two set sides meet, the land between them stays within the heights those sides go through.
- **The verge, sidewalks, junctions, fords and streams** are met as the land that follows the road meets them.
- A point's **Land at the edge** lifts or lowers the land at the verge's edge.

The open edge follows the squares of the land (it lies within a square, at most 16 m, past the Land width). The road's own ground is laid whole however short the Land width is, and its first row of faces ends at the Slope width (where the ground is wide enough, and never nearer the verge than 1 m), so the top of a bank or the foot of an embankment lies on a row of faces. A finer [Land face size](#land-face-size) shapes the slope more closely.

Each change is one step for Ctrl+Z and kept in the lines file (`land_right`, `land_left` in the section; see [Line files](Line-files)).

## Land face size

The land is laid in faces about 16 m across, and the Sculpt tool (its Bumps too) only moves the land's points, so nothing smaller than a face can be shaped.

**Land face size** (the main road's Line tab; it is the stage's setting) lays the land finer: **16 m** (what a stage has until you choose another), **8, 4, 2 or 1 m**.

- At a finer size every face of each road's own ground is cut into pieces no larger than the size, level land too.
- The land past it is laid in squares of the size out to the **Finer land reach** past the roads' edges; past the reach it is laid at 16 m, and the two sizes join with no gap.
- The picture is not changed: each piece shows its part of the face's picture (which repeats every 16 m). Only the land's shape can change; the collision follows the faces.
- Sculpted and bumped land is carried through an Apply at any size, onto a finer grid or back to a coarser one.

**Finer land reach** is 0 to 200 m (200 m is all the land). Unless set, it goes by the size, and the panel shows the one in force:

| Face size | Reach unless set |
| --- | --- |
| 8 m, 4 m | 50 m |
| 2 m | 20 m |
| 1 m | 10 m |

A reach you set is kept as set, and only a set reach is written to the lines file.

Edges are kept where they must be:

- An edge the ground shares with a road, a verge or a sidewalk keeps its two ends, so nothing lies on the road's edge. The first row of the ground beside a verge fans from the verge's two corners to the finer points beyond.
- An edge that another road's ground already meets with points of its own is cut at those points, so the two meet.
- A face of ground thinner than 25 cm (a sliver, as at a road's end) is cut only at such points.

**The cost.** The faces grow about four times at each halving. A short stage of one road with a junction makes about 5,200 faces at 16 m, 7,600 at 8 m, 18,000 at 4 m, 57,000 at 2 m and 211,000 at 1 m.

Apply tells three counts and refuses a stage past any of them, with the reason (choose a larger size or a shorter reach):

| Count | Room |
| --- | --- |
| The stage's faces | 524,287 |
| The course's size | 64 MB for a mod's course (the game's own stages have 15 MB) |
| The most faces in one view | 65,536 |

The faces in one view are counted every 8 m along each road: the faces of all the cells (32 m squares) a view there may gather, as far as the stage's draw distance reaches, and a cell more each way for the camera. Apply tells the most with its place ("most faces in one view: N of 65,536, at Main road line 1, 412 m along it"). The count takes every face of those cells, where the race leaves out the cells behind the view, so a stage near the room may be refused that would have raced.

## A picture over the road, the verge, the sidewalk and the ground, and how it fades

Each strip of a section (the road, the verge, the sidewalk's top) may carry a **picture over** its own. It is the face's second picture, the one the Face tool's "Face's over it" gives, and it is laid the way the face's own is. The ground has no picture over of its own choosing here, but it has the fade (its picture is the line's).

A **fade** blends the picture in across the strip's width:

| Setting | Range | Meaning |
| --- | --- | --- |
| Opacity near the road | 0 to 255 | How much of the picture shows at the strip's edge nearer the road: 0 is clear, 255 the whole picture. For the road itself, "near" is the driver's left edge. |
| Opacity far from the road | 0 to 255 | The same at the strip's other edge. |

- A strip with a picture over and no fade shows it whole (255 and 255).
- A new sidewalk starts as the game's town sidewalks are: grass over the top, fading from nothing at the kerb to 144 at the outer edge. The verge beside it has the same grass fading from 255 beside the sidewalk to nothing at its outer edge.
- **Take the looks from the stage as it is now** also takes the picture the stage lays over its verge beside the road, and its fade, where the faces that touch the road have one.
- A junction's faces carry the pictures over their strips with the opacity half way across the fade. Pieces cut from a face keep the opacity their corners would have had.

The pictures and fades are saved in the line's document: the strip's look has `second_texture`, and a section's `fades` have `road`, `verge`, `sidewalk` and `ground`, each with `inner` and `outer` (see [Line files](Line-files)).

## Sections: the road changing along the line

Every look of a road line belongs to a **section**: a stretch of the road from one point to the next point that starts a section. Every road line has a first section at its point 1, made with the line; it cannot be deleted.

**Right and left** in a section (the ground, the land, the sidewalks and their own sides when they differ) are the sides of a driver going along the line **from point 1 towards its last point**: the side the orange **Right** arrow of the Point box's junction row points to. Lines tied to a road (walls along roads) and the Sculpt tool's road bumps count their sides the same way.

**The Section tab** of the Item panel is the one place for the looks, and for the ready-made road looks. What it shows depends on what is chosen:

| Chosen | The Section tab shows |
| --- | --- |
| A point where a section starts | That section, with **Take the looks from the stage as it is now** (the stage's road and verge pictures for the section, its ground picture for the line). |
| A point where none starts | Which section the point is in, and **Start a section here**. |
| No point, or several | The list of the line's sections. A click chooses the section's point. |

"Start a section here" (in the Point tab too) copies what is in force at the point; "Delete the section" deletes it.

From its point on, until the next section, the road has the section's settings:

| Setting | Range | Notes |
| --- | --- | --- |
| Road look, verge look | | The pictures of the road and the verge. |
| Half width, verge width | | |
| Ground on the right, on the left | 0 to 48 m (32 m unless set) | The road's own ground beside the verge, at the road's height; 0 is none. It eases over the same run as the widths. |
| Sidewalks | none, left, right or both | As a driver sees the road. |
| Kerb height | 0.02 to 0.4 m | |
| Sidewalk width | 0.5 to 8 m | |
| Sidewalk picture | | The flat top. |
| Kerb picture | | The upright side. It is the sidewalk's picture until one is chosen; **As the top** goes back to that. |

A new sidewalk starts with the pictures of the game's town sidewalks. A stage whose texture list lacks them has them added (as "Add texture" does); if they cannot be added the sidewalk has no picture and the Item panel says so.

The ground's picture and the splits stay the line's.

## The Line tab

The Line tab holds only what is the whole line's:

- the main road's settings: **Reverse the race direction**, *Road ends at its points*, **Splits every** (240 m at first), the gates, and laying the stage again;
- the length: "Between the start and the finish: N m, M checkpoints";
- on a secondary road, **Make this the main road**;
- the **Land face size**;
- the preview;
- a button **The looks of section 1**, which opens the Section tab on point 1.

Where the other settings are:

| Setting | Where |
| --- | --- |
| Looks, widths, sidewalks, the picture blend | The Section tab (each section's). |
| **Kerb radius**, **Junction blend** | The Point tab of the line's first and last points (each end's). |
| The **ground's picture** | Every section's Ground band. It is the whole line's: changing it in one section changes it for the line. Sections set the ground's widths, fade and turn. Apply also lays the stage's land round the main road with it. |

## Blending a change of picture

Where a section gives the road, the verge or a sidewalk's top a different picture from the section before (tarmac to gravel, say), the change can fade in instead of cutting.

1. Choose the point where the later section starts (section 2 or later; section 1 has nothing before it, so its box is greyed).
2. In the Section tab tick **Blend into this section**.
3. Set the **Blend length (m)**: 0.5 to 40 m, 6 m at first.

The faces in the blend length before the section's start show the new picture over their own, with more of it at each cut across the road: none at the blend's start, all of it where the section starts. The faces after the start have the new picture as their own.

- Apply puts a cut across the road where the blend begins.
- The blend stops at the start of the section before when that is nearer than the length.
- A face that already has a picture over its own keeps it and is not blended.
- The ground has no blend (its picture is the line's).
- Each section has its own setting, so one change can fade over 20 m and the next cut.
- Reversing a road moves each blend to the same change of sections.

The setting is saved as `blend` of the section in the lines file ([Line files](Line-files)).

## The Item panel's looks by band

A section's looks are grouped by **band**, each under a small header that folds: **Road**, **Verge**, **Sidewalk** (in a section that has sidewalks) and **Ground** (the line's picture, with the section's fade and turn of it). Whether a band is open is kept between sessions (`bands_open` in `var/rc2k_editor_ui.toml`).

Each band is a table with the label on the left and the control on the right:

| Row | Holds |
| --- | --- |
| **Texture** | The picture, **Pick...**, the number. |
| **Picture over** | The same, with **No picture over**, and the **Opacity near** and **Opacity far** sliders when there is one. |
| **Picture turn** | The list of turns. |

The Road band also has **Edges drawn in the picture**, **left** and **right**: how much of the picture's width, in percent, is an edge drawn in it (grass, dirt, a painted line). The editor measures them from the picture, together with the loose stones beside the grass. They matter only at junctions, see [Roads with an edge drawn in their picture](Stage-editor-junctions#roads-with-an-edge-drawn-in-their-picture). Type another number where the measure is wrong (0 to 40; 0 for no drawn edge); choosing another picture measures again. A picture that cannot be read is laid as one with no drawn edge, and Apply warns of it with the road and the texture.

The Sidewalk band adds **Kerb height**, **Width**, **Top texture**, **Top turn**, **Kerb texture** (and **As the top**), **Kerb turn** and **Kerb angle**.

## A run of pictures along the road (the Road run band)

A section's road may lay **several pictures one after another** along it. The **Road run** band, under the section's Road band, lists the run: the road's own picture first (the Road band's Texture), then the others.

| Control | What it does |
| --- | --- |
| **The chosen texture** | Adds the texture chosen in the Textures window at the end of the run. |
| The number of a picture | Typed or changed like any texture number. |
| **Up**, **Down**, **Delete** | Move a picture in the run or take it out. |
| **From faces** | Takes the run from faces picked with the Move tool (below). |

- A run has **1 to 8 pictures** (the game's own dirt roads repeat patterns of up to eight faces).
- The road's faces are counted from the section's start: the first has the first picture, the second the second, and so on, round again after the last. Only the road's faces count, not the verge's or the sidewalk's. A later section starts its own run from its first picture.
- Every picture is laid with the road's picture turn, so the pieces of one picture meet end to end.
- A junction's middle that shows this road's picture takes the first picture of the run.

**From faces** reads a row of road faces picked one after another along one road: one round of the pattern, eight at most. They are read in order along the road (the way the stage's route goes, else from the end with the smaller x), with the turn that lays their pictures along the road. Faces that are not one row, or whose pictures lie in different turns, are refused with the reason.

What Apply keeps of hand work is the same with a run: the new faces are in the same places, and a face you changed by hand keeps its change (see [Hand work kept by Apply](#hand-work-kept-by-apply)).

## Road presets

Under the run's rows, **Road looks** keeps runs by name, as the wall looks do. Each look is a row of its pictures in order. Click one to lay it on the section: the road's own picture, the run, and the turn the look says.

There are three lists, and one more for each mod in force that brings road looks ("From the mod ...": [Presets a mod ships](Stage-editor-lines#presets-a-mod-ships)).

**Favourites**: seven hand-picked runs of the game's.

| Look | What it is |
| --- | --- |
| Dirt road, Curraghs | Eight faces to a round: a dirt road with grass beside its tracks. |
| Dirt road, two pieces | The same dirt road in pairs of pieces. |
| Dirt ruts and grass strip | |
| Pale tarmac, dashed line | |
| Grey tarmac, dashed line | |
| Snow tracks | |
| Tarmac, painted lettering | |

**From the game's stages**: every look the game's own stages lay along their roads, read from your install the first time a list of road looks is shown (the program brings none of them).

- They are listed under the region of the stage's rally: **Wales**, **England**, **Scotland**, **Scottish Borders**, **Northern Ireland** and **Isle of Man**, each a header to open with its count.
- A look is named by the first stage that lays it, by its surface and, for a pattern, by its pieces: "Clocaenog Mid, gravel", "Hafren, snow gravel, 3 pieces". A second look of the same words has a number after them.
- Hover a look for how many faces of the game's routes it covers and the stages it is in.
- Each look carries the picture turn most of its faces have.
- While the stages are read the list says "reading the game's stages..." and the editor goes on working. The looks are kept in `var/rc2k_game_road_looks.toml` and made again when the game's stage or texture files change; deleting the file is harmless. A stage the install lacks is left out.

How they are found: the faces the route of each stage stands on are read in order and cut into the runs their pictures make. A look is a pattern of two to eight pieces that goes round at least three times, or one picture over 24 faces or more. The same pictures in the same order are one look, whichever stages lay it and whichever piece a stretch starts at. A run with a see-through picture or with water (a ford, a splash) is left out, and a look that is a favourite is left to the favourites.

**Yours**: the looks you saved. Type a name and press **From this road** (the section's run as it is) or **From picked faces**. Each has **Rename** and **Delete** (asked first).

A look names its pictures as the wall looks do (see [What a look holds, and its pictures](Stage-editor-lines#what-a-look-holds-and-its-pictures)): `game:<number>`, or `added:<mod>/<picture>` for a picture a mod adds. A stage's own picture file cannot be kept; the refusal gives the reason and the way out. Laying a look finds the stage's textures for its pictures or adds them (in a stage of a mod), or is refused, naming the mod or the picture. Another picture is never used in its place.

Yours are kept in `var/rc2k_road_presets.toml`: `format = 1`, at most 256 looks and 1 MB, a name of at most 40 characters.

<!-- example: road_presets -->
```toml
format = 1

[[preset]]
name = "Dirt road (Curraghs)"
order = 1                     # how every picture lies on a face, 0 to 7; left out: the section's own
pictures = [                  # 1 to 8, in order along the road; a picture as in the wall presets
  { texture = "game:2785" },
  { texture = "game:2788" },
  { texture = "game:2788" },
  { texture = "game:2788" },
  { texture = "game:2788" },
  { texture = "game:2789" },
  { texture = "game:2788" },
  { texture = "game:2788" },
]

[[preset]]
name = "Gravel and sand"      # a mod's own pictures go by their ids
pictures = [{ texture = "added:sample_mod/gravel" }, { texture = "added:sample_mod/sand" }]
```

A file that cannot be read (another format, an unknown key, a name twice, an order over 7, more than 8 pictures, a picture that is no picture) is left as it is and named in the panel; nothing is written over it.

## Sides differ

In a section's Sidewalk band, the box **Sides differ** gives the right and the left sidewalk each their own rows, under "Right side" and "Left side": picture, picture over and fade, turns, kerb picture, kerb angle, kerb height and width.

- Ticking it copies the right side's settings to the left.
- Unticking it drops the left's; both sides have the right's again.
- A sidewalk is made only on the sides the section's Sidewalks choice names.
- Reversing a secondary road swaps the two blocks with the sides.

The left side's block is saved in the section as `sidewalks.left`, with `kerb`, `kerb_angle`, `width`, `look`, `kerb_look`, `fade`, `turn` and `kerb_turn`. A section without it has the one sidewalk on both sides.

### How a section's changes come in

The first section, on the line's first point, is also what the run-up has. Points with no section keep what the point before them has.

| What changes | How |
| --- | --- |
| The widths and the sidewalks | Ease in over a short run that begins at the section's point: 12 m, or less where the next section begins sooner. |
| The road's and the verge's pictures | Change in one cut across the road at the point (or fade: see [Blending a change of picture](#blending-a-change-of-picture)). |
| A kerb | Starts and ends with a ramp: it grows from nothing over the run in, and shrinks to nothing over the run after a section with no sidewalk (the sidewalk's picture stays on the shrinking ramp). |

A section that starts at a **square junction corner** takes its measures whole from the corner, with no ease: the junction itself brings a sidewalk that ends there down round the corner.

A section's point is marked with a diamond in the tool's view, with its sidewalks named; the status bar tells the chosen point's width and sidewalks.

### How a sidewalk is made

The sidewalk is made as the game's town stages have it:

- a **kerb** standing on the road's edge: one face of the kerb picture, seen from both sides, with no wall bits, so the car meets it as a step it can climb;
- the sidewalk's flat **top** at the kerb's height;
- then the verge and the ground, which begin from that height and hold it out to the side's Land width.

The kerb's face leans out by the section's **Kerb angle**: 90 to 180 degrees between the road's surface and the face, 127 unless set (what the game's kerbs measure). 90 is an upright step; 180 a face lying flat, a ramp up to the sidewalk's outer edge. The top begins where the face ends (0.11 m out from the road's edge for a 0.15 m kerb at 127 degrees), and never further out than the sidewalk reaches. The angle eases with the other measures.

### A section that cannot be made

A section's settings that cannot make a road (no picture, a kerb or a sidewalk out of range) are a problem of the line, named by point, and Apply is refused. Meanwhile the **preview keeps the last road that could be made** and the Item panel says why.

A line is saved with its sections in the edit list (`[[line]]` points with a `section`; the first point always has one). A `lines.toml` that has the looks on the line itself and no first section is read as the same road, and written with the section at the next save; the editor names such lines when it opens the stage ([Line files](Line-files#road-kind--road)).

## Fords: the road dipping under water

A point of a road line may **make a ford**, as the game's own stages have them. Choose the point and press "Make a ford here" in the Item panel; "Delete the ford" deletes it. A point that makes a ford is marked with a blue circle and "ford", and the preview shows the water in blue.

The ford is centred on the point. The road's bed is flat along the bottom, at the depth below the water, and eases up over a ramp each side of about 10% (8 m for the default depth). The water's level is the road's own height at the point.

| Setting | Range | To start with |
| --- | --- | --- |
| Length of the bottom | 2 to 60 m | 8 m |
| Depth | 0.2 to 2 m | 0.8 m |
| Bank (beyond the verge) | 1 to 10 m | 3 m |
| Water picture | A texture of the stage, chosen like the road's | The first water picture of the stage's table |

What is built:

- **Under the water** (the road, the verges and the bank up to the water), the faces carry the bit that makes the wheels take a face as a **wet surface** whatever its picture, as the game's ford beds do. The splash, the sound, the grip and the wear are the game's own rules for water.
- **The water** is flat faces at the level, over the road, the verges and the bank: no picture of their own, a water picture over them, flagged as not driven on and shaded to about a third, as the game's water is. The bed is dimly lit, as the game's ford beds are. A ford wider than 24 m has several water faces side by side.
- **The ground beside the ford** is banked up from the verge's lowered edge to the water's level over the bank's width. Where the road is above the flat ground the bank's top is lifted to the water by up to 0.6 m; a ford is not laid higher than that.
- The route's checkpoints and the computer drivers follow the bed.

A ford is made only on a new stage's road line. It is saved in the edit list as the point's `ford`.

**Refused** (Apply names the ford and the place):

- the depth out of range;
- a sidewalk beside the ford;
- water with no picture.

**Built, with a warning** at the place (see [Warnings](#warnings-a-build-with-a-flaw-is-built-and-told-where)):

| Warning | What is wrong |
| --- | --- |
| Needs more road each side | The dip runs off the end of the road. |
| Too steep or uneven | The road may rise or fall by a quarter of the depth at most over the ford, or the water hangs over the lower end. |
| Too near another ford | The dips run into one another. |
| On a junction | A ford whose dip (its bottom and two ramps) reaches into a junction's stretch of road is not sunk there, and a warning says so. |
| No bank | The ground beside falls too far from the water's level. A ford is laid where the road is within about 0.6 m plus its depth of the flat ground. |

## The preview

While a road line is edited and not applied as it is, the tool shows a **see-through preview** laid over the stage where Apply would put it:

| Part | Colour |
| --- | --- |
| Road | grey |
| Verge and ground | green |
| Sidewalk | cream |
| Kerb | orange |

- The preview is built again when a line or its settings change, which is when a point is let go, not while one is dragged.
- **Preview before Apply**, in the road line's panel, turns it off.
- The build status line at the top of the Item panel tells how far the preview's build is, and why a line cannot be built or previewed. It stays in view however far the panel is scrolled.
- A line that was applied and not changed has no preview: it is the stage.

## Where a refusal is

Every refusal of the road builder names its place: the line, how far along it, and the points either side. For example: "Road line 1: the start and the finish line are 40 m apart, a stage's are at least 64 m apart (the checkpoints a stage holds)". A refusal about a junction names the road and the place along it. A warning names its place the same way: "Road line 1 bends with a radius of 5.0 m, 943 m along it, between points 9 and 10: a bend needs the road's half width (4.0 m) and its sidewalk, plus 1 m, so the road's inner edge is squeezed there".

- **In the view** the place is a red ring with a short red stretch of the line round it, drawn over everything. The stretch of the preview's road at fault (15 m each side) is drawn red.
- **Show the problem** puts the camera there. It is a button beside the reason in the build status line, **Shift+P**, and a click on the red message in the status bar. An orthographic view keeps its direction and looks at the place; a perspective camera looks at it from a little above.
- **The Messages window** keeps the place with each such refusal and has a **Show the problem** button on its entry, so an old refusal can be shown again. (A click on the status bar's message opens the Messages window when the message has no place; a right click always opens it.)

## Warnings: a build with a flaw is built, and told where

Where the road builder can lay what was asked but the result may look or drive wrong, it builds it and tells a **warning**, with its place named as a refusal's is. Nothing is changed in what was asked: a warning is never a hidden fix. Mend it by hand (move a point, a ford or a road, ease a height) and Apply again, or leave it.

Where the warnings of the last build show:

- as an **amber ring** each, in every view (a refusal's ring is red);
- in the Item panel under the Apply button ("N warning(s) of the last build, ringed in the view"), each with a **Show it** button that puts the camera there;
- in the Messages window, each with its place and a **Show the problem** button.

The warnings:

| About | The warning |
| --- | --- |
| Junctions | A junction laid with no middle piece (gaps where the sky may show). A ford's dip reaching into a junction's stretch of road. A square corner turning more than 137 degrees. |
| Fords | Too near a junction, too near another ford, too steep, off the end of the road, or with no bank. |
| Roads | A main road narrower than 4 m (the computer drivers may leave it). Two roads that do not meet but run along one another, their faces overlapping. A road within its own width of itself. A bend with a radius too small for the road, its verge or its sidewalk (the verge is narrowed and the ground is none there). |
| Streams | A small bridge less than 3 m from a junction or a ford. A stream that begins or ends on a road, or runs along one that has no ford (its stretch there is left out). |

What a warning cannot cover is still **refused**, because building it would change what was asked: a face that would span more than 30 m, a place over the game's limits for faces, points or cuts, two points at one place with different heights, a road that ends beyond the road it is attached to, a junction that could not be laid.

## Hand work kept by Apply

Apply keeps what was done to the stage by hand. It finds the hand work by comparing the stage with what the road lines laid at their last Apply, face by face (by the place of each face's corners seen from above), and lays it on the new stage.

What the lines laid is kept with the stage, in `stage_lines/<stage>/lines.laid` (written with `lines.base` and `lines.toml`). So a build of the editor whose builder lays a junction differently does not take the faces laid before for your hand work: only what you changed is carried.

| Hand work | How it is kept |
| --- | --- |
| Objects put with New object | They stand at the same x and z on the new ground, with their turn and their height above it. |
| Faces and walls made by hand | Kept. A corner that stood on the old ground stands on the new ground's height at its place; the other corners (the top of a wall) stay as they were. |
| Looks changed by hand (a face's picture, the picture over it, its opacity, its light) | Given to the new face with the same corners; else to the new faces of the same look whose middle is inside the old face; else to the one under its middle. |
| Faces deleted | Deleted from the new stage in the same way. |
| Moved corners | Count as faces deleted and faces put. |
| Sculpted ground | Its heights are carried (see [Stage editor](Stage-editor)). |

The heights of the road and the verge themselves are always the new line's.

**What cannot be placed** is never dropped silently. It is counted in red under the road line's settings, listed under "The hand work not placed", and told in the message:

- a change of look or a removal where the new road now runs (no face of that look is there);
- an object or a face standing where the new road or the edge of the ground now is. These are kept where they were; **Forget these** takes them out of the stage (one undo step) and clears the list.

A stage whose lines have no record of what they laid is refused, and nothing is changed: "this stage's lines have no record of what they laid; make the lines again". Use [Lay the stage again from the lines](#lay-the-stage-again-from-the-lines).

## Lay the stage again from the lines

The main road's panel has the button **Lay the stage again from the lines**. The whole stage is laid from its road lines alone, as a first Apply lays it, and its other lines (walls, poles, streams) are built again on it.

- **Nothing done by hand is kept**: not sculpted ground, faces and objects put, looks changed or faces deleted.
- When there is hand work it would leave out, it asks first and lists it (each piece with its place, and the points of sculpted ground). A stage with no record says that its hand work cannot be told and is all left out.
- The record of what the lines laid (`lines.laid`) is made afresh. So this also mends a stage whose record is lost, or whose record holds faces that later Applies kept carrying as if they were hand work.
- It is one step: Ctrl+Z takes it back.

## Lines and "Save the stage"

A stage of a mod saved whole keeps its lines. Beside the stage the mod gets two files in `stage_lines/<stage>/`:

| File | Holds |
| --- | --- |
| `lines.base` | The course as it was without what the lines made, with the faces they cut put back. |
| `lines.toml` | A first line with the check number of the stage's course file, then the edit list over `lines.base`: it adds what the lines made, deletes what they cut, and holds the lines. |

Opening the stage applies the list to `lines.base`, which gives the state the editor was in, so the lines can be edited and applied again. If the stage's course is not the file the pair was made for (another tool changed it), the lines are not opened and the Item panel says so.

## The box at the chosen point

Choose **one point** of a road line and a small label shows beside the point in the view: "Point 3 of Road line 1 (F2: its numbers)". Press **F2**, or the **Point box (F2)** button of the Item panel's Point tab, and it opens into a box with the point's fields, so that they are at hand where the point is.

| Field | What it is |
| --- | --- |
| **Height** | The road's height at the point. Typing one fixes the height, as the Item panel's Fixed height does; **Free** lets it go. With a fixed height the box also has **Part of the road's long slope** and, for a bump, **Reach before (m)** and **Reach after (m)** (see [Heights](#heights)). |
| **Bend radius** | 0 for none. A line's end points have none. |
| **Kerb radius** | Shown in place of the bend radius at a square junction corner (the radius of the corner's inside), on the first point of a side road, and at either end of a secondary road (the kerbs where the road meets another road; 3 m until set). |
| **Road width** | The whole width of the road from the point on: 1 to 20 m. It is twice the half width of the section that starts at the point; typing one where no section starts **starts a section** there, as the road is just before it. |
| **Picture turn** (a band, folded at first) | How the pictures beside the road are turned from the point on ([Picture turn](#how-the-pictures-lie-against-the-road-picture-turn)). |
| **Split here** | A timed place at the point (the main road; not on an end). |

The junction blend of a road's end is on the Item panel's Point tab only.

Under the fields the box says how far along the road the point is.

Each field is one slider that also takes a typed number, shown with its unit ("12.50 m"). The height's slider runs from -20 to 100 m and the radius's to 100 m; the bend radius slider rests at the road's least radius. Each change is one step for Ctrl+Z.

| Key or action | What it does |
| --- | --- |
| Drag a slider | Sets the value when it is let go. |
| Ctrl+click a slider, or reach it with **Tab** | Lets you type a number. |
| **Enter**, **Tab**, or a click elsewhere | Sets the typed value (Tab also goes to the next field). |
| **Escape** | Gives the typing up. |
| **F2** | Puts the cursor in the first field. |
| The x | Folds the box back into its label. |

- Typed values are held to the limits the Item panel's fields hold. A bend radius under the road's least is built with a warning.
- The folded label takes no clicks: a click on it is a click on the road under it.
- The box follows the point as the view moves. It stands across the road from the point, away from the road ahead, inside the part of the view the Item panel and the status bar leave free.
- A refusal is not repeated in the box: it is in the status line, ringed in the view, and in the Item panel.
- Whether the box is open is remembered between sessions (`point_box_open` in the [interface settings](Stage-editor-windows#size-of-the-interface-and-compact-mode)), and it stays as it was from point to point.