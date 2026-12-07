# Adding models and pictures

*Category: Getting started*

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
mods that add some named.

## An asset pack

A mod may hold only models and pictures (no stages): an asset pack. Another mod, one that makes stages or edits, names the
pack in its `depends` (`depends = { roadside = ">= 1.0" }`) and uses its ids without copying its files. A pack that is
missing, switched off or too old refuses the mods that need it, with the reason (the same rules as any dependency, see
[Mods](Mods)).

```
mods/roadside/
  mod.toml
  assets.toml
  models/post.ro3         a model file
  pictures/stripes.pcx    a picture (256 x 256 PCX); pictures/stripes.png beside it is its big picture
```

`assets.toml`:

```toml
[[model]]
name = "post"                  # id: roadside/post
title = "Marker post"          # what the editor lists it as (default: the name)
file = "models/post.ro3"       # default: models/<name>.ro3
pictures = ["stripes"]
behaves_like = 3               # the game's object kind whose record the model takes (what a car hits)

[[picture]]
name = "stripes"               # id: roadside/stripes
title = "Stripes"
file = "pictures/stripes.pcx"  # default: pictures/<name>.pcx
```

- A model's faces name their pictures **by place in the model's `pictures` list**: a face's texture word (the
  face's second dword in the `.ro3`) is `0x18000 + place` (`0x10000`, the game's "this word is a picture's number", plus
  `0x8000`, "a place in the list, not a game picture"). When the game reads the model it puts the picture's number
  in the word's place. A face that names a picture of the game outright, as the game's own scenery does (`0x10000 + the
  picture's number`), passes unchanged. Names in `pictures` without a `/` are the mod's own pictures; a picture of another
  mod (a pack) is written with its full id.
- What a car hits is the model's **points** (a car is stopped when a point of the object is inside it), and which
  objects are hit at all, how they are drawn and how they react is in a record each object kind has. An added model has no
  record of its own: `behaves_like` names one of the game's object kinds (below 800; see [Object files](Object-files)) and
  the model takes that kind's record. Without it a car passes through the model. Give a model that is to be hit enough
  points where the car goes (the game's trees have a ring of them).
- Files in `models/` and `pictures/` must be named by the list; the list must name files the mod has.
- Models change how the game plays (a car hits them) and the pictures are part of what a replay is played with: the
  list, the models and the pictures are all in the mod's fingerprint. A replay or saved game that used the mod is played
  only with the same assets, and refuses naming the missing one.

## In the editor

New object lists the models after the game's objects, with the mod's name; choose one and click the ground as for any
object. The edit list gets the usual entries, by id: the slot of the stage's table the model takes, and the pictures it loads:

```toml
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

## Making the model files: the Blender add-on

`tools/blender/rc2k_assets.py` in the source is a Blender add-on (Edit > Preferences > Add-ons > Install from disk, or
run it from Blender's Text editor). With meshes selected, File > Export > "Rally Championship asset pack" writes, into the
folder of the file you name (`assets.toml`), `models/<object name>.ro3` for each mesh, `pictures/<image name>.pcx`
(256 x 256, 24 bit) for each image its materials use, `assets.toml`, and a `mod.toml` when the folder has none (edit its id,
name and author). The folder name is the mod's id, so name it as you want the mod called.

Step by step:

1. Model the object in metres, z up; the game's y up is Blender's z. Keep to 4096 points and faces and faces of at most
   64 corners (triangles and quads are the usual).
2. UV-unwrap it (the active UV map is used; v runs up as in Blender) and give each face a material whose Image Texture
   node feeds Base Color. Images are scaled to 256 x 256.
3. Give the object custom properties: `rc2k_behaves_like` (a number below 800: the game's object kind whose record the
   model takes, so a car hits it as it hits that object; without it a car passes through) and, if you like, `rc2k_title`
   (what the editor lists it as).
4. Export into `mods/<pack id>/`. A mod that makes stages names the pack in its `depends`.
5. Switch the pack on in the game's mods page, open the stage editor, choose New object, find the model (last in the list,
   "from mod ...") and click the ground.

A model file is the game's own `.ro3`: a header, the points (16.16 fixed point), then the faces (the corner count, the
texture word, the face's normal number, then for each corner its point, its place in the picture in 16.16 pixels and its
normal number) and the normals (three floats each). Other converters (glTF, OBJ) need a writer for this format that also
sets the texture words as above; the add-on's `build_ro3` is the reference.

## A test pack to try it with

`tools/test_assets/make_pack.py` makes a small pack, `rc2k_test_pack`, from nothing but the script (run it with
Blender: `blender -b --python tools/test_assets/make_pack.py -- <folder>/rc2k_test_pack`): a crate, a traffic cone and
a sign board on a post, which a car hits (`behaves_like = 3`), and three pictures made in the script, a checker, stripes
and an arrow. `tools/test_assets/rc2k_test_map/` is a mod that needs the pack and puts the three models on the road
near the start of stage 4-3 (stage 73). Copy both into `mods/`, switch the pack on and then the map, and race the stage.

