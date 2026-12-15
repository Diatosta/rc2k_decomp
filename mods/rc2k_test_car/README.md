# rc2k_test_car

A test fixture and a worked example: a made-up boxy car, "Box Racer", with a model, pictures and sounds of its own.
Nothing in it is from the original game. A script makes it from nothing.

## What it is for

It is the hand-test mod for the car pipeline: the model exporter, the checks on a car's files, the car choice
with its own pictures and sounds, damage (the dented body) and the HUD icon. No automated test reads this
folder; it is looked at in the game. It is also the shortest complete example of a car with its own model.
If you want a car with no art, read [sample_car](../sample_car/README.md) instead.

## Structure

```
rc2k_test_car/
  mod.toml                          the manifest
  assets.toml                       the list of added models and pictures
  cars/rc2k_test_car.toml           the car: name, sounds, menu pictures, model, wheels
  models/rc2k_test_car_body.ro3     the body
  models/rc2k_test_car_dent.ro3     the dented body (same points and faces as the body)
  models/rc2k_test_car_hull.ro3     the hull the car collides with (a few points)
  pictures/rc2k_test_car_paint.pcx  the body's picture, 256 x 256
  pictures/rc2k_test_car_tyre.pcx   the tyres' picture, 256 x 256
  pictures/box_icon.pcx             the HUD icon sheet
  pictures/box_icon_mask.pcx        the icon's mask
  media/box_revs.wav                the engine's revs sound
  media/box_throttle.wav            the engine's throttle sound
  media/box_name.wav                the announcer's line in the car choice
  media/box_page1..4.png            the car choice's four pages
  media/box_service.png             the service area's background
  media/box_small.pcx               the small picture on the results page
```

## How it works

`assets.toml` lists the models and pictures the car uses, by name (the files are `models/<name>.ro3` and
`pictures/<name>.pcx`). A file in `models/` or `pictures/` that `assets.toml` does not name refuses the mod.

`cars/rc2k_test_car.toml` is the car. `model = 3` names the game's car it takes what it does not give from. Then it
gives its own parts:

```toml
[car]
name = "Box Racer"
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
```

`[model] pictures` lists exactly 8 pictures (the file has the paint once and the tyre seven times). `[pictures]`
names the car choice's pages, the service background and the results picture.

## What it teaches

- A car with its own model is a few files and one car file. The game checks every number (wheel ranges, hull size,
  faces and groups) when the mod is found, and refuses with the reason.
- Parts of a model are meshes named by their role in Blender (`body`, `wheel_fl`, `bonnet`, ...).
- The sounds and pictures are optional. Without them the car keeps its base car's.

## Make your own

1. Install Blender and the car exporter add-on (see [Making a car](../../wiki/Making-a-car.md)).
2. Model the car, with the parts named by role. Export it with the add-on into `mods/my_car/`.
3. To see the whole route in one script, run `blender -b --python tools/test_assets/make_car.py -- <folder>/rc2k_test_car`.
   It also runs `make_car_icon.py` and `make_car_media.py` for the icon, sounds and pictures.
4. Check `cars/<id>.toml` against [Car files](../../wiki/Car-files.md), switch the mod on and find the car in the car choice.

## Wiki

- [Making a car](../../wiki/Making-a-car.md)
- [Car files](../../wiki/Car-files.md)
- [Asset packs](../../wiki/Adding-models-and-pictures.md)
- [Rallies and cars](../../wiki/Mod-rallies-and-cars.md)
