# Stage editor: lines, walls and streams

*Category: [Modding](Modding)*

The Lines tool, and what it builds along a line of points. Roads are on [Roads](Stage-editor-roads), junctions on [Junctions](Stage-editor-junctions). Part of the manual of the [stage editor](Stage-editor).

## Lines

The keys a line is saved with (each with its range and default) are on [Line files](Line-files).
The **Lines** tool (key 4, on the tool shelf) lays a line of points on the ground and builds along it: a wall (a fence, a wall, stands or a tree wall), a row of objects (poles) or a **stream** (see [The stream line](#the-stream-line)). Roads are lines too: see [Roads](Stage-editor-roads).

The tool works in any stage. While a mod's mode is open (a course a mod's program builds), it works the same, with these differences:

- Apply lays the fence's faces, the ground it cuts and the poles as entries of the mode's document. Building again deletes the line's earlier entries first, and one Ctrl+Z takes it all back.
- The line is kept with the document, in the mod's `programs/lines/<target>.toml`, with a mark of each entry it made. After a restart it can be edited and applied again, replacing its own entries.
- A fence that snaps to the ground's corners lays only the faces beside the edges it runs along and cuts nothing.

### Laying and editing a line

| To | Do this |
| --- | --- |
| Start a line | Press a button of the Item panel's **New line** row (Road, Wall, Poles, Stream) and click the ground: the line starts there, on another line's curve too (more below). |
| Choose a line | Click a point or the curve of any line: that line (and the point) is chosen, whichever line was edited last. So does its row in the [outliner](Stage-editor-windows#the-outliner) (F4). A box over empty ground chooses the points of the first line with some in it. |
| Add a point at the end | Click the ground again. |
| Put a point into the line | Click the line's curve. |
| Move a point | Drag it; the other chosen points move with it. |
| Choose several points | Shift+click, or drag a box over empty ground. |
| Grab the chosen points | **G** (below). |
| Delete the chosen points | **Delete**. |
| Let go | **Escape**, one thing at a time: a grab, a drag, a pressed New line button, the chosen points, the line, the tool. |

Starting a line:

- The New line button stays pressed until the click (the status line says so). Escape, or the button again, lets go of
  it.
- It lets go of the line that was chosen, so a click beside a road starts a new road and does not choose or lengthen
  that one.
- With no line chosen and no button pressed, a click starts a line of the kind started last: a wall at first (the
  road, on a new stage that has none).

The tool's panel has a button "N lines in the outliner (F4)" that opens the [outliner](Stage-editor-windows#the-outliner)
on the lines ("No lines yet." while there is none).

A point is a **corner** or a **curve**. The line curves through a curve point (a centripetal Catmull-Rom curve, worked out the same on every machine). A point's height follows the ground unless a **fixed height** is typed for it; between two fixed heights the line slopes.

The line being edited is yellow and its points are numbered. The other lines are light blue with a dark edge, so they show over a pale reference picture too.

![The Lines tool over a junction: the road line being edited drawn in yellow with its points, another road line in light blue with a dark edge](images/lines-tool-roads.png)

### Grabbing points with G

With one point or several chosen, **G** grabs them as it grabs faces in the Move tool. They follow the mouse over the level plane through the first point.

| Key | What it does |
| --- | --- |
| Click or **Enter** | Keeps the move, as one step of undo. |
| **Escape** or right click | Gives the move back. |
| **X**, **Y**, **Z** | Locks the move to that world axis (**Y** is up). The axis is drawn through the point in red (x), green (y) or blue (z). |
| The same key again, or **Shift** and the key | Locks the move to the plane without that axis (**Shift+Y** is the ground plane). A third press lets the lock go. |
| A number, with an axis locked | The exact distance along the axis in metres (digits, a minus first, a point; **Backspace** takes the last back). "G Y 2 Enter" lifts the points 2 m. |
| **Ctrl** (or the Snap switch) | Rounds the move to the step. |

The status bar names the move ("G: Y +1.25 m").

- A move up or down sets each point's **fixed height**: the shown height plus the move (for a road, within the heights a road may have). A point that had none becomes a **bump** (see [Heights](Stage-editor-roads#heights)). So Y is the way to raise or lower a road at a point, and points lifted together make a raised stretch.
- A move along the ground keeps the height rule the drag has.
- A tied line's points are the road's and are not grabbed.
- With the road's **Preview before Apply** on, the preview follows the grab.

### The right-click menu of the Lines tool

A right click that does not move the mouse opens the tool's own menu. Its first line names what the click was on. The keyboard works it as the other menus (Up, Down, Right or Enter, Left, Escape), and your favourites about it come first (see [the command palette and the right-click menu](Stage-editor-windows#the-command-palette-and-the-right-click-menu)).

| Clicked on | Commands |
| --- | --- |
| A point (it is chosen as a click chooses it; the chosen points stay when it is among them) | **Split here**, **Start line here**, **Finish line here** (the main road; on a point that has one, they take it off). **T junction**, **Fork** and **Square corner**, each **left** or **right**, and **Crossroads**. **Start a side road here**. **Start a section here**. **Bend radius of the point** (opens the point's box with the cursor in its bend radius). **Delete the point**. The point's box (F2). |
| A line's curve (that line is chosen) | **Join these lines**, **Reverse the race direction**, **Apply the line**, **Delete the line**, **Select the whole line**. |
| A road line's curve | Also **Wall along this road**: a new wall line tied along the whole road on the side you clicked, 4 m from its edge, with the look the next wall would have (see [Along the road](#along-the-road)). |
| A tied line, or its road while the tied line is the one being edited | Also **Start the line here** and **End the line here**: they move its start or end to the place clicked. |
| The ground | **Start a road line here**, **Start a wall line here**, **Start a pole line here**, **Start a stream line here**. The new line's first point is where you clicked. |

A command that cannot be done is greyed, with the reason in its hover: a split on a secondary road, a start line on a road whose ends are not at its points, a junction the palette refuses there, a bend radius on a line's end.

### Apply

Nothing is built while a line is edited. **Apply** (the button, or Enter) builds the line's faces and replaces the ones it made before, as one undo step. The build status line at the top of the Item panel says "Changed, not applied" while the line's points or settings are newer than its faces. Ctrl+Z also undoes the points' edits one by one.

### Walls

![A stone wall on one side of a road and a wooden fence on the other, each made by a wall line](images/walls.png)

A wall line's panel has four tabs: **Point** (when points are chosen), **Look** (the one it opens on: the
[wall looks](#wall-looks)), **Wall** (the settings by hand) and **Along the road**.

On the **Wall** tab, **Kind:** chooses what the wall is. Each kind sets the height, the thickness, where the block stands and the layers; the picture, "Solid" and the snapping stay. Every setting can be changed after.

| Kind | What it makes |
| --- | --- |
| **Fence** | A thin wall: one face seen from both sides, 1.5 m high. |
| **Wall** | A block 2 m high and 0.4 m thick, centred on the line. |
| **Stands** | A tall block, 3 m high and 4 m thick, standing all to the right of the line. |
| **Tree wall** | A thin wall of layers three metres high, piled up like the game's tree walls, with the pictures of the texture browser's Trees list that the stage has (the chosen texture first when it is one of them). Refused when the stage has none. |

The settings of a wall:

| Setting | What it does |
| --- | --- |
| Picture | A texture of the stage. Click one in the Textures window (the list, favourites and collections the faces use), or press "Pick..." beside the picture and click one, or type its number. |
| Height | The height of the wall, which is its first layer's. |
| Post spacing | The length of a piece of wall between posts; the picture repeats on each piece. |
| Solid | Cars are stopped by it. |
| Thickness | 0 makes one thin face seen from both sides. Above 0 the wall is a block that thick, with a top and closed ends, and its pieces meet cleanly at a bend. A bend too sharp for the thickness, or a path that turns back on itself, is refused with the reason. |
| Stands | Where a block is beside the line as it was clicked, first to last: centred on it, to its left or to its right. A small picture shows it (the arrow is the line walked, the grey block beside it). To one side, the block's inner face is on the line. |
| Sides and Top | A block's two pictures, each with a thumbnail, a "Pick..." button and a number field. The top is "like the sides" until one is chosen; **Top like the sides** deletes the top's own picture again. A texture clicked in the list does not change a block: use the "Pick..." buttons. |
| Layers | "Add above..." puts a layer with its own height and picture over the chosen one (four layers at most). See [Columns](#columns-pictures-that-change-along-the-wall). |
| One side only, Face the other way | A thin wall seen from one side: see [One side only](#one-side-only). A block with a board (the look Road closed) has a **Face the other way** for the board. |
| Snap to the ground's corners, Reach (m) | See [Solid walls and the ground under them](#solid-walls-and-the-ground-under-them). |

**Take the look of the picked faces** copies a wall of the stage: select one of its faces with the Move tool first, or up to four stacks side by side for a pattern. The line takes the heights, pictures and flags of the layers standing on each other there, and its Thickness goes to 0 (a wall of the game is thin). A canopy that leans over is not copied.

**How a car meets a wall.** A thin wall is met at its line (see [Solid walls](#solid-walls-and-the-ground-under-them)). A block is met at its own faces: the ground under its foot is cut along the foot's outline, both sides and both ends, so a car driving into it from any side stops at the face it sees, never half inside the block.

**Limits of the numbers.** What is typed in a line's panel is held to the limits below, so the editor never saves a value a line refuses. They are the limits of a line's file ([Line files](Line-files) has them in millimetres): a file with a number past them is refused when read, with the number and its limit; a tie's two limits refuse Apply.

| Number | Limits |
| --- | --- |
| Height, and a layer's height | 1 mm to 60 m |
| Post or pole spacing | 0.5 m to 200 m |
| Thickness | 0 to 20 m |
| A pole's offset | 100 m either side |
| The snap's reach | 0.1 m to 20 m |
| A tie's "From" and "To" along the road | at least 1 m apart, at most 100 km |
| A tie's "From the road's edge" | 0 to 100 m |

A look may be up to 50 m thick ([The file of your looks](#the-file-of-your-looks)), a wall line 20 m.

### Wall looks

The **Wall looks** header of the **Look** tab (the tab a wall line opens on) lays a whole look on the wall line in one click. The settings by hand (the kind, pictures, height, columns, thickness, snap) are on the **Wall** tab.

- Each look is a row: a picture of the wall as it repeats, every column and layer in its own proportion, with its name. Hover for its layers, columns and post spacing; click to lay it.
- The look chosen last has a yellow rim and **starts the next wall line**, for as long as the program runs. With none chosen yet, the next wall takes the first ready-made look whose pictures the stage has, so a wall is never without a picture.
- With no wall line yet, the section is under "No lines yet.": a look chosen then is the next wall line's ("Next wall: ...").

There are three lists.

**Ready-made**: the game's own kinds of wall, with the heights, pictures and repeat the game's stages give them.

| Group | Looks |
| --- | --- |
| Fences | Wooden fence, Wire fence |
| Stone walls | Stone wall, Stone wall block |
| Hedges | Hedge, Hedge low, Hedge mixed, Hedge block |
| Tree walls | Pine wall, Pine wall dense, Spruce wall, Spruce wall low, Spruce wall white foot, Tall spruce wall |
| Barriers | Road closed (the game's concrete bar with one Road Closed board on top, one straight block from the line's first point to its last; see [A road closed to cars](Stage-editor-junctions#a-road-closed-to-cars)) |

The blocks (the two of the stone wall and the hedge, and Road closed) are laid as blocks, the others as thin walls with their layers piled up. A look whose pictures the stage lacks is added only by a click on it.

**From the game's stages**: the walls of every stage of the game, read from your install the first time the section is shown (the program brings none of them). They are listed by the rally's region and then by stage; open a stage's header to see its looks.

- A look's name says what the wall is of and how high it is: "Trees 9.9 m", "Hedge 1.9+0.6 m" (a layer of 1.9 m under one of 0.6 m), "Fence 1.2 to 1.5 m" (it stands at different heights in the stage). Where two looks of a stage would have one name, the game's picture is added ("pic 181"), then the part of it ("pic 181b"), then the number of columns ("x4"), then "mirrored" or "turned".
- The looks that line the most metres of the stage come first. Walls that look the same are one look: the same pictures in the same order with every layer's height within a quarter (or 30 cm), and the stretches of a pattern with its pictures in another order (when they are less than a quarter of the whole). It is laid as most of them stand.
- The tooltip says how near the look comes to the stage's wall: "As the stage has it", or what differs (its heights, which sides it is drawn from, crowns the game leaves off some pieces, pictures the game mixes along it, a pattern of more than 4 columns laid with 4). What fewer than 5% of its pieces have otherwise is not told.
- A kind that no wall line can make is not listed: more than 4 layers, 60 m or more high, or a picture of the stage's own. The stage's header says how many, with the reasons on hover.
- While the stages are read (about a second) the section says "reading the game's stages...". The result is kept in `var/rc2k_game_walls.toml` and made again when a stage's files change; deleting the file is harmless.
- **Read this stage's walls** lists the stage being edited (a mod's stage too) the same way, under "This stage".

A wall look cannot hold everything of a stage's wall: not the faces' corner light (a wall line's faces are lit by the stage's light), not pieces of differing lengths (the posts are laid along your line at the spacing), not pictures laid at random.

**Yours**: the looks you saved. Type a name and press one of the two buttons; each of yours has **Rename** and **Delete** (asked first).

| Button | What the look is made from |
| --- | --- |
| **From this wall** | The wall line's settings as they are. |
| **From picked faces** | A wall's faces selected with the Move tool: one stack of faces, or up to four stacks side by side along the wall. The layers, their pictures and how each picture lies come from the faces; the post spacing, thickness and "Solid" from the line. |

A mod may ship looks too: see [Presets a mod ships](#presets-a-mod-ships).

#### How the game's walls are found

Of use to see why a look is listed as it is; not needed to lay a wall.

A piece of wall is a stack of upright faces (four corners each, 0.5 m high or more, stacked by the edges they share) whose foot stands within 150 m of the road. Two faces back to back are one piece seen from both sides. Pieces whose feet end at one place are strung into rows; where more than two meet, each goes on in the one that carries on in about the same line, is drawn from the same sides and is about as high (within 35%), so that a hedge, the tree wall behind it and the single trees before it stay apart. Each row is cut into stretches whose pictures go round in a pattern of 1 to 8 columns, at least twice and over 3 pieces or more. Where only the lowest layer goes round and the layers above come and go (crowns on some pieces), the stretch is taken whole, each layer with the picture most of its pieces have.

Stretches of one pattern and about one height (each layer within 15%) are one kind. Its layers' heights and its post spacing are the means of its pieces, rounded to 1/16 m. It is "Solid" when most of its pieces stand on ground the car meets as a wall, and laid from one side only when most of its pieces are drawn so. A kind of fewer than 12 pieces in the stage is left out, and one of fewer than 24 that stands only in rows shorter than 6 pieces.

### One side only

A thin wall can be **One side only** (a check box of the Wall tab): one face seen from one side, as the game's own walls are, with nothing behind it. It is off for the ready-made looks, and on for a look read from the game's stages when most of that kind of wall is so. The face is seen from the right-hand side of the way the line runs; **Face the other way** turns it to the left-hand side. A block is always seen from both sides.

### Columns: pictures that change along the wall

A wall's pictures can go round in a pattern of 1 to 4 **columns**. The first piece between posts takes the first column's pictures, the next the second's, and so on round again, in every layer. A block's sides and end caps take their piece's column too.

The **Wall** tab shows the whole wall as one picture, every column side by side and every layer on top of each other, as wide and as high as they are laid; the pattern's repeats after it are dimmed. Hover a picture for its column, layer and texture. A click chooses it (a yellow rim), and what is under the picture is about the one chosen:

- **Pick...** or the texture number changes the picture. A click in the Textures window does the same.
- **Turn** turns it a quarter to the right, **Mirror** mirrors it left to right. How it lies is said beside them.
- **Column: Add** puts a column after the chosen one, with its pictures; **Take away** takes it out; **Left** and **Right** move it along the wall.
- **Layer: Add above...** puts a layer over the chosen one, with the picture picked next; **Take away** takes it out; **Down** and **Up** move it. The height field is the chosen layer's.
- **Take the look of the picked faces** gives the line the layers and the columns of the picked faces at once. The faces are read from the end of the wall with the smaller x (then z), whatever order they were picked in, and each picture's order is worked out so that the line lays it as the picked face has it. A layer's height is the mean of the stacks'. Stacks whose layers differ much, or in number, are refused.

### What a look holds, and its pictures

A look holds the make (fence, wall, stands or tree wall), each layer's height, the columns with each picture's order, the picture of a block's top, the post spacing, the thickness, which side a block stands on, "Solid" and "One side only".

A look names its pictures by what they are, not by the stage's texture numbers, which differ from stage to stage. Laying it finds the stage's texture with that picture, or adds one, and says so. It never takes another picture in its place.

| The stage | A picture the stage lacks |
| --- | --- |
| A stage of a mod | A texture is added to the stage, past its first 256 if need be (see [More than 256 textures](Stage-editor-objects-and-pictures#more-than-256-textures)). |
| A course a mod's program builds (the Connected rally's joins mode) | The picture is added by a texture entry in the mode's document, the course is built again with it and then the wall is laid. A mode that does not take textures refuses. |
| A stage of the game (an edit list) | Refused with the reason; nothing changes. |

A look may also name a **picture a mod adds** (a `[[picture]]` of the mod's `assets.toml`, see [Adding models and pictures](Adding-models-and-pictures)) by its id, which is the same on every machine.

- Laid in a stage of a mod, it uses the stage's copy of that picture, or copies the picture into the stage's folder as a new texture (with the surface and look of the texture the wall has now).
- It is refused, naming the mod, when the mod is not in force, when the mod is kept in an archive, or in a stage of the game.
- A look that uses a picture file of the stage's own that is not a mod's picture cannot be saved. The refusal tells how to make it one: put the file in the mod's `pictures/` folder, list it in `assets.toml`, put that picture on the stage and save again.

### The file of your looks

Your looks are kept in `var/rc2k_wall_presets.toml` (next to the texture sets), which can be written by hand:

<!-- example: wall_presets -->
```toml
format = 1

[[preset]]
name = "Pine wall"
make = "tree wall"          # fence, wall, stands or tree wall
spacing = 8000              # the length of a piece between posts, in millimetres (500 to 200000)
thickness = 0               # millimetres, 0 to 50000; above 0 the wall is a block this thick
stands = "centred"          # centred, left or right (only with a thickness)
solid = true                # true when left out
one_sided = true            # a thin wall drawn from one side only, as the game's walls are; false when left out
# top = { texture = "game:2948" }   # a block's top (only with a thickness)

[[preset.layer]]            # from the ground up, 1 to 4 layers
height = 10000              # millimetres, 1 to 60000
columns = [{ texture = "game:2021", order = 1 }, { texture = "game:2020", order = 1 }]

[[preset.layer]]
height = 4188
columns = [{ texture = "game:2017", order = 1 }, { texture = "game:2016", order = 1 }]
```

| Key | Needed | Value |
| --- | --- | --- |
| `name` | yes | At most 40 characters, no space at its start or end, no name twice. |
| `make` | yes | `fence`, `wall`, `stands` or `tree wall`. |
| `spacing` | yes | Millimetres, 500 to 200000. |
| `thickness` | no (0) | Millimetres, 0 to 50000. |
| `stands` | no (`centred`) | `centred`, `left` or `right`; other than centred only with a thickness. |
| `solid` | no (true) | |
| `one_sided` | no (false) | Only without a thickness. |
| `top` | no | A picture; only with a thickness. |
| `board` | no | Only with a thickness: the wall is a bar, one straight block from the line's first point to its last, sunk below the ground, with one board on its far edge, `{ front = <picture>, back = <picture>, height = <mm>, length = <mm> }`; the two pictures have the same `order`, `height` 1 to 60000, `length` 500 to 200000. |
| `[[preset.layer]]` | at least one | 1 to 4 layers from the ground up, each with a `height` (millimetres, 1 to 60000; all together less than 60000) and `columns` (1 to 4 pictures; every layer has the same number). |

A picture is one of:

- `texture = "game:<number>"`: a texture kind of the game's own, 1 to 63999. An optional `record` (256 hexadecimal digits) is the texture's own record, for a picture laid in a window of its own.
- `texture = "added:<mod>/<picture>"`: a picture a mod adds. It has no `record`.

Each may have an `order` (0 to 7; 0 when left out).

The file holds at most 256 looks and 1 MB. A file that cannot be read (an unknown key, a name twice, a number out of range, a texture that is no texture) is left as it is and named in the panel with the reason; nothing is written over it.

The wall line's own settings in its `[[line]]` hold the stage's texture numbers, and a `pattern` table when the wall has columns (see [Line files](Line-files#wall-kind--wall)).

### A wall line from faces

"Wall line from the picked faces" (above the list of lines) starts a wall line through the corners, at the foot, of the faces selected with the Move tool. The points are then yours to move, add or delete.

- **Picked ground faces**: the corners are strung from the one farthest from their middle to the nearest one not taken yet, so a row of faces comes out in order.
- **Picked wall faces** (upright faces): the line follows the wall's foot, its points on the foot's corners in order along the wall. Stacked layers count once. End caps and fins (faces square across the wall with a foot of at most 5 m) are left out, so picking a wall with its caps gives the same line. A wall that forks, or whose pieces are apart, falls back to the strung corners.

The new line takes the picked wall's look at once (height, picture, layers, as a thin wall) and the status line says so. Starting a wall line by a click does the same while a wall's faces are picked.

The line's points are corners, so it runs straight between them, and **Snap to the ground's corners** is off, so it keeps to the picked corners. Switch Snap on to have it follow the ground's edges.

A wall line with no picture says in its panel which buttons give it one.

### Along the road

In a stage made with New stage, a wall or a row of poles can be **tied** to a road line. A tied line's points are worked out from the road, one every 3 m, and are not yours.

Three ways to tie a line:

1. Press **Tie along the road (Road line N)** at the top of the line's **Along the road** tab (one button for each road line). The line is tied along that road from where it is.
2. Lay the first two points of a new wall or pole line beside a road (both within 12 m of its edge, on one side, running the road's way). The editor asks **Along Road line 1? Yes / No**.
3. Right-click the road line and choose **Wall along this road**: the quickest way to a wall along a whole road.

The tie's settings are on the **Along the road** tab:

| Setting | What it is |
| --- | --- |
| Road | The road line the line follows. |
| Side | Right or left as the road is driven, or **both**: the line runs along the right and then along the left, with a gap between them so that no wall crosses the road. |
| From, To | The stretch of road, in metres along it. **Whole road** sets them to the road's start and end. |
| From the road's edge | The distance from the road's edge, or from the outer edge of its sidewalk where it has one. |
| Go round the corners | On (as for every line tied anew): at a junction on its side the line follows each corner round, beyond the kerb, sidewalk and verge, to the road that leaves there. Off: it stops where each corner begins to turn. |

Three green circles on the road in the view drag the start, the end and the distance (a line on both sides has them on its right). Each says what it holds in metres, and while one is dragged the line shows where it will stand and the numbers in the panel follow it; one undo step a drag.

- **Dragging an end.** It follows the road near where it was (within 40 m along it), so it does not jump to another stretch where the road comes back past it, a hairpin or a junction's other road. **Ctrl** (or the Snap switch) rounds it to the step, as a grab does.
- **The line's own points.** Dragging one of them within 15 m of an end moves that end. The points between follow the road and are not moved by hand: the status line says so.
- **G** on a tied line takes its end nearer the mouse: move the mouse along the road and click to keep it, or right-click or press Escape to give it back.
- **Go to** beside **From** and **To** puts the camera at that end.
- **Right-click** the line, or its road while the line is the one being edited: **Start the line here** and **End the line here**.
- **An end put in an opening** (a junction's mouth on its side, or a ford) by a drag, the menu or a typed number goes to the nearer edge of the opening, where the line may stand. The other end stays where it is.

- **When the road is applied again**, the tied line is laid along the new road in the same step and built again with the other lines. If the road moved sideways or up, the wall goes with it and stands on the new ground. A line tied to a road never applied follows the road line as it is.
- **Cuts.** The line is cut only on a side that is open, so no wall stands across a road or in the water:

  | At | The tied line |
  | --- | --- |
  | a road leaving its road on its side (a crossroads opens both sides) | is cut: it stops where the corner begins to turn at the line's own distance, so the gap is only the opening and its corners |
  | the end of its road at another road | is cut the same way |
  | a ford (its ramps and bottom, both sides) | is cut |
  | the side no road leaves (the other side of a T, a fork or a Y) | goes on along the road's edge as if there were no junction |
  | a junction where its road turns, on the inside of the turn | goes round the corner between the road's two arms, gone round or not |
  | a square corner of the road's own | is not cut: on either side it goes round the corner in one run |
  | an open side, with **Go round the corners** | follows each corner round: an arc about the corner's middle, as the bands beside the road go round it, or one sharp turn where the corner is too tight for an arc at that distance |

  - **Mates.** Where a line of the same kind (a wall with a wall, poles with poles) tied to the other road also goes
    round that corner, the two end in the corner's middle at one point. Else the line goes round the whole corner and
    ends where the other road's straight edge begins. So walls tied to every road of a junction, on both sides, enclose
    it with only the roads' openings left.
  - Which lines meet is judged from their ties, so the order they are applied in does not matter. Changing a tie or
    deleting a line lays its mates again (Apply builds them).
  - The panel and the status line say how many places the line was cut at on its side(s). A piece between two cuts
    shorter than a metre is left out.
- **Lines already built.** A tied line already built stays as it is until its road or the line is applied again. A tie
  without Go round the corners stops at each corner: tick it to go round.
- **Editing.** A tied line is not edited point by point: clicks and Delete are refused with the reason. **Untie** lets it go; its points stay where they are as a line of its own, and a cut stays a cut.
- **Deleting the road** leaves the tied line with a message to untie it.

### Attaching a wall's end to another wall

The start or the end of a wall line (a fence, a wall, a tree wall, stands) can be **attached** to an end of another wall line. The two then stand at one place, with no gap between their last posts, whatever each of them snaps to or is tied to. Nothing is attached unless you press the button.

Choose the line's first or last point. At the foot of the Item panel:

| Control | What it does |
| --- | --- |
| *Attach the start to Wall line N's end*, *Attach the end to ...* | One for each end of another wall line within 12 m, the nearest first. |
| **Detach** | On an attached end: lets it go where it is, as a point of its own. |

- **Which ends.** A line's start and end. Where a line is cut, as a tied line is at a junction's opening, also the two ends there: *Wall line N's end before gap 1* is where it stops, *Wall line N's start after gap 1* where it goes on. The gaps are counted along the line.
- **The end follows.** When the other line, the road it is tied to, its tie or its snapping moves that end, the attached end moves with it in the same step. **Apply** on the other line, or on the road, also builds the attached line again if it was built before.
- **Only the end is placed.** The attached point does not snap; the stretch to it runs straight, as to a point with *Snap this point* off. The other points of the line snap as before.
- **Heights.** The foot of the last post is at the height of the other line's foot. Each line keeps its own height, so the tops may differ. Thick walls share the place of their lines (see *Stands* above): at an angle their ends overlap a little on the inside of the turn.
- **Junctions that come and go.** When the other line gets another number of cuts, the end stays on the cut it was at. If that cut is gone, the end is let go where it is, and the Messages window (or what Apply says) tells you.
- Two walls may close a loop: A's end on B's start and B's end on A's start.
- A line that is tied to a road cannot be attached by its own ends: the tie places them. Attach the other line to it instead. Two tied lines meet at a corner with **Go round the corners**.
- Poles are not attached: two of them would stand at one place.

Refused:

- moving, lifting or deleting an attached end on its own (Detach first), and tying its line to a road;
- deleting a line that has another attached to it;
- joining attached lines (detach first);
- ends attached to each other in a ring (A's end on B's end while B's end is on A's end).

The attachment is kept in the lines file (`attach_end` on the end point, see [Line files](Line-files)).

### Solid walls and the ground under them

A solid wall is made of the ground under it, and how depends on **Snap to the ground's corners**, a tick of the Wall tab (on for a new fence; a wall tied to a road does not snap, it follows the road's own edge):

- **Snap on**: the wall runs along the ground's edges and cuts nothing.
- **Snap off**: the line cuts the ground faces it crosses.

Why: the game finds a wall where the car passes between two ground faces that carry the two "wall bits" (two of a face's switches). So a solid fence is made of the ground's faces, not of the fence's own: the face on the line's left gets one bit, the face on its right the other. A fence that is not solid is only drawn.

**With Snap on, the wall runs along the ground's edges and cuts nothing.**

- Each point you click or drag goes to the nearest corner of a ground face within the **reach** (the Wall tab's **Reach (m)**). A new wall's reach is 16 m on a stage made with New stage (the size of its land's largest faces, so a point laid anywhere finds a corner) and 5 m on a game's stage; a wall already made keeps its own. A corner on the ground's boundary counts, such as the foot of an existing wall, so the new wall meets it exactly.
- Between two points the fence follows the ground's edges from corner to corner, keeping as near as it can to the line you drew. The preview shows the way before you Apply, in blue.
- The two faces beside each edge are made again just as they were, with the wall bits, so the road and the verge show exactly their pictures. A stretch over the ground's boundary has one face beside it and is not solid.
- The wall's posts are the ground's corners it runs over, not a post every spacing.
- A point with no corner of the ground within the reach is laid on the ground where it is, as a point not snapped is: the stretches to and from it run straight and cut the ground they cross. The first such point of a line is told in the status line.
- Where no way over edges joins two points' corners, that stretch is ringed in red and Apply is refused: "no way over the ground's edges joins points N and M: add a point between them or turn Snap off".
- The bits are not used where they would make a wall somewhere else (a face on both sides of the line, or one that meets a face with the other bit across an edge the line is not on). The wall is then not solid there.

So a fence along the side of a road needs two rough clicks near its corners.

The way between two points is searched in a corridor as wide as the reach on each side of the drawn line. Of the ways no more than 1% longer than the shortest, the one that strays least from the line is taken, so the wall may zigzag along edges where that is no longer but does not go out to a farther row of corners and back. Where the corridor holds no way it is widened, up to half the stretch's length. Points that stand at one place (the copies of a corner that a mod's builder makes) count as one corner.

**Snapping per point.** Each point of a snapping wall has its own **Snap this point** tick (the Point tab; kept in the lines file as `free`), ticked for a new point. **Alt+click** while drawing places a point that is not snapped.

- A point not snapped stays where it is put, and the stretches to and from it are laid as with Snap off.
- Ticking it again takes the point to the nearest corner.
- So a wall may start free in the middle of a field and then keep to the road's edge.

**With Snap off, the line cuts the ground faces it crosses.**

- Each face crossed is taken apart into its two triangles, and those are cut into pieces along the line. The pieces on one side carry one wall bit, those on the other side the other. A straight stretch is one cut; a curve is followed to within 3 cm.
- The faces cut are deleted and the pieces are the line's.
- **Deleting the line** (or Apply again, or joining it to another line) puts the faces it cut back as they were, in whatever order lines are deleted, and Ctrl+Z takes that back too. Where you edited a piece of a cut face by hand (its picture, its corners), that face stays away and all its pieces stay as plain faces, so your work stays and the ground has no hole.
- Only faces of the stage's own file are cut, not faces that other lines or hand edits added. A line that crosses no face it may cut is not solid, and the message says so.
- Where the line runs along an edge the ground already has (a corner within 0.3 m of the line is taken as a place of the line), nothing is cut: the two faces beside the edge are made again with the bits, as with Snap on.
- A face that a route marker names as its ground is named as face 0 afterwards, as for any face deleted (only the computer driver's choice of surface reads it). The message says how many.

**The picture of a cut face.** A face lays its picture on its four corners in one of eight orders; it has no texture coordinates of its own. So a piece cannot always show the part of the picture it covered:

- a picture the game maps from the world's x and z (a setting of the texture) shows exactly as before on the pieces;
- any other picture is laid on each piece the way it ran on the face, squeezed to fit, so the picture changes along the wall.

**The foot follows the ground.** A wall's foot stands on the ground at every post and, between posts, where the ground bends under it: a ridge or a dip more than 2 cm off the straight foot gets a post of its own. The top of a block (a thick wall's, a closed road's bar) is not ground: a line that meets a block or crosses it keeps its foot on the land under it, and does not snap to the block's corners. A corner point is a place of the wall and of its posts, so the wall goes right up to the corner on both sides. A chosen point's place in the Item panel names its height on the ground.

### Poles

Poles are objects standing on the ground along the line.

| Setting | What it does |
| --- | --- |
| Object | Chosen from the same grid as the New object tool's ("Use object N (chosen in the Objects window)"); it takes a slot of the stage's table as that tool does. A line with no object refuses Apply: "choose the object first". |
| Spacing | The metres between two poles along the line. |
| Offset | How far to the left of the way the line goes (negative: to the right). |
| Turn (degrees) | -180 to 180, added to the line's direction. |
| Faces across the line | Turns the poles across the line. |

### What a line owns

The faces and object markers a line makes are ordinary added faces that the line owns. The edit list's `[[line]]` keeps the points, the settings and the faces' numbers, with a check number of each.

- Apply replaces only the line's own faces.
- A face of a line that was **edited by hand** (another look, light or place) is kept when the line is built again and **flagged in red**. It stays the line's: delete it, or the line, to be rid of it.
- A face deleted by hand leaves the line.
- A line that would take the course past the game's room for faces is refused, naming the line.
- In a course a mod's program builds, the tool has the same limits as the New object tool: the course is changed by the mode's entries alone.

### The stream line

A **stream** is a line whose channel is cut into the ground and laid with water, as the game's own stages make their streams. Only streams are made: there are no ponds. It works on any stage, the game's own included.

A stream has three parts:

- the **water**: flat faces at the water's level with a water picture over them (the water of a ford is the same);
- the **bed** below it, which the wheels take as a wet surface (the game's splash, sound and slowing happen by its own rules, as in a ford), dimly lit as the game's beds are;
- the **banks**, which rise from the water's edge to the ground beside it.

To make one:

1. Press **New line: Stream** (or "Next line is a stream" in the command palette).
2. Click the ground for each point.
3. Press Apply (Enter).

#### Settings of a stream

| Setting | Range | To start with | What it is |
| --- | --- | --- | --- |
| Water width | 0.3 to 30 m | 4 | |
| Depth of the bed | 0.1 to 3 m | 0.6 | Below the water. |
| Bank each side | 0 to 30 m | 4 | The width from the water's edge to where the bank meets the ground. A narrower bank is a steeper one. 0 is an upright side of the bed's picture, which a car can fall into (the player resets). |
| Water below the ground | 0.05 to 2 m | 0.3 | |

The bed's sides slope at 45 degrees, so the water must be at least twice the depth plus 10 cm wide (a 0.3 m stream is at most 0.1 m deep). Anything else is refused with the numbers.

#### Pictures of a stream

| Part | Its picture |
| --- | --- |
| Water | Chosen like a ford's: "Pick..." opens the texture browser on its **Water** list, or click a texture of the stage's table, or type the number. A new stream starts from the first water picture the stage has. |
| Bed | A new stream's bed has the picture of the ground it lies on. A pick sets one; "Use the ground's own picture" goes back. |
| Banks | As the bed. Banks with no picture of their own are laid with the bed's: "Banks of their own picture" gives them one, "Banks as the bed" goes back. |

- A picture chosen for the bed or the banks is laid **along the stream**, its right the way the line goes and its top up the bank, so a bed of pebbles or a bank of turf does not run across the channel.
- Each part takes a **run of 1 to 8 pictures** laid one after another along the stream, every two metres, and round again, as a road section's run is. The first picture is the part's own; the rest are added under it with "Add the chosen texture to the run" or typed; "Delete" takes one out.
- Under each part, *Ready-made and saved looks* lays a road look as that part's pictures (the same lists as the road's: see [Road presets](Stage-editor-roads#road-presets)), adding the stage's missing textures as a road look does.

#### Stream looks

Above the three parts, **Stream looks** lays the water, the bed and the banks together in one click. Each look is a row of its pictures (the water's, then the bed's, then the banks').

- **Ready-made** are the game's own streams: **Stream with stony banks** (water and bed of one picture, banks of another), **Stream, one picture** and **Canal with walls** (banks of two pictures in turn). A picture the stage lacks is added as a road look's is.
- **Yours**: type a name and press **From this stream** to keep the three parts' pictures, each with its run. A part left on the ground's own picture, or water with none chosen, has no picture to keep and is refused, naming the part; a picture of the stage's own folder is refused as a road look's is. *Rename or delete yours* renames a look or deletes it (after a question).
- **A mod's** `[[stream]]` looks in its `presets.toml` are listed under "From the mod ..." (see [Presets a mod ships](#presets-a-mod-ships)).

Yours are kept in `var/rc2k_stream_presets.toml`. A file that cannot be read is left as it is and named in the panel; nothing is written over it.

<!-- example: stream_presets -->
```toml
format = 1

[[look]]
name = "Brook with turf banks"
water = [{ texture = "game:6801" }]                # 1 to 8 pictures, in order along the stream
bed = [{ texture = "game:6801" }]
banks = [{ texture = "game:5824" }, { texture = "added:sample_mod/turf" }]   # a mod's own picture goes by its id
```

#### How a stream lies

- The channel is laid in cross-sections two metres apart along the line. The line's points are corners or curves as for a wall, and a bend radius works too.
- The water lies *Water below the ground* under the lowest ground of its stretch, smoothed along the line so that it rises and falls gently with the land, and flat across. A stream's points have no height of their own, and the height controls say so; a point with a fixed height or a gap refuses Apply.
- An end of the stream that is the line's own end closes to the ground's height over 8 m, so nothing is left open there.
- A bend too sharp for the width (a corner of more than 120 degrees, or banks that would fold over each other) is refused, naming the place.

#### The ground a stream takes

- The ground faces under the channel are cut along its outer edge and the part under the channel is deleted. What lies outside is made again as pieces that keep the face's picture, so there is no gap and nothing lies twice.
- Only faces of the stage's own file are cut, not faces another line made. A stream laid over a wall's cut ground lies over the pieces; the overlaps view shows them.
- A marker standing on a face that was cut stands on the course's first face afterwards (the message says how many).
- A line with no ground under a place of its channel is refused, naming the place.
- Deleting the line, or Apply again, puts the ground back first.

#### A stream and a road

A stream may not run onto a road line's road. Where its channel comes within a metre of the road (verge and sidewalk counted), one of three things happens:

| At the road | What is built |
| --- | --- |
| The road has a **ford** there | The stream stops 1 m beyond the ford's bank, at its full width, with its end walled up, and goes on beyond the road. The ford's own water takes its place across the road. |
| The stream is set to **pass under roads** | A small bridge (below). |
| Neither | The stretch of the stream near the road is left out and a warning names the road and the place. Make a ford at the road line's point near it ("Make a ford here") and apply again, or move the stream. |

Lay the line straight across the road, from a point on one side to a point on the other.

On the game's own stages, which have no road line, the stream cuts what it crosses, roads included: keep it off the roads.

#### A small bridge

*Pass under roads as a small bridge* (in the stream's panel) lets the line cross a road without a ford, in a culvert as the game's own small bridges are made.

- The road is the deck: its faces and height are not touched and no ground under it is cut.
- Under the road the water dips to *Headroom under the road* (0.6 to 4 m, 1.5 to start with) below the road's surface, and rises back to its own level over 6 m before and after.
- At each side of the road a **mouth** is built: an **arch** face over the water (the opening is see-through, so you look into the culvert) and a plain **stone** wing each side out to the ground's edge. The wall's top meets the road's underside with no gap, and no face of the bridge lies on or above the road.
- Under the road the channel's sides are the bridge's stone.
- The pictures are the arch and plain stone of one of the game's culverts, brought into the stage's table when it has none; "Pick..." chooses others.

The bridge is **solid**. A car driven up the channel stops at the arch and is never lifted onto the deck; a car driven along the road to its edge meets the same wall as a parapet; the banks and the ground beside are driven on as ground. (The channel's ground for 0.5 m before each mouth carries the wall bits, since the game finds no wall in an upright face. The faces under the road, the arch and the wings are flagged *not driven on*.)

A bridge is **refused**, with how far off it is and the place marked in the view, when:

| What is wrong | Limit |
| --- | --- |
| The road's built width at the crossing | under 3 m or over 24 m |
| The stream's angle to the road | more than 25 degrees off square |
| The road's turn within the channel's reach of the crossing | more than 10 degrees |
| The stream either side of the road | less than 10 m (the 8 m over which an end closes, and 2 m), counted from the road's built edge (the outer edge of its verge and sidewalk). The refusal says how many metres to move the stream's first or last point. |
| Two bridges | under 12 m apart (twice the 6 m over which the water dips) |

Other cases:

- A road is built only between its ends. A stream that passes beyond the end of a road does not cross it.
- A line that begins or ends on the road gets no bridge there; the stretch on the road is left out, with a warning.
- A bridge within 3 m of a junction's stretch of road or of a ford's water is built, with a warning at the crossing: its mouths and the junction's faces overlap, so move the crossing along the road.
- A road that has a ford at the crossing keeps the ford.

#### What a stream line owns

A stream line is saved and kept like the other lines (the edit list's `[[line]]` with `kind = "stream"`: its points and settings, the faces it made and the faces it cut). It is listed in the outliner (F4) as "Stream line N". When a road line is applied the stage is built again and the stream is built again on the new ground. A face of it edited by hand is kept and flagged in red when it is built again.

### Presets a mod ships

A mod may hold a file `presets.toml` at its top, with wall looks, road looks and stream looks for the editor.

- While the mod is in force, they are listed in the Wall looks, Road looks and Stream looks sections under the mod's name ("From the mod ..."), beside *Ready-made* and *Yours*, and are laid like any other.
- A picture the mod adds goes by its id, `added:<mod>/<picture>`, so a mod's looks can use its own pictures. The stage a look is laid in gets a copy of each picture; a stage of the game is refused, naming the mod.
- The file changes nothing in play: it is left out of the mod's fingerprint.

The file has `format = 1` and is written as the players' own files are:

| In `presets.toml` | Is written as |
| --- | --- |
| `[[wall]]` | A wall look's `[[preset]]` (see [The file of your looks](#the-file-of-your-looks)). |
| `[[road]]` | A road look's `[[preset]]` (see [Road presets](Stage-editor-roads#road-presets)). |
| `[[stream]]` | A stream look's `[[look]]` (see [Stream looks](#stream-looks)). |

A mod is not trusted, so the file is read within limits: 256 KB at most, and 64 looks of each kind. A file that is damaged, too large, has a look that cannot be laid, or names a stage's own picture is left out whole, and named under the mod's name with the reason.

<!-- example: mod_presets -->
```toml
format = 1

[[wall]]
name = "Mod hedge"
make = "fence"
spacing = 8000

[[wall.layer]]
height = 1500
columns = [{ texture = "added:sample_mod/hedge", order = 1 }]

[[road]]
name = "Mod gravel"
pictures = [{ texture = "added:sample_mod/gravel" }, { texture = "added:sample_mod/sand" }, { texture = "game:2788" }]

[[stream]]
name = "Mod brook"
water = [{ texture = "added:sample_mod/water" }]
bed = [{ texture = "added:sample_mod/water" }]
banks = [{ texture = "added:sample_mod/turf" }, { texture = "game:5824" }]
```
