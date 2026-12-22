# Stage editor: lines, walls and streams

*Category: [Modding](Modding)*

The Lines tool, and what it builds along a line of points: walls, fences, rows of poles and streams. Roads are on [Roads](Stage-editor-roads), junctions on [Junctions](Stage-editor-junctions). Part of the manual of the [stage editor](Stage-editor).

## Lines

The keys a line is saved with (each with its range and default) are on [Line files](Line-files).

The **Lines** tool (key 4, in the Tools window; it works in any stage and while a mod's mode is open, as the other tools do: in a course a mod's program builds, Apply lays the fence's faces, the ground it cuts and the poles as entries of the mode's document, building again takes the line's earlier entries away first, one Ctrl+Z takes it all back, and the line itself is kept with the document, in the mod's `programs/lines/<target>.toml`, with a mark of each entry it made, so after a restart it is edited and applied again, replacing its own entries; a fence that snaps to the ground's corners lays only the faces beside the edges it runs along, the same but for the wall bits, and cuts nothing) lays
a line of points on the ground and builds a wall (a fence, a wall, stands or a tree wall), a row of objects (poles) or a **stream** along it (see [The stream line](#the-stream-line)).

- **Laying a line.** Click the ground: the first click starts a line (a wall; choose "poles" or "streams" under "The next click starts:" first for a row of objects or a stream),
  each next click adds a point at its end. A click on the line's curve puts a point into it, there. Drag a point to move it
  (the others chosen move with it); Shift+click chooses several, a drag over empty ground is a box that chooses the points in it,
  **G** grabs the chosen points (see below), **Delete** takes the chosen points away, Escape lets go (a drag, the points, the line, then the tool). A point may be a **corner** or a
  **curve** (the line curves through it: a centripetal Catmull-Rom curve, worked out the same on every machine), and its height follows the ground
  unless a **fixed height** is typed for it (between two fixed heights the line slopes). The yellow line is the one being edited; its points are numbered; the other lines are light blue with a dark edge, so they show over a pale reference picture too.
- **Grabbing points with G.** With one point or several chosen (clicked or box-chosen), **G** grabs them as it grabs faces in the Move tool: they follow the mouse over the ground (the level plane through the first point), and a click or **Enter** keeps the move as one step of undo, **Escape** or a right click gives it back. **X**, **Y** and **Z** lock the move to that world axis (**Y** is up, so the height); the same key again, or **Shift** and the key, locks it to the plane without that axis (**Shift+Y** is the ground plane), and a third press lets the lock go. The axis is drawn through the point in red (x), green (y) or blue (z) while it is locked. With an axis locked, a **typed number** is the exact distance along it in metres (digits, a minus first, a point; **Backspace** takes the last back): "G Y 2 Enter" lifts the points 2 m. **Ctrl** (or the Snap switch) rounds the move to the step. The status bar names the move ("G: Y +1.25 m"). A move up or down sets each point's **fixed height** (the shown height plus the move; for a road, within the heights a road may have; a point that had none becomes a **bump**, see Heights), so Y is the way to raise or lower a road at a point, and points chosen together and lifted make a raised stretch; a move along the ground keeps the height rule the drag has. A tied line's points are the road's and are not grabbed. With the road's **Preview before Apply** on, the preview follows the grab.
- **The right-click menu.** A right click that does not move the mouse opens the Lines tool's own menu, about what it
  was on (the keyboard works it as the other menus: Up, Down, Right or Enter, Left, Escape; your favourites about it come
  first, see [Stage editor](Stage-editor-windows#the-command-palette-and-the-right-click-menu)). Its first line names it.
  - **On a point** (of any line; it is chosen as a click chooses it, and the chosen points stay when it is among them):
    **Split here**, **Start line here**, **Finish line here** (the main road; again on a point that has one, they
    take it off), the Junctions row's **T junction**, **Fork** and **Square corner**, each **left** or **right**, and
    **Crossroads**, **Start a side road here**, **Start a section here**, **Bend radius of the point** (opens the
    point's box with the cursor in its bend radius), **Delete the point** and the point's box (F2).
  - **On a line's curve** (that line is chosen): **Join these lines**, **Reverse the race direction**, **Apply the
    line**, **Take the line away**, **Select the whole line** and, on a road line, **Wall along this road** (a new
    wall line tied along the whole road on the side you right-clicked, 4 m from its edge, with the wall look the
    next wall would have; see Along the road).
  - **On the ground**: **Start a road line here**, **Start a wall line here**, **Start a pole line here**, **Start a
    stream line here**: the new line's first point is where you right-clicked.
  Each is greyed when it cannot be done, with the reason in its hover (a split on a secondary road, a start line on a
  road whose ends are not at its points, a junction the palette refuses there, a bend radius on a line's end, and so on).
- **Not in real time.** Nothing is built while the line is edited. **Apply** (the button or Enter) builds the line's faces and replaces
  the ones it made before, as one undo step; a line that is "Changed, not applied" (the build status line at the top of the Item panel) is of older points or settings than its faces. Ctrl+Z undoes the
  points' edits one by one as well.
- **A wall** is made as a **Fence** (thin: one face seen from both sides, 1.5 m high), a **Wall** (a block 2 m high and 0.4 m thick,
  centred on the line), **Stands** (a tall block, 3 m high and 4 m thick, standing all to the right of the line) or a **Tree wall** (thin,
  three metres a layer, the layers piled up like the game's tree walls with pictures of the texture browser's Trees list that the stage has,
  the chosen texture first when it is one of them; refused when the stage has none): the four buttons at the top of a wall's panel set the
  height, thickness, stands and layers, and the picture, "Solid" and the snapping stay; each setting can then be changed.
  It has a picture (a texture of the stage: click one in the Textures window, the same list of pictures, favourites and
  collections the faces use, and the wall takes it; or press "Pick..." beside the picture and click one; the number field stays), a height, a post spacing (the length of a piece of wall between posts, the picture repeating on each) and "Solid".
  **Thickness** (metres): 0 makes one thin face seen from both sides; above 0 the wall is a solid block that thick, with a top and closed ends;
  at a bend the two pieces meet cleanly (a bend too sharp for the thickness, or a path that turns back on itself, is refused with the reason).
  **Limits of the numbers**: what is typed in a line's panel is clamped to the limits the edit list's loader holds, so the editor never saves a value its own loader refuses: height 1 mm to 20 m, a layer's height 1 mm to 20 m, post or pole spacing 0.5 m to 200 m, thickness 0 to 20 m, a pole's offset 100 m either side, the snap's reach 0.1 m to 20 m, and a tie's "From" and "To" (along the road, at least 1 m apart, at most 100 km) and "From the road's edge" (0 to 100 m). A file (`lines.toml`, the edit list) with a number past them is refused when read, with the number and its limit.
  **Stands** says where the block is in relation to the line as it was clicked, first to last: centred on the line, to its left or to its
  right, shown by a small picture (the arrow is the line walked, the grey block beside it); to one side, the block's inner face is on the
  line. **A solid block is met at its own faces**: the ground under its foot is cut along the foot's outline (both sides and both ends,
  whatever the thickness and wherever it stands; with Snap on too, the block's line still keeping to the ground's corners), the ground
  outside the block carrying one wall bit and the ground under it the other, so a car driving into it from either side or an end stops
  at the face it sees, never half inside the block. A thin wall (thickness 0) is met at its line, as below.
  **Sides** and **Top** are two pictures, each with its thumbnail, a "Pick..." button and a number field: the top is "like the
  sides" until one is chosen (the **Top like the sides** button, greyed while it is so, takes the top's own picture away again); a texture clicked in the list does not change a thick wall, it goes to the sides or the top with their "Pick..." buttons.
  **Layers**: the wall's height is its first layer's; "Add a layer" puts a layer with its own height and
  picture above it (up to four layers), and "Take the layers from the picked wall" (select a face of a wall of the stage with the Move
  tool first; Thickness goes to 0, a wall of the game being thin) copies the height, picture and flags of that face's layer and of the
  layers standing on it or under it (a canopy that leans over is not copied).
- **Wall presets and columns.** A **Wall looks** section at the top of a wall's panel (open at first) lays a whole look on the wall line in one click.
  Each look is a row: a **picture** (the first column's pictures of its layers piled up, as tall as the layers are) with its whole name beside it; hover for the layers, columns and post spacing, click to lay it. With no wall line yet (new lines are walls) the section is there too, under "No lines yet.": a look chosen then is the next wall line's ("Next wall: ..."). The look chosen last has a yellow rim and **starts the next wall line** (kept while the program runs; with none chosen yet, the first of the ready-made looks the stage has the pictures of, so a wall made from a road's **Wall along this road** or from the ground is never without a picture; a look the stage lacks a picture of is skipped, which only a click adds). The settings by hand (Make it, pictures, height, columns, thickness, snap) are under **Customise the wall**, closed at first. *Ready-made* are the game's own, grouped by what they look like: **Fences** (Wooden fence, Wire fence), **Stone walls** (Stone wall, Stone wall
  block), **Hedges** (hedge, low hedge, mixed hedge, hedge block) and **Tree walls** (pine wall, dense pine wall, spruce wall, low spruce wall,
  spruce wall with a white foot, tall spruce wall), each with the heights, the pictures and the repeat of them along the wall that the game's stages
  give it; the tooltip of each says its layers, columns, post spacing and whether it is a thin wall or a block. Each is laid with the make it needs: a
  thin wall (one face seen from both sides, its layers piled up) or, for the stone wall block and the hedge block, a block.
  A thin wall can be **One side only** (a check box in the wall's settings; off for the ready-made looks, on for a look read from the game's stages when most of that kind of wall is so): one face seen from one side, as the game's own walls are (towards the road, nothing behind it), not one seen from both. It is seen from the right-hand side of the way the line runs; **Face the other way** (shown with it) turns it to the left-hand side. A block is always seen from both sides.
  **From the game's stages** lists the walls of every stage of the game, read from your install (the program brings none of them) the first time
  the section is shown, under the region of the stage's rally (a header to open, with how many looks it has) and then the stage (a header to open, closed at first, named by the stage with its count of looks; the pictures of a closed stage are not made). A look is a row of its pictures (up to three columns, each layer's picture piled up) with its technical words (heights, picture, columns) in small grey letters; the whole name is the first line of its tooltip. The editor finds
  them as follows: every stack of upright faces (four corners each, 0.5 m high or more, one stacked on another by the edges they share) whose foot
  stands within 40 m of the road the route runs on is a piece of wall; two faces back to back are one piece seen from both sides; pieces whose feet
  end at one place are neighbours, strung into rows (a row parts where three pieces meet). Each row is cut into the stretches whose pieces' pictures
  (each layer's picture and how it lies) go round in a pattern of 1 to 8 columns at least twice and over 6 pieces or more; a stretch whose lowest
  layer goes round while the layers above come and go (the game's hedges and tree walls have crowns on some pieces only, of a few pictures) is
  taken whole, each layer the picture most of its pieces have. The stretches of one pattern (the same however it is met: from either end, at any
  column) and about one height (each layer within 15%) are one **kind**, its layers' heights and its post spacing the means of its pieces,
  rounded to 1/16 m, and "Solid" when most of its pieces stand on ground the car meets as a wall; a kind of fewer than 12 pieces in the stage is
  left out. Each is named by the stage, its layers' heights, the game's picture its first column shows at the foot and its columns
  (the stage's name, cut to the room a name has, then "1.5 m, pic 181" or "10+4.2 m, pic 127 x2": a 1.5 m wall of picture 181, a wall of a 10 m layer under a 4.2 m one, two columns; a second kind of the same words has "#2"). Hover one for its
  layers, columns and post spacing and how near it comes to the stage's wall: "As the stage has it", or what differs: a wall of which part is drawn from the other number of sides than the look is laid
  (a look is laid from one side only when most of the kind's pieces are, else from both), crowns the game leaves off some pieces (laid on every piece), pictures the game mixes along it
  (the most common laid), a height that changes much along it (laid at the mean). A kind no wall line can make (a pattern of more than 4 columns, more
  than 4 layers, 20 m or more high, a picture of the stage's own) is not listed: the stage says how many with the reasons on hover. With a game
  install of the 36 stages the editor finds 427 kinds: 265 laid as the stage has them, 131 near (11 of them only by their sides), 31
  that a wall line cannot make; no game wall's foot is a walled border of the ground, so none is Solid. While the stages are read (a second, on a thread of its own) the section says "reading the game's stages...";
  the walls are kept in `var/rc2k_game_walls.toml` and read from there, made again when a stage's course or settings file changes (deleting the
  file is harmless). **Read this stage's walls** lists the stage being edited (a mod's stage too) the same way under "This stage", its pictures named
  as a saved look names them (so a picture of the stage's own folder that no mod adds makes a kind not listed). What a wall look cannot hold of a
  stage's walls: the faces' corner light (a wall line's faces are lit by the stage's light), one-sided faces, pieces of differing lengths (the posts
  are laid along your line at the spacing) and pictures laid at random. *Yours* are the looks you saved: type a name and press
  **From this wall** (the wall line's settings as they are) or **From picked faces** (select a wall's faces with the Move tool: one stack of
  faces, or up to four stacks side by side along the wall; the layers, their pictures and how each picture lies are read from the faces, with
  the post spacing, thickness and "Solid" of the line), and the look is kept; each of yours has **Rename** and **Delete** (asked first).
  A preset holds the whole look: the make, each layer's height, the **pictures along the wall** (a pattern of 1 to 4 **columns**: the first piece
  between posts takes the first column's pictures, the next the second's, and so on round again, in every layer; a thick wall's sides and end
  caps take their piece's column too), how each picture lies (its **order**, 0 to 7: the turn and flip on the face, set with the slider under each
  picture), the picture of a block's top, the post spacing, the thickness, which side a block stands on and "Solid". A preset names its
  pictures by what they are (the game's texture number: the picture's number times 16 and its place on the sheet, and, for a picture a stage
  placed differently (its window, repeat or mirrored repeat), that texture's own record), not by the stage's texture numbers, which differ from stage to
  stage: laying it in a stage finds the stage's texture with that picture, or **adds one** to the stage (past its first 256, in a stage of a mod;
  see [More than 256 textures](Stage-editor-objects-and-pictures#more-than-256-textures)), and says so. In a course a mod's program builds (the Connected rally's joins mode) the
  table is the program's: a picture its table has is used as it is, and one it lacks is added by a texture entry in the mode's document (with the
  texture's own record, when the picture has one), the course is built again with it and then the wall is laid; a mode that does not take textures
  refuses. It never takes another picture in its place: where the stage cannot take the textures (a game stage's edit list) it is refused with the reason and nothing changes.
  A preset may also name a **picture a mod adds** (a `[[picture]]` of the mod's `assets.toml`, see [Adding models and pictures](Adding-models-and-pictures)) by its id,
  `texture = "added:<mod>/<picture>"`: the id stays the same on every machine, while the game's number for it does not. Laying such a preset in a stage of a mod
  looks for the stage's copy of that picture (a picture file of the stage's own that is the very picture, which the texture browser makes when a mod's picture is put on a face) or
  copies the picture into the stage's folder as a new texture (made like the texture the wall has now: its surface and look), then lays the wall; if the mod is not in force, is kept in an archive,
  or the stage is a game stage (whose edit list carries the game's textures only), it is refused naming the mod. A look that uses a picture file of the stage's own that is
  not a picture of a mod cannot be saved: the refusal tells how to make it a picture of the mod (put the file in the mod's `pictures/` folder and list it in `assets.toml`, then put that picture on the stage and save again). The panel also has **Columns along the wall** (a number) with a
  texture and an order for each layer in each column, and **Take the pattern from the picked faces**, which gives the line the layers and the
  columns of the picked faces at once. The faces are read from the end of the wall with the smaller x (then z), whatever order they were picked in;
  the order of each picture is worked out so that the line lays it as the picked face has it. A layer's height is the mean of the stacks' (a wall built over a slope has pieces of different heights); stacks whose layers differ much, or in number, are refused.
  A mod may ship presets too: see [Presets a mod ships](#presets-a-mod-ships).
  Yours are kept in `var/rc2k_wall_presets.toml` (next to the texture sets): a small file with `format = 1` and a `[[preset]]` for each,
  by hand if you like:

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
  height = 10000              # millimetres, 1 to 20000
  columns = [{ texture = "game:2021", order = 1 }, { texture = "game:2020", order = 1 }]

  [[preset.layer]]
  height = 4188
  columns = [{ texture = "game:2017", order = 1 }, { texture = "game:2016", order = 1 }]
  ```

  `name`, `make`, `spacing` and at least one layer are needed; `thickness` (0), `stands` (centred), `solid` (true) and `one_sided` (false) may be left out, and
  `stands` other than centred and `top` are taken only with a thickness, and `one_sided` only without one. A name is at most 40 characters, with no space at its start or end;
  the layers together are less than 20000 millimetres high; the file holds at most 256 presets and 1 MB.
  Every layer has the same number of columns (1 to 4). A picture is `texture = "game:<number>"` (a texture kind of the game's own, 1 to 63999; any other number refuses the file) or `texture = "added:<mod>/<picture>"` (a picture a mod adds; it has no `record`) with an optional `order` (0 to 7, 0 when left
  out) and an optional `record` (the texture's own record, 256 hexadecimal digits, for a picture laid in a window of its own). A file that
  cannot be read (not this format, an unknown key, a name twice, a spacing, thickness, height or order out of range, a texture that is no texture) is left
  as it is and said in the panel with the reason, and nothing is written over it. The wall line's own settings in `lines.toml` hold the
  stage's texture numbers, and a `pattern` table (the columns, the extra columns' textures and the orders) when the wall has a pattern.
- **A wall line from faces.** "Wall line from the picked faces' corners" (above the list of lines) starts a wall line through the corners,
  at the foot, of the faces selected with the Move tool (a wall's, or the ground's): the corners are strung from the one farthest from
  their middle to the nearest one not taken yet, so a row of faces comes out in order; the points are then yours to move, add or take away.
  When the faces are a wall's (upright faces), the line follows the wall's foot, its points exactly on the foot's corners in order along the wall
  (stacked layers count once; end caps and fins, faces standing square across the wall with a foot of at most 5 m and no longer than the wall's own edge they meet, are left out, so picking a wall with its caps gives the same line; a wall that forks or whose pieces are apart falls back to the strung corners). The new line **takes the picked wall's
  look at once** (height, picture, layers, as a thin wall, as "Take the layers from the picked wall" does) and the status line says so; starting a
  wall line by a click does the same while a wall's faces are picked. The line's points are corners (it runs straight between them, not as a curve) and **Snap to the ground's corners is off**, so it keeps to the picked corners and does not wander along the ground's edges to other corners; switch Snap on to have it follow the ground's edges instead. A wall line with no picture says in its panel which buttons give it one.
- **Along the road.** In a stage made with New stage, a wall or a row of poles can be tied to a road line (the **Tie along the road** button at the top of the line's panel, one for each road line, ties it along that road from where it is; **Along the road** in the panel has the rest). When the first two points of a new wall or pole line lie beside a road (both within 12 m of its edge, on one side, running the road's way) the editor asks **Along Road line 1? Yes / No**: Yes ties the line, No leaves it as it is. The tie is the road, the side of it (right or left as the road is driven, or **both**: the line runs along the right
  and then along the left, with a gap between them so no wall crosses the road), the stretch of road (from and
  to, in metres along it; **Whole road** sets them to the road's start and end) and the distance from the road's edge (from the outer edge of its sidewalk where it has one). A tied line's points
  are worked out from the road, a point every 3 m, not yours: three green circles on the road in the view drag the start, the end and the
  distance (one undo step each; a line on both sides has them on its right), and the fields of the panel type them. A
  wall along a whole road is quickest from the road line's right-click menu: **Wall along this road**. When the road line is applied again the line is laid along the new
  road in the same step (the road moved sideways or up, the wall goes with it, standing on the new ground) and built again with the other lines.
  **The cut:** where a road that meets the tied line's road makes its junction (the stretch the junction takes of the road) and where the
  road has a ford (its ramps and bottom), the line stops short and goes on beyond, so that no wall stands across a junction or in the
  water; the panel and the status line say how many places it was cut at, and a piece left between two cuts shorter than a metre is left out.
  A line tied to a road is not edited point by point (clicks and Delete are refused with the reason): **Untie** lets it go, its points staying
  where they are as a line of its own (a cut stays a cut). Taking the road line away leaves the tied line with the message to untie it.
  A line tied to a road is made as the road was last applied; one never applied is tied to the road line as it is.
  The game finds a wall where the car passes between two ground faces that carry its two wall bits, so a solid fence is made of
  those bits, and it keeps the ground looking as it was wherever it can. **Along edges.** Where the line runs along an edge the ground's
  faces already have (a corner of a face within 0.3 m of the line is taken as a place of the line, and two such corners that an edge joins make
  the stretch between them that edge), nothing is cut: the two faces beside the edge are made again just as they were, with the wall bits
  (the one on the line's left has one, the one on its right the other), so the road and the verge show exactly their pictures. A
  fence along the edge of the road, or across it on one of its cross edges, is solid this way; the solid part is then at most 0.3 m from
  the drawn fence. **Snap to the ground's corners** (a toggle of the fence, on for a new fence, with a reach in metres, 5 to start with, more than half the length of a road's faces, so that a point laid beside a road finds a corner; a wall saved before keeps the reach it has; a wall tied to a road does not snap, it follows the road's own edge):
  each point you click or drag goes to the nearest corner of any ground face within the reach (a corner on the ground's boundary, such as the foot of an existing wall, included: the new wall meets it exactly), and between two points the fence **always** follows the
  ground's edges from corner to corner: the way over edges that keeps nearest to the line you drew inside a corridor as wide as the reach on each side of it (the farthest corner of the way from the line as small as it can be while the way is no more than 1% longer than the shortest way in the corridor, then the shortest of those: zigzags along edges are fine where they are no longer, as a staircase over square faces, but the way does not go out to a nearer row of corners and back, as it did over the fanned triangles of the ground round a junction), over the edges a wall can stand on, else over the ground's boundary; where the corridor of the reach holds no way at all it is widened, up to half the stretch's length, and the nearest way then is taken (the preview shows the way before you Apply). Points that stand at one place, such as the copies of a corner that a mod's builder makes for the faces it fills a gap with, count as one corner, so a wall can run along ground the numbers do not join. So a fence along the side of a road needs
  only two rough clicks near its corners and divides nothing: the line and its points show in blue before Apply, and the drawn fence
  is the same path. **A snapped wall never stands across faces and never cuts or changes the ground**: where no way over edges joins two points' corners at all (or a point has no corner in reach) that stretch is ringed in red in the view and Apply is refused with "no way over the ground's edges joins points N and M: add a point between them or turn Snap off". **Snapping per point**: each point of a snapping wall has its own **Snap this point** tick (the Point tab; one step of undo; kept in the lines file as `free`), ticked for a new point; **Alt+click** while drawing places a point that is not snapped. A point not snapped stays where it is put (it is never refused for having no corner in reach), and the stretches to and from it are laid as a wall with Snap off: straight, with a post every spacing and where the ground bends, cutting the ground faces they cross; the stretches between two snapped points keep to the corners and are refused as above. So a wall may start free in the middle of a field and then keep to the road's edge. Ticking it again takes the point to the corner nearest it. On the edges the line runs along the two faces beside each edge are made again just as they were, with the wall bits (the one on the line's left has one, the one on its right the other), so the road and the verge show exactly their pictures; a stretch over the ground's boundary has one face beside it and is not solid. A chosen point's place in the Item panel names its height on the ground. **The foot follows the ground**: a wall's foot stands on the ground at every post and, between posts, also where the ground bends under it (a ridge or a dip of the ground's faces more than 2 cm off the straight foot gets a post of its own), so it does not float or sink between its posts ; a fence that snaps has no post for the spacing: its posts are the ground's corners it runs over (each face of the wall stands on one edge, with the same corners); a place within 3 mm of a ground face's edge counts as on it. The bits are not used when they would make a wall somewhere else (a face on both sides of the line, or one that
  meets a face with the other bit across an edge the line is not on): the wall is then not solid, with Snap on. **With Snap off the line cuts the ground faces it
  crosses** (each taken apart into its two triangles, the ones the line crosses cut into pieces along it: the pieces on one side of the
  line carry one wall bit, those on the other side the other; a straight stretch is one cut, a curve is followed to within 3 cm) and the
  pieces take the faces' place: the faces cut are taken away, the pieces are the line's. A corner point is a place of the wall and of the
  fence's posts, so the wall goes right up to the corner on both its sides. **The picture of a cut face.** A face has no texture coordinates of its own: it
  lays its picture on its four corners by one of eight orders (the low three bits of its type byte), so a piece cannot show the part of the
  picture it covered. A picture the game maps from the world's x and z (a setting of the texture) shows exactly as the game draws it on the
  pieces; any other is laid on each piece in the order that runs it the way it ran on the face, squeezed to fit the piece, so a face of such a
  picture shows a change along the wall. A face a route marker names as its ground is named as face 0 afterwards
  (as for any face taken away; only the computer driver's choice of surface reads it): the message says how many. A line
  that crosses no face it may cut is not solid (the message says so); only faces of the stage's own file are cut, not faces other lines or hand edits
  added. A fence that is not solid is only drawn.
- **Poles** stand on the ground every *spacing* metres along the line, *offset* to the left of the way it goes (negative: to
  the right), turned along the line plus the **Turn (degrees)** (-180 to 180), or across it with the **Faces across the line** switch. The object is chosen from the same grid as the New object tool's and
  takes a slot of the stage's table as it does.
- **What a line owns.** The faces and object markers a line makes are ordinary added faces that the line owns (the edit list's `[[line]]` keeps
  the points, the settings and the faces' numbers with a check number of each). Applying replaces only those. A face of a line
  that was **edited by hand** (another look, light or place) is kept when the line is built again and **flagged in red**
  (it stays the line's; delete it, or the line, to be rid of it). A face deleted by hand leaves the line.
  A line that would take the course past the game's room for faces is refused naming the line. In a course a mod's program builds
  (the connected rally's join editor) the tool has the same limits as the New object tool: the course is changed by the mode's entries alone.

### The stream line

A **stream** is a line whose channel is cut into the ground and laid with water, as the game's own stages make their streams: flat faces at the water's level with no picture of their own and a water picture over them (the water faces of a ford are the same), the bed below them taken by the wheels as a wet surface (the game's splash, sound and slowing happen by its own rules, as in a ford) and dimly lit as the game's beds are (the water's picture washes a brightly lit bed out to plain white), and banks that rise from the water's edge to the ground beside it. Only streams are made: there are no ponds. Choose "streams" under *The next click starts* (or "Next line is a stream" in the command palette) and click the ground; Apply (Enter) builds it, as for a wall. It works on any stage, the game's own included, and a new stage's water pictures are offered first.

- **Settings.** *Water width* (0.3 to 30 m, 4 by default), *Depth of the bed* below the water (0.1 to 3 m, 0.6), *Bank each side* (0 to 30 m, 4: the width from the water's edge to where the bank meets the ground; a narrower bank is a steeper one, and 0 is an upright side of the bed's picture, which a car can fall into: the player resets) and *Water below the ground* (0.05 to 2 m, 0.3). The bed's sides slope at 45 degrees, so the water must be at least twice the depth plus 10 cm wide (so a 0.3 m stream is at most 0.1 m deep) (refused with the numbers otherwise). The **water's picture** is chosen like a ford's: "Pick..." opens the texture browser on its **Water** list (the game's water pictures), a texture of the stage's table is clicked, and the picture's number may be typed; a new stream starts from the first water picture the stage has. The **bed** and the **banks** each have a picture of their own (a new stream's have the picture of the ground each lies on; a pick sets one, "Use the ground's own picture" goes back, and a stream saved before the banks had their own picture lays them with the bed's until "Banks of their own picture" is pressed, "Banks as the bed" goes back). A picture chosen for the bed or the banks is laid **along the stream**, its right the way the line goes and its top up the bank, however the face's corners are listed, so a bed of pebbles or a bank of turf does not run across the channel. The water, the bed and the banks each take a **run of 1 to 8 pictures** laid one after another along the stream, cell by cell (two metres), and round again, as a road section's run is (the first picture is the one above, the rest are added under it with "Add the chosen texture to the run" or typed, "Remove" takes one out); under each, *Ready-made and saved looks* lays a road look (the same lists as the road's: the ready-made ones, yours in `var/rc2k_road_presets.toml` and the looks a mod ships in its `presets.toml`) as that part's pictures, adding the stage's missing textures as a road look does. Above the three parts, **Stream looks** lays **the water, bed and banks together** in one click. *Ready-made* are the game's own streams (found by looking at what lies beside the faces the game's stages make wet: the water's face, and the faces above and below it): **Stream with stony banks** (stages 63 and 66: water and bed of one picture, banks of another), **Stream, one picture** (stages 61 and 64) and **Canal with walls** (stage 72: banks of two pictures in turn); a picture the stage lacks is added as a road look's is. Each look is a row of its pictures (the water's, then the bed's, then the banks'), click one to lay it. **Yours** are kept under the pictures: type a name and press **From this stream** to keep the water's, bed's and banks' pictures (each with its run, in order) as they are now (a part left on the ground's own picture, or the water with none chosen, has no picture to keep and is refused, naming the part; a picture of the stage's own folder is refused as a road look's is), *Rename or delete yours* renames a look or deletes it (after a question). They are kept in `var/rc2k_stream_presets.toml`, a file of its own as the wall and road looks have, and a file that cannot be read is left as it is, said in the panel, and nothing is written over it. A mod's `[[stream]]` looks in its `presets.toml` are listed under "From the mod ..." (see Presets a mod ships). The looks of one part ("Ready-made and saved looks" under each part) are the road looks above.

<!-- example: stream_presets -->
```toml
format = 1

[[look]]
name = "Brook with turf banks"
water = [{ texture = "game:6801" }]                # 1 to 8 pictures, in order along the stream
bed = [{ texture = "game:6801" }]
banks = [{ texture = "game:5824" }, { texture = "added:sample_mod/turf" }]   # a mod's own picture goes by its id
```

- **How it lies.** The channel is laid in cross-sections two metres apart along the line (the line's points are corners or curves as for a wall; a bend radius works too). The water lies under the lowest ground of its stretch by *Water below the ground*, smoothed along the line so that it rises and falls gently with the land and is flat across; it lies the same on every machine. Each end of the stream that is the line's own end closes to the ground's own height over 8 m, so nothing is left open there (an end at a ford is walled up instead, see below). A stream's points have no height of their own (the water follows the ground); the height controls say so. A bend too sharp for the width (a corner of more than 120 degrees, or banks that would fold over each other) is refused naming the place.
- **The ground it takes.** The ground faces under the channel (water and banks) are cut along its outer edge and the part under the channel is taken away; what lies outside is made again as pieces that keep the face's picture, so there is no gap and nothing lies twice. As for a wall, only faces of the stage's own file are cut, not faces another line made (a stream laid over a wall's cut ground lies over the pieces: the overlaps view shows them). A marker standing on a face that was cut stands on the course's first face afterwards (the message says how many). A line with no ground under a place of its channel is refused naming the place. Taking the line away, or Apply again, puts the ground back first.
- **Roads.** A stream may not run onto a road. Where its channel comes within a metre of a road line's road (its verge and sidewalk counted) the road must have a **ford** there; the stream then stops short of the ford's bank (1 m beyond it), at its full width, with its end walled up (the ford's own water takes its place across the road), and goes on beyond the road as a stream of its own. Lay the line straight across the road, from a point on one side to a point on the other: the stretch of it that lies across the road and the ford's bank is left out. Where a road has no ford (and the stream is not set to pass under it) the stretch of the stream near the road is **left out**, as a ford's is, and a **warning** names the road and the place along it: make a ford at the road line's point near it ("Make a ford here") and apply again, or move the stream. A stream may instead pass **under** the road as a small bridge (next item). On the game's own stages, which have no road line, the stream cuts what it crosses, roads included: keep it off the roads.
- **A small bridge.** *Pass under roads as a small bridge* (in the stream's panel) lets the line cross a road line's road without a ford, in a culvert as the game's own small bridges are made. The road is the deck: its faces and height are not touched, and no ground under it is cut. The channel runs on under the road with the water dipped to *Headroom under the road* (0.6 to 4 m, 1.5 by default) below the road's surface, rising back to its own level over 6 m before and after; at the two places where the stream meets the road's built edge a **mouth** is built, a wall across the channel from the water's edge out to the ground, up to the road's surface and no further (the wall's top edge meets the road's underside with no gap, and no face of the bridge lies on or above the road): an **arch** face over the water (the stage's arch picture, whose opening is see-through, so you look into the culvert) and a plain **stone** wing each side up to the ground's edge. Under the road the channel's sides are the bridge's stone (steep or upright, whatever the banks' width: the earth banks meet the stone at the mouths). The channel faces under the road, the arch and the wings are flagged *not driven on* (as the game's own bridge at Bothwell is), and the bridge is **solid**: the game finds no wall in a face that stands upright (its ground search looks from above), so the channel's ground for 0.5 m before each mouth (outside the road: the stream gets a cross-section there) carries the solid-wall bits. A car driven up the channel stops there, at the arch (it is never lifted onto the deck: the game's ground search finds the road above a car whose wheels are under its edge), a car driven along the road to its edge meets the same wall as a parapet, and the banks and the ground beside are driven on as ground. The pictures are the arch and the plain stone of stage 72's culvert, brought into the stage's table when it has none ("Pick..." chooses others). A bridge is refused, with how far off it is and where, when the road's built width at the crossing is under 3 m or over 24 m, the stream crosses more than 25 degrees off square, the road turns more than 10 degrees within the channel's reach of the crossing, the line has less than 10 m of stream either side of the road (the channel closes and dips there; the 10 m are counted from the road's built edge, the outer edge of its verge and sidewalk, not from the asphalt: the refusal says how far that edge is from the road's middle and of what it is made, how many metres to move the stream's first or last point, and the place is marked in the view), two bridges are under 12 m apart. A road is built only between its ends (the main road with its run-up and run-out, a side road to the middle of the road it ends on): a stream that passes beyond the end of a road, on the line the road would go on in, does not cross it. A line that begins or ends on the road gets no bridge there and the stretch on the road is left out, told by a warning. A bridge whose span is within 3 m of a junction's zone (the stretch of road the roads that meet it take: up to 45 m each side of a slanting junction) or of a ford's water is built, and told by a warning at the crossing (it says the span, the stretch the junction or ford takes and how far apart they are): the bridge's mouths and the junction's faces overlap, so move the crossing along the road. A road that has a ford at the crossing keeps the ford. Where the stream runs beside a road without crossing it, the refusal as above stays.
- **What it owns.** A stream line is saved and kept like the other lines (the edit list's `[[line]]` with `kind = "stream"`, its points and settings, the faces it made and the faces it cut), is listed in the outliner (F4) as "Stream line N", and when a road line is applied the stage is rebuilt and the stream is built again on the new ground. A face of it edited by hand is kept and flagged in red when it is built again.

### Presets a mod ships

A mod may hold a file `presets.toml` at its top, with wall looks, road looks and stream looks for the editor: they are listed in the Wall looks, Road looks and Stream looks sections under the mod's name ("From the mod ..."), beside *Ready-made* and *Yours*, while the mod is in force, and are laid like any other (a picture the mod adds goes by its id, `added:<mod>/<picture>`, so a mod's looks can use its own pictures; the stage a look is laid in gets a copy of each picture, and a game stage is refused, naming the mod). The file is written as the players' preset files are (a `[[wall]]` is a wall look's `[[preset]]`, a `[[road]]` a road look's, a `[[stream]]` a stream look as in `var/rc2k_stream_presets.toml`: its `[[look]]`), with `format = 1`; it changes nothing in play (it is left out of the mod's fingerprint). A mod is not trusted: the file is read within limits, at most 256 KB and 64 looks of each kind, and a file that is damaged, too large, has a look that cannot be laid or names a stage's own picture is left out whole and said under the mod's name with the reason.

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
