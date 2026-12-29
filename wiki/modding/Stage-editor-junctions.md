# Stage editor: junctions

*Category: [Modding](Modding)*

Side roads, and the places where the road lines of a stage meet: T junctions, forks, crossroads and square corners. The road line itself is on [Roads](Stage-editor-roads). Part of the manual of the [stage editor](Stage-editor).

## A square junction corner (a T)

A point of a road line may be a **Square junction corner** in place of a bend: a checkbox in the Item panel beside the bend radius (ticking it clears the bend radius, and the other way round).

The road runs **straight** to the point and turns there at a **square corner**: the outer edge of the road, its verge and its ground turn at a sharp mitre. A side road that starts at the point makes a **T**, with the crossing road straight across.

![A road that turns at a square junction corner, seen from above: its outer edge turns sharply and a side road goes straight on from the corner](images/junction-square-corner.png)

- Any turn up to about 137 degrees is laid. The bend radius rule (half width plus 1 m) does not apply.
- The legs next to the point are made straight for as far as the corner reaches (about the road's half width, its verge, the kerb radius and a few metres). You may draw them curving: the corner straightens the centre line there and blends it into the drawn curve without a kink, and the road still passes through every point.
- A point too near the corner for that is refused, naming it and how many metres from the junction it must be at the least.
- The route (the cars, the cameras and the map) does not run the sharp corner: it takes a small arc of 8 m round it (less where the legs are short).

**Kerb radius (m)**, beside the checkbox, rounds the corners of the junction; 0 leaves them sharp. Which point's kerb radius a corner takes:

| The corner | Takes the kerb radius of |
| --- | --- |
| Between two of the main road's own legs (the inside of the square corner) | The main road's point. |
| At a side road's mouth, where its edges meet the other road's edge | The side road's first point. |
| At a road drawn as one line across another | The crossing road's first point. |

A corner's arc is laid in chords that keep it within 12 cm of the circle (twelve at the most).

![A crossroads: a road crossed by another, the four corners rounded and one middle piece joining the four roads](images/junction-crossroads.png)

What makes a T or a crossroads:

| Drawn | Result |
| --- | --- |
| A side road starting at a square corner, or leaving a straight stretch at a point with the checkbox | A square T. A side road that starts or ends within 1 m of such a point is moved onto it. It may run in line with either leg of the corner: the two legs in line are the crossing road, the other leg is the stem. |
| Two side roads starting at one point of a road, one on each side | A crossroads. |
| A road drawn as one line across another road, not ending on it | A crossroads, with no checkbox. |

The junction is laid as every junction is (see [How a junction is laid](#how-a-junction-is-laid)): a middle piece between the roads' end lines, with the picture most of its roads have. Two junctions on one road may be as near as their middles allow (see [Junctions close together](#junctions-close-together)).

The corner is saved in the line's document: `corner` of the point, the kerb radius in millimetres.

## A side road from a point

1. Choose a point of a road line.
2. Press **Start a side road here**.
3. Click the ground for the side road's further points.

The new line is a secondary road. Its first point is **attached** to the point you chose: it stays on it when the point is moved and takes the road's height there (see [Attaching a road's end to another road](#attaching-a-roads-end-to-another-road)). It starts with the section the road has at the point, so it looks as the road does there. Its further points have no height of their own: the side road runs level from the junction until one of its points fixes a height.

**At a point with a bend radius.** A secondary road that starts or ends within 1 m of such a point starts on the bend's arc, in its middle, on the outside of the corner. The usual junction rules hold:

- The side road meets the road at the angle between its direction and the road's direction at the arc's middle. Going straight on, that is half the bend's turn, so a bend of less than 80 degrees is refused with the angle.
- A corner with a sidewalk needs room for the sidewalk inside the arc.

### A new road started beside another

**New line: Road** starts a new road at the next click wherever it lands, on another road's curve too. When that first point is within 30 m of a point of another road line, the foot of the Item panel offers that point's junction: **T**, **Fork** and **Crossroads** (greyed, with the reason, where the junction palette would refuse it).

- Press one: the junction is placed on that point as the Point tab's Junctions row does, its side road leaving on the side you clicked, and the one-point road is deleted in the same undo step.
- Ignore it: the next clicks lay the new road as drawn.

## Secondary roads and junctions

The first road line of a stage is its **main road**: the route, the timed places, the replay cameras, the map and the computer drivers' line are its. Every later road line is a **secondary road**: the same road, verges and ground, with its own sections and sidewalks, and **no route**.

Apply builds all the stage's road lines together. A road line with under two points waits, and is said to have been left out.

### Which road is the main road

**Make this the main road**, in a road line's panel, changes it. A stage has exactly one main road; a stage with none or two is refused.

- Deleting the main road's line makes the first road line left the main road. A road with another road attached to it is not deleted: detach that road first.
- The road that stops being the main one gives up its **Split here**, **Start line here** and **Finish line here** marks: only the main road has them, and such a mark on a secondary road is refused, naming its point.

### Reversing the race direction

**Reverse the race direction** (a button in the main road's panel and a command in the palette; greyed on a secondary road, with the reason) turns the main road round in one undo step. Its last point becomes its first, so the start and the finish swap. The route, the timed places, the checkpoints and the replay cameras follow at the next Apply; spaced splits are counted from the new start.

| What | After reversing |
| --- | --- |
| A point | Keeps its height, bend radius, kerb radius, ford, split mark and gap. A bump's Reach before and Reach after swap, and the Start line here and Finish line here marks swap. |
| A section's widths and looks | Go with its stretch of road. A section's picture blend moves to the same change of sections. |
| A section's sidewalks and ground sides | Swap: left becomes right. |
| Picture turns | Mirrored along the road, so the pictures lie the same way on the ground. |
| The computer drivers' four class times and gap; a rally's arcade levels | Stay (they are for the whole stage). |
| The computer drivers' times set per timed place (Stage details) | Cannot be mapped onto the reversed places. The command is refused until they are cleared. |

### Where roads meet

Where a secondary road meets or crosses another road, a **junction** is made. The roads end at lines across them a little before the place, and one middle piece is laid between those lines (see [How a junction is laid](#how-a-junction-is-laid)). The faces of the roads and of the middle share their corner points, so there is no step and no seam; the main road's route is unchanged; no place has two roads over it.

![A side road ending square on another road: the two roads' faces and one middle piece join with no seam, and the kerbs go round both corners](images/junction-t.png)

![A side road leaving another road at a slant: the middle piece reaches along both roads to where their edges have parted](images/junction-slanting.png)

| To make a road | Draw it |
| --- | --- |
| End on another | With its last point on that road. The road is taken on to the other's middle. |
| Start on another | With its first point on that road (or with **Start a side road here**). |
| Cross another | Over it: a crossroads. |

- A road that ends on another is laid exactly like one that starts on it. The **Kerb radius (m)** of its end point rounds the corners at its mouth, at any angle (3 m until the point has one; 0 for sharp corners). Between two roads that part slowly the middle reaches out to where they have parted, up to 400 m.
- A road may leave a road and come back to end on it.
- **Kerbs and sidewalks** keep their height and turn the corner beside the corner's arc, the verge beyond them. Where only one of two roads has a sidewalk, the sidewalk and its kerb go round the corner and narrow to nothing at the other road's edge.
- **Pictures** round a corner are laid as along the straight stretches, each strip showing its own road's picture.
- **Heights**: a secondary road meets the other road on that road's surface (see [A junction on a slope](#a-junction-on-a-slope)). Its own points may fix other heights further away.

## Joining two lines

**Join these lines** makes two lines of one kind (two road lines, two wall lines, two pole lines or two streams) into one, in one undo step.

Where the command is:

- in the command palette and the right-click menu of a line's curve;
- in the Item panel's action row under Apply: "Join with Road line N" for each line of the kind whose end is within 1 m of one of this line's ends;
- in the list "Join with another line..." there. Choose an end point of your line first, then a line in the list, to weld that end to the nearer end of the other even when they are up to 20 m apart (the weld is at the first one's place).

What the joined line is:

- The points run on from the line that comes first to the other. The two meeting points are welded into one, at the first line's place.
- Every point keeps its own settings: heights and bumps, bend and kerb radii, sections, splits, fords, gaps and picture turns. The weld takes the height either end fixes (the first's when both do).
- The joined line has the number and the line-wide settings of the line you were editing.
- **Roads**: where the other road's looks, widths, sidewalks or grounds differ, a section at the weld carries them, so nothing changes on the ground.
- **Walls, poles and streams** with different settings take those of the line you were editing, and the message says so.
- **The main road**: if either line is the main road, so is the joined line, with its gates and the spacing of its splits. The main road is not turned round, so a line that meets its start runs before it and the race then starts earlier.
- **Direction**: a road or stream that runs against the other is turned round to run on. Walls and pole lines are not (they stand on one side of their way): two that run against each other are refused until you turn one round.

What either line had built is deleted (except faces you edited, which stay), and the joined line is built with Apply. Junctions of other roads that met either line keep meeting the joined line.

The command is refused, with the reason, when:

- the lines are of different kinds, or a line is joined to itself;
- a line has fewer than two points;
- no ends meet, or several lines meet (choose in the Item panel); ends further apart than the list's 20 m are told to be moved within 20 m of each other first;
- a line is attached to a road or a wall line, or has one attached to it (detach it first);
- another road has a junction at the weld;
- a wall or pole line is tied to either road, or either line is tied itself (take the tie off first);
- the joined line would have more points than a line may.

## A junction on a slope

A road that goes on through a junction may climb or fall there at any grade. A road is level across, so its surface beside it has its own height at that place along it. The road that ends there gives way to that surface over the **Junction blend**. Every corner of the junction's middle is on the roads' one surface (a kerb, a sidewalk and a verge as far above the road's edge as the roads have them), so the faces share their corner points with no step, crack or dip.

- The junction may be at any height over or under the flat ground: the land hangs from the roads' edges as the junction lays them.
- Where a road climbs steeply out of a junction (a quarter and more), the verge inside the corner is steeper than the road, as its line is shorter than the road's edge.

## Attaching a road's end to another road

The start or the end of a road line can be **attached** to another road line. The end then lies exactly on the middle of that road, at its height there, and follows it.

In the Item panel of the road line:

| Control | What it does |
| --- | --- |
| *Attach the start to Road line N*, *Attach the end to ...* | One for each road within 12 m of the end. |
| **Anchor point**, *Metres from the point* | For an attached end: the point of the other road it is anchored to, and how far along the road from it. Changing the anchor point's number keeps the end where it is. |
| **Detach** | Lets the end go where it is, as a point of its own. |

- The end is anchored to the nearest point at or before the place, or exactly to a point when you attach within half a metre of it.
- It follows the road whenever the road is moved, reshaped, given other heights or undone, in the same step. Move the anchor point and the end goes with it, at the same distance along the road.
- Points put into the road, taken out of it, or turned round by reversing keep the end on the same point. If the anchor point is deleted, the end is anchored to the nearest point left, where it is.
- Both ends of one line may be attached, to the same road or to two.
- The attached road keeps its other points and heights, and the junction it makes is as any other.

Refused:

- moving, lifting or deleting an attached end on its own (Detach first);
- deleting a road that has another attached to it;
- joining attached lines (detach first);
- attachments that go round in a ring;
- an anchor beyond the end of the road (it became shorter: move the end in).

The attachment is kept in the lines file (`attach` on the end point).

## Junctions close together

- A junction's middle reaches along each road as far as its corners need: the other road's half width and bands, and the corner's arc.
- Two junctions near each other on a road **share the road between them**: neither's end line lies further than half way to the other.
- A corner's radius is made smaller where its arc has no room, down to a sharp corner.
- The land between them is laid as beside any road.
- Roads that do not meet are laid beside each other; where their ground or verges lie on each other, the earlier road's stays.

**A junction is almost never refused for its shape.** Where it cannot be laid as asked, it is built as well as it can be and a warning at the place says so:

| The trouble | What is built |
| --- | --- |
| The middle cannot be laid: the roads' edges part too far out (more than 400 m along them, as for roads running side by side); a road is too short for its end line to be clear of the other roads (a fork's side road that ends before it has left the road); or the middle's faces would fold over one another (a fork leaving the inside of a tight bend) | The junction is laid **with no middle piece**: its roads are cut to one another as they lie, with sharp corners and no kerb arcs. The warning says what would let the middle be laid: a longer side road, a wider angle or a smaller kerb radius. |
| A square corner turns more than 137 degrees | Built, its outer wedge kept within 80 m of the corner and the rest filled with ground. |
| A road climbs or falls very steeply at the junction | It may leave steep faces, which the Gaps view shows: ease the heights. |
| The junction leaves gaps in the ground, or a road runs along another without a junction | Built as drawn. |

The preview shows the whole stage's roads together. Hand work on the stage is kept across Apply as it is for one road.

## Kerb radius and junction blend (per end)

The Point tab of the first and of the last point of a road line has the **Junction blend**; a secondary road's ends have the **Kerb radius** too (the main road's ends have none). Each end of the road has its own; both are undoable and saved with the point.

| Field | Range | To start with | What it is |
| --- | --- | --- | --- |
| **Kerb radius (m, 0 none)** | 0 to 60 m | 3 m | The radius of the kerbs round the corners where this end of the road meets another road. 0 is a sharp corner. A radius the roads' edges have no room for is made smaller (its arc reaches at most 16 m along an edge, and no further than the road's end line), down to a sharp corner. |
| **Junction blend (m)** | 1 to 60 m | 8 m | The length over which the road gives way, at that end, to the level of a stronger road it meets. The longer of the road's two blends is also the stretch beyond a junction's middle that is laid again with it, and the room kept between two near junctions on a bent road. |

## A road closed to cars

A secondary road can be closed where it meets another road, as the game's stages close the roads that leave their route: choose the end point of the road that meets the other and tick **Closed to cars** in its Point tab. Apply stands the game's Road Closed barrier across the road:

- a concrete bar 1 m high and 0.57 m thick, one straight block right across the road. Each end goes straight on until it meets the face of a wall line beside the road (a fence, a wall, stands or a tree wall, tied to the road or drawn free) within 10 m of the road's edge, and stops where neither of its corners falls short of that face (a wall at a slant or bending there is met by the corner further out); the wall's face is taken where the wall is built, after its tie to the road or its snap to the ground's corners; where there is none it stops 0.3 m past the road's edge (its sidewalk included). The two ends are found each on its own;
- the bar's top is 1 m over the road and leans as the road leans across; below, the bar goes down past the lowest ground under it, so no gap shows where the ground falls away past the road, and a sidewalk simply covers a bit of it. Its picture is laid in 4 m pieces, the board's size;
- one Road Closed board, 4 m long and 1.5 m high, on the bar's far edge over the road's middle, its front facing the junction and its back blank (530 of the game's 538 boards stand alone). On a road narrower than the board the bar is made as long as the board at its free ends;
- with **Cones in front**, a row of traffic cones across the road 4 m in front of the bar, about 2.8 m apart.

**Barrier from the road met (m)** is how far the bar stands beyond the edge of the road it meets (its verge and sidewalk included), measured along the closed road's middle: 9 m unless set, 0 to 100 m. The bar's face towards the junction is put on the nearest place where the road's faces already end across it, so it stands within about half a road face of that distance. It never stands in the junction: nearer than the junction's middle piece and its kerbs allow, it is moved out and the build says so.

The car meets the bar at its face towards the junction: the road's faces on the two sides of that cut carry the wall bits, as a solid fence's faces do. Nothing of the road, its kerbs, sidewalks or ground is cut or laid again, and every face keeps its picture. Past the road's edge the ground stops a car only where its faces also end along the bar's face; elsewhere, in the last metres to a wall, a car can pass. A car coming from the closed side meets the same face, after going through the bar.

The barrier belongs to the road: it is made again from the road as it is at every Apply, so it follows the road when the road is moved, made wider or narrower. A road closed at both ends has a barrier at each. The main road cannot be closed (the route and the rivals run along it): its ends do not offer the switch, and a road made the main road while closed is refused at Apply, with the reason. A wall beside the closed road is not cut at the barrier: the bar stops at its face. A wall line applied on its own does not move the bar; its Apply says which road to apply so that the barrier fits it.

The barrier's look is the ready-made wall look **Road closed** (group Barriers in the Wall looks), which can also be laid on a wall line of your own: it is then one straight bar from the line's first point to its last (the points between are passed over), its foot on the ground at the two ends and straight between, sunk below the ground as the road's is, with one board in its middle read from the right of the way the line runs (**Face the other way** turns it round). It is solid as a block is: the ground is cut along its foot.

## Which road runs through a junction

Where two side roads cross, the older line (the lower number) runs through and the other is laid as its arm. To choose otherwise:

1. Switch on the View section's *Road network* box.
2. Click the place.
3. Choose the road that runs through in the box that opens ([Stage editor windows](Stage-editor-windows#road-network)).

The choice is kept with the lines, is one undo step and takes effect at the next Apply. The main road always runs through its places, and a road that ends at a place cannot run through it.

## The Junctions palette

The **Junctions** row is a fold-out row of the Item panel's Point tab, shown while a point of a road line is chosen. It places one of four things on the chosen point, which must be **between the road's ends**. (A bend is not one of them: give the point a **Bend radius**.)

**Left and Right** are the sides of the road as you drive along the line in the order of its points, from point 1 towards the last. While the row is open, two arrows are drawn on the road at the chosen point: a **green** one the way the line runs, marked "towards point N", and an **orange** one to the chosen side, marked "Left" or "Right".

| Button | What it places | On a road that turns at the point |
| --- | --- | --- |
| **T** | A side road leaving square to the road, on the side chosen. | Where the point turns the road 15 degrees or more, the point becomes a **square corner** and the side road goes straight on. |
| **Fork** | A side road peeling off at 15 degrees from the road's direction, on the side chosen (see [Forks](#forks)). It is made long enough to run clear of the road, 40 m at the least. | Up to **25 degrees** with the side road on the outside of the turn, up to **8 degrees** with it on the inside. A sharper turn is refused, naming the turn: ease it by moving a neighbouring point, choose the other side, or place a T. From 20 degrees a fork may leave a few gaps in the ground, each told by a warning. |
| **Crossroads** | Side roads on both sides of the point, square to the road's direction there. | Up to 45 degrees. A sharper turn is refused, naming the turn: ease it, or place a T. |
| **Square corner** | The road turns at the point with a square outer corner. The row's **Kerb radius** field rounds its inside. | |

How the turn is measured:

- For a **corner** (a square corner, or the T of a road that turns) it is the point's own turn, from the point before it to the one after.
- For the **direction** side roads leave in, and for the turn a fork and a crossroads allow, it is the road's turn over the junction's own extent (its half width, its verge and its kerb radius either side of the point: 11 m for a road as it starts), along the centre line as it is laid. The road curves through its points, so a road drawn with points 40 m apart that turns 45 degrees at the point turns about 23 over the junction. A turn beyond the junction does not count.

**The side road a button makes** has two points:

- the first at the junction, **attached** to the road's point (see [Attaching a road's end to another road](#attaching-a-roads-end-to-another-road)); its kerb radius is the row's field;
- one more 40 m away (further for a fork: about 99 m for a road as it starts), with no height of its own, which is **chosen**: drag it to lead the side road where it should go, or click the ground to add points.

It starts with the section the road has at the point (road and verge pictures, widths, sidewalks, turns and fades), so it looks as the road it leaves; its own sections change it further on. One press is one step: Ctrl+Z takes the whole junction back.

**A button that cannot be used is greyed**, and hovering it says why:

- the roads would meet at less than 40 degrees;
- a crossroads where the road turns more than 45 degrees, or a fork beyond the turn it allows on that side;
- a point at an end of the road;
- another road already starts or ends at the point (within 0.5 m of it);
- a **Square corner** where the road turns under 15 degrees ("the road does not turn at this point ... move a neighbouring point first");
- no point, or several points, chosen ("choose one point of the road line first").

Whether the row is folded is kept between sessions; its side (Left or Right) and its Kerb radius are kept while the editor runs.

What only the builder can tell (a point too near the junction for the road to be made straight to it, a road with no room for the corner) is shown by the preview before Apply: the reason is in the build status line at the top of the Item panel, and the place is ringed in red.

The palette only sets the point's corner and the side roads' first points. **Start a side road here** and the **Square junction corner** checkbox in the Item panel do the same one at a time. The palette places with a click; nothing is dragged onto the point.

## Forks

![A fork seen from above: a side road leaving the road at a shallow angle, the kerb going round the sharp tip between them](images/junction-fork.png)

A fork is a side road that starts on (or ends on) another road at a shallow angle, from **5 degrees** up. It is laid as every junction is:

- The two roads end at lines across them, past the place where their edges, kerbs, sidewalks and verges part.
- The middle between those lines is the shared road, which **widens** as the side road leaves.
- The **gore** (the wedge of verge between the roads) ends in a nose rounded by the kerb radius where there is room, and the bands are laid across the gore from one road's side to the other's.

The side road must run on past the place where the roads part: for two roads 8 m wide with 4 m verges at 15 degrees, about 90 m. A shorter one is laid with no middle piece and told by a warning (see [Junctions close together](#junctions-close-together)). A fork's side road should leave on the **outside** of a road that bends.

The **Fork** button of the Junctions palette starts a side road at 15 degrees from the road's direction at the point, long enough for its roads' widths (see [The Junctions palette](#the-junctions-palette)).

## Junctions on a bent road

A road that curves through a junction **keeps its curve across the middle**. The roads are laid as drawn up to their end lines, the middle is worked out between the end lines, and then its corners are moved onto the roads as they are laid. So the road's edges do not straighten, and the ground beside the middle meets it.

On a tight bend (a radius of a few tens of metres) the end lines stand aslant and the middle is tried from lines further out. Where it still cannot be laid, the junction is laid without a middle and warned of at its place.

## How a junction is laid

Apply lays every road first as if it were alone, then lays each place where roads meet again:

- Each road ends at a line across it, a little before the junction.
- One middle piece fills the space between those end lines. It is of the surface most of the roads have there
  (tarmac, gravel, mud, snow) and shows the picture most of them have; the roads of another picture fade into it.
- Kerbs, sidewalks and verges go round the corners by the kerb radius, and the heights are one surface with no step.
- A junction whose middle cannot be laid is laid without one, with sharp corners, and a warning says why.

How the mesh, its heights and its pictures are made is on [How a junction is laid](Junction-laying).

### Roads with an edge drawn in their picture

Some road pictures have grass, dirt or a painted line drawn along their sides. Laid straight on, that edge would run
across the mouth of a side road. So at a junction:

- The drawn edge goes round the rounded corners with the kerb, from one road into the other.
- The mouth shows the clean road beside the edge instead. The rest of the road that goes on is not changed.
- At a sharp corner (kerb radius 0, a crossroads) each road's edge ends at the corner.

How wide the edges are is measured from the picture and kept with the section. Correct it, or set it to 0, with
**Edges drawn in the picture** in the [Road band](Stage-editor-roads#the-item-panels-looks-by-band). A road with no
measure kept is measured at its next Apply, so its junctions change then.
