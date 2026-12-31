# Car files

*Category: [Modding](Modding)*

A mod changes one of the game's 34 cars (how it drives, its model, its sounds) with a file `cars/<NN>.toml`, a car
another mod adds with a file `cars/<mod>/<car>.toml`, and adds a car with a file `cars/<id>.toml`. This page is the
reference for all three: every key, its range and the reason a bad file is refused. An
overview with the rally files is on [Rallies and cars](Mod-rallies-and-cars).

## Patching a game car

A file `cars/<NN>.toml`, `NN` the car's two-digit number, 00 to 33 (`cars/00.toml` is the first car; the
number is the one at the start of the car's title in its spec record). Only what the file names changes; the rest is
the game's. A mod may have a file for each car. A file that changes nothing is refused.

<!-- example: car name=07 -->

```toml
# cars/07.toml: more power for car 07
[spec]
engine_top = 9000
torque_curve = [0.5, 0.55, 0.65, 0.8, 1.0, 1.0, 1.0, 0.95, 0.7]
grip_scale = 1.1

[flags]
lights = 7          # the light record of car 7 (0 to 33)
gets_mud = false
```

A car that drives differently is another race, so the file is one of the mod's data files: part of its fingerprint
(see [Mod folder](Mod-folder)). A replay or a saved game made with the mod is played back only with the same file; see
[Mods in play](Mods-in-play). If two mods in force change the same field of a car, the later one in the list wins.

### Another model for a car that is there

The same file may give the car **another model**, with the sections a new car's file has: `[model]` (a body, a hull,
eight pictures: [below](#a-model-of-its-own-model)), `[car]` with an `icon` and its `icon_mask`, `[sounds]`
and `[pictures]` ([New cars](#new-cars)). Each is optional and stands alone: a file may change only the engine's sound.
The car keeps its number, its name, its place in every list and how it drives, and everyone who drives it, the
computer's drivers too, has the new model.

<!-- example: car name=07 -->

```toml
# cars/07.toml: car 07 looks like this mod's own model
[car]
icon = "hatch_icon"         # optional, both or neither
icon_mask = "hatch_icon_mask"

[model]
body = "hatch_body"         # models and pictures of the mod's assets.toml
hull = "hatch_hull"
pictures = ["hatch", "hatch", "hatch", "hatch", "hatch", "hatch", "hatch", "hatch"]

[model.wheels]
track = 0.8
front = 1.3
rear = 1.2
height = 0.3

[sounds]                    # optional
revs = "media/hatch_revs.wav"
```

What the file leaves out is the car's own: without `[model.views]` or `[model.lights]` its cameras and lights stay where
they were. Mud gathers on it only where its own `[pictures] mud` says (the game's mud fits the game's pictures). Every one of the game's cars can have
another model at once. A car a mod made from this car
(`model = 7`) without a model of its own looks and sounds as the car now does.

## Changing another mod's car

A file `cars/<mod>/<car>.toml` changes the car `<car>` that the mod `<mod>` adds: `cars/rc2k_test_car/rc2k_test_car.toml`
changes the sample's Box Racer. It has the same sections as a change to a game's car, a new model among them.

<!-- example: car name=other_mod/kart -->

```toml
# cars/other_mod/kart.toml: the car `kart` of the mod `other_mod` gets a taller gearbox and another engine sound
[spec]
gear_count = 6

[sounds]
revs = "media/kart_revs.wav"
```

The other mod's files are not touched, and the two mods may be in the list in either order. While the other mod is off
the file does nothing (the log says `<mod>: <file> changes the car <car>, which no mod in force adds: it does nothing`); a mod that is no use without it names it in its manifest's `depends`
([mod.toml](Mod-manifest)). If several mods change one car, the later one in the list wins, a section's file or figure at
a time. A mod's own car is changed in its own file: naming your own mod here is refused.

## `[spec]`: the car's figures

A number with a fraction may be written as a whole number (`grip_scale = 1`). A whole figure written with a fraction is
refused. A list is a TOML array with exactly the number of figures named.

| Field | Values | What it does |
| --- | --- | --- |
| `drive_kind` | 0 or 1 | the driven wheels: 0 the front ones, 1 all four |
| `gear_count` | whole, 3 to 7 | the forward gears. Those between the first and the top one are evenly spaced |
| `gearbox_figures` | four, whole, 0 to 100000 | the gears' top speeds, in **miles per hour**, by the gearing set in the service area: the first gear's and the top gear's with the shortest gearing, then the first's and the top's with the longest. A lower speed pulls harder. The game takes each as 8 at least |
| `over_top` | whole, 0 to 100000 | the car's power: how hard it pulls. The game's rally cars have some 150 to 275, about their horsepower |
| `engine_top` | whole, 1000 to 20000 | the highest revs, where a gear's top speed is reached. It changes the sound, the rev display and when the gears change, not how hard the car pulls. A car a mod adds has the HUD's rev counter that reads to 7 when this is 7000 or less, else the one that reads to 9 |
| `torque_curve` | nine, 0 to 4 | the engine's pull at 0, 1/8, 2/8 ... 8/8 of the highest revs, as a share of the power figure |
| `shift_points` | three, 0 to 4 | the automatic gearbox's points, as shares of the highest revs: where it changes up; where it changes down; and where it changes down while the car brakes (the game adds a tenth to the last two) |
| `grip_scale` | 0.1 to 4 | the grip in corners: how fast the car takes one before it runs wide |
| `side_grip_scale` | 0.1 to 4 | how strongly the car is held against sliding sideways |
| `surface` | three, 0.1 to 4 | the tyres' grip under power, under braking and in a slide |
| `weights` | two, 0.01 to 100 | the strength of the handbrake, then of the brakes |
| `ride_height_handling_scale` | 0.1 to 4 | how high the car's weight is (its centre of gravity), 1 as the game's rally cars: [below](#a-tall-car). It does not lift the car |
| `downforce` | 0 to 10 | what presses the car to the road besides its weight, the same at any speed |
| `whole_figures` | three, whole, 0 to 100000 | the box the car is hit in, in millimetres from its middle: ahead, behind and to each side. Only for the cars from number 23 on and new cars made from them; the others share one box |
| `scratch_value` | 0 to 10 | nothing: the game does not use it |

What a file does not give is the car's (a new car's: its `model`'s). The figures of the game's 34 cars are in
`tools/blender/rc2k_cars.toml` of the game's source, to start from. The Blender
plugin has [a form](Making-a-car#how-it-drives) with a field for each figure, the base car's shown where the car has none
of its own. The car's title and the figures of its record the game never reads cannot be changed, and a key that is not
in the table is refused.

### A tall car

`ride_height_handling_scale` is how high the car's weight is. The higher it is, the more the car leans in a corner, and
the sooner it **rolls over**. All the game's rally cars have 1. Measured with the Box Racer on flat tarmac, on slicks, the
suspension as the service area first has it, at full throttle and full lock from some 135 km/h:

| Figure | What happens |
| --- | --- |
| 1 or less | it stays flat |
| 1.05 to 1.1 | it leans far over, up to some 55 degrees |
| 1.2 | it rolls over |

So leave it out (or at 1) for a rally car, and set it above 1 for one that should tip, as an off-roader or a van; a
little is enough. A car that rolls over on its own in fast corners has it too high. How wide the car stands hardly
matters. Where the body is drawn and what it clears do not change with it: those are the model's.

[Car physics](Car-physics) says how the game uses them.

## `[flags]`: how the car is treated

| Field | Values | What it is |
| --- | --- | --- |
| `has_views` | true or false | the car has the camera views of a car (the game's cars 23 and 25 to 32 have none) |
| `gets_mud` | true or false | mud gathers on it. A car with a model of its own needs a mud picture for it (`[pictures] mud`, [below](#new-cars)), and gathers mud when it has one |
| `hit_sounds` | true or false | its hits sound |
| `shows_parts` | true or false | its parts show (and so can fall off); a car with a model of its own made from one of the special cars (23 to 32) loses its parts in a crash only with `true` |
| `lights` | a car's number, whole, 0 to 33 | the light record the car's lights are drawn with (a car with a model of its own can give its lights' places: [`[model.lights]`](#a-model-of-its-own-model)) |

## The cars' numbers

The 34 cars of the game, by the title of their spec record. The menus show a longer name for some (07 is the
"Mitsubishi Lancer Evo V", 22 the "Mitsubishi Lancer Evo IV"), and `--car` on the command line takes the menus'
name ([Running and options](Running-and-options)).

| `NN` | Car | `NN` | Car | `NN` | Car |
| --- | --- | --- | --- | --- | --- |
| 00 | Renault Maxi Megane | 12 | Honda Civic | 24 | MF Boyota (MF Hothatch in the menus) |
| 01 | Vauxhall Astra | 13 | Nissan Micra | 25 | Pug 309 |
| 02 | Seat Cordoba | 14 | Peugeot 206 | 26 | Skip |
| 03 | Hyundai Coupe | 15 | Ford Escort RS2000 | 27 | Potato |
| 04 | Subaru Impreza | 16 | Skoda Octavia | 28 | Cow |
| 05 | Peugeot 106 | 17 | Seat Ibiza | 29 | Sheep |
| 06 | Citroen Maxo | 18 | Skoda Felicia | 30 | RC Ibiza |
| 07 | Mitsubishi Lancer | 19 | Proton Compact | 31 | Volvo Estate |
| 08 | VW Golf | 20 | Ford Maxi | 32 | Local Shop |
| 09 | Nissan Almera | 21 | Ford Puma | 33 | Renault Sport Clio |
| 10 | Proton Wira | 22 | Mitsubishi EVO 4 | | |
| 11 | Citroen Saxo | 23 | MF Supercar | | |

## New cars

A file `cars/<id>.toml` whose name is an id and not two digits adds a car after the game's 34. The id is lower-case
letters, digits, `_` and `-`, at most 32 characters, not only digits (those name the game's cars).

<!-- example: car name=sunrise -->

```toml
# cars/sunrise.toml: a new car made from car 3
[car]
name = "Sunrise"      # 1 to 32 printable ASCII characters, no space at either end; shown after its number
model = 3             # the game's car (0 to 33) whose model, pictures, lights and sounds it uses
description = [       # optional: up to 7 lines of at most 48 characters for its spec page
  "A clone of car 3",
  "with a bigger engine",
  "and no mud.",
]

[spec]                # the spec of car 3 with these figures written over (as above)
engine_top = 9500

[flags]               # likewise
gets_mud = false
```

| Key | Values | What it is |
| --- | --- | --- |
| `[car]` | needed | the section that makes the file a car |
| `name` | 1 to 32 printable ASCII characters | the car's name; the title is its number and the name. The menus show its class or `category` after it, "Sunrise (A7)" |
| `model` | whole, 0 to 33 | the game's car it is made from |
| `category` | `A8`, `A7`, `A6`, `A5`, or 1 to 10 printable ASCII characters with no brackets and no space at either end | what it races in ([below](#its-category)); none given: the class of its `model` car. A change to a car that is there cannot have one |
| `description` | at most 7 lines, 48 characters each, letters with accents (Latin-1) among them; some 36 fit on the page beside the turning car | its spec page's lines (one not given is blank); none given: the model's. Each line may be in [several languages](#in-the-players-language) |
| `icon`, `icon_mask` | names of pictures of the mod's `assets.toml`, both or neither | the car's icon in the race's corner and its mask (see below); none given: the model's icon |
| `[spec]`, `[flags]` | as above | optional; a new car may have neither |
| `[sheet]` | [below](#what-its-pages-say-sheet) | what its engine, transmission and vehicle pages say; optional |
| `[model]` | see [below](#a-model-of-its-own-model) | optional: the car's own model, pictures and wheels; without it the car shows the model of the game's car `model` |

A new car uses the model of the game's car `model` unless it has a `[model]` section: a body, a crumpled body, a hull
and eight pictures of its own, made in Blender. [Making a car](Making-a-car) is the whole route, and its exporter
writes the section; its keys are [below](#a-model-of-its-own-model).

A new car is its model's car, as the patches of the mods in force left it, with its own name and the figures of its file
written over. Its number is 34 and its place among the new cars of the mods
in force (the mods' order, the files by name). There is no limit to how many new cars are in force together: the
game's tables grow with them, and the menus hold only the cars near the one shown (see
[below](#many-cars-at-once)).
**The icon** is the small picture of the car the race screen shows in its corner.
The smaller picture beside the clocks of the cars ahead and behind, on the ends of the progress bar, is the car's
[results picture](#new-cars) (`[pictures] results`) shrunk to fit 36 x 13 pixels, as those of the game's cars are. A car that has none
gets it from its icon; a `.png` beside the icon's `.pcx` is used for that one.

| Key | The picture |
| --- | --- |
| `icon` | A picture of the mod's `assets.toml` (a bare name, the mod's own: not a pack's), its `.pcx` 256 x 256 pixels as the game's icon sheets are. The icon is the 82 x 42 pixels in its top left corner; the rest is not drawn. |
| `icon_mask` | The picture of the icon's shape, as the game's masks are: black where the icon is, white where it is see-through, grey for a soft edge. |

- **The game can draw both** from the car itself, as its own cars' icons are: [`--car-icons`](Running-and-options#a-cars-icons),
  or the [Blender add-on's button](Making-a-car#the-icons).
- A car that names no icon shows the icon of its `model` car.
- Refused, with the reason: a name that `assets.toml` does not list, a picture that is not 256 x 256, an `icon`
  without its `icon_mask` or the other way round. For example: `cars/box.toml: car.icon: pictures/box_icon.pcx:
  it is 82 x 42 pixels and an icon picture is 256 x 256 (the icon in its top left 82 x 42)`.

**The car's own sounds and menu pictures** are files of the mod, named in two optional sections of the car's file by
their place in the mod's folder (any folder but `pictures/` and `models/`, which are for `assets.toml`). What is left
out is the model's.

<!-- example: car name=boxy -->

```toml
# cars/boxy.toml
[car]
name = "Boxy"
model = 3

[sounds]                              # each a PCM WAVE of the mod
revs = "media/boxy_revs.wav"          # the engine's loop: its pitch follows the revs
throttle = "media/boxy_throttle.wav"  # the loop whose volume follows the throttle
announcer = "media/boxy_name.wav"     # said in the car choice when the car is shown

[pictures]
service = "media/boxy_service.png"    # the service area's background, 800 x 600 (PNG or PCX)
pages = ["media/p1.png", "media/p2.png", "media/p3.png", "media/p4.png"]  # the car choice's four pages, 800 x 600
slides = ["media/s1.png", "media/s2.png", "media/s3.png"]  # the car choice's slideshow, 640 x 480
results = "media/boxy_small.pcx"      # the small car in the results, standings, times and lobby rows
mud = "media/boxy_mud.pcx"            # where mud gathers on the car
```

Each value is a path inside the mod's folder, with `/` between its parts: letters, digits, `_`, `-` and `.`.
Another path is refused: `sounds.revs: <path> is not a path of the mod's folder (letters, digits, _ - . and /)`.

| Key | What it is | The game checks |
| --- | --- | --- |
| `sounds.revs`, `sounds.throttle` | the engine's two loops (the whole file loops: make its end meet its start) | mono, 16 bits, 8000 to 48000 Hz, at least 2000 samples, at most 1 MB |
| `sounds.announcer` | the line the car choice plays when the car is shown | the same, any length up to 8 MB |
| `pictures.service` | the service area's background; the game can [make it](Running-and-options#pictures-of-the-service-area), as its own cars have theirs | a PNG or PCX of exactly 800 x 600 |
| `pictures.pages` | the car choice's pages (description, engine, transmission, vehicle) behind the game's texts: exactly 4 | each 800 x 600 |
| `pictures.slides` | the car choice's slideshow, shown in this order: 1 to 100, in place of all the model's | each a PNG or PCX of exactly 640 x 480; the game's title bar covers the top 50 or so rows |
| `pictures.results` | the small car beside a driver in the results, the standings, the best times and the network lobby, and, shrunk, beside the clocks on the progress bar; the game can [make it](Running-and-options#a-cars-icons) | a PCX of full colour (3 planes of 8 bits), at most 64 x 32 pixels; magenta (255, 0, 255) around the car is see-through; a picture of more or fewer than one shape is left out with a line in the log |
| `pictures.mud` | where the player's car gathers mud | a PNG or PCX of exactly 256 x 256 |

A PNG here is plain colour of 24 bits or a full palette of 256: no alpha channel, no 16 bits a channel, not interlaced
([Screens (PNG)](Screens-PNG)).

The **mud** picture is four grey maps of 128 x 128 in one picture, one for each of the car's first four pictures: the
first picture's in the upper left quarter, then the upper right, the lower left and the lower right. Each place of a map stands for 2 x 2
pixels of the car's picture; white gathers the most mud, black none, and splashes land only where it is 32 of 255
or lighter. The game's own cars are mostly at 10 to 60, with 150 and more on the sills and round the wheels. The Blender plugin
makes, paints and writes it ([Mud](Making-a-car#mud)).

A file the mod does not hold, one of the wrong kind or size, refuses the mod with the reason, for example
`cars/boxy.toml: sounds.revs: media/boxy_revs.wav: it has 2 channel(s) of 16 bits; a car's sound is mono, 16 bits`.
Only these sounds are a car's own: the gear change, turbo, back-fire, tyre and hit sounds are one set for all cars.
A computer's cars drive with the shared engine sound. Sound is not
part of the race, so replays are not changed by it.

A new car's name and description lines are texts of their own, apart from the rallies' 248.

### Its category

A new car races in the class of its `model` car, unless its file names another class or a category of its own:

<!-- example: car name=box_racer -->

```toml
[car]
name = "Box Racer"
model = 3
category = "BR7"      # the menus show "Box Racer (BR7)"
```

- **One of the game's classes** (`A8`, `A7`, `A6`, `A5`): the car is of that class wherever the game asks for one.
- **Any other name is a category of its own.** Cars whose files write the same name are in the same category, whichever
  mods they are of; the size of the letters does not matter (`br7` is `BR7`). The sample mod `rc2k_test_car` is the
  example: its Box Racer is the only car of `BR7` until another mod's car joins it.

What a category of its own does:

| Where | What happens |
| --- | --- |
| the car's name in the menus | the category stands after it, in brackets |
| the game's first championship | the car can enter it. Its driver has 20 places of their own (the players in the category and rivals), with the category's name on the class pages, its own points table, and a place in the overall tables. The rivals drive the category's cars, dealt in turn |
| the rivals' times | they follow from how fast the category's cars are, compared with the game's four classes |
| the car choice, with "choose cars by category" on | the category is a value of its row, after the game's classes ([Choosing cars by category](Running-and-options#choosing-cars-by-category)) |
| the opponents row "same category" | the cars of the category come first ([The opponents' cars](Running-and-options#the-opponents-cars)) |
| the A8 championship | closed to it, whatever its `model` car is: only cars of the class `A8` enter |
| best scores of the championship | the overall list only: the class lists are the game's four classes' |
| a program's races and series | the car counts as one of its `model` car's class |

- **A category with one car installed has every rival in that car.** Give a category two or three cars, or use a name
  that other mods use too.
- A saved championship goes on only with the category it was saved with. If the car's file names another one since, the
  game says so and does not load it.
- `A8` lets a car into the A8 championship, and keeps it out of the game's first championship, which has no A8 class: the
  first championship's car choice does not show it.

### What its pages say: `[sheet]`

The car choice's pages on the engine, the transmission and the vehicle show the model's words and figures. A new
car's `[sheet]` puts its own in their place:

<!-- example: car name=boxy -->

```toml
# cars/boxy.toml
[car]
name = "Boxy"
model = 3

[sheet]                     # each key is optional: one left out is the model's
capacity = 1998             # cubic centimetres
engine = "4 in line"
power = 210                 # brake horsepower
power_rpm = 7500
torque = 250                # newton metres
torque_rpm = 5500
bore = 85                   # millimetres, as every length here
stroke = 88
compression = "12:1"
transmission = "6 speed"
drive = "front wheels"
steering = "power assisted"
front_brake_size = 330
front_brakes = "vented"
rear_brake_size = 280
rear_brakes = "solid"
front_suspension = "struts"
rear_suspension = "trailing arm"
length = 4200
width = 1770
height = 1390
wheelbase = 2600
front_track = 1540
rear_track = 1520
weight = 980                # kilograms
```

- It is **only shown**: how the car drives is its [`[spec]`](#spec-the-cars-figures). So a sheet may be added or changed
  and the car's replays, saved games and records stay good, which no other change to a car's file allows.
- The words are 1 to 24 characters, letters with accents (Latin-1) among them. On the engine page about 20 fit.
  On the transmission page about 16 fit for a suspension and about 6 for the brakes, whose size comes first; how many
  depends on the language, so look at the page in the game. The figures are 0 (shown as not known, "n/a") or more: the lengths up to
  5900, the horsepower and the torque up to 5000, the revolutions up to 30000, the capacity and the weight up to 20000.
- The pages show them in the player's units (imperial or metric).
- Only a new car has one: a file that changes a car that is there is refused with a `[sheet]`.

#### In the player's language

A line of the `description` and a word of the `[sheet]` may be a key of the mod's texts, `text:` and the key. The game
then shows the text of the player's language, and the default language's (English, unless `mod.toml` says another) when
the mod has not the player's:

<!-- example: part -->
```toml
# cars/boxy.toml
description = ["text:boxy.line_1", "text:boxy.line_2"]
[sheet]
engine = "text:boxy.engine"
```

<!-- example: toml -->
```toml
# lang/en.toml, and the same keys in lang/pt.toml, lang/fr.toml ...
[boxy]
line_1 = "Made of boxes,"
line_2 = "driven by boxers."
engine = "4 boxes in line"
```

- The lengths above are each language's text's, not the key's.
- The texts can be changed, and languages added, with the car's replays, saved games and records staying good. Putting
  keys in place of a description's plain lines is a change of the car's file, though, as any but the `[sheet]`'s is: do
  it before you give the car away.
- The Box Racer has its words in six languages. More on the files: [Mod texts](Mod-texts).

A replay or a saved game keeps a new car by its id with the mod's (`mod:car`) and is played with exactly those mods.
New cars are in the car choices where the player picks a car, in the spec pages and in the carousel, after the game's
cars. A network game offers the cars of the session's mods (see [Mods in play](Mods-in-play)). If the mod is switched
off, a player who had a new car gets the game's first car again.

Times, scores and record holders set while a car patch or a new car is in force are not the game's: see
[Mods in play](Mods-in-play).

### A model of its own: `[model]`

The Blender exporter writes this section ([Making a car](Making-a-car#export)); you need not write it by hand. It is
what makes a car one with a model of its own, in a new car's file or in
[a change to a car that is there](#another-model-for-a-car-that-is-there).

<!-- example: car name=box_racer -->
```toml
[car]
name = "Box Racer"
model = 3                  # the base car: the game's car whose sounds, spec and menu pages it takes
icon = "box_icon"          # optional, with icon_mask (above)
icon_mask = "box_icon_mask"

[model]
body = "box_body"          # models of the mod's assets.toml (bare names are the mod's own)
dented = "box_dent"        # optional: the same points and faces, moved
hull = "box_hull"
pictures = ["box_paint", "box_tyre", "box_tyre", "box_tyre", "box_tyre", "box_tyre", "box_tyre", "box_tyre"]
exhaust = [0.5, 0.27, -2.15]  # optional: where the smoke comes out

[model.wheels]             # metres
track = 0.8                # a wheel's distance from the middle, sideways
front = 1.3                # the front axle ahead of the middle
rear = 1.3                 # the rear axle behind it
height = 0.3               # the wheels' centres above the ground

[model.gravel_pictures]    # optional: a picture of the list above = the one in its place on gravel and snow tyres
box_tyre = "box_tyre_gravel"

[model.views]              # optional: where each view looks from
driver_eye = [-0.37, 1.08, -0.2]
interior_eye = [0.0, 1.1, -0.1]
bonnet_eye = [0.0, 1.35, 0.3]
bumper_eye = [0.0, 0.7, 1.95]

[model.lights]             # optional: where the lights glow, the right one of each pair
head = [0.67, 0.72, 1.82]
spot_1 = [0.4, 0.7, 1.92]  # the night stages' lamps, up to three pairs
spot_2 = [0.15, 0.7, 1.92]
spot_3 = [0.55, 0.45, 2.12]
brake = [0.67, 0.68, -1.82]
brake_middle = [0.0, 0.76, -1.82]
tail = [0.67, 0.76, -1.82]
reverse = [0.4, 0.68, -1.82]
fog = [0.4, 0.76, -1.82]

[model.windscreen]         # optional: where the rain and the snow gather
top = [0.52, 1.27, 0.23]   # the glass's top right corner
bottom = [0.66, 0.88, 0.81]  # its bottom right corner; the left ones mirror them

[model.cabin]              # optional: the steering wheel and the driver are parts of the model
steering_wheel = { hub = [0.35, 0.92, 0.2], axis = [0.0, 0.309, -0.951] }
driver_arm_left = { shoulder = [0.19, 0.97, -0.41], hand = [0.18, 0.92, 0.2] }
driver_arm_right = { shoulder = [0.52, 0.97, -0.41], hand = [0.52, 0.92, 0.2] }
```

Every place is three numbers in metres: x to the car's right, y above the ground, z forward from the car's middle.

| Key | Values | What it is | Left out |
| --- | --- | --- | --- |
| `body` | a model of `assets.toml` | the car | needed |
| `dented` | a model | the body crumpled: as many points and faces, of the same looks | the car does not crumple |
| `hull` | a model | what the car hits things with: 2 to 55 points, none lower than 0.14 m | needed |
| `pictures` | exactly 8 pictures of `assets.toml` (or a pack's, `pack/name`) | a face names its picture by its place, 0 to 7, in this list; a face's number from 1000 on is a picture of the game | needed |
| `exhaust` | a place within 5 m | where the smoke and the flames come out | the base car's |
| `rev_display` | whole, 250 to 5000 | the revs from one look of the dashboard's rev display to the next: `1000` for a display of thousands | the looks go by the base car's own table |
| `[model.wheels]` `track` | 0.3 to 1.5 | a wheel's distance from the middle, sideways | needed |
| `front`, `rear` | 0.1 to 3 | the axles ahead of and behind the middle | needed |
| `height` | 0.1 to 0.8 | the wheels' centres above the ground | needed |
| `[model.gravel_pictures]` | names of `pictures`, each `=` another picture of `assets.toml` (or a pack's; a name with a `/` goes in quotes) | the picture the car wears in that one's place on dry gravel, wet gravel and snow tyres, laid out alike ([Wheels for gravel and snow](Making-a-car#wheels-for-gravel-and-snow)). It does not count among the 8. Mud gathers on it as on the other | the same pictures on all tyres |
| `[model.views]` `driver_eye`, `interior_eye`, `bonnet_eye`, `bumper_eye` | places within 5 m | where a view looks from ([The cameras](Making-a-car#the-cameras)) | the base car's (the bumper's: the game's) |
| `[model.lights]` `head`, `spot_1`, `spot_2`, `spot_3`, `brake`, `brake_middle`, `tail`, `reverse`, `fog` | places within 5 m | where each light glows: the right one of a pair, which the game mirrors; `brake_middle` is alone ([Lights and the exhaust](Making-a-car#lights-and-the-exhaust)) | with the table: that light has no glow. Without the table: the base car's lights |
| `[model.windscreen]` `top`, `bottom` | the glass's right corners, each at least 0.1 m from the middle, the top at least 0.1 m above the bottom and not ahead of it | where the rain, the snow and the dirt gather, and the plane the inside wipers turn in | the base car's windscreen |
| `[model.cabin]` | a table, empty for a car with a driver alone | the faces of groups 19 to 22 are the steering wheel, the driver and the arms ([The steering wheel and the driver](Making-a-car#the-steering-wheel-and-the-driver)) | they are faces like any others |
| `steering_wheel` `hub`, `axis` | a place within 5 m; a direction whose last number is below 0 | the point the wheel turns about, and the way from it to the driver | no steering wheel |
| `driver_arm_left`, `driver_arm_right` `shoulder`, `hand` | places 0.15 to 1.5 m apart, the hand within 0.1 m of the rim | the end of the arm that stays, and the middle of the hand on the rim; an arm needs a `steering_wheel` | no such arm |

- The model files are `assets.toml` models ([Asset packs](Adding-models-and-pictures)), numbered by the game.
- The parts are told by the groups of the model's faces
  ([the groups](Making-a-car#the-groups)), so the file has no table of them; `[model.cabin]` only says where the driver's parts move.
- **What the car keeps from its base car** (`model`): the sounds, the figures of `[spec]` and `[flags]` (the car's
  own `[spec]` and `[flags]` write over them as usual), and the menu pages' pictures. Also,
  unless the file gives its own: what the rev display shows, the lights' places, the exhaust's place, the windscreen, the views, the icon, and
  what `[sounds]` and `[pictures]` can replace.

### What the game checks of a model

Every file is checked when the mod is found, and a bad one refuses the whole mod with the reason on the mods page.

| What | The rule |
| --- | --- |
| the names in `[model]` | each is in `assets.toml` |
| `pictures` | exactly 8 |
| the wheels, the views, the lights, the exhaust, the windscreen, the cabin | within the ranges of the table above |
| a model file | not cut short, some points and faces, faces of 3 to 64 corners, within the size and counts of [Making a car](Making-a-car#limits) |
| the body | has the needed parts (the body and the four wheels); no face of group 31; no face of a look the game does not have; every face's picture 0 to 7 or 1000 to 3999 |
| each wheel's group | centred within 0.25 m of its axle |
| the steering wheel and the arms, with `[model.cabin]` | each has its faces and its figures, or neither; the hub within 0.1 m of the wheel's faces, a shoulder and a hand within 0.2 m of the arm's |
| the dented body | as many points and faces as the body, of the same looks |
| the hull | 2 to 55 points, none lower than 0.14 m |
| the mud picture | 256 x 256; no `gets_mud = true` without one |
| added cars with a model of their own | any number in force together; the menus load a car's body and pictures when the car comes near the front of the list ([below](#many-cars-at-once)) |

### Many cars at once

Any number of new cars can be in force, with or without a model of their own. What follows from it:

- **In the menus** a car with a model of its own is loaded when it comes near the one shown (the three before and
  after it), in the background: its name, class and pages change at once with each press, and its body and pictures
  appear together a moment later. Nothing is drawn in its place until then. The menus hold six such cars at a time
  (fewer when their bodies are large: all held bodies share what is left of 65536 faces after the menus' own objects).
- **A file found damaged only then** (changed after the mod was accepted) does not end the game: the car is shown
  without its body, with one line in `rc2k.log`,
  `menus: the car <mod>:<car> is shown without its body: <reason>`. In a race it is refused as before.
- **A car's models and pictures are numbered apart** from those a stage can use. The models a car names as its body,
  dented body and hull, its eight pictures, its icon and icon mask get numbers of their own range (models from 1200,
  pictures from 4000), not the 400 models and 1000 pictures [the mods' stages share](Adding-models-and-pictures). So
  cars take no room from stages, such a file is not in the editor's lists, and a stage's edit list cannot name it:
  `the model <id> is a part of a car: a stage cannot use it (list the file again under another name)`. To use one
  file both ways, list it twice in `assets.toml` under two names.
- **What is left as a limit**: 31568 car models (three a car) and 28768 car pictures (eight a car, and two for an
  icon) over all mods in force, so some 3000 cars with all of their own; and 524288 cars for their texts' ids. Past
  one of them the mod is left out with the reason (`adds models of cars past the 31568 the game has numbers for`,
  `its <n> cars do not fit: the mods before it add <m> and the game has ids for the texts of 524288 in all`).

## Checks

A file is checked when the mod is assessed, and a bad one refuses the whole mod ([Mod refusals](Mod-refusals)). The
reason names the file, the field and the range. Messages, quoted:

- a file that is not UTF-8: `cars/x.toml is not UTF-8 text`
- a patch not named by two digits below 34:
  `cars/34.toml: the file is named by the car's number, 00 to 33, e.g. cars/07.toml`
- a patch that changes nothing:
  ``cars/07.toml: the file changes nothing: it has no `[spec]`, `[flags]`, `[model]`, `[sounds]`, `[pictures]` or icon to set``
- a change to a car of the mod itself: `cars/my_mod/kart.toml: the car is the mod's own: change its file, cars/kart.toml`
- a bad id of a new car: `cars/my car.toml: a new car's file is named by an id of lower-case letters, digits, _ and -
  (at most 32, not only digits: those name the game's cars), e.g. cars/my_rally_car.toml`
- a spec key that is not one: `cars/07.toml: spec.speed is not a field of a car's spec (the fields are drive_kind,
  gear_count, ...)`; the reason lists all fifteen
- a flag that is not one: `flags.wings: is not a flag of a car (the flags are has_views, gets_mud, hit_sounds,
  shows_parts, lights)`
- a figure out of its range: `spec.engine_top: 20001 is not between 1000 and 20000`
- a list of the wrong length: `a list of 3 numbers is expected, this has 2`; a list for a single figure:
  `one number is expected, not a list`
- a whole figure with a fraction: `a whole number is expected`; a flag that is not `true` or `false`:
  ``flags.gets_mud: `true` or `false` is expected``
- a light record out of range: `flags.lights: 34 is not a car's number, 0 to 33`
- a bad name: `car.name: 1 to 32 printable ASCII characters, none of them a space at either end`
- a model out of range: `car.model: 34 is not an original car's number, 0 to 33`
- a bad description: `car.description: at most 7 lines of at most 48 characters, letters with accents (Latin-1) among them`

A key or a section the reader does not know is refused with the first line of the TOML reader's message,
after the file's name. A change to a car that is there may not give `name` or `model` in its `[car]`: the car
keeps its own. A new car without `[car]` is refused: ``missing field `car` ``.
