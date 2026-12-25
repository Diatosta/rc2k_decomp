# Making a car

*Category: [Modding](Modding)*

A mod can add a car that has a **model of its own**: its body, its wheels, the parts that fall off, its pictures,
modelled in Blender and added to the game as a mod's new car. This page is the whole route, from Blender to the
game. A car that only changes figures, or that borrows one of the game's models, needs no Blender: see
[Car files](Car-files).

**Start from the sample.** The sample mod `rc2k_test_car` (in the repository's `mods/`) is a made-up boxy car, and its
source is a Blender file, `tools/blender/samples/rc2k_test_car.blend`: open it to see everything below laid out as the
exporter wants it (each part a mesh named by its role, the wheels on their axles, the hull drawn as wire, the `dent`
shape key, the pictures packed, the collection's custom properties), with a Text block, `README`, that says what each
part is. Exported unchanged into `mods/rc2k_test_car/`, it writes that mod's files exactly as they are. Save it under
your own name and change it, or import a car to start from (section 6). The file was made by
`tools/test_assets/make_car.py` (`blender -b --factory-startup --python tools/test_assets/make_car.py -- mods/rc2k_test_car`).

## 1. Model the car in Blender

Metres, the ground at z = 0, the car's **front towards -Y**, up Z: the axes of every model
([Adding models and pictures](Adding-models-and-pictures#making-the-model-files-the-blender-add-on), "Axes"), so Blender's Front view
shows the car's nose, and the car's own left side is at +X (its right at -X). Make one mesh object a part
and **name it by its role** (anything after the role, `wheel_fl.001`, is fine; a mesh with none of these names is
part of the body):

| Name begins | Group | What it is | Needed |
| --- | --- | --- | --- |
| `body` | 0 | the shell: whatever stays on the car | yes |
| `interior` | 1 | seats, dashboard: drawn only near and from inside | no |
| `windows` | 2 | the glass, drawn see-through | no |
| `wheel_fl`, `wheel_fr`, `wheel_rl`, `wheel_rr` | 3 to 6 | the wheels (front or rear, left is +X), centred on their axles | yes |
| `front_bumper` | 7 | comes off when the car is damaged | no |
| `bonnet` | 8 | comes off | no |
| `rear_bumper` | 9 | comes off | no |
| `spoiler` | 10 | comes off | no |
| `lamps` | 11 | the night lamps on the bonnet: drawn only on night stages, come off | no |
| `mirror_a`, `mirror_b` | 12, 13 | the mirrors, come off; drawn from inside | no |
| `hull` | | the collision points (see below) | no |

Keep the driver's eye (and the interior eye) outside the `windows` mesh: the glass is drawn with the game's glass
picture, pale streaks, so a glass box that surrounds the eye fills the in-car view with streaks. Model the glass as
sheets (a windscreen, side panes) that the eye looks through, and set `rc2k_driver_eye` where the driver sits.

The wheels turn about their axles and steer, so a wheel mesh is centred on its axle (the game's wheel is a short
cylinder along X). The add-on measures the axles from the four wheel meshes: the left ones at +X, the front ones at -Y.
A part that is missing is not on the car, and so cannot fall off.

- **Pictures**: UV-unwrap and give each face a material whose Image Texture node feeds Base Color. The car may use up
  to 8 different images (scaled to 256 x 256, PCX).
- **Damage**: the body can be crumpled where the car is hit. Give any mesh a **shape key named `dent`** (the car as it
  looks crumpled; the same points and faces, moved). The game blends from the whole shape to the dent by the damage,
  front, back and sides separately. A car without a `dent` key does not crumple.
  To make one in Blender: select the mesh, open Properties > Object Data > Shape Keys and press **+** once (that adds
  `Basis`, the whole shape), then **+** again and rename the new key to exactly `dent`. With `dent` selected, go into
  Edit Mode and move the points to the crumpled shape (only move points: do not add, delete or merge any, the key
  keeps the same points and faces). Back in Object Mode leave the key's **Value at 0**: the exporter reads the
  `dent` shape itself, and the value only changes how the car looks in Blender (at 1 the car is shown crumpled). Any
  part may have its own `dent` key; parts without one keep their shape when the car is crumpled.
- **Hull**: a mesh named `hull` with 2 to 55 vertices and at least one face. These points are what the car hits
  walls and scenery with (the game's own hulls have about 30). Keep every point at least 0.14 m above the ground: the
  game adds the four wheels' contact points on the ground (from the wheels' places) and a little clearance itself, and
  takes the lowest points of the hull as the wheels' contacts, so a hull needs no wheel points and must not go lower.
  With no hull the body's bounding box is used (lifted to 0.14 m).
- **Limits**: at most 4096 points and 4096 faces in the body, faces of at most 64 corners (triangles and quads),
  a file of at most 262144 bytes.

On the collection that holds the car (or the scene's), custom properties: `rc2k_name` (the name in the menus, up to 21
characters), `rc2k_base` (the game's car, 0 to 33, whose sounds, lights and menu pages it takes; default 3), and,
optionally, `rc2k_driver_eye` and `rc2k_interior_eye` (x, y, z in metres, the driver's and the interior views' eye).
Also optional, the car's own icon, sounds and menu pictures ([Car files](Car-files#new-cars)): `rc2k_icon` and
`rc2k_icon_mask` (names of pictures; the exporter lists them in `assets.toml` if it lacks them), `rc2k_sound_revs`,
`rc2k_sound_throttle`, `rc2k_sound_announcer` (WAV files of the mod's folder, as `media/box_revs.wav`),
`rc2k_picture_service`, `rc2k_pictures_pages` (the four car pages' files, separated by commas) and
`rc2k_picture_results`. The exporter writes the `[sounds]` and `[pictures]` of the car's file from them and refuses a
file that is not in the folder; making the files is up to you (`tools/test_assets/make_car_media.py` makes the Box
Racer's). The add-on writes a `title` in `assets.toml` only for a model that has an `rc2k_title` different from its name.

## 2. Export

Build the Blender extension with `python3 tools/blender/build_extension.py` (it writes `dist/rc2k_blender-<version>.zip` in the source folder; `dist/` is not committed), then in Blender (4.2 or later; tested with 5.3) open Edit > Preferences > Get Extensions, the arrow menu at the top right > **Install from Disk**, and choose the zip. One extension holds both add-ons (the car's uses the asset pack's). Its permission "files" is the exporter and importer reading and writing the mod's folder; it uses no network. Select the car's meshes (with none
selected the active collection's meshes are taken) and choose **File > Export > Rally Championship car**; name the file `cars/<id>.toml` inside the mod's folder, `<id>` being
lower-case letters, digits, `_` and `-`. The add-on checks the limits first and refuses with the reason (a missing
wheel, a wheel on the wrong side, more than 8 images, too many points). It writes:

```
mods/<mod>/
  mod.toml                    when the folder has none
  assets.toml                 the car's models and pictures are added to the list
  cars/<id>.toml              the car
  models/<id>_body.ro3        the body
  models/<id>_dent.ro3        the crumpled body (with a dent key)
  models/<id>_hull.ro3        the hull
  pictures/<id>_<image>.pcx   the images
```

Exporting into a folder that has an `assets.toml` replaces the car's blocks in their place and keeps the others as
they are. The rest of `cars/<id>.toml` is written anew: tables the exporter does not write (`[spec]`, `[flags]`) are
not kept, so add them again after an export.

## 3. The car's file

The exporter writes `cars/<id>.toml`; its `[model]` is what makes it a car with a model of its own (the rest is as in
[Car files](Car-files#new-cars)):

<!-- example: car name=box_racer -->
```toml
[car]
name = "Box Racer"
model = 3                  # the game's car whose sounds, lights, mud-less spec and menu pages it takes
icon = "box_icon"          # optional, with icon_mask: its icon in the race's corner (256 x 256, the icon in the top left 82 x 42)
icon_mask = "box_icon_mask"  # the icon's shape, black where the icon is (see Car files)

[model]
body = "box_body"          # models of the mod's assets.toml (bare names are the mod's own)
dented = "box_dent"        # optional: the same points and faces, moved
hull = "box_hull"
pictures = ["box_paint", "box_tyre", "box_tyre", "box_tyre", "box_tyre", "box_tyre", "box_tyre", "box_tyre"]

[model.wheels]             # metres
track = 0.8                # a wheel's distance from the middle, sideways
front = 1.3                # the front axle ahead of the middle
rear = 1.3                 # the rear axle behind it
height = 0.3               # the wheels' centres above the ground

[model.views]              # optional, metres: x sideways, y above the ground, z forward
driver_eye = [-0.37, 1.08, -0.2]
interior_eye = [0.0, 1.1, -0.1]
```

`pictures` lists exactly 8 pictures of the mod's `assets.toml` (or a pack's, `pack/name`): a face of the model names
its picture by the place, 0 to 7, in this list (the exporter does it); a number from 1000 on is a picture of the game.
The model files are `assets.toml` models ([Asset packs](Adding-models-and-pictures)), numbered by the game, so they
appear in the stage editor's list of new objects too.

What the car keeps from its base car (`model`): the sounds, the figures of `[spec]` and `[flags]` (the car's `[spec]`
and `[flags]` write over them as usual), where the lights' flares are drawn, the sounds and the menu pages' pictures (the icon too, unless the car's file names its own, `icon` and `icon_mask`; and the engine sounds, the service area's background, the car choice's four pages and the small picture in the results rows, which the car's `[sounds]` and `[pictures]` can replace: [Car files](Car-files#new-cars)). The
parts' layout is the table above: the game reads the groups of the faces, so the model needs no table of its own.

## 4. What the game checks

Every file is checked when the mod is found, and a bad one refuses the whole mod with the reason on the mods page:
the size and counts of the model files, the names the car's file gives (each must be in `assets.toml`), exactly 8
pictures, wheels within the ranges (track 0.3 to 1.5 m, axles 0.1 to 3 m, height 0.1 to 0.8 m), a body with the
needed parts and no face of group 31, no face with a variant, every face's picture 0 to 7 or 1000 to 3999, the dented
body with as many points and faces as the body, a hull of 2 to 55 points, none lower than 0.14 m, every wheel's group centred within 0.25 m of
its axle, finite eyes within 5 m, no `gets_mud = true` (the game's mud masks fit the game's pictures). At most 6 cars
with a model of their own can be in force together (the menus hold their pictures), and a mod that would go past that is
left out with the reason.

## 5. In the game

The car is in the car choice with its own model and pictures, drives with its wheels, loses its parts and crumples
in a crash, and a replay made with it plays with the same model, as any mod's car does
([Mods in play](Mods-in-play)): the model files and pictures are part of the mod's fingerprint, so a replay or a saved
game is played only with the same files.

## 6. Importing a car

The game draws a face from one side only (the side its corners go counter-clockwise from; the back is not drawn), and a car has inner and outer faces at the same place (the inside of the wheels, the interior under the roof). The imported materials, and the sample's, have **Backface Culling** on (Material properties > Settings) so that Blender shows what the game shows; turn it on in your own materials too, or the inside faces show through.

The add-ons read what they write, so a car can be opened again in Blender (install the extension, as for exporting):

- **File > Import > Rally Championship car** reads a mod's `cars/<id>.toml` with its models and pictures (found
  through the mod's `assets.toml`): a collection named by the id, every part a mesh named by its role, the wheels'
  meshes standing at their axles (their origins at the wheels' centres), the dented body as the `dent` shape key of
  the parts it moves, the hull (drawn as wire), the faces' pictures as materials with the images packed into the
  `.blend`, and the collection's custom properties as the exporter wants them (`rc2k_name`, `rc2k_base`, the eyes, the
  icon, the sounds and menu pictures). A car the exporter wrote, imported and exported again, gives the same files,
  byte for byte. An
  imported face keeps the normal its file had while it still faces the same way (the face attribute `rc2k_normal`, and
  `rc2k_dent_normal` for the dented body), and a face with no picture of the mod keeps the game picture it names
  (`rc2k_texture`). What is not kept: the tables of the car's file the exporter does not write, a picture of another
  pack, pictures that are not 256 x 256 24-bit (they are written as such), and a picture used at two places of the
  list (one place is written).
- **File > Import > Rally Championship game car** reads one of the game's cars from your own game's files (the dialog
  asks for the game's folder, the one that holds `files`, and lists the cars by the names the game's car choice
  shows, each with its number in brackets; the collection is named after the car). The game folder is kept in the extension's preferences (Edit > Preferences > Get Extensions > the extension > Game folder): the dialog starts with it, and the model and stage imports open their file picker in it; a folder you choose in a dialog is saved back (when Blender's "Auto-Save Preferences" is on): the body, the dented body and the hull of that car, its eight
  pictures, and the eyes, laid out as above with `rc2k_base` set to that car, so it exports as a mod car at once. The
  game's groups become the roles (its wipers become body; the parts drawn only from inside, the interior), the faces of
  the car's other looks (its numbers, letters and decals) are left out (but each wheel's outer face, the rim picture, which the game draws as a face of its own while the wheel turns slowly, is kept as an ordinary face), and the hull's points on the ground (the wheels'
  contacts, which the game adds itself to a mod car) are left out. A face drawn with a picture of the game other
  than the car's eight (the glass, whose magenta is the game's see-through colour) shows it through a material whose
  custom property `rc2k_game_picture` names it, and is exported naming that picture of the game. The collection is
  named `car_<n>` and the car `Car <n>`: rename them. The pictures are imported with the game's see-through colour
  (magenta: red and blue full, green none, by their top five bits) clear in the picture's alpha, so the glass shows
  through in the Solid view's textures and in Material Preview, and casts no shadow; the picture's colours are
  untouched, and the exporter ignores alpha, so an untouched import exports the same files.

The game's models are yours to look at and to start from on your own machine. A mod that ships them gives away the
game's art: a mod you share must carry models of its own.

