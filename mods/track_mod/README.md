# track_mod

A whole stage made with the stage editor, "Mod Track", and a rally that drives it. Unlike
[sample_track](../sample_track/README.md), which is as small as a stage can be, it shows what the editor's tools make
together: a main road with side roads, junctions, sidewalks, fences tied to the roads, hedges, closed roads, pace notes
and a map of its own.

## What the player sees

- The mod is in the mods list. Switch it on at options, mods.
- A rally called "Mod Rally" with one stage, "Mod Track", in the single rally, the time trial and the arcade (against
  five rivals).

## Structure

```
track_mod/
  mod.toml                          the manifest: id, name, version
  rallies/mod_rally.toml            the rally: the stage, and the arcade level's rivals
  stages/mod-track/
    stage.toml                      the stage's name, the game stage it is driven as (21), times, the arcade's clock
    cdat00c                         the course the game drives (made by the stage editor)
    map.sq                          the race's minimap ("Make the map" in the editor)
    menu.png                        the stage page's picture (the same button)
    pacenotes.toml                  the co-driver's calls
  stage_lines/mod-track/            what the editor needs to go on with the stage; the game does not read it
    lines.toml                      the lines: roads, walls, streams, with all their settings
    lines.base, lines.laid          the course without the lines, and as they were last laid
```

## How to try it

- **Drive it.** Start a single rally or the arcade and choose "Mod Rally".
- **Change it.** Options, advanced, "stage editor", and choose "Mod Track". The road and wall lines are there as they were
  drawn: move a point and press Enter to apply. Save writes into this folder, so copy the mod under another name first
  (the folder's name and the `id` in `mod.toml`) if you want to keep the one the game came with (an update of the game replaces it).

The wiki's [Stage editor](../../wiki/modding/Stage-editor.md) pages explain the tools, and
[Mod stages](../../wiki/modding/Mod-stages.md) the files.
