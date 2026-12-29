# sample_track

A stage mod. It adds one short, flat stage, "Flat Sample", with a texture of its own and co-driver calls of its
own. It also has a switch on the mods page that swaps that texture for a blue one.

## What the player sees

- The mod is in the mods list, off. Switch it on at options, mods.
- The stage is not in the game's stage list by itself. A rally of a mod can drive it. [sample_rally](../sample_rally/README.md)
  does.
- Enter on the mod opens its settings. The row "Blue texture" turns the second picture on.

## Structure

```
sample_track/
  mod.toml                          the manifest: id, name, version, the switch
  stages/flat/
    stage.toml                      the stage's name, which game stage it is driven as, the page's text
    cdat00c                         the course, in the game's own format (made by the stage editor the game once had)
    tx0902.pcx                      the stage's own texture, 64 x 64
    pacenotes.toml                  the co-driver's calls, by name and place along the route
    sections.toml                   the time of day and the weather along the stage, in words
  variants/blue/stages/flat/
    tx0902.pcx                      the blue picture, used instead while the switch is on
```

## How it works

**The stage.** A stage is a folder `stages/<id>/`. It has two files that are needed, `stage.toml` and
`cdat00c`. Here `stage.toml` is the whole of its manifest:

```toml
name = "Flat Sample"
base = 21
# The stage page's text (without it, the page shows the text of the base stage).
description = "A short flat road on open ground, made with the stage editor: the sample of a mod's own stage."
```

`base = 21` means the stage is driven as the game's stage 21. Its route map and class times are
stage 21's, and so is its weather where `sections.toml` says nothing; its page's text is the `description` (left out, stage 21's text). Only the course (`cdat00c`), the
pictures and the text are the mod's own. A stage gets its own page map with a `menu.png`; this one has none,
so its page shows stage 21's map.

**The texture.** `tx0902.pcx` is a picture of the stage. Pictures of a stage are numbered from 902, even
numbers only, the numbers the game has no picture for. A face of the course picks it by that number. This course
also moves its pictures: the checked picture and the grass take turns on the same faces. A moment with grass
only is not a picture that failed to load.

**The co-driver.** `pacenotes.toml` lists the calls of the route driven forwards: each note's place in metres from
the start line, its corner (`auto` for one the game grades from the road, or `left 3` and the like) and the words
after it (`over crest`, `tightens`), and `finish` at the finish line. The game says them as it says its own stages'
calls, with "into" and the distances worked out from the gaps, and shows the corner signs on the HUD. The road of this
sample is straight, so the calls are there to show the file, not to fit the road.

**Time and weather.** `sections.toml` cuts the stage into three: a bright day, a wet dusk from 0.4 km on, a snowy night from
0.75 km on, each coming in over the 0.2 km before. The looks are said in words (`time = "dusk"`, `rain = "medium"`), and the
last one sets two figures of its own under `[section.settings]`. Drive the stage as a single rally, change a word and save:
the game shows it at once.

**The switch.** `mod.toml` declares a setting and a folder that goes with one of its values:

```toml
[[settings]]
id = "blue"
label = "Blue texture"
kind = "switch"
default = false

[[files_if]]
setting = "blue"
value = true
folder = "variants/blue"
```

While `blue` is on, the files under `variants/blue/` stand in the place of the mod's own files of the same path.
So `variants/blue/stages/flat/tx0902.pcx` replaces `stages/flat/tx0902.pcx`. A stage's pictures are part of the
stage, so the switch changes how the game plays. A race and its replay keep the value they were made with.

## Make your own

1. In the game's folder run `rc2k --new-mod my_track --mod-name "My track"`. It makes `mods/my_track/` with its `mod.toml`
   and a `README.md` that lists what a mod can hold.
2. Make the course with RC2KEdit, the stage editor by Dummiesman, and put its `cdat00c` into
   `mods/my_track/stages/<name>/` with a `stage.toml` like the one above
   ([Making a stage](../../wiki/modding/Making-a-stage.md)). The game has no stage editor of its own.
3. Give the stage a picture of its own: a 64 x 64 PCX named `tx09NN.pcx` (an even number from 902) in the
   stage's folder, on the faces that pick that number.
4. For a switch, copy the `[[settings]]` and `[[files_if]]` tables above into `mod.toml`. Put the second
   picture in `variants/<value>/stages/<name>/tx09NN.pcx`, the same path as the first.
5. Switch the mod on at options, mods. Choose "look in the mods folder again" after each change on disk.
6. To race it, add it to a rally ([sample_rally](../sample_rally/README.md)).
7. To give it away, zip the folder's contents (`mod.toml` at the zip's root) and name the zip by the id:
   `cd mods/my_track && zip -r ../../my_track.zip . -x '.*'`.

## Wiki

- [Making a mod](../../wiki/modding/Making-a-mod.md), part 1
- [Stages of a mod](../../wiki/modding/Mod-stages.md)
- [Settings and variants](../../wiki/modding/Mod-settings.md)
- [Mod manifest](../../wiki/modding/Mod-manifest.md)
- [Making a stage](../../wiki/modding/Making-a-stage.md)
- [Packaging and sharing](../../wiki/modding/Packaging-a-mod.md), [Testing a mod](../../wiki/modding/Testing-a-mod.md)
