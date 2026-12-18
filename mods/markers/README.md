# markers

A sample mod with a mode of the stage editor that puts named markers on a course. It is the small sample of
everything a mode can have: a document of entries, a tool, commands, a popup menu, a section of the panel and
an overlay drawn in the world. It has a rally of its own, so the mode has a course to open on. The game's tests
run the program (`src/programs/interface_tests.rs`).

## What the player sees

- A rally "Markers sample" in the single rally, the time trial and the arcade, with one stage: a stage of the
  game, as a course the mod's course builder makes.
- On the mods page, under "Markers", an entry "Markers on: Markers sample, forwards". It opens the stage editor
  on that course, in the mode "Markers (built course)".

In the mode:

- key J takes the tool "Put a marker": a click on a face puts a marker there;
- key P puts a marker at the picked corner;
- Ctrl+K opens a popup of names for the marker chosen in the list of entries;
- the panel has a section "Markers": how many there are, the height and colour of new ones, a button that
  takes all away, and a row for each marker that chooses it and turns the camera to it;
- each marker is drawn as a pole with a diamond and its name.

The markers are kept in a file of the mod, with undo and redo. The course is not changed, and a race does not
show them: they are the editor's.

The mod has a second mode, "Markers", the same on a stage that no program builds. The editor offers a mode of
that kind on a stage of the mode's own mod (`mods/markers/stages/`). This mod has no stage, so the editor's
list of modes shows "Markers" greyed out; make a stage in the editor with the mod "markers" chosen ("New
stage...") to use it.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/markers` into the game's `mods` folder. A
   built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Markers" on.
3. **The race.** Start a single rally (or a time trial), and on the stage page press Left or Right on the
   rally's name until it says "Markers sample". Start it as any stage. The arcade has it as a level after the
   game's six, driven the other way.
4. **The editor.** Options, mods, Enter on "Markers" (the mod's own page), "menu entries", then the entry
   "Markers on: Markers sample, forwards". The editor opens on the course at its start line. Press J and click
   on the road: a pole with the name "Marker 1" stands there. Click again for more. Pick a row of the panel's
   section "Mod Markers - Markers" to turn the camera to its marker. Ctrl+Z takes the last marker back, Ctrl+S
   saves the document to `mods/markers/markers/course-markers__sample_fwd.toml`.

The stage editor's own list of stages has the course too, as its last item.

## The files

```
mods/markers/                       the mod: what the game loads
  mod.toml                          the manifest: the program, and the course builder
  rallies/sample.toml               the rally: one drive, on a course the course builder makes
  programs/markers.wasm             the program (built; not kept in git)
  programs/rebuild_builder.wasm     the course builder of the sample rebuild_test (built; not kept in git)
```

The program's source is `tools/programs/markers/`. Its [README](../../tools/programs/markers/README.md) walks through
the rally, the manifest and the code, function by function, and says how to build it and how to start a mod like it.

## Wiki

- [Editor modes](../../wiki/modding/Program-editor-modes.md)
- [Interface programs](../../wiki/modding/Program-interface.md): pages and widgets
