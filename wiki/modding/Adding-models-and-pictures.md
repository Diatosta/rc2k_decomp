# Adding models and pictures

*Category: [Modding](Modding)*

A mod can add new models (objects that stand on a course: posts, signs, buildings) and new pictures, not only
replace the game's. They are offered in the [stage editor](Stage-editor) (the New object tool lists the models, the
texture browser lists the pictures) and can be used on any stage, a game stage or a stage of a mod, through the stage's
edits.

## Ids, not numbers

Every added model and picture has an **id**: `<mod id>/<name>`, for example `roadside/post`. A name is lower-case
letters, digits, `-` and `_`. Everything that is stored, the stage edit lists, the extended course files, the lists of
favourite textures, names an asset by its id and never by a number. The game numbers the assets itself, internally, while
the mods are in force: all ids of the mods in force are sorted and given the free numbers in turn (models from object
kind 800, pictures from picture 3000: kinds and pictures the game's own files never use), so the same mods give the same
numbers on every machine. A mod cannot pick a number, and no number is written to a file.

At most 400 models (object kinds 800 to 1199, the kinds the game has records for) and 1000 pictures can be in force together; a mod that would go past that is left out, with the
mods that add some named. The models and pictures a car's file names as its own (its body, dented body, hull, eight
pictures, icon) do not count among them and are not a stage's to use: they are numbered apart
([Car files](Car-files#many-cars-at-once)).

## An asset pack

A mod may hold only models and pictures (no stages): an asset pack. Another mod, one that makes stages or edits, names the
pack in its `depends` (`depends = { roadside = ">= 1.0" }`) and uses its ids without copying its files. A pack that is
missing, switched off or too old refuses the mods that need it, with the reason (the same rules as any dependency, see
[mod.toml](Mod-manifest#depends)).

```
mods/roadside/
  mod.toml
  assets.toml
  models/post.ro3         a model file
  pictures/stripes.pcx    a picture (256 x 256 PCX); pictures/stripes.png beside it is its big picture
```

`assets.toml`:

<!-- example: assets mod=roadside files=models/post.ro3,pictures/stripes.pcx -->
```toml
[[model]]
name = "post"                  # id: roadside/post
title = "Marker post"          # optional: the name the editor lists it by (without it, the name)
group = "Poles"                # optional: the tab of the editor's Objects window it is listed in (see below)
file = "models/post.ro3"       # default: models/<name>.ro3
pictures = ["stripes"]
behaves_like = 3               # optional: the game's object kind whose record the model starts from
hit = "shakes"                 # optional: none, solid, shakes, falls, rises, touches or flashes
reach = "outline"              # optional: centre (only the place it stands on) or outline (every point of it)
sound = 4                      # optional: the sound of a touch, 0 to 11
fades_at = 120                 # optional: the distance it is drawn to (0: always)

[[picture]]
name = "stripes"               # id: roadside/stripes
file = "pictures/stripes.pcx"  # default: pictures/<name>.pcx
surface = "gravel"             # optional: what a car drives on where the picture is laid (see below)
```

- `group` names the tab of the stage editor's Objects window the model is listed in ([Stage editor](Stage-editor-objects-and-pictures#new-objects)).
  A game group's name (Trees, Buildings, Vehicles, Signs, People, Animals, Others, in any case) puts it in that tab;
  any other name makes a new tab after the game's, one tab for a name however it is written (the first spelling
  met is shown) however many mods use it. The name is 1 to 24 characters: letters, digits, spaces, `-`, `_` and `'`,
  starting and ending with a letter or a digit; another is refused with the mod. Without `group` the model is in
  Others.
- A model's faces name their pictures **by place in the model's `pictures` list**: a face's texture word (the
  face's second dword in the `.ro3`) is `0x18000 + place` (`0x10000`, the game's "this word is a picture's number", plus
  `0x8000`, "a place in the list, not a game picture"). When the game reads the model it puts the picture's number
  in the word's place. A face that names a picture of the game outright, as the game's own scenery does (`0x10000 + the
  picture's number`), passes unchanged. Names in `pictures` without a `/` are the mod's own pictures; a picture of another
  mod (a pack) is written with its full id.
- What a car hits is the model's **points** (a car is stopped when a point of the object is inside it), and which
  objects are hit at all, how they are drawn and how they react is in a record each object kind has. An added model has no
  record of its own: `behaves_like` names one of the game's object kinds (below 800; see [Object files](Object-files)) and
  the model takes that kind's record. Without it (and without `hit`) a car passes through the model. Over the record the
  model may name what the kind's record does by name: `hit`, `reach`, `sound` and `fades_at`, as described in
  [Object files](Object-files#what-a-kinds-record-does) (without `behaves_like` the record starts from nothing hit, its
  outline tried; a `reach` the response has no kind for, a sound past 11 or a distance past 65535 refuses the mod with the
  reason). The properties can also be changed in the stage editor: choose the model in the New object list (or select one
  placed) and the Item panel's "Object properties" shows them; for a model of a mod in a folder they are edited there, one
  undo step each, and written into `assets.toml` when saved (Ctrl+S; the file is read and written as a table, so
  comments in it are not kept); the race uses them from the next start after the editor is closed. The game's own kinds are
  shown there but not changed. Give a model that is to be hit enough points where the car goes (the game's trees have a
  ring of them), or use `reach = "centre"` for a small one.
- Files in `models/` and `pictures/` must be named by the list; the list must name files the mod has.
- Models change how the game plays (a car hits them) and the pictures are part of what a replay is played with: the
  list, the models and the pictures are all in the mod's fingerprint. A replay or saved game that used the mod is played
  only with the same assets, and refuses naming the missing one.
- **A pack puts the game's own records aside while it is on.** Its models count as scenery models and its list as a
  data file, so the game takes the pack for a mod that changes how the game's own stages play, even while no stage
  uses its models: times are kept for the set of mods in force, and the game's own records come back when the pack
  is off ([Mods in play](Mods-in-play#the-games-own-records)).
- A picture's big `.png` beside its `.pcx` is a texture's (`tx<digits>.png`): it is read as a replacement texture is,
  with alpha allowed, up to the size below. Only a PNG screen (the menus' pictures) is held to 8 bits a channel, no alpha,
  not interlaced and at most 800 x 600 ([Replacement textures](Replacement-textures)).
- A big picture may be as large as 16384 x 16384 (268 435 456 pixels), and what the PC can hold is up to the PC. Where
  the game's own picture sits in the corner of a larger texture (a dial of 128 x 128 in a texture of 256 x 256), the big
  picture is drawn on a page as much larger than itself as the texture is than the game's picture, and it is that page
  that has the limit: a file whose page would be more is not used (the game's picture is loaded as always) and the
  notice says so. When a picture cannot be held (the
  memory for its pixels cannot be had, the graphics card's textures are smaller than the picture, the memory the game
  may use for big pictures is full, or the file is no longer of the size it had when the game looked at it), the game
  does not stop and does not draw it white: it draws its own smaller copy of
  the picture and shows a notice once that names the mod, the picture and the reason, so that the mod can be switched
  off in the mods menu or its picture made smaller. A mod gets at most three such notices in a run and then one that
  says the rest are listed in the program's log (`rc2k.log`) only.

## The surface of a picture

A picture may say what its surface is, so a car drives on it as on that surface: tarmac, gravel, grass and the rest.
`surface` in the `[[picture]]` is either one name, for the whole picture, or a list of four names, one for each quarter of
it, in the order of the texture's corners: top left, top right, bottom left, bottom right of the picture laid on a face
unturned (a face that turns or flips the picture moves the quarters with it).

<!-- example: assets mod=surfaces files=pictures/verge.pcx,pictures/edge.pcx -->
```toml
[[picture]]
name = "verge"
surface = "gravel"                 # all four quarters

[[picture]]
name = "edge"
surface = ["tarmac", "tarmac", "grass", "grass"]   # the top half tarmac, the bottom half grass
```

The names are the game's surface kinds: `none`, `tarmac`, `gravel`, `mud`, `snow`, `water`, `dust`, `grass`, `rough`, `ice`,
`cattlegrid`, `thick snow` and `snow gravel` (capitals do not matter, and `-` or `_` may stand for the space). There are no
other kinds and no grip figures to set: how a car grips on each kind is the game's. A name that is none of them, or a list
that is not four long, refuses the mod with the reason. A surface changes how the game plays, so it is part of the mod's
fingerprint with the rest of `assets.toml`.

Without `surface` the picture has the surface of the texture it is made like: when the browser adds a picture to a
stage of a mod it copies that texture's record (the one chosen in the list, or of the first selected face), so a picture
laid over tarmac drives as tarmac. With `surface` the four surface bytes of the new texture's record are the picture's;
everything else of the record, how the texture is drawn included, is still copied from that texture. The record is
stored in the stage, so the surface stays as it was when the picture was added.

## How a picture is drawn over another

A face may have a second texture, its "picture over", drawn on top of its first. A texture's record says how it is drawn
when it is that second texture, and a picture may say it with `draw`:

- `blended`: blended over the first texture by its own opacity (what most pictures over do);
- `shadow`: drawn as a shadow, as the game's shadow maps are (a picture of a dark blotch with soft edges); a car driving
  on the face is darkened by the picture's opacity too;
- `added`: its colours added to what is under it, as the game's light shafts and water are.

<!-- example: assets mod=shafts files=pictures/shaft.pcx -->
```toml
[[picture]]
name = "shaft"
draw = "added"                     # a light shaft: bright where it lies, never darkens
surface = "grass"                  # (optional) it can say a surface too
```

Any other name refuses the mod with the reason. Without `draw` the picture is drawn as the texture it is made like is
(the same record rule as `surface`: only what the picture names is changed).

## In the editor

New object lists the models after the game's objects, with the mod's name; choose one and click the ground as for any
object. The edit list ([Stages of a mod](Mod-stages#the-edit-list)) gets the usual entries, by id: the slot of the
stage's table the model takes, and the pictures it loads. As a whole file:

<!-- example: edits assets=roadside -->
```toml
format = 1
stage = 41

[[object_slot]]
slot = 5
model = "roadside/post"

[[object_picture]]
asset = "roadside/stripes"
```

The texture browser lists the pictures, one collection a mod ("Show: the mod"). A game stage's edits cannot add textures
to the stage: put a picture on the faces of a stage of a mod, where it is added to the stage's table of textures like a
picture of another mod's stage, or use a model that carries it. A stage that names an id no mod in force holds does not
load, and the log names the id.

## A sky of your own

A sky is an object like any other: a dome of faces the game draws around the camera, from the object slot a stage (or
a [section](Course-sections)) names as its sky. So a mod can add one: a model with a picture of its own, put in a free
slot of a stage's table, and a section whose `sky` names that slot. Three files besides the model and the picture
make a complete mod. In the example the sky changes over the second half of a stage of the game, between checkpoints
200 and 400, and the bar along the top stays as it is.

1. **The model** is a dome seen from inside: its faces wind the way the game's own sky's do (a corner order that
   looks clockwise from inside), a fan of triangles round the apex and rings of quads below it, the last ring
   below the horizon so that the ground never shows a gap. The game's own skies have a radius of 1.5 units; a model of that size fills the
   view the same way. Faces name the mod's picture by place, as every added
   model's do (above). `behaves_like` names the sky kind of the stage you mean to put it in: the stage's `LOCALDAT`
   holds that kind in object slot 1 (the stage's own sky), and the record of the kind says how the sky is lit and
   drawn.
2. **The slot**: the edit list of the stage names a slot of the stage's table that the stage leaves free (2 to 55), the
   model, and the picture, which a game stage does not load by itself: `[[object_picture]]`. Without it the sky draws
   white.
3. **The section**: `sky` names the slot.

<!-- example: assets mod=dusk_sky files=models/dusk.ro3,pictures/glow.pcx -->
```toml
[[model]]
name = "dusk"
title = "Dusk sky"
file = "models/dusk.ro3"
pictures = ["glow"]
behaves_like = 115          # the sky kind of the stage it goes in

[[picture]]
name = "glow"               # a name is used by one model or picture only
title = "Dusk glow"
file = "pictures/glow.pcx"
```

The edit list, `srclvls/level41/cdat00c.edit.toml`; slot 31 is free in that stage:

<!-- example: edits assets=dusk_sky -->
```toml
format = 1
stage = 41

[[object_slot]]
slot = 31
model = "dusk_sky/dusk"

[[object_picture]]
asset = "dusk_sky/glow"
```

And `srclvls/level41/sections.toml`:

<!-- example: sections id=flat -->
```toml
[[section]]
name = "Day"
start = 0

[[section]]
name = "Dusk"
start = 400
sky = 31
blend = [200, 400]
```

Between checkpoints 200 and 400 the game's sky fades out under the new one, which is whole from 400 on. Free slots are
found by reading the stage's `LOCALDAT` (`0x0500`, one dword a slot; 0 is free: [Course files](Course-files)).
The script that made the sky's model and picture, `tools/test_assets/make_sky.py`, is a worked example of writing
them without Blender (`python3 tools/test_assets/make_sky.py <repository> <mod folder>`).

## Installing the Blender extension

One Blender extension holds the add-on for asset packs (below) and the one for cars ([Making a car](Making-a-car)).
It needs Blender 4.2 or later (tested with 5.3).

1. Download `rc2k_blender-<version>.zip` from the game's release page, where the mods' zips are. Do not unzip it.
2. In Blender, open **Edit > Preferences > Get Extensions**.
3. In the arrow menu at the top right choose **Install from Disk** and pick the zip.

**File > Export** and **File > Import** then have the entries "Rally Championship asset pack" and "Rally Championship
car". A newer version is installed the same way, over the old one. The extension asks for the "files" permission, to read and write the
mod's folder, and uses no network.

From the source, `python3 tools/blender/build_extension.py` makes the same zip in `dist/`.

## Making the model files: the Blender add-on

The asset pack add-on comes with [the Blender extension](#installing-the-blender-extension) (`tools/blender/rc2k_assets.py` in the source). With meshes selected (with none, the active collection's meshes), File > Export >
"Rally Championship asset pack" writes, into the folder of the file you name (`assets.toml`), `models/<object name>.ro3`
for each mesh, `pictures/<image name>.pcx` (256 x 256, 24 bit) for each image its materials use (and a PNG of its full size beside it when it is bigger, which the game shows), `assets.toml`, and a
`mod.toml` when the folder has none (edit its id, name and author). The folder name is the mod's id, so name it as you
want the mod called. **Start from the sample**: `tools/blender/samples/rc2k_test_pack.blend` is the test pack below laid
out as the exporter wants it, with a Text block, `README`, that says what every property does.

**Axes** (the same for every model, a stage and a car): what you see in Blender is what the game shows, not its mirror
image. Metres; Blender's Z is up (the game's y), the ground is z = 0. A model's **front faces -Y**: Blender's Front
view (numpad 1) shows the model as the game shows it to an eye looking along the game's z (heading 0) when the object
stands with no turn, and as you face it, its right is +X. Text on a face reads in the game as it reads in Blender.
Blender's +Y is the game's "ahead" (its z) and +X the game's right (its x). The game draws a face from one side only:
the side Blender shows as its front (its normal points out, the corners counter-clockwise seen from there); turn on
**Backface Culling** (Material properties > Settings) to see what the game draws. The sample's sign shows it: its
arrow points right (+X) and its post is at its left end, seen from the front, in Blender and on the road.

Step by step:

1. Model the object in metres, z up, its front towards -Y (the axes above). Keep to 4096 points and faces and faces
   of at most 64 corners (triangles and quads are the usual). A model is its mesh's own points: where the object
   stands in the scene is not exported (the sample's models stand side by side).
2. UV-unwrap it (the active UV map is used; v runs up as in Blender) and give each face a material whose Image Texture
   node feeds Base Color. A bigger image than 256 x 256 is kept at its size.
3. Give the object custom properties: `rc2k_hit` ("none", "solid", "shakes", "falls", "rises", "touches" or
   "flashes"), `rc2k_reach` ("centre" or "outline"), `rc2k_sound` (0 to 11), `rc2k_fades_at` (the distance it is drawn
   to) and, if you like, `rc2k_behaves_like` (a number below 800: the game's object kind whose record the model starts
   from; without any of these a car passes through), `rc2k_title` (what the editor lists it as) and `rc2k_group` (the
   tab of the Objects window).
   A picture's `[[picture]]` keys are the custom properties of the material that wears it: `rc2k_surface` (a surface
   name, or four separated by commas for the quarters), `rc2k_draw` (`blended`, `shadow` or `added`) and `rc2k_title`;
   a material with `rc2k_picture` set has its picture exported even when no model wears it.
4. Export into `mods/<pack id>/`. A mod that makes stages names the pack in its `depends`.
5. Switch the pack on in the game's mods page, open the stage editor, choose New object, find the model (last in the list,
   "from mod ...") and click the ground.

A model file is the game's own `.ro3`: a header, the points (16.16 fixed point), then the faces (the corner count, the
texture word, the face's normal number, then for each corner its point, its place in the picture in 16.16 pixels and its
normal number) and the normals (three floats each). Other converters (glTF, OBJ) need a writer for this format that also
sets the texture words as above; the add-on's `build_ro3` is the reference.

## A test pack to try it with

The sample mod `rc2k_test_pack` (in the repository's `mods/`, and in a built game's `mods` folder) is a small pack: a
crate that shakes where any point of it is under the car, a traffic cone that is knocked away when the car is over its foot
and a sign board on a post that is a wall (`hit` and `reach` in its `assets.toml`; its arrow points right, its post at
its left end as you face its front), and three pictures, a checker, stripes (which says its surface is gravel) and an
arrow. Switch it on, and the stage editor's New object list and texture browser offer them. Its source is
the Blender file `tools/blender/samples/rc2k_test_pack.blend`: exported unchanged into `mods/rc2k_test_pack/`, it writes
the pack's files exactly as they are. The file was made by a script, `tools/test_assets/make_pack.py`
(`blender -b --factory-startup --python tools/test_assets/make_pack.py -- mods/rc2k_test_pack`).

## Importing models

The add-on reads what it writes, and the game's own models (the game's folder is kept in the extension's preferences, "Game folder": the model and stage imports open their file picker in it, and the game's folder of a file you pick is saved back):

- **File > Import > Rally Championship asset pack** reads a mod's `assets.toml`: every model a mesh named by its name,
  side by side in a collection named by the mod's folder, with its custom properties and its pictures as materials
  (the images packed into the `.blend`); the pictures' keys become their materials' properties, and a picture no model
  wears is kept as a material marked `rc2k_picture`. A pack the exporter wrote, imported and exported again, gives the
  same files, byte for byte: an imported face keeps the normal its file had while it still faces the same way (the face
  attribute `rc2k_normal`), and a face that names a picture of the game keeps its word (`rc2k_texture`). What is not
  kept: a `file` other than `models/<name>.ro3` or `pictures/<name>.pcx`, a picture of another pack (`pack/name`,
  imported without its picture), and pictures that are not 24-bit (written as such).
- **File > Import > Rally Championship model** reads one `.ro3` (or several): a mod's, with its pictures when the mod's
  `assets.toml` names it, or one of the game's own (`files/a`, `files/b`, `files/g/frnt`, `files/s/extr` of your game,
  `OBJnnnn.RO3`), with the game's pictures as the game draws it outside a stage (a texture kind a stage gives its own
  picture shows the picture of the kind's number). Only the faces of the model's ordinary look are imported; its
  faces of two corners become edges. It stands in the axes above (a sign's text reads as in the game). A game
  car's body read this way stands as a car does (front towards -Y);
  to start a car from a game car, import it as a car ([Making a car](Making-a-car#importing-a-car)).
- **File > Import > Rally Championship stage** reads a stage of your game (its `files/levels/LEVELnn/LOCALDAT`): each
  object kind the stage's table names as a model drawn with that stage's pictures (in the collection `<stage> models`,
  left out of the view), every object standing on the course as an instance of its model, placed and turned as the
  course has it, and (with **Course** ticked in the file picker, the default) the course's ground and walls as one mesh
  object, `<stage> course`, drawn as the game draws it (below). The stage stands in Blender as it does in the game, in the axes
  above: the game's x to the right, z ahead and y up become Blender's x, y and z, so neither the stage nor its models
  are mirrored. The course can also be a mod's stage folder whose course is
  `cdat00c` (plain or the extended format of mods' stages).

What the course mesh holds:

- Every drawn face as the game cuts it, two triangles (corners 0, 1, 2 and 3, 2, 1; a triangle face has the first),
  each wound so that Blender's **Backface Culling** (on in every course material) shows the side the game draws. A
  two-sided face (the walls of trees, fences) has its back as triangles of their own, lit by the face's back lights.
  Each triangle keeps its face's number in the course file (the face attribute `rc2k_face`, the one the stage
  editor shows) and `rc2k_back` for a back.
- The stage's pictures: each texture of the stage's table is its picture (`TXnnnn.PCX` of the game, or of the stage's
  own folder for a mod's stage) laid by the texture's record in the game's `TEXTINFO` the way the face turns it
  (the UV map `UVMap`), or laid from above where the record says so, or by a mod stage's own picture corners. The
  pictures are converted to images and packed into the `.blend` (Blender cannot read a PCX, and a packed `.blend`
  stays whole when moved; a stage's pictures take a few megabytes). Their magenta is clear, as in the game.
- The picture over a face (its second texture: shadows, the fades of the grass over the road, light shafts) by its
  own coordinates (the UV map `UVOver`, with its own corners in a mod's stage), shown at each corner as strongly as
  the face says (the corner attribute `rc2k_over_strength`, 0 to 1), times its own opacity: blended over the first
  picture, added to it, or darkening it, as its texture record says.
- The corners' light as the colour attribute `Light`: the stage's dark-to-lit colour by each corner's light byte,
  times the texture's tint. The materials are unlit (an emission of the picture times the light), so Material
  Preview and a render show the course as the game lights it, whatever lights the scene has; Solid mode can show
  the attribute (Viewport Shading > Color > Attribute).

What is approximate: an animated texture shows its first frame; the game's fog and sky, the lamps' light and the cars'
headlights are not drawn; a picture's coordinates in a window of its own (a mod stage's "Repeat" and mirrored
repeats) are wrapped by nodes of the material, which filter a little differently at the window's edge than the game;
and Blender mixes the picture over in its linear colours where the game mixes the shown ones, so a soft fade is a shade
different in the middle. The objects' models are lit by the scene (not by the corners' light), as the model import
draws them. A stage's edit list (`srclvls`, a mod's `*.edit.toml`) is not read: the course is the file as it is.

The game's models are yours to look at and to start from on your own machine. A mod that ships them gives away the
game's art: a mod you share must carry models of its own.

