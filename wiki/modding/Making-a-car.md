# Making a car

*Category: [Modding](Modding)*

A mod can add a car that has a **model of its own**: its body, its wheels, the parts that fall off, its pictures,
modelled in Blender and added to the game as a mod's new car. This page is the whole route, from Blender to the
game. The same model can also [take the place of a car that is there](#7-in-place-of-a-car-that-is-there), one of the
game's or another mod's. A car that only changes figures, or that borrows one of the game's models, needs no Blender: see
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
| `bonnet` | 8 | comes off; the driver sees it over the dashboard | no |
| `rear_bumper` | 9 | comes off | no |
| `spoiler` | 10 | comes off | no |
| `lamps` | 11 | the night lamps on the bonnet: drawn only on night stages, come off | no |
| `mirror_a`, `mirror_b` | 12, 13 | the mirrors, come off; drawn from inside | no |
| `wiper_right`, `wiper_left` | 14, 15 | the [wipers](#wipers-and-the-windscreen-in-the-rain) as they are seen from outside | no |
| `inside_wiper_a`, `inside_wiper_b` | 16, 17 | the wipers as the driver sees them: they sweep in the rain and the snow | no |
| `outside` | 18 | what is seen from outside and from the bonnet, never from the seats: an air scoop, wide arches, a rear wing's struts, whatever would be in the driver's way | no |
| `hull` | | the collision points (see below) | no |

Keep the driver's eye (and the interior eye) outside the `windows` mesh: the glass is drawn with the game's glass
picture, pale streaks, so a glass box that surrounds the eye fills the in-car view with streaks. Model the glass as
sheets (a windscreen, side panes) that the eye looks through, and put the [driver's camera](#the-cameras) where the
driver sits.

Things that change while the car is driven (the race number, lit lamps, cracked glass and more) are meshes with names of
their own: [below](#numbers-lamps-glass-the-things-that-change).

The wheels turn about their axles and steer, so a wheel mesh is centred on its axle (the game's wheel is a short
cylinder along X). The add-on measures the axles from the four wheel meshes: the left ones at +X, the front ones at -Y.
A part that is missing is not on the car, and so cannot fall off.

- **Pictures**: UV-unwrap and give each face a material whose Image Texture node feeds Base Color. The car may use up
  to 8 different images (scaled to 256 x 256, PCX).
- **Shine, shade and round surfaces**: see [below](#shine-shade-and-round-surfaces). Without them paint is dull and every
  edge is hard.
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
characters) and `rc2k_base` (the game's car, 0 to 33, whose sounds, menu pages and, when it has none of its own, lights
and cameras it takes; default 3). Also optional, the car's own icon, sounds and menu pictures ([Car files](Car-files#new-cars)): `rc2k_icon` and
`rc2k_icon_mask` (names of pictures; the exporter lists them in `assets.toml` if it lacks them), `rc2k_sound_revs`,
`rc2k_sound_throttle`, `rc2k_sound_announcer` (WAV files of the mod's folder, as `media/box_revs.wav`),
`rc2k_picture_service`, `rc2k_pictures_pages` (the four car pages' files, separated by commas) and
`rc2k_picture_results`. The exporter writes the `[sounds]` and `[pictures]` of the car's file from them and refuses a
file that is not in the folder; making the files is up to you (`tools/test_assets/make_car_media.py` makes the Box
Racer's). The add-on writes a `title` in `assets.toml` only for a model that has an `rc2k_title` different from its name.

### The cameras

Four of the game's views are fixed to the car, and a model may say where each looks from: add a camera (or an empty)
with the view's name to the car's collection.

| Name | The view | Without it |
| --- | --- | --- |
| `view_bumper` | the lowest, at the front bumper | 0.75 m above the ground, 1.75 m ahead of the middle, for every car |
| `view_bonnet` | over the bonnet; the body, the bonnet and the `outside` are drawn | the base car's |
| `view_driver` | the driver's seat; the interior, body, bonnet, mirrors and inside wipers are drawn | the base car's |
| `view_interior` | between the seats | the base car's |

Only the **place** counts: the game looks straight ahead from it (the interior view a little down), whatever the
camera's turn and lens. An imported car's cameras are turned and set as the game's view is, so looking through one
(select it, then View > Cameras > Set Active Object as Camera) shows about what the driver will see. Nothing nearer to the
eye than about 0.4 m is drawn. The collection's properties `rc2k_driver_eye`, `rc2k_interior_eye`, `rc2k_bonnet_eye` and
`rc2k_bumper_eye` (x to the right, y up, z ahead, metres) do the same for a view without its camera.

The **chase views** (behind the car, near and far), the replay's cameras and those of the roadside are the game's and the
same for every car: they stand at a distance from its middle that a model does not change. A car whose base car has no
inside views (23, 25 to 32) shows the driver's and the interior view when its file says `has_views = true` in
[`[flags]`](Car-files#flags-how-the-car-is-treated).

The plugin has a button for each of these views: press **N** over the 3D view and open the tab **Rally**. **Camera
views** looks through the car's camera and hides what the game does not draw from there; **Back** puts everything back.
From the bumper the game draws nothing of the car. A view the car has no camera for is shown from where the game
would look.

### Mud

The player's car gets dirty as it drives. Where, and how much, is a **mud map**: a grey picture over the car's own
picture, white where the most mud sticks and black where none does. The game puts mud on the first four of a car's
pictures (the exporter puts the muddy ones first), in the colour of the stage's mud, only on the player's own car, and
washes it off for the next stage.

You need do nothing for it: a car with no maps gets automatic ones when it is exported, with the most mud low down, behind
the wheels and at the back, hardly any on the roof, and none on the glass, the wipers and inside. To see or change them,
press **N** over the 3D view and open the tab **Rally**, the panel **Mud**:

1. **Make mud** makes the automatic maps and shows the car dirty (the view changes to Material Preview: the Solid view
   does not show mud).
2. **Clean to filthy** is how dirty Blender shows the car, from the start of a stage to the end of a long muddy one. It changes
   nothing that is exported.
3. **Paint mud** lets you paint the maps straight on the car. **More mud** and **Less mud** set what the brush does
   (Ctrl turns it round), its size and strength are Blender's own, and Alt+Q with the pointer over another part of the car
   goes on to that part. **Done painting** ends it.
4. **Make again** makes the automatic maps anew, over what was painted; **No mud** makes a car that stays clean.

Faces that share a place on a picture share its mud, as they share its paint: give the sides, the roof and the ends
places of their own (both sides may share one). The exporter writes the maps as `media/<id>_mud.pcx`
([the file](Car-files#new-cars)). A car imported from the game brings its own maps, and a mod's car the ones in its file; a
car that had none when it was imported stays clean until you press Make mud.

### Numbers, lamps, glass: the things that change

Some faces of a car are drawn only while the car is in a state: the digit 4 on car 42, the brake lamp's lit face, the
cracks of a window that was hit. Each state is a **look**, and a mesh named by a look is drawn only then. All of them are
optional, and a car made before they were there works as it did. A car that uses them needs a game that knows them: an
older one refuses the mod (`the body has a face with a variant`).

| Mesh names | What it is | Part |
| --- | --- | --- |
| `number_tens_0` .. `number_tens_9` | the race number's tens, for a number from 10 | body |
| `number_units_0` .. `number_units_9` | its units, for a number from 10 | body |
| `number_below_10_0` .. `number_below_10_9` | the one digit of a number below 10 | body |
| `rally_plate_0` .. `rally_plate_6` | the plate of the rally: 0 none (the menus), 1 Wales, 2 Kielder, 3 Scotland, 4 Jim Clark, 5 Ulster, 6 Isle of Man; a mod's stage has the plate of the game's stage it stands on | body |
| `rev_display_0` .. `rev_display_13` | the display on the dashboard, a look for every 250 rpm, as the base car's shows it (up to 35: digits, then letters) | interior |
| `lit_head_left`, `lit_head_right`, `lit_tail_left`, `..._right`, `lit_brake_left`, `..._right`, `lit_brake_middle`, `lit_reverse_left`, `..._right`, `lit_fog_left`, `..._right` | a lamp lit, laid over the lamp as it is when dark (an ordinary face of the body); `dark_` in place of `lit_` is a face drawn only while it is dark | body |
| `lit_spot_1`, `lit_spot_2` (right side), `lit_spot_3`, `lit_spot_4` (left side) | the night stages' lamps on the bonnet | lamps |
| `lit_spot_5` (right), `lit_spot_6` (left) | the same in the front bumper | front_bumper |
| `wheel_fl_slow`, `wheel_fl_fast`, and the same for `fr`, `rl`, `rr` | a wheel's outer side, and the same blurred, while it turns fast | that wheel |
| `crack_windscreen`, `crack_front_left`, `crack_front_right`, `crack_rear_left`, `crack_rear_right`, `crack_back` | a window's cracks | windows |

The name may go on after that (`lit_head_left.001`), and several meshes may be the same look: a number on each door and
one on the roof. The part in the last column is what the faces come off with; another is given with the mesh's custom
property `rc2k_part` (a plate on the bonnet: `rc2k_part` = `bonnet`).

- **A panel in place of ten meshes.** `number_tens`, `number_units`, `number_below_10`, `rally_plate` and `rev_display`
  with no number after them are **panels**: one mesh whose UVs lie on the look 0 of the picture. The exporter makes the
  other looks from the places to its right, each as wide as the first, and goes on in the next row when the picture
  ends. So a picture with the digits 0 to 9 in cells of 48 x 48 (five to a row) and one face for the tens give the ten
  digits. A panel has 10 looks, the plate 7, the rev display 14; the exporter refuses one whose picture has no room.
- **The side plate** is those four together: the tens and the units side by side, the one digit in the middle, the
  rally's plate above. Lay them a few millimetres off the door (the Box Racer's stand 6 mm off a white board), with
  their front to the outside. In the menus the car has no number.
- **Broken glass.** A `crack_` mesh lies over a window's glass. The game shows it, with the sound of breaking glass,
  once damage has moved it a tenth of the way to its place in the shape key `dent`: so the glass and the cracks need a
  `dent` key that moves them, and **a window the dent does not move never cracks**. For the picture, name the game's own
  (custom property `rc2k_game_picture` = 1826 on the material, UVs on the picture's lower half) or give one of yours.
- **Broken lamps.** The same bend puts a lamp out: a `lit_` mesh that the dent moves fails when the car is hit there, one
  that it does not move always works.
- **Where the lights glow.** An empty named `light_head`, `light_spot_1`, `light_spot_2`, `light_spot_3`, `light_brake`,
  `light_brake_middle`, `light_tail`, `light_reverse` or `light_fog` is the place of that light's glow, on the car's
  right side (-X): the game mirrors it for the left (the middle one is alone). With at least one of them the car has
  only the lights it names; with none it has its base car's.

Look meshes may be hidden with the eye in the Outliner, so that the car is not shown with ten numbers at once: the
exporter takes a car's hidden looks along with the meshes selected, and its hidden wheels and wipers too. (Another hidden
mesh, an older version of the body for one, stays out of the car.)

### Shine, shade and round surfaces

Three things make a car look like the game's own:

- **Round surfaces.** The faces are lit as Blender shades them. Select the object and use Object > Shade Smooth (or Shade
  Auto Smooth, which keeps the hard edges hard) and the light runs over a wing or a tyre with no edges; Shade Flat, which
  a new mesh has, shows every face. Sharp edges and custom normals count too. The points and faces stay as they are.
- **Shine.** The material's custom property `rc2k_shine` (Properties editor > Material > Custom Properties, + New, an
  integer from 0 to 255) is how much of the sky its faces reflect. The game's cars have **3 for paint** and **5 for
  glass**; more than 10 looks like a mirror. A material without it has none, but for the `windows`, which have 5. Players
  who turn reflections off in the graphics options see none.
- **Shade.** `rc2k_shade`, on the material as well, draws its faces darker: 1 is black, 255 hardly any darker, and 0 (or
  no property) not at all. The game's cars have **112 in the cockpit**, where the sun does not reach, and that is what an
  `interior` mesh has when its material does not say; set 0 on a part of it that should be bright. Faces of the `body`
  that are seen from inside, door panels or the roof's lining, want it as well.

The faces of a mesh may have different materials, so one picture can be used by two of them, a shining and a dull one: it
still counts as one image. An imported car has all of this: its materials are named by it (`rc2k tx1016.pcx shine 3`).
The looks [above](#numbers-lamps-glass-the-things-that-change), a lit lamp for one, have no shine or shade unless their
material says.

### Wipers and the windscreen in the rain

In the driver's and the interior view the rain and the snow gather on the windscreen, and the wipers clear it. Without
any of this a car has the drops where its base car's windscreen is, and no wipers.

- **The wipers** are up to four meshes, two pairs at the same place: `wiper_right` and `wiper_left` for the outside views,
  where they lie still, and `inside_wiper_a` and `inside_wiper_b` for the inside ones, where they move. (Two copies of
  each blade will do. The importer hides the inside ones with the eye.) Model them **lying along the bottom of the glass**.
  An inside wiper turns about its **lowest point**, so make the end it turns on a little lower than the other. It sweeps
  up from the side it lies on; the one that turns nearest the middle of the car goes through 90 degrees, the other through
  80, and one alone through 90. Each has at most 64 points.
- **`rain_windscreen`** is a mesh of four corners laid on the glass, as wide as it at the top and at the bottom. It is not
  drawn and is no part of the car: it says where the drops are, how far the glass leans, and so the plane the wipers turn
  in. Make its top at least 0.1 m above its bottom and not ahead of it.

### The exhaust

An empty named `exhaust` is where the smoke comes out, and the flames of a gear change. Without it they come out where the
base car's exhaust is. There is one for a car.

## 2. Export

Install [the Blender extension](Adding-models-and-pictures#installing-the-blender-extension) first. Select the car's meshes (with none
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
  media/<id>_mud.pcx          where it gathers mud
```

Exporting into a folder that has an `assets.toml` replaces the car's blocks in their place and keeps the others as
they are. `cars/<id>.toml` is written anew, but for what is not Blender's: the `[spec]` and `[flags]` you wrote in it, with
the notes above them, and the `description` stay. (Notes elsewhere in the file do not.)

## 3. The car's file

The exporter writes `cars/<id>.toml`; its `[model]` is what makes it a car with a model of its own (the rest is as in
[Car files](Car-files#new-cars)):

<!-- example: car name=box_racer -->
```toml
[car]
name = "Box Racer"
model = 3                  # the game's car whose sounds, spec and menu pages it takes (and lights, without [model.lights])
icon = "box_icon"          # optional, with icon_mask: its icon in the race's corner (256 x 256, the icon in the top left 82 x 42)
icon_mask = "box_icon_mask"  # the icon's shape, black where the icon is (see Car files)

[model]
body = "box_body"          # models of the mod's assets.toml (bare names are the mod's own)
dented = "box_dent"        # optional: the same points and faces, moved
hull = "box_hull"
pictures = ["box_paint", "box_tyre", "box_tyre", "box_tyre", "box_tyre", "box_tyre", "box_tyre", "box_tyre"]
exhaust = [0.5, 0.27, -2.15]  # optional, metres as the eyes below: where the smoke comes out; else at the base car's

[model.wheels]             # metres
track = 0.8                # a wheel's distance from the middle, sideways
front = 1.3                # the front axle ahead of the middle
rear = 1.3                 # the rear axle behind it
height = 0.3               # the wheels' centres above the ground

[model.views]              # optional, metres: x sideways, y above the ground, z forward
driver_eye = [-0.37, 1.08, -0.2]
interior_eye = [0.0, 1.1, -0.1]
bonnet_eye = [0.0, 1.35, 0.3]
bumper_eye = [0.0, 0.7, 1.95]

[model.lights]             # optional, metres as the eyes: where the lights glow, the right one of each pair
head = [0.67, 0.72, 1.82]  # a light left out has no glow; without the table the car has its base car's lights
spot_1 = [0.4, 0.7, 1.92]  # the night stages' lamps, up to three pairs
spot_2 = [0.15, 0.7, 1.92]
spot_3 = [0.55, 0.45, 2.12]
brake = [0.67, 0.68, -1.82]
brake_middle = [0.0, 0.76, -1.82]
tail = [0.67, 0.76, -1.82]
reverse = [0.4, 0.68, -1.82]
fog = [0.4, 0.76, -1.82]

[model.windscreen]         # optional, metres: where the rain and the snow gather; else on the base car's windscreen
top = [0.52, 1.27, 0.23]   # the glass's top right corner
bottom = [0.66, 0.88, 0.81]  # its bottom right corner; the left ones mirror them
```

`pictures` lists exactly 8 pictures of the mod's `assets.toml` (or a pack's, `pack/name`): a face of the model names
its picture by the place, 0 to 7, in this list (the exporter does it); a number from 1000 on is a picture of the game.
The model files are `assets.toml` models ([Asset packs](Adding-models-and-pictures)), numbered by the game, so they
appear in the stage editor's list of new objects too.

What the car keeps from its base car (`model`): the sounds, the figures of `[spec]` and `[flags]` (the car's `[spec]`
and `[flags]` write over them as usual), where the lights glow (unless the car's file has `[model.lights]`), where its exhaust ends and its windscreen is (unless the file says), what the rev display shows, the sounds and the menu pages' pictures (the icon too, unless the car's file names its own, `icon` and `icon_mask`; and the engine sounds, the service area's background, the car choice's four pages and the small picture in the results rows, which the car's `[sounds]` and `[pictures]` can replace: [Car files](Car-files#new-cars)). The
parts' layout is the table above: the game reads the groups of the faces, so the model needs no table of its own.

## 4. What the game checks

Every file is checked when the mod is found, and a bad one refuses the whole mod with the reason on the mods page:
the size and counts of the model files, the names the car's file gives (each must be in `assets.toml`), exactly 8
pictures, wheels within the ranges (track 0.3 to 1.5 m, axles 0.1 to 3 m, height 0.1 to 0.8 m), a body with the
needed parts and no face of group 31, no face of a look the game does not have, every face's picture 0 to 7 or 1000 to 3999, the dented
body with as many points and faces as the body, of the same looks, lights and an exhaust within 5 m, a windscreen at least 0.1 m high and leaning back or upright, a hull of 2 to 55 points, none lower than 0.14 m, every wheel's group centred within 0.25 m of
its axle, finite eyes within 5 m, a mud picture of 256 x 256, no `gets_mud = true` without one. At most 6 added cars
with a model of their own can be in force together (the menus hold their pictures), and a mod that would go past that is
left out with the reason; the game's cars given another model do not count.

## 5. In the game

The car is in the car choice with its own model and pictures, drives with its wheels, loses its parts and crumples
in a crash (a car made from one of the special cars, 23 to 32, keeps its parts, as they do, unless its file says
`shows_parts = true` in [`[flags]`](Car-files#flags-how-the-car-is-treated)), and a replay made with it plays with the same model, as any mod's car does
([Mods in play](Mods-in-play)): the model files and pictures are part of the mod's fingerprint, so a replay or a saved
game is played only with the same files.

## 6. Importing a car

The game draws a face from one side only (the side its corners go counter-clockwise from; the back is not drawn), and a car has inner and outer faces at the same place (the inside of the wheels, the interior under the roof). The imported materials, and the sample's, have **Backface Culling** on (Material properties > Settings) so that Blender shows what the game shows; turn it on in your own materials too, or the inside faces show through.

The add-ons read what they write, so a car can be opened again in Blender (install the extension, as for exporting):

- **File > Import > Rally Championship car** reads a mod's `cars/<id>.toml` with its models and pictures (found
  through the mod's `assets.toml`): a collection named by the id, every part a mesh named by its role, the wheels'
  meshes standing at their axles (their origins at the wheels' centres), the dented body as the `dent` shape key of
  the parts it moves, the hull (drawn as wire), the [things that change](#numbers-lamps-glass-the-things-that-change)
  as a mesh a look (all but one look of each hidden with the eye), the lights and the exhaust as empties, the
  [cameras](#the-cameras) and the windscreen's rain area the file places; the numbers, rev display, lamps, cracks, wheels,
  wipers, lights and cameras each in a collection of their own; the faces' pictures as materials with the images packed into the
  `.blend`, and the collection's custom properties as the exporter wants them (`rc2k_name`, `rc2k_base`, the
  icon, the sounds and menu pictures, and `rc2k_description` and `rc2k_figures`: the description and the `[spec]` and
  `[flags]` of the file, written again when the car is exported to a new file). It reads a file that changes a car that is
  there (`cars/07.toml`, `cars/<mod>/<car>.toml`) in the same way when it has a `[model]`. A car the exporter wrote, imported and exported again, gives the same files,
  byte for byte. An
  imported face keeps the normal its file had while it still faces the same way (the face attribute `rc2k_normal`, and
  `rc2k_dent_normal` for the dented body), and a face with no picture of the mod keeps the game picture it names
  (`rc2k_texture`). What is not kept: a picture of another
  pack, pictures that are not 256 x 256 24-bit (they are written as such), and a picture used at two places of the
  list (one place is written).
- **File > Import > Rally Championship game car** reads one of the game's cars from your own game's files (the dialog
  asks for the game's folder, the one that holds `files`, and lists the cars by the names the game's car choice
  shows, each with its number in brackets; the collection is named after the car). The game folder is kept in the extension's preferences (Edit > Preferences > Get Extensions > the extension > Game folder): the dialog starts with it, and the model and stage imports open their file picker in it; a folder you choose in a dialog is saved back (when Blender's "Auto-Save Preferences" is on): the body, the dented body and the hull of that car, its eight
  pictures, its mud maps, its four cameras, its exhaust and the rain area of its windscreen, laid out as above with `rc2k_base` set to that car, so it exports as a mod car at once. The
  game's groups become the roles (its wipers the four wipers; the roof scoop eight of the cars keep with a wiper, `outside`; the parts drawn only from inside, the interior; those drawn only from outside, `outside`), its
  race number, plate, lamps, cracks, rims and rev display become the looks' meshes and its lights the empties, and the hull's points on the ground (the wheels'
  contacts, which the game adds itself to a mod car) are left out. A face drawn with a picture of the game other
  than the car's eight (the glass, whose magenta is the game's see-through colour) shows it through a material whose
  custom property `rc2k_game_picture` names it, and is exported naming that picture of the game. The collection is
  named `car_<n>` and the car `Car <n>`: rename them. The pictures are imported with the game's see-through colour
  (magenta: red and blue full, green none, by their top five bits) clear in the picture's alpha, so the glass shows
  through in the Solid view's textures and in Material Preview, and casts no shadow; the picture's colours are
  untouched, and the exporter ignores alpha, so an untouched import exports the same files.

The game's models are yours to look at and to start from on your own machine. A mod that ships them gives away the
game's art: a mod you share must carry models of its own.

## 7. In place of a car that is there

A model need not be a new car: it can take the place of one of the game's cars, or of a car another mod adds. In the
export dialog (the panel at the right of the file list; **N** shows it) set **The car is**:

| Choice | Then | The file written |
| --- | --- | --- |
| A new car | name the file | `cars/<id>.toml` |
| In place of a game car | choose the car | `cars/<NN>.toml`, the car's number |
| In place of a mod's car | write the mod's id and its car's, `mod/car` | `cars/<mod>/<car>.toml` |

Go to **your own mod's** folder in the dialog, whichever you choose: the other mod's files are never touched. The names
in the list of the game's cars are read from the game folder kept in the extension's preferences (without one, numbers).

The car keeps its name, its number, its place in the championship and how it drives; its model, pictures, wheels, hull,
dent, lights and cameras are the new ones, for the player and the computer's drivers alike. `rc2k_name` and `rc2k_base`
are not used. The easiest start is **File > Import > Rally Championship game car**: change what you like, then export it
in place of the same car. What the file means, key by key, is on
[Car files](Car-files#another-model-for-a-car-that-is-there); share only models and pictures of your own.

A mod that changes a game's car changes the game's play (its wheels and hull are part of how it drives), so times set
with it are kept apart from the game's own, and a replay or a saved game made with it asks for the same files:
[Mods in play](Mods-in-play).
