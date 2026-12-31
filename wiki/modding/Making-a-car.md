# Making a car

*Category: [Modding](Modding)*

A mod can add a car with a **model of its own**: its body, its wheels, the parts that fall off, its pictures. You make
it in Blender and export it into a mod's folder. The same model can instead
[take the place of a car that is there](#in-place-of-a-car-that-is-there). A mod may hold
[several cars](#several-cars-in-one-mod).

You need Blender 4.2 or later, the game's Blender extension, and a little Blender: moving points, UV maps, materials.
This page is the Blender side. What each key of the car's file means is on [Car files](Car-files). A car that only
changes figures, or borrows one of the game's models, needs no Blender: it is on [Car files](Car-files) too.

## The flow

![Six steps in a row: install the Blender extension; open the sample car or import a game car; model the car, its meshes named by their part; export with File, Export, Rally Championship car into the mod; switch the mod on in the game's Mods page; choose the car and drive](images/car-flow.png)

1. **Install** [the Blender extension](Adding-models-and-pictures#installing-the-blender-extension).
2. **Start** from [the sample car or one of the game's cars](#start-from-the-sample-or-a-game-car).
3. **Model** the car. Each topic has its section, in the order you are likely to need it:

   | You want | Section |
   | --- | --- |
   | the car's shape, wheels and what it hits walls with | [The parts](#the-parts) |
   | its paint | [Pictures](#pictures), [Shine, shade and round surfaces](#shine-shade-and-round-surfaces) |
   | a body that crumples | [Damage](#damage-the-dent-shape-key) |
   | a race number, lamps that light, glass that cracks | [Numbers, lamps, glass](#numbers-lamps-glass-the-things-that-change) |
   | the lights' glow and the exhaust's smoke in their places | [Lights and the exhaust](#lights-and-the-exhaust) |
   | wipers, rain on the windscreen | [Wipers and the windscreen in the rain](#wipers-and-the-windscreen-in-the-rain) |
   | the driver's view | [The cameras](#the-cameras) |
   | mud | [Mud](#mud) |
   | its icon, sounds and menu pictures | [Its pictures and sounds](#its-pictures-and-sounds) |
   | its name and the rest | [The car's name and the rest](#the-cars-name-and-the-rest) |

   [Where a car is edited in Blender](#where-a-car-is-edited-in-blender) shows where all of it is.
   Only the body and the four wheels are needed. Everything else is optional.
4. **Export** it into your mod's folder: [Export](#export). A second car goes into the same mod the same way:
   [Several cars in one mod](#several-cars-in-one-mod).
5. **Switch the mod on** in the game's [mods page](Mods#the-mods-page).
6. **Drive**: the car is in the car choice, after the game's cars. See [In the game](#in-the-game).

The tables of every name, property and limit are at [the end](#reference).

## Where a car is edited in Blender

![Blender's window with the Box Racer, five places marked: 1 the tab Rally at the right edge of the 3D view; 2 its panels The car, Camera views, Surface, Mud, Car pages, Pictures and sounds, and How it drives; 3 the car's collection rc2k_test_car in the outliner; 4 the white box icon of the Collection tab in the Properties editor; 5 the forms Rally Championship: the car and car pages there](images/car-where.png)

Everything about the car but its shape is in the tab **Rally**:

1. Put the pointer over the 3D view and press **N**. A bar opens at its right edge: click its tab **Rally** (1 in the
   picture).
2. Click a part of the car, then a panel's name to open it (2). Scroll with the mouse wheel over the panels, or drag the
   bar's left edge to make it wider.

| Panel | What you change there |
| --- | --- |
| **The car** | its [name and its base car](#the-cars-name-and-the-rest) |
| **Camera views** | nothing: it shows the car as [the game's views](#the-cameras) do |
| **Surface** | the paint's [shine and shade](#shine-shade-and-round-surfaces), round or flat |
| **Mud** | where [mud](#mud) sticks |
| **Car pages** | [the description and figures](#what-its-pages-say) the car choice shows |
| **Pictures and sounds** | the images on the car, [its wheels for gravel and snow](#wheels-for-gravel-and-snow), [the menus' pictures, the icon and the sounds](#its-pictures-and-sounds) |
| **How it drives** | [power, gears, grip, weight](#how-it-drives) |

**The car** and the last three are also in the Properties editor, where there is more room: click the car's **collection** in the outliner
(3), then the **Collection** tab, the white box (4), and scroll down to **Rally Championship** (5). Under them,
**Custom Properties** (closed at first: click it) holds everything by its property's name, `rc2k_name`, `rc2k_base` and
the rest, also [what has no form](#the-cars-name-and-the-rest).

There is no tab **Rally**? The add-on is not installed or not switched on
([installing it](Adding-models-and-pictures#installing-the-blender-extension)). The panels say "Import a car, or click
one"? Click a part of the car.

## Start from the sample or a game car

### The sample car

The sample mod `rc2k_test_car` (in the repository's `mods/`) is the Box Racer, a made-up boxy car. Its source is the
Blender file `tools/blender/samples/rc2k_test_car.blend`. It has every thing on this page laid out as the exporter
wants it, and a Text block, `README`, that says what each part is.

1. Open the file and save it under your own name.
2. Make your mod: `rc2k --new-mod my_car` in the game's folder ([Making a mod](Making-a-mod)).
3. The sample names an icon, sounds and menu pictures that are files of their own, in the folders `media` and
   `pictures` beside the `.blend`. The exporter copies those your mod lacks into it, so save your file in the same
   place, or take the two folders along. Without them the exporter says so, and the car has its base car's.
4. Change the car and [export](#export) it.

Exported unchanged into `mods/rc2k_test_car/`, the sample writes that mod's files exactly as they are. The file itself
was made by a script:
`blender -b --factory-startup --python tools/test_assets/make_car.py -- mods/rc2k_test_car`.

All the pictures on this page show the Box Racer.

### Importing a car

The extension reads what it writes, and the game's own cars.

**File > Import > Rally Championship game car** reads one of the game's cars from your own game's files.

- The dialog asks for the game's folder (the one that holds `files`) and lists the cars by the names the car choice
  shows, each with its number in brackets.
- You get the body, the dented body, the hull, the car's eight pictures, its mud maps, its four cameras, its lights,
  its exhaust and the rain area of its windscreen, laid out as this page says, with `rc2k_base` set to that car. So it
  exports as a mod car at once.
- The collection is named `car_<n>` and the car `Car <n>`: rename them.
- The game's groups become the parts of [the table](#the-parts). Its race number, plate, lamps, cracks, rims and rev
  display become [meshes named by their looks](#numbers-lamps-glass-the-things-that-change). What is drawn only from
  inside becomes the `interior`, what is drawn only from outside the `outside` (the roof scoop that eight of the cars
  keep with a wiper is there too).
- The hull's points on the ground are left out: the game adds a mod car's itself.
- A face that wears a picture of the game other than the car's eight (the glass) has a material whose custom property
  `rc2k_game_picture` names it, and is exported naming that picture.
- Magenta is the game's see-through colour (red and blue full, green none, by their top five bits). The pictures are
  imported with it clear in the picture's alpha, so the glass shows through in Blender and casts no shadow. The
  colours are untouched, and what is clear only where it is magenta needs no PNG, so an untouched import exports the
  same files.

The game's folder is kept in the extension's preferences (Edit > Preferences > Get Extensions > the extension > Game
folder). The dialogs start with it, and a folder you choose in a dialog is saved back when Blender's "Auto-Save
Preferences" is on.

**The game's models are yours to look at and to start from on your own machine. A mod that ships them gives away the
game's art: a mod you share must carry models of its own.**

**File > Import > Rally Championship car** reads a mod's `cars/<id>.toml` with its models and pictures, found through
the mod's `assets.toml`. It also reads a file that changes a car that is there (`cars/07.toml`,
`cars/<mod>/<car>.toml`) when the file has a `[model]`.

- The collection is named by the id. The pictures are packed into the `.blend`.
- The collection gets the [custom properties](#the-cars-name-and-the-rest) the exporter reads, and three more:
  `rc2k_description`, `rc2k_figures` and `rc2k_texts`, the description, the `[spec]`, `[flags]` and `[sheet]` of the file, and
  their words in the mod's languages. They are written again when the car is exported to a new file.
- A car the exporter wrote, imported and exported again, gives the same files, byte for byte. An imported face keeps
  the normal its file had while it still faces the same way (the face attributes `rc2k_normal`, and `rc2k_dent_normal`
  for the dented body). A face with no picture of the mod keeps the game picture it names (`rc2k_texture`).
- Not kept: a picture of another pack, pictures that are not 24-bit (they are written as such), and a
  picture used at two places of the list (one place is written).

Either import lays the car out the same way:

| What | How it comes |
| --- | --- |
| every part | a mesh named by its role; the wheels' origins at their centres |
| the dented body | the `dent` shape key of the parts it moves |
| the hull | a mesh drawn as wire |
| the things that change | a mesh a look, all but one look of each hidden with the eye |
| the lights and the exhaust | empties |
| the views | cameras, turned and set as the game's view is |
| the rain area of the windscreen | the mesh `rain_windscreen` |
| the inside wipers | hidden with the eye: they lie where the outside ones do |

The numbers, rev display, lamps, cracks, wheels, wipers, lights and cameras are each in a collection of their own
inside the car's.

## The parts

![The Box Racer from the front and from the back with its parts labelled: windows, outside (the roof scoop), interior, mirror_a, mirror_b, wiper_right, wiper_left, bonnet, lamps, front_bumper, body, the four wheels, spoiler and rear_bumper](images/car-parts.png)

**Axes.** Metres. The ground is z = 0, up is Z, and the car's **front looks towards -Y**. So Blender's Front view
shows the car's nose, the car's own left side is at +X and its right at -X. These are the axes of every model
([Adding models and pictures](Adding-models-and-pictures#making-the-model-files-the-blender-add-on), "Axes").

**One mesh object is one part, named by its role.** The name begins with the role, and what follows is free
(`wheel_fl.001`). A mesh with none of these names is part of the body. A part that is missing is not on the car, and
so cannot fall off.

| Name begins | What it is | Needed |
| --- | --- | --- |
| `body` | the shell: whatever stays on the car | yes |
| `interior` | seats, dashboard: drawn only near and from inside | no |
| `windows` | the glass, drawn see-through | no |
| `wheel_fl`, `wheel_fr`, `wheel_rl`, `wheel_rr` | the wheels: front or rear, left (+X) or right | yes |
| `front_bumper` | comes off when the car is damaged | no |
| `bonnet` | comes off; the driver sees it over the dashboard | no |
| `rear_bumper` | comes off | no |
| `spoiler` | comes off | no |
| `lamps` | the night lamps on the bonnet: drawn only on night stages, come off | no |
| `mirror_a`, `mirror_b` | the mirrors, come off; drawn from inside too | no |
| `wiper_right`, `wiper_left` | the [wipers](#wipers-and-the-windscreen-in-the-rain) as they are seen from outside | no |
| `inside_wiper_a`, `inside_wiper_b` | the wipers as the driver sees them | no |
| `outside` | what is seen from outside and from the bonnet, never from the seats: an air scoop, wide arches, a rear wing's struts, whatever would be in the driver's way | no |
| `steering_wheel` | the [steering wheel](#the-steering-wheel-and-the-driver): it turns as the car steers | no |
| `driver` | the driver's body and head | no |
| `driver_arm_left`, `driver_arm_right` | the driver's arms with the hands, which stay on the wheel | no |
| `hull` | the collision points (below) | no |

Other names mean other things, each in its section: a [look](#numbers-lamps-glass-the-things-that-change)
(`number_tens`, `lit_brake_left`, `crack_windscreen`, ...), `rain_windscreen`, and the empties and cameras
(`light_...`, `exhaust`, `view_...`).

**The wheels.** A wheel turns about its axle and steers, so centre its mesh on its axle. The game's wheel is a short
cylinder along X. The exporter measures the axles from the four wheel meshes, with their modifiers: the left ones must be at +X and the
front ones at -Y, and the left and the right ones as far from the middle (X = 0).

**The glass.** Model it as sheets (a windscreen, side panes) named `windows`. It is seen from outside only: the game
does not draw it from the seats, so it cannot be in the driver's way.

**The hull** is what the car hits walls, scenery and the ground with.

![The Box Racer from the front right and from the back right: the hull is a wire box around it, rain_windscreen is on the glass, and empties mark light_head, light_spot_1, light_spot_2 and light_spot_3 at the front, light_brake, light_tail, light_reverse, light_fog and light_brake_middle at the back, and exhaust at the pipe's end](images/car-helpers.png)

- A mesh named `hull` with 2 to 55 vertices and at least one face. The game's own hulls have about 30 points.
- Keep every point at least 0.14 m above the ground. The game adds the four wheels' contact points on the ground and a
  little clearance itself, and takes the lowest points of the hull for the wheels. So a hull needs no wheel points and
  must not go lower.
- **Take it up to the roof**, with a point at each of the roof's corners, as the game's own hulls have. Turned over, a car
  lies on its hull: what stands above the hull goes into the ground. The exporter warns of a hull that ends more than
  0.2 m under the car's top.
- With no `hull` mesh the car's bounding box is used, lifted to 0.14 m.

**Limits.** At most 4096 points and 4096 faces in the body, faces of 3 to 64 corners (triangles and quads are the
usual), and a model file of at most 262144 bytes.

**Eight cars in one race** share one room for their points and [directions of light](#points-and-directions-of-light), and
each keeps its own copy. Up to about 3500 of the two together, eight of your car fit; with more, a full race can be
refused with `a shape that does not fit the objects' memory`. The Box Racer has 2054 and 1111. A driver costs a lot of
them: shade the fingers and the wheel's rim flat, as the Box Racer's are.

### Points and directions of light

A car's model holds two lists, each with room for 4096:

- its **points**, which are Blender's vertices. The `hull` is a file of its own and does not count.
- its **directions of light**, Blender's *normals*: which way a surface faces, for the game to light it. Every face has
  one, and a smooth face needs one more for each of its corners. The same direction is kept once, but a vertex can need
  several, where the faces round it are lit differently (a sharp edge, flat faces beside smooth ones).

**Blender's statistics count the vertices only**, so a car has more in it than they show. The panel **The car** (press
**N** over the 3D view, tab **Rally**) counts all of it: click **Count** (add-on 1.11.0). It shows the points, the
directions of light, the faces and the model file's size, each beside its limit and red over it; the export of a car over
a limit is refused. The numbers are those of the click: click again after a change. An example, a car of 1291 faces:

| | Count |
| --- | --- |
| vertices in Blender's statistics | 1974 |
| of them the `hull`'s | 22 |
| points of the car | 1952 |
| directions of light | 3230 |
| directions of light with the `interior` and the `outside` shaded flat | 2108 |

To see the directions: Edit Mode, the overlays menu, the **Normals** buttons. To have fewer, shade flat what nobody sees
the light on, such as the seats and the underside (select the mesh, right click > Shade Flat). With more than 4096 the
exporter rounds them until they fit.

Up to the version of 25 December 2026 the two lists shared one room of 4096, and a car with more in them **together** lost
its body and its windows in the game ([Parts missing in the game](#parts-missing-in-the-game)). The car above, 5182 in
all, did; shaded flat as in the last row, 4060 in all, it did not. The Blender add-on 1.11.0 does not check for
this: the game to have is a newer one.

## Pictures

- UV-unwrap each mesh and give each face a material whose **Image Texture node feeds Base Color**.
- The car may use up to **8 different images** in all, its wheels, inside, lamps and plates included ([the form](#its-pictures-and-sounds) counts them), of any size up to 16384 x 16384. Square ones of 512, 1024 or 2048 are
  sharp enough; keep the whole mod under 32 MB if you want others to get it from you in a network game.
- Each is written as a 256 x 256 PCX file, which every player's game can show. A bigger image is **also written at its
  full size**, as a PNG beside it, and the game shows that one.
- **See-through parts** (grilles, holes, the glass inside a window's trim) are the image's own transparency, or magenta:
  [See-through parts](#see-through-parts).
- Turn on **Backface Culling** in your materials (Material properties > Settings). The game draws a face from one side
  only, the side its corners go counter-clockwise from, and a car has inner and outer faces at the same place (the
  inside of the wheels, the interior under the roof). Without culling the inside faces show through in Blender. The
  sample's materials and an imported car's have it on.
  [Parts missing in the game](#parts-missing-in-the-game) says how to turn a face round.
- A material may show one of the game's pictures instead: set its custom property `rc2k_game_picture` to the
  picture's number (an imported game car's glass has it). The image in Blender is then only for you to see.

### Wheels for gravel and snow

The game's own cars show other wheels when they are on gravel or snow tyres. Yours can too: it is the same mesh with
another picture on it.

1. Copy the picture that is on your wheels, and paint the other rims and tyres over it, each in the place it has.
2. Click a part of the car, press **N** over the 3D view and open **Rally** > **Pictures and sounds**. Under each picture
   that is on a wheel is a row **On gravel** (and snow): click **The same** and choose your copy.
3. [Export](#export).

| The tyres | The picture |
| --- | --- |
| slicks, intermediate, wets | the one on the mesh |
| dry gravel, wet gravel, snow | the one in the row |

- The whole picture changes, wherever the car wears it: a body or a dashboard on the same picture as the wheels is on the
  second one too, so keep it alike there, or give the wheels a picture of their own.
- The second picture does not count among the car's 8. It is written into the mod as the others are, and kept in the
  `.blend`: the button with the arrow saves it as a file to paint on, the cross takes it off.
- The menus show the car on its ordinary wheels. To see the others, drive a stage on those tyres, for instance with
  `--mode time-trial --tyres dry-gravel` ([Running and options](Running-and-options)).
- An imported game car brings its gravel wheels along, where the game has some for it.
- A replay does not say which wheels to show: the car wears those of the tyres last chosen in the menus, as the game's
  own cars do. Look at them in a race, or in the replay right after it.

### Parts missing in the game

A car that is whole in Blender and has holes in the game (no doors, no roof, only some of a seat) has faces that point
the wrong way: the game draws a face from its front only, and Blender draws both sides unless told not to.

1. In the 3D view open **Viewport Overlays** (the two circles at the top right) and tick **Face Orientation**. What the
   game draws is blue from where you look, what it does not is red.
2. Select the red meshes, press Tab for Edit Mode, A for everything, then **Shift+N** (Mesh > Normals > Recalculate
   Outside). For the few faces it gets wrong, select them and use Mesh > Normals > **Flip**.
3. A thin sheet that is to be seen from both sides (a flag, a mud flap) needs two faces, one each way.

If all of it is blue, look at the picture: what is transparent or magenta in it is not drawn either
([See-through parts](#see-through-parts)).

If whole parts are gone (all of the `body`, all of the `windows`) and their faces are blue, the car has more than 4096
points and directions of light together, and the game is of 25 December 2026 or older
([Points and directions of light](#points-and-directions-of-light)). A newer game draws the car whole. For the older one,
shade parts such as the `interior` and the `outside` flat (right click > Shade Flat) and export again.

### See-through parts

Save the image as a **PNG with transparency** (an alpha channel). Any size works, and nobody needs to paint magenta. The
exporter writes such an image as a PNG, and gives its small PCX the game's see-through colour wherever the image is more
clear than solid.

**Magenta** (255, 0, 255) works too, as in the game's own pictures. An image may have magenta in one place and
transparency in another: the exporter makes both see-through. For a PNG you put into a mod yourself:

| The PNG | What is see-through |
| --- | --- |
| has no alpha channel | what is magenta |
| has an alpha channel | what its alpha says, and only that: magenta stays pink |

**To see the transparency in Blender**, connect the image's alpha to the material:

![Blender's window with the Box Racer above and the Shader Editor below: the image node "glass" has its Color connected to Base Color and its Alpha to Alpha of the Principled BSDF, and the car's windows are clear inside a black trim](images/car-transparency.png)

1. Select the object and open the **Shading** tab at the top of the window (or a **Shader Editor**).
2. Drag from the Image Texture's **Alpha** to the Principled BSDF's **Alpha**. **Color** stays connected to **Base
   Color**: the exporter finds the picture by it.
3. Look at the car in **Material Preview** or **Rendered** view (the round buttons at the top right of the 3D view).
4. If clear parts look wrong against each other, open Material properties > Settings and set the **Render Method** to
   **Dithered**.

This only changes what Blender shows. The game goes by the picture.

<details><summary>To see magenta as clear in Blender (a script)</summary>

Blender knows nothing of the game's magenta. Open the **Scripting** tab, press **New**, paste this and press the play
button. It works on every material whose image feeds Base Color, changes no picture, and does not disturb the export. Cars
[imported](#importing-a-car) with the extension have no need of it.

```python
# Shows magenta (255, 0, 255) as see-through on every material that has a picture.
# The pictures themselves are not changed. Running it twice does no harm.
import bpy

for mat in bpy.data.materials:
    tree = mat.node_tree
    if tree is None or "Magenta key" in tree.nodes:
        continue
    shader = next((n for n in tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
    links = shader.inputs["Base Color"].links if shader else None
    picture = links[0].from_node if links else None
    if picture is None or picture.type != "TEX_IMAGE":
        continue
    picture.interpolation = "Closest"

    distance = tree.nodes.new("ShaderNodeVectorMath")
    distance.operation = "DISTANCE"
    distance.inputs[1].default_value = (1, 0, 1)
    distance.location = (picture.location.x + 20, picture.location.y - 300)

    key = tree.nodes.new("ShaderNodeMath")
    key.name = key.label = "Magenta key"
    key.operation = "GREATER_THAN"
    key.inputs[1].default_value = 0.08
    key.location = (distance.location.x + 180, distance.location.y)

    tree.links.new(picture.outputs["Color"], distance.inputs[0])
    tree.links.new(distance.outputs["Value"], key.inputs[0])
    tree.links.new(key.outputs["Value"], shader.inputs["Alpha"])

    if hasattr(mat, "surface_render_method"):
        mat.surface_render_method = "DITHERED"
    else:
        mat.blend_method = "HASHED"
```

</details>

**Windows**: the glass is the part [`windows`](#the-parts). The game tints it itself, so its picture is only what lies on
the glass: the Box Racer's `glass` is a black trim round each window with nothing inside it. A window whose picture is
solid cannot be seen through.

### Shine, shade and round surfaces

Without these, paint is dull and every edge is hard. All three are in the panel **Surface**: press **N** in the 3D view
and open the tab **Rally**, then click a part of the car.

![Blender's 3D view with the Box Racer's body selected and the tab Rally open at the right; its panel Surface holds the list of the part's materials, the sliders Shine at 3 and Shade at 0, the buttons Round and Flat, and Show on the whole car](images/car-surface-panel.png)

- The list holds the part's materials. **Shine** and **Shade** are those of the material chosen in it, on every part that
  wears it.
- **Round** and **Flat** are for the whole part.
- The 3D view shows shine and shade in **Material Preview** (**Show on the whole car** switches to it), not in the solid
  view. It is a likeness: Blender reflects its own studio light, the game the stage's sky.
- The sliders set the material's custom properties `rc2k_shine` and `rc2k_shade`. You can also set those by hand:
  Properties editor > Material > Custom Properties.

**Shine**: how much of the sky the faces reflect. None, the game's paint, and a mirror:

![The Box Racer three times: with shine 0 its paint is dull, with 3 it has a soft gloss, with 16 it is a mirror](images/car-shine.png)

**Shade**: the faces drawn darker. The cockpit as bright as the outside, and as the game's cars have it:

![The Box Racer's cockpit twice: with shade 0 the seats and dashboard are bright, with shade 112 they are dark](images/car-shade.png)

**Round and flat**: the same faces, lit as one curve or each by itself. The outline does not change:

![Two arches of ten faces each: on the flat one every face is seen, on the round one the light runs over it smoothly](images/car-round.png)

| What | How | Values |
| --- | --- | --- |
| Round surfaces | the panel's buttons, or Object > Shade Smooth, or Shade Auto Smooth, which keeps hard edges hard. Sharp edges and custom normals count too. Shade Flat, which a new mesh has, shows every face. | the points and faces stay as they are |
| Shine: how much of the sky the faces reflect | the slider, or the material's custom property `rc2k_shine` | 0 to 255. The game's cars have **3 for paint** and **5 for glass**; more than 10 looks like a mirror. Not set: 0, but 5 on the `windows` |
| Shade: the faces drawn darker | the slider, or the material's custom property `rc2k_shade` | 1 is black, 255 hardly any darker, 0 not at all. The game's cars have **112 in the cockpit**, where the sun does not reach. Not set: 0, but 112 on the `interior` |

- Set `rc2k_shade` to 0 on a part of the interior that should be bright. Faces of the `body` that are seen from
  inside, door panels or the roof's lining, want a shade as well.
- The faces of one mesh may have different materials. So one picture can be worn by two materials, a shining and a
  dull one: it still counts as one image.
- The [looks](#numbers-lamps-glass-the-things-that-change), a lit lamp for one, have no shine or shade unless their
  material says.
- Players who turn reflections off in the graphics options see no shine.
- An imported car has all of this: every material carries both properties, 0 too, and is named by those that are not 0
  (`rc2k tx1016.pcx shine 3`).

## Damage: the dent shape key

The body crumples where the car is hit. The crumpled shape is a **shape key named `dent`**: the same points and faces,
moved. The game blends from the whole shape to the dent by the damage, front, back and sides separately.

![The Box Racer twice: with the dent key at 0 it is whole, at 1 its nose, bonnet edge and side are pushed in](images/car-dent.png)

1. Select the mesh. Open Properties > Object Data > Shape Keys.
2. Press **+** once: that adds `Basis`, the whole shape. Blender needs it: a shape key only holds how far each point is
   moved from the first key, so `dent` cannot be alone. Leave it as it is, first in the list.
3. Press **+** again and rename the new key to exactly `dent`.
4. With `dent` selected, go into Edit Mode and move the points to the crumpled shape. Only move points: do not add,
   delete or merge any.
5. Back in Object Mode leave the key's **Value at 0**. The exporter reads the `dent` shape itself. The value only
   changes how the car looks in Blender: at 1 it is shown crumpled.

Any mesh may have its own `dent` key. A part without one keeps its shape when the car is crumpled, and a car with no
`dent` key at all does not crumple.

## Numbers, lamps, glass: the things that change

Some faces are drawn only while the car is in a state: the digit 4 on car 42, the brake lamp's lit face, the cracks
of a window that was hit. Each state is a **look**, and a mesh named by a look is drawn only then. All of them are
optional.

| Mesh names | What it is | Part |
| --- | --- | --- |
| `number_tens_0` .. `number_tens_9` | the race number's tens, for a number from 10 | body |
| `number_units_0` .. `number_units_9` | its units, for a number from 10 | body |
| `number_below_10_0` .. `number_below_10_9` | the one digit of a number below 10 | body |
| `rally_plate_0` .. `rally_plate_6` | the plate of the rally: 0 none (the menus), 1 Wales, 2 Kielder, 3 Scotland, 4 Jim Clark, 5 Ulster, 6 Isle of Man; a mod's stage has the plate of the game's stage it stands on | body |
| `rev_display_0` .. `rev_display_13` | the display on the dashboard. With "Rev display" set in the panel "The car" (`rev_display` in the file), a look every so many revs: 1000 for a display of thousands, whose look 6 shows from 6000. Without it, by the base car's own table, in which a look is not a thousand (up to look 35) | interior |
| `lit_head_left`, `lit_head_right`, `lit_tail_left`, `..._right`, `lit_brake_left`, `..._right`, `lit_brake_middle`, `lit_reverse_left`, `..._right`, `lit_fog_left`, `..._right` | a lamp lit, laid over the lamp as it is when dark (an ordinary face of the body); `dark_` in place of `lit_` is a face drawn only while it is dark | body |
| `lit_spot_1`, `lit_spot_2` (right side), `lit_spot_3`, `lit_spot_4` (left side) | the night stages' lamps on the bonnet | lamps |
| `lit_spot_5` (right), `lit_spot_6` (left) | the same in the front bumper | front_bumper |
| `wheel_fl_slow`, `wheel_fl_fast`, and the same for `fr`, `rl`, `rr` | a wheel's outer side, and the same blurred, while it turns fast | that wheel |
| `crack_windscreen`, `crack_front_left`, `crack_front_right`, `crack_rear_left`, `crack_rear_right`, `crack_back` | a window's cracks | windows |

- The name may go on after that (`lit_head_left.001`).
- Several meshes may be the same look: a number on each door and one on the roof.
- The last column is the part the faces come off with. The mesh's custom property `rc2k_part` names another (a plate
  on the bonnet: `rc2k_part` = `bonnet`).
- A car that uses looks needs a game that knows them. An older game refuses the mod
  (it says the body has a face with a variant).

**Hide the looks you do not want to see.** Hide them with the eye in the Outliner, so that the car is not shown with
ten numbers at once. The exporter takes a car's hidden looks along with the meshes selected, and its hidden wheels and
wipers too. Another hidden mesh, an older version of the body for one, stays out of the car.

### A panel in place of ten meshes

`number_tens`, `number_units`, `number_below_10`, `rally_plate` and `rev_display` with no number after them are
**panels**: one mesh whose UVs lie on the look 0 of the picture. The exporter makes the other looks from the places to
its right, each as wide as the first, and goes on in the next row when the picture ends.

![Left, the Box Racer's door: the mesh rally_plate above the meshes number_tens and number_units, both showing 0. Right, its picture: the digit 0 is outlined as the look 0 of the numbers, with the digits 1 to 4 to its right and 5 to 9 in the next row; the first plate is the look 0 of the rally plate, with six more in two columns; the first cell of the row of small digits is the look 0 of the rev display](images/car-number-panel.png)

- A number panel has 10 looks, the plate 7, the rev display 14.
- So a picture with the digits 0 to 9 in cells of 48 x 48, five to a row, and one face for the tens give the ten
  digits.
- The exporter refuses a panel whose picture has no room for a look.

**The side plate** is four of them together: the tens and the units side by side, the one digit of a number below 10
in the middle, the rally's plate above. Lay them a few millimetres off the door, with their front to the outside (the
Box Racer's stand 6 mm off a white board). In the menus the car has no number.

### Broken glass and broken lamps

- A `crack_` mesh lies over a window's glass. The game shows it, with the sound of breaking glass, once damage has
  moved it a tenth of the way to its place in the [`dent` shape key](#damage-the-dent-shape-key). So the glass and the
  cracks need a `dent` key that moves them: **a window the dent does not move never cracks**.
- For the cracks' picture, name the game's own (the material's custom property `rc2k_game_picture` = 1826, UVs on the
  picture's lower half) or give one of yours.
- The same bend puts a lamp out. A `lit_` mesh that the dent moves fails when the car is hit there. One that it does
  not move always works.

## Lights and the exhaust

These are **empties** (Add > Empty), not meshes. Only their place counts.

| Empty's name | What it is |
| --- | --- |
| `light_head` | the head lamps' glow |
| `light_spot_1`, `light_spot_2`, `light_spot_3` | the night stages' lamps |
| `light_brake`, `light_brake_middle` | the brake lamps, and the one in the middle |
| `light_tail` | the tail lamps |
| `light_reverse` | the reversing lamps |
| `light_fog` | the rear fog lamps |
| `exhaust` | where the smoke comes out, and the flames of a gear change |

- **One empty is a pair of lights.** Put it at the lamp of the car's right side (-X): the game mirrors it for the
  left. (An empty on the left side is read as the right one.) `light_brake_middle` is alone and is not mirrored. Two
  empties of the same light are refused.
- **Three spot empties are six lamps.** On the Box Racer `light_spot_1` and `light_spot_2` are the two lamps on the
  right half of the bonnet (the meshes `lit_spot_1` and `lit_spot_2`), and their mirrors are the two on the left
  (`lit_spot_3`, `lit_spot_4`). `light_spot_3` is the right lamp in the bumper (`lit_spot_5`), and its mirror the left
  one (`lit_spot_6`). The spots glow only on a night stage, and only while the `lamps` part is on the car.
- With at least one `light_` empty the car has only the lights it names. With none it has its base car's.
- The `lit_` meshes are the lamps' lit faces; the empties are where the glow in the air is drawn. A car may have
  either without the other.
- There is one `exhaust`. Without it the smoke comes out where the base car's exhaust is.

## Wipers and the windscreen in the rain

In the driver's and the interior view the rain and the snow gather on the windscreen, and the wipers clear it. Without
any of this a car has the drops where its base car's windscreen is, and no wipers.

**The wipers** are up to four meshes, two pairs at the same place:

| Meshes | Seen from | They |
| --- | --- | --- |
| `wiper_right`, `wiper_left` | the outside views | lie still, always |
| `inside_wiper_a`, `inside_wiper_b` | the driver's and the interior view | sweep in the rain and the snow |

- So **the outside wipers never move, only the inside ones do**. Two copies of each blade will do. Hide the inside
  pair with the eye, as the importer does: they lie where the others do.
- Model them **lying along the bottom of the glass**.
- An inside wiper turns about its **lowest point**, so make the end it turns on a little lower than the other.
- It sweeps up from the side it lies on. The one that turns nearest the middle of the car goes through 90 degrees, the
  other through 80, and one alone through 90.
- Each has at most 64 points.

**`rain_windscreen`** is a mesh of four corners laid on the glass, as wide as it at the top and at the bottom.

- **It looks empty in Blender, and it is**: four corners that say where the rain lands. It is not drawn and is no part
  of the car. (The sample shows it as wire.)
- It says where the drops are and how far the glass leans, and so the plane the wipers turn in.
- From the seats the game also draws a thin film of dirt over this area, but for the part the inside wipers sweep. A car
  without inside wipers has clean glass. When the windscreen breaks, its cracks are seen there too.
- Rain runs on to upright glass while the car stands as if the glass leaned 45 degrees, so a boxy car gets wet too.
- Make its top at least 0.1 m above its bottom and not ahead of it, and each side at least 0.1 m from the car's
  middle.

## The cameras

Four of the game's views are fixed to the car. A model may say where each looks from: add a camera (or an empty) with
the view's name to the car's collection.

| Name | The view | The game draws | Without it |
| --- | --- | --- | --- |
| `view_bumper` | the lowest, at the front bumper | nothing of the car | 0.75 m above the ground, 1.75 m ahead of the middle, for every car |
| `view_bonnet` | over the bonnet | the body, the bonnet and the `outside` | the base car's |
| `view_driver` | the driver's seat | the interior, body, bonnet, mirrors and inside wipers | the base car's |
| `view_interior` | between the seats | the same | the base car's |

![Three of the Box Racer's views side by side: from the bonnet only the bonnet's stripes are seen; from the driver's seat the dashboard with its rev display, the roof, a pillar and a mirror; from between the seats the same from the middle, with both mirrors](images/car-camera-views.png)

- Only the **place** counts. The game looks straight ahead from it (the interior view a little down), whatever the
  camera's turn and lens.
- Nothing nearer to the eye than about 0.4 m is drawn.
- An imported car's cameras are turned and set as the game's view is. Looking through one (select it, then View >
  Cameras > Set Active Object as Camera) shows about what the driver will see.
- A view without its camera can be given by a custom property of the collection instead: `rc2k_driver_eye`,
  `rc2k_interior_eye`, `rc2k_bonnet_eye`, `rc2k_bumper_eye`, three numbers in metres (x to the right, y up, z ahead).
  The sample car gives its two inside views this way.
- Two objects for the same view are refused.

**Look through them from the panel.** Press **N** over the 3D view and open the tab **Rally**. Under **Camera views**
is a button for each view. It looks through the car's camera and hides what the game does not draw from there.
**Back** puts everything back. A view the car has no camera for is shown from where the game would look.

**What a model does not change.** The chase views (behind the car, near and far), the replay's cameras and those of
the roadside are the game's and the same for every car: they stand at a distance from its middle. A car whose base car
has no inside views (23, 25 to 32) shows the driver's and the interior view when its file says `has_views = true` in
[`[flags]`](Car-files#flags-how-the-car-is-treated).

## Mud

The player's car gets dirty as it drives. Where, and how much, is a **mud map**: a grey picture over the car's own
picture, white where the most mud sticks and black where none does.

- The game puts mud on the **first four** of a car's pictures. The exporter puts the muddy ones first. If more than
  four are muddy, the muddiest four are taken and the exporter says how many stay clean.
- The mud has the colour of the stage's mud, shows only on the player's own car, and is washed off for the next stage.

**You need do nothing for it.** A car with no maps gets automatic ones when it is exported: the most mud low down,
behind the wheels and at the back, hardly any on the roof, and none on the glass, the wipers and inside.

![The Box Racer from the back left twice: with the slider Clean to filthy at 0 it is clean, at 1 its wheels, sills and back are brown](images/car-mud.png)

To see or change the maps, press **N** over the 3D view, open the tab **Rally** and look at the panel **Mud**:

| Button | What it does |
| --- | --- |
| **Make mud** | makes the automatic maps and shows the car dirty. The view changes to Material Preview: the Solid view does not show mud |
| **Clean to filthy** | how dirty Blender shows the car, from the start of a stage to the end of a long muddy one. It changes nothing that is exported |
| **Paint mud** | lets you paint the maps straight on the car |
| **More mud**, **Less mud** | what the brush does while painting (Ctrl turns it round). Its size and strength are Blender's own |
| **Done painting** | ends the painting |
| **Make again** | makes the automatic maps anew, over what was painted |
| **No mud** | makes a car that stays clean (the collection's custom property `rc2k_no_mud`) |

![Painting mud: the 3D view in Texture Paint with the brush's ring on the bonnet and brown mud painted across it; the Rally tab at the right shows Camera views with its four buttons, Surface, and Mud with the slider at 0.35, the buttons More mud, Less mud and Done painting, and the line "Alt+Q over another part paints that"](images/car-mud-paint.png)

- While painting, **Alt+Q** with the pointer over another part of the car goes on to that part.
- Faces that share a place on a picture share its mud, as they share its paint. Give the sides, the roof and the ends
  places of their own (both sides may share one).
- The exporter writes the maps as `media/<id>_mud.pcx`. The file's layout is on [Car files](Car-files#new-cars).
- A car imported from the game brings its own maps, and a mod's car the ones in its file. A car that had none when it
  was imported stays clean until you press Make mud.

## The car's name and the rest

The name, the base car and the category are in the panel **The car** (press **N** over the 3D view, tab **Rally**), also for a car you
modelled from nothing. All of it is kept as **custom properties of the collection that holds the car** (Properties
editor > Collection > Custom Properties, at the bottom), where you can write it by hand too. Each is optional.

| Property | What it is | Not set |
| --- | --- | --- |
| `rc2k_name` | the name in the menus, up to 32 characters (plain letters, digits and signs: no accents), without the class or category: the menus write it after the name | the file's id |
| `rc2k_base` | the **base car**: the game's car, 0 to 33, whose sounds, menu pages, figures and whatever else the model does not give it takes ([the cars' numbers](Car-files#the-cars-numbers)) | 3 |
| `rc2k_category` | what it races in: `A8`, `A7`, `A6`, `A5` or a category of your own, up to 10 characters, no brackets ([Its category](Car-files#its-category)) | the base car's class |
| `rc2k_icon`, `rc2k_icon_mask` | names of the two pictures of its icon in the race's corner; give both. The exporter lists them in `assets.toml` if it lacks them | the base car's icon |
| `rc2k_sound_revs`, `rc2k_sound_throttle`, `rc2k_sound_announcer` | WAV files of the mod's folder, as `media/box_revs.wav` | the base car's |
| `rc2k_picture_service` | the service area's background, a file of the mod's folder | the base car's |
| `rc2k_pictures_pages` | the car choice's four pages: four files, separated by commas | the base car's |
| `rc2k_pictures_slides` | the car choice's slideshow: 1 to 100 files, separated by commas | the base car's |
| `rc2k_picture_results` | the small picture in the results rows | the base car's |
| `rc2k_driver_eye`, `rc2k_interior_eye`, `rc2k_bonnet_eye`, `rc2k_bumper_eye` | a view's place, for a view without [its camera](#the-cameras) | the base car's (the bumper's: the game's) |
| `rc2k_no_mud` | the car stays clean ([Mud](#mud)) | it gathers mud |
| `rc2k_description`, `rc2k_figures`, `rc2k_texts` | the description, the `[spec]`, `[flags]` and `[sheet]`, and their words in each language: set by the importer and by [the form](#what-its-pages-say), so do not write in them here | none |

- The exporter writes the `[sounds]` and `[pictures]` of the car's file from these. A file that is not in the mod's
  folder is **copied from beside the `.blend`** when it is at the same place there (`media/box_revs.wav` in a folder
  `media` next to it; an icon as `pictures/<name>.pcx`), and otherwise **left out with a warning** that names it.
  Of the files your mod has, one is written over when the one beside the `.blend` was changed later, or was picked in [the form](#its-pictures-and-sounds) since the last export. Their sizes and kinds are on
  [Car files](Car-files#new-cars). (`tools/test_assets/make_car_media.py` makes the Box Racer's; `make_car_slides.py` beside it renders its slideshow in Blender.)
- The icon, the pictures and the sounds are easier to give in [a form](#its-pictures-and-sounds), and what the pages of
  the car choice say has [another](#what-its-pages-say).
- The menus show the car's **class** after its name, "Sunrise (A7)": the class of its base car, or the **Category** you
  give it in the panel. The sample has one of its own, `BR7`: "Box Racer (BR7)". Do not write it in the name. An A8 car drives the
  A8 championship and not the first one; every other car the first one and not the A8's.
- How the car drives has [a form](#how-it-drives). Its `[flags]` are written by hand in the car's file after the first
  export: the exporter keeps them ([below](#export)).
- **What the car keeps from its base car**: the sounds, the figures of `[spec]` and `[flags]`, and the menu pages'
  pictures. Also, unless the model gives its own: what the rev display shows, the lights' places, the exhaust's place,
  the windscreen, the cameras and the icon.

## Its pictures and sounds

Press **N** over the 3D view, open the tab **Rally** and then **Pictures and sounds**. (The form is in the Properties
editor's **Collection** tab too.) Save the `.blend` first: the car's files are kept beside it.

![The form "Rally Championship: pictures and sounds" with the Box Racer: 6 of 8 images on the car, each with two buttons, and under the two on the wheels a row for the one worn on gravel; the four pages of the car choice, the seven pictures of the slideshow, the other pictures and the sounds, each with the name of its file on a button and a cross to take it away; last, the box Made by the game: the car's file, the button for the race icon and the results picture, the van and the button for the service area picture](images/car-media-form.png)

- **Click a file's name** (or "The base car's") to pick another, from any folder. The cross takes it away.
- **Any picture will do** (PNG, JPEG, WebP, PCX and others). One the game does not take as it is gets made into what it
  takes: a page, a slide or the service area is cut to the right shape round its middle and scaled. The service area's
  can be [made by the game](#the-picture-of-the-service-area).
- The **race icon** and the **results** picture can be [made by the game](#the-icons) too. To give your own, use a picture
  of the car with a see-through background, a PNG for instance. The icon's shape is made with it.
  The results picture also shows, smaller, beside the clocks of the cars ahead and behind on the progress bar; without
  one the icon does.
- **The slideshow** takes several files at once with **Add pictures**. The arrow shows a picture earlier.
- **A sound must be right already**: WAV, mono, 16 bits. The add-on says what is wrong with one that is not.
- What you pick is copied into `media` or `pictures` beside the `.blend`, and into your mod with the next [export](#export).

### The icons

The game draws two small pictures of your car the way its own cars have theirs: the **race icon** in the race's corner,
from the front with a black rim, and the car in the **results** rows, from the side. At the bottom of **Pictures and
sounds**, in **Made by the game**:

1. [Export](#export) the car once into your mod, in the game's folder `mods`. The car's file is then named in the form.
2. Press **Make the race icon and the results picture**. The car is exported again, the game draws it (without a window,
   in a few seconds), and both are the car's: the icon and its shape (`..._icon`, `..._icon_mask`) lie in `pictures` and
   the results picture in `media`, beside the `.blend` and in your mod. The icon is listed in `assets.toml` for you.

- **After a change to the car** press it again: the new ones take the last ones' places. One you painted over, or
  picked yourself, is kept as a file, and the new one gets a name of its own; to have yours back, click the name and
  pick it.
- **The windows** show the sky where the car has glass ([`windows`](#the-parts)) and nothing of the car is behind it. An
  opening without glass is black in the race icon.
- A car of any size is drawn whole. The results picture keeps the scale of the game's cars: a small car is small in it.
- **The night lamps** are on the car in the results picture and not in the race icon, as with the game's cars.
- **On the progress bar** the results picture is shown, shrunk, as the game's own cars are there.
- Without Blender: [`--car-icons`](Running-and-options#a-cars-icons).

### The picture of the service area

The screen of the service area shows the car under a tent, a van of its team beside it. The game makes that picture for
your car too, in the very place its own cars were pictured in. At the bottom of **Pictures and sounds**:

1. [Export](#export) the car once into your mod, in the game's folder `mods`. The car's file is then named in the form.
   It is where the button exports to; for a car made before this button, pick the file yourself.
2. Choose the **van**: a plain white one, one of the game's teams', or **My own picture**.
3. Press **Make the service area picture**. The car is exported again, the game draws it (without a window, in a few seconds), and
   the picture is the car's: it lies in `media` beside the `.blend` and in your mod. Blender goes on answering
   meanwhile, and **Esc** stops it.

- **After a change to the car** press it again: the new picture takes the last one's place. One you painted over is
  kept, and the new one gets a name of its own.
- The first time, Blender may ask for **the game's program**: `rc2k`, on Windows `rc2k.exe`, on macOS the application. It
  asks when the program is not in the game's folder, and keeps the answer in the extension's preferences.
- **A van of your own**: choose **My own picture** and press **Make one to paint on**. The plain van's picture, made
  from your game's files, is put beside the `.blend` as `van.png`. Paint your team on it in any paint program that
  keeps its see-through parts (the windows and what is round the wheels), save it as a PNG and press the button. It
  may be larger, as long as it is square. Of the van's two long sides, the upper one is the one the picture shows.
  Keep the file beside the `.blend`, not in the mod: the game refuses a mod with a see-through PNG in `media`. (The Box
  Racer has its van in both, as an example, `media/box_van.png`: a plain PNG with magenta, 255 0 255, where it is clear,
  which `--van` takes too.)
- **The game's vans, and every picture made here, hold the original game's pictures.** They come from your own copy of
  the game. The scene is the original's too, whichever van you choose: think of that before you give the mod to others.
- When the game makes no picture, Blender shows what it said. The same picture can be made without Blender:
  [`--service-picture`](Running-and-options#pictures-of-the-service-area).

### The images on the car

**On the car** lists the images the model wears, out of the [8 it may have](#pictures), with some of the meshes that wear
each:

- **The folder** puts another image in this one's place, on every material that shows it.
- **The arrow out of the box** saves an image kept inside the `.blend`, as an imported car's are, as a file in `textures`
  beside it. Change that in a paint program and save it.
- **The round arrows** then read the file again.

## What its pages say

The car choice has four pages for a car: its description, its engine, its technical side and its dimensions. In
Blender, click the car's collection in the outliner and open the **Collection** tab of the Properties editor. The form
**Rally Championship: car pages** has a field for each line, word and figure. (It is in the 3D view's tab **Rally** too, as
**Car pages**.)

![The Collection tab with the form "Rally Championship: car pages": the language Portuguese, the seven lines of the Box Racer's description in their own fields, and under them the fields of the pages Engine and Technical](images/car-pages-form.png)

- An empty field is the **base car's**: its figure is there in grey, so fill in only what is different. An empty line of the description is an empty line, once another
  line is written.
- **Other languages**: the button **Write in other languages too** makes the words you have the English ones. Then choose
  a language and write its words; a field with none shows the English in grey, which is what the game shows then. The languages are English, Portuguese,
  French, German, Italian, Spanish, Dutch, Swedish, Danish, Norwegian and Finnish.
- A field turns red when the game would refuse what it holds, and the exporter refuses it too, with the reason.
- All of it is **only shown**. How the car drives has [a form of its own](#how-it-drives).

The export writes the words and figures in the car's file, and those in several languages in the mod's `lang/` files
([Car files](Car-files#in-the-players-language)). When the files are there already, it puts in them only what you
changed in the form since the last export, so what you wrote in them by hand stays.

## How it drives

Under that form, in the same tab, is **Rally Championship: how it drives** (in the 3D view's tab **Rally** it is **How it
drives**): the car's power, revs and torque, its gears, its grip and brakes, its centre of gravity and downforce.

![The form "Rally Championship: how it drives" of the Box Racer: the parts Engine, Gears, Grip and brakes and Body, each field with its figure, and an arrow beside those that are the car's own](images/car-drive-form.png)

- Every field is filled in: one you have not changed shows its **base car's** figure and follows it. Another base car
  (in the panel **The car**) fills them in anew, but for those you changed. So a car that drives as its base car needs nothing here.
- An **arrow** beside a field says that the figure is the car's own. Click it to take the base car's again.
- Hold the mouse over a field to read what it does. The whole list is on [Car files](Car-files#spec-the-cars-figures).
- Start from the base car nearest to yours, change a few figures and drive: the power (`Power`), the gears' top speeds
  and the grip are felt the most.
- **Centre of gravity** is 1 for a rally car. Above 1 the car leans more and can roll over in fast corners (at 1.2 it
  does), which suits a tall car as an off-roader; the form and the export say so, and neither stops you
  ([A tall car](Car-files#a-tall-car)).
- The speeds are in miles per hour: 100 is 161 km/h.

The export writes them in the `[spec]` of the car's file, as it does the pages' words: only what you changed since the last
export, in a file that is there. They go along too when you export the model
[in place of a car that is there](#in-place-of-a-car-that-is-there).

**A change to how a car drives makes it another car** for its replays, saved games and records: the game asks before it
plays an old replay with it. So settle the figures before you give the car away.

## The steering wheel and the driver

In the game's own cars the steering wheel turns and the driver's arms go with it. Four meshes give your car the same.
All are optional; a car with none of them is drawn as it always was.

![The Box Racer's driver at the wheel: turned to the left, straight ahead and turned to the right, above from the seat and below from the front. The hands stay on the rim, the shoulders stay in their place and the arms bend between them](images/car-driver.png)

| Mesh | What it is | What the game does with it |
| --- | --- | --- |
| `steering_wheel` | the rim, the spokes and the middle | turns it about its own hub |
| `driver` | the body and the head | draws it still |
| `driver_arm_left`, `driver_arm_right` | an arm from the shoulder to the hand, the glove included | keeps the hand on the rim and the shoulder in its place, and bends the arm between them |

**Step by step:**

1. Move the wheel's faces out of `interior` into a mesh of their own (**P > Selection** in Edit Mode) and name it
   `steering_wheel`. Leave the column in the interior.
2. Set the wheel straight ahead, tilted as it sits in the car.
3. Model the driver's body and head as `driver`, in the seat.
4. Model each arm as one mesh with its hand closed round the rim. The left arm is the one on the car's left (+X).
5. Export. Blender's status bar says what was measured:
   `the steering wheel is 0.28 m across and leans back 30 degrees; driver_arm_left is 0.62 m from shoulder to hand`.

There are no bones to add and no weights to paint: the exporter measures the wheel's hub and axis, and each arm's
shoulder (its far end) and hand (where it is nearest to the rim).

- **The names are exact**: after them comes only a full stop and what you like (`driver.head`, `driver_arm_left.001`).
  `driver_seat` is part of the body, and the exporter tells you so.
- **An arm needs a `steering_wheel`** to hold. One arm alone is fine: the other hand may lie on the gear lever, as part of
  `driver`.
- **Let the shoulder's end reach a little into the body.** The end stays where it is, so no gap opens.
- **Give an arm some rings of edges** along it, a few at the elbow: it can bend only where it has points. The last 9 cm up
  to the middle of the hand turn with the wheel as one piece.
- **How far it turns.** With the driver seen the wheel turns up to 46 degrees to each side, as in the game's cars: no
  farther than hands reach that hold on. With "driver seen from inside" set to hidden (the graphics page), the
  driver and the arms are left out of the driver's and the interior view, and the wheel turns the whole way, as far as
  the player's own steering wheel does.
- **Where they are seen**: from inside, and from outside while the car is within some 20 m.
- The driver's eye is inside the head. The game draws faces only from their front, so the head is not in the way.
- They get the interior's [shade](#shine-shade-and-round-surfaces) and no mud, unless you say otherwise.

**A wheel of an odd shape.** A round wheel is measured, one with a flat bottom too. For a yoke the exporter asks for an
empty:

1. **Add > Empty > Single Arrow**, and name it `steering_wheel_hub`.
2. Put it at the point the wheel turns about.
3. Turn it until the arrow (its Z axis) points to the driver.

In the same way an empty `driver_arm_left_hand` or `driver_arm_left_shoulder` (or `driver_arm_right_...`) says where
an arm holds the rim or stays, should the measured place not suit you. An imported car gets these empties where its
file says something else than its meshes.

**A car with these parts needs this version of the game.** An older one refuses the mod and names the reason, ``unknown field
`cabin` ``. To tell players which game to get, write it in `mod.toml` ([Mod manifest](Mod-manifest)).

## Export

1. Select the car's meshes. With none selected, the active collection's meshes are taken.
2. Choose **File > Export > Rally Championship car**.
3. Go to your mod's own folder, `mods/<mod>/` (not `mods/` itself), and name the file `cars/<id>.toml`. The id is lower-case letters, digits, `_` and `-`, at
   most 32 characters and not only digits.
4. Leave **The car is** (in the panel at the right of the file list; **N** shows it) at **A new car**. The other
   choices are [below](#in-place-of-a-car-that-is-there).

The exporter checks the car first and [refuses with the reason](#what-the-exporter-refuses). When a car has no
interior, windows, bonnet, bumpers or hull it says so, in case you left them out by mistake. It also names the sounds,
menu pictures and icon that are neither in the mod's folder nor beside the `.blend`: the car has its base car's until you put them there and export
again. Then it writes:

```
mods/<mod>/
  mod.toml                    when the folder has none
  assets.toml                 the car's models and pictures are added to the list
  cars/<id>.toml              the car
  models/<id>_body.ro3        the body
  models/<id>_dent.ro3        the crumpled body (with a dent key)
  models/<id>_hull.ro3        the hull
  pictures/<id>_<image>.pcx   the images, 256 x 256
  pictures/<id>_<image>.png   those that are bigger, at their full size
  media/<id>_mud.pcx          where it gathers mud
```

- A new `mod.toml` has the folder's name as the mod's id, the car's name, version 1.0.0 and the author "unknown": edit
  it ([Mod manifest](Mod-manifest)).
- Exporting into a folder that has an `assets.toml` replaces the car's blocks in their place and keeps the others as
  they are.
- `cars/<id>.toml` is written anew, but for what is not Blender's: the `[spec]`, `[flags]` and `[sheet]` you wrote in it, with
  the notes above them, and the `description` stay. Notes elsewhere in the file do not.
- The car's file lists eight pictures: the car's images, then the last one repeated.

The car's file, key by key, is on [Car files](Car-files#a-model-of-its-own-model).

### Several cars in one mod

A mod may hold several cars: each is a file of its own in `cars/`, with its own models and pictures. To add a second
car to a mod that has one:

1. Keep each car in a **collection of its own**, in the same `.blend` or in another. Give the new car's collection its
   name and base car in the panel [**The car**](#the-cars-name-and-the-rest).
2. Select the second car's meshes. Or select nothing and click its collection in the outliner, so that it is the active
   one.
3. Choose **File > Export > Rally Championship car**, go to the **same** mod's folder and give the file another name:
   `cars/<second id>.toml`.

What the export does then:

| File | What happens to it |
| --- | --- |
| `mod.toml` | kept as it is |
| `assets.toml` | the second car's models and pictures are added; the first car's blocks stay |
| `cars/`, `models/`, `pictures/`, `media/<id>_mud.pcx` | new files named by the second car's id; the first car's are not touched |
| pictures and sounds picked in [the form](#its-pictures-and-sounds) | copied when the mod lacks them; two cars that name the same file share it |

- **A car exported under a new name is a second car.** The old file stays. To rename a car, delete the old
  `cars/<id>.toml`, `models/<id>_*.ro3`, `pictures/<id>_*` and `media/<id>_mud.pcx`, and their blocks in
  `assets.toml`.
- A car made as a copy of another keeps the keys of its [words in several languages](#what-its-pages-say): both cars
  show the same words, and a change in one form changes both.
- How many added cars the game takes at once is under [In the game](#in-the-game).

## In the game

Switch the mod on in the [mods page](Mods#the-mods-page). The car is then in the car choice with its own model and
pictures. It drives with its wheels, loses its parts and crumples in a crash.

- **A bad file refuses the whole mod**, with the reason on the mods page. What the game checks is on
  [Car files](Car-files#what-the-game-checks-of-a-model).
- **Any number of cars with a model of their own** can be in force together. In the menus a car's body and pictures
  are loaded when it comes near the one shown, so they may appear a moment after its name
  ([Car files](Car-files#many-cars-at-once)).
- A car made from one of the special cars (23 to 32) keeps its parts in a crash, as they do, unless its file says
  `shows_parts = true` in [`[flags]`](Car-files#flags-how-the-car-is-treated).
- A replay made with the car plays with the same model, as any mod's car does. The model files and pictures are part
  of the mod's fingerprint, so a replay or a saved game is played only with the same files
  ([Mods in play](Mods-in-play)).

## In place of a car that is there

A model need not be a new car. It can take the place of one of the game's cars, or of a car another mod adds. In the
export dialog set **The car is**:

| Choice | Then | The file written |
| --- | --- | --- |
| A new car | name the file | `cars/<id>.toml` |
| In place of a game car | choose the car (the list starts at the car you imported) | `cars/<NN>.toml`, the car's number |
| In place of a mod's car | write the mod's id and its car's, `mod/car` | `cars/<mod>/<car>.toml` |

- Go to **your own mod's** folder in the dialog, whichever you choose. The other mod's files are never touched.
- The names in the list of the game's cars are read from the game folder kept in the extension's preferences. Without
  one the list shows numbers.
- The car keeps its name, its number, its place in the championship and how it drives. Its model, pictures, wheels,
  hull, dent, lights and cameras are the new ones, for the player and the computer's drivers alike.
- `rc2k_name` and `rc2k_base` are not used.
- The easiest start is **File > Import > Rally Championship game car**: change what you like, then export it in place
  of the same car. Share only models and pictures of your own.

What the file means, key by key, is on [Car files](Car-files#another-model-for-a-car-that-is-there).

A mod that changes a game's car changes the game's play (its wheels and hull are part of how it drives). So times set
with it are kept apart from the game's own, and a replay or a saved game made with it asks for the same files:
[Mods in play](Mods-in-play).

## Reference

### Names

| Kind | Names | Section |
| --- | --- | --- |
| Meshes: the parts | `body`, `interior`, `windows`, `wheel_fl`, `wheel_fr`, `wheel_rl`, `wheel_rr`, `front_bumper`, `bonnet`, `rear_bumper`, `spoiler`, `lamps`, `mirror_a`, `mirror_b`, `wiper_right`, `wiper_left`, `inside_wiper_a`, `inside_wiper_b`, `outside` | [The parts](#the-parts) |
| Meshes: the driver | `steering_wheel`, `driver`, `driver_arm_left`, `driver_arm_right` | [The steering wheel and the driver](#the-steering-wheel-and-the-driver) |
| Meshes: not drawn | `hull`, `rain_windscreen` | [The parts](#the-parts), [Wipers](#wipers-and-the-windscreen-in-the-rain) |
| Meshes: looks | `number_tens`, `number_units`, `number_below_10`, `rally_plate`, `rev_display` (panels, or with `_<n>`), `lit_...`, `dark_...`, `wheel_.._slow`, `wheel_.._fast`, `crack_...` | [The things that change](#numbers-lamps-glass-the-things-that-change) |
| Shape key | `dent` | [Damage](#damage-the-dent-shape-key) |
| Empties | `light_head`, `light_spot_1`, `light_spot_2`, `light_spot_3`, `light_brake`, `light_brake_middle`, `light_tail`, `light_reverse`, `light_fog`, `exhaust` | [Lights and the exhaust](#lights-and-the-exhaust) |
| Empties, for odd shapes only | `steering_wheel_hub`, `driver_arm_left_shoulder`, `driver_arm_left_hand`, `driver_arm_right_shoulder`, `driver_arm_right_hand` | [The steering wheel and the driver](#the-steering-wheel-and-the-driver) |
| Cameras or empties | `view_bumper`, `view_bonnet`, `view_driver`, `view_interior` | [The cameras](#the-cameras) |

Capital letters do not matter, and a name may go on after a full stop (`body.001`). The longest role a name begins
with is the one it has; the driver's four names are taken only as they are.

### Custom properties

| On | Property | Section |
| --- | --- | --- |
| the car's collection | the car's name, base car, icon, sounds, menu pictures, views and mud | [The car's name and the rest](#the-cars-name-and-the-rest) |
| a material | `rc2k_shine`, `rc2k_shade` | [Shine, shade and round surfaces](#shine-shade-and-round-surfaces) |
| a material | `rc2k_game_picture` | [Pictures](#pictures) |
| a look's mesh | `rc2k_part` | [The things that change](#numbers-lamps-glass-the-things-that-change) |

The collection that carries the properties is the first one with an `rc2k_name` or an `rc2k_base` that holds one of
the car's meshes, else the active collection.

### The groups

A model file keeps each face's part as a number, its **group**. The game's refusals name it
(`the body has no face of group 3 (wheel_fl): the model needs it`).

| Group | Part | Group | Part | Group | Part |
| --- | --- | --- | --- | --- | --- |
| 0 | `body` | 7 | `front_bumper` | 14 | `wiper_right` |
| 1 | `interior` | 8 | `bonnet` | 15 | `wiper_left` |
| 2 | `windows` | 9 | `rear_bumper` | 16 | `inside_wiper_a` |
| 3 | `wheel_fl` | 10 | `spoiler` | 17 | `inside_wiper_b` |
| 4 | `wheel_fr` | 11 | `lamps` | 18 | `outside` |
| 5 | `wheel_rl` | 12 | `mirror_a` | 19 | `steering_wheel` |
| 6 | `wheel_rr` | 13 | `mirror_b` | 20 | `driver` |
| 21 | `driver_arm_left` | 22 | `driver_arm_right` | | |

The game reads the parts from the groups, so the model needs no table of its own. Only groups 19 to 22 need
[`[model.cabin]`](Car-files#a-model-of-its-own-model) in the car's file; without it they are faces like any others.

### Limits

| What | Limit |
| --- | --- |
| points, faces of the body | 4096 each |
| corners of a face | 3 to 64 |
| a model file | 262144 bytes |
| images | 8, each up to 16384 x 16384 |
| hull | 2 to 55 points, at least one face, none lower than 0.14 m |
| an inside wiper | 64 points |
| the car's name | 32 characters, no accents, without its class |
| the car's category | 10 characters, no accents, no brackets |
| the file's id | 32 characters: lower-case letters, digits, `_`, `-`; not only digits |
| pictures that take mud | 4 |
| `rc2k_shine`, `rc2k_shade` | 0 to 255 |
| different [directions of light](#points-and-directions-of-light) | 4096 (more are rounded until they fit) |
| added cars with a model of their own in force together | no limit ([Car files](Car-files#many-cars-at-once)) |

### What the exporter refuses

The reason is shown in Blender. Fix it and export again: a refused export may have written some of the files
already.

| It says | What to do |
| --- | --- |
| `no meshes: select the car's meshes` | select the car, or make its collection the active one |
| `... is the folder all the mods are in: ...` | make a folder for your mod inside `mods/` and export into that |
| `the car has no wheel_fl mesh` (or another wheel) | all four wheels are needed |
| `the left wheels (wheel_fl, wheel_rl) must be at +X ...`, `the front wheels must be at -Y ...` | turn the car: front towards -Y |
| `the car is not in the middle: move all of it by ... m along X` | select every mesh, light and camera of the car and move them so that the left and the right wheels are as far from X = 0 |
| `wheel_fl is 1.08 m from the car's middle (X = 0), the four wheels' mean is ...`, and the like for Y and Z | the game takes one distance for the left and the right wheels and one height for all, and a wheel may be 0.25 m off at most. Move the wheel, or take what does not belong to it out of its mesh; a second mesh named like it (`wheel_fl.001`) counts too |
| `the car uses 9 images (at most 8)` | share pictures between materials |
| `the car's faces use no picture: give the materials an Image Texture` | an Image Texture node into Base Color |
| `a model has at most 4096 points and 4096 faces`, `a face has N corners (3 to 64)`, `the model file would be N bytes (at most 262144)` | fewer points or faces |
| `the model's smooth faces have too many different directions of light (at most 4096)` | shade some of it flat |
| `the hull has N points (2 to 55) and needs a face` | a simpler hull, with a face |
| `a hull point is lower than 0.14 m: ...` | lift the hull's lowest points |
| `rc2k_shine of the material M is N (0 to 255)` (or `rc2k_shade`) | a value in the range |
| `rc2k_part: X is no part of a car (...)` | one of the parts' names |
| `X has no place on its picture: lay its UVs over the look 0`, `X: its picture has no room for the look N ...` | a [panel](#a-panel-in-place-of-ten-meshes)'s UVs and picture |
| `two empties are the light X: the game mirrors the right one` | one empty a light |
| `N empties are the exhaust: the game has smoke from one` | one `exhaust` |
| `two objects are the eye of the X view` | one camera or empty a view |
| `rain_windscreen has N points (it needs its four corners)`, `rain_windscreen is no windscreen: ...` | four corners, the top at least 0.1 m above the bottom and not ahead of it |
| `steering_wheel is not round ...`, `steering_wheel is not flat ...` | take what is not the wheel (the column) out of the mesh, or place the empty `steering_wheel_hub` ([the wheel](#the-steering-wheel-and-the-driver)) |
| `steering_wheel does not look to the driver ...` | turn the wheel to face the seat |
| `steering_wheel is N m across (0.16 to 0.80) ...` | model in metres, or apply the scale |
| `the empty steering_wheel_hub does not point to the driver ...` | turn the empty until its Z axis comes out of the wheel towards the seat |
| `driver_arm_left does not reach the steering wheel: its nearest point is N m from the rim ...` | move the hand onto the rim |
| `driver_arm_left is N m long from its shoulder to its hand ...` | the mesh is the whole arm up to the sleeve's end, not only the hand |
| `driver_arm_left and driver_arm_right are the wrong way round ...` | swap the names: the car's left is at +X |
| `the car has the mesh driver_arm_left and no steering_wheel ...` | name the wheel's mesh `steering_wheel` |
| `the empty X marks a mesh the car does not have`, `the empty X is N m away from the mesh ...` | remove the empty, or put it in its place |
| `rc2k_pictures_pages names N pictures, the car choice has 4 pages` | four files, separated by commas |
| `rc2k_pictures_slides names N pictures, a slideshow has at most 100` | fewer pictures |
| `the car's id (the file's name) is lower case letters, digits, _ and - (at most 32, not only digits)` | another file name |
| `the car's name: N characters, at most 32`, `the car's name: plain letters, digits and signs only: no accents` | a shorter name, without accents |
| `the car's category: N characters, at most 10`, `the car's category: plain letters, digits and signs only: no accents, no brackets` | a shorter category, without accents and brackets |
| `cars/NN.toml: a file named by a number changes the game's car of that number, 00 to 33` | a name that is not a number, or one of the game's cars |
| `write the other mod's car as its mod's id and its own: mod/car ...` | `mod/car` in the field |
| `X is in a collection left out of the view layer: tick the collection in the Outliner` | tick the collection's box |
