# Box Racer (`rc2k_test_car`)

A test fixture and a worked example: a made-up boxy car with a model, pictures and sounds of its own.
Nothing in it is from the original game but the picture of the service area and its van: the game draws the car in the
original's own service scene, and the van is the original's plain one painted in the car's colours. Its source is a Blender file,
[`tools/blender/samples/rc2k_test_car.blend`](../../tools/blender/samples/rc2k_test_car.blend): open it to see how a car is
laid out for the exporter (every part named by its role, the wheels, the hull, the dent, the collection's properties,
and a Text block, `README`, that says what each is).

## What it is for

It is the hand-test mod for the car pipeline: the model exporter, the checks on a car's files, the car choice
with its own pictures and sounds, damage (the dented body, windows that crack, lamps that fail), the race number and the rally's
plate on the doors, the lit lamps and their glows, the blurred wheels, the rev display, the HUD icon, and the steering wheel with the driver whose arms follow it. No automated test reads this
folder; it is looked at in the game. It is also the shortest complete example of a car with its own model.
If you want a car with no art, read [sample_car](../sample_car/README.md) instead.

## Structure

```
rc2k_test_car/
  mod.toml                          the manifest
  assets.toml                       the list of added models and pictures
  cars/rc2k_test_car.toml           the car: name, sounds, menu pictures, model, wheels
  lang/<code>.toml                  its words in six languages: the mod's line, the car's description and pages
  models/rc2k_test_car_body.ro3     the body
  models/rc2k_test_car_dent.ro3     the dented body (same points and faces as the body)
  models/rc2k_test_car_hull.ro3     the hull the car collides with (a few points)
  pictures/rc2k_test_car_<name>.png  the car's pictures as they are drawn, 512 x 512; beside each a .pcx of 256 x 256, the
                                    small copy the game needs (software drawing, the game's small screens)
  pictures/rc2k_test_car_paint      the body
  pictures/rc2k_test_car_tyre       the tyres
  pictures/rc2k_test_car_glass      the windows: black trim, clear inside it (the PNG's alpha; magenta in the .pcx)
  pictures/rc2k_test_car_marks      the digits, the plates, the rev display and the lamps' colours
  pictures/rc2k_test_car_rims       the wheels' rims, slow and fast
  pictures/rc2k_test_car_driver     the driver's and the steering wheel's plain colours
  pictures/box_icon.pcx             the race icon's sheet, drawn by the game (`--car-icons`)
  pictures/box_icon_mask.pcx        the icon's mask
  media/box_revs.wav                the engine's revs sound
  media/box_throttle.wav            the engine's throttle sound
  media/box_name.wav                the announcer's line in the car choice
  media/box_page1..4.png            the car choice's four pages
  media/box_slide1..7.png           its slideshow
  media/box_service.png             the service area's background, drawn by the game (`--service-picture`)
  media/box_van.png                 the van beside the car in it, painted on the game's `--van-template`: only for making the
                                    picture again, the game does not show it (magenta is what is clear in it)
  media/box_small.pcx               the small picture of the results rows, drawn by the game too
  media/rc2k_test_car_mud.pcx       where the car gathers mud
```

## How it works

`assets.toml` lists the models and pictures the car uses, by name (the files are `models/<name>.ro3` and
`pictures/<name>.pcx`). A file in `models/` or `pictures/` that `assets.toml` does not name refuses the mod.

`cars/rc2k_test_car.toml` is the car. `model = 3` names the game's car it takes what it does not give from. Then it
gives its own parts:

```toml
[car]
name = "Box Racer"
description = ["text:box.line_1", "..."]   # its spec page's lines, 7 of them: keys of the files in `lang/`
model = 3
icon = "box_icon"
icon_mask = "box_icon_mask"

[sounds]
revs = "media/box_revs.wav"
throttle = "media/box_throttle.wav"
announcer = "media/box_name.wav"

[model]
body = "rc2k_test_car_body"
dented = "rc2k_test_car_dent"
hull = "rc2k_test_car_hull"

[model.wheels]
track = 0.8
front = 1.3
rear = 1.3
height = 0.3

[model.lights]              # where the lights glow, the right one of each pair
head = [0.667, 0.72, 1.82]
# ... and the spot, brake, tail, reversing and fog lights
```

`[sheet]`, at the file's end, is what the car's engine, transmission and vehicle pages say: made-up figures, only shown;
its words are keys of `lang/` too. `[spec]` is how it drives: 150 horsepower and five short gears, with less grip than
car 3, whose figures it has for the rest. `[model] pictures` lists exactly 8 pictures (the file has four, the last repeated). `[pictures]`
names the car choice's pages, its slideshow, the service background and the results picture.

## Make your own

1. In the game's folder run `rc2k --new-mod my_car --mod-name "My car"`. It makes `mods/my_car/` with its `mod.toml`
   and a `README.md` that lists what a mod can hold.
2. Install Blender and the add-ons (see [Making a car](../../wiki/modding/Making-a-car.md)). Open
   `tools/blender/samples/rc2k_test_car.blend`, save it under your own name, change the car (keep the parts' names),
   and export it with File > Export > Rally Championship car into `mods/my_car/` as `cars/<id>.toml`. Its icon,
   sounds and menu pictures lie beside the `.blend`, in `media/` and `pictures/`: the exporter copies
   those your mod lacks, so take the two folders along if you save the file somewhere else. Exported
   unchanged into this folder, the sample writes this mod's files as they are.
3. `tools/test_assets/make_car.py` is how the sample was made, by script
   (`blender -b --factory-startup --python tools/test_assets/make_car.py -- mods/rc2k_test_car`): it saves the
   `.blend`, exports it here, and runs `make_car_media.py` and `make_car_slides.py` for the sounds and pictures.
   `make_car_by_game.py <the game's program> <the game's folder>` has the game draw the icons and the service area's
   picture, and makes the van.
4. Check `cars/<id>.toml` against [Car files](../../wiki/modding/Car-files.md), switch the mod on and find the car in the car choice.

## Wiki

- [Making a car](../../wiki/modding/Making-a-car.md)
- [Car files](../../wiki/modding/Car-files.md)
- [Asset packs](../../wiki/modding/Adding-models-and-pictures.md)
- [Rallies and cars](../../wiki/modding/Mod-rallies-and-cars.md)
