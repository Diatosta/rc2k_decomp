# markers

**The sample of a stage editor mode**: a tool of your own in the stage editor, with commands, a popup menu, a
section of the panel and an overlay, that puts named markers on a course, and a course builder that stands a pole
at each marker, so a race shows them. To see it: options, mods, switch "Markers" on, Enter on "Markers", "menu
entries", "Markers on: Markers sample, forwards"; in the editor press J and click the road, then Ctrl+S. Race the
rally "Markers sample" (single rally or time trial): a pole of the marker's colour stands where you clicked. The
game's tests run the program (`src/programs/interface_tests.rs`).

## What the player sees

- A rally "Markers sample" in the single rally, the time trial and the arcade, with one stage: a stage of the
  game, as a course the mod's course builder makes, with a pole at each marker of its document.
- On the mods page, under "Markers", an entry "Markers on: Markers sample, forwards". It opens the stage editor
  on that course, in the mode "Markers (built course)".

In the mode:

- key J takes the tool "Put a marker": a click on a face puts a marker there;
- key P puts a marker at the picked corner;
- Ctrl+K opens a popup of names for the marker chosen in the list of entries;
- the panel has a section "Markers": how many there are, the height and colour of new ones, a button that
  takes all away, and a row for each marker that chooses it and turns the camera to it;
- each marker is drawn as a pole with a diamond and its name.

The markers are kept in a file of the mod, with undo and redo. The course builder stands a square pole at each,
as tall as the marker and of its colour (red, yellow or blue): in the editor as it is changed, and in a race on
the rally once the document is saved.

The mod has a second mode, "Markers", the same on a stage that no program builds. The editor offers a mode of
that kind on a stage of the mode's own mod (`mods/markers/stages/`). This mod has no stage, so the editor's
list of modes shows "Markers" greyed out; make a stage in the editor with the mod "markers" chosen ("New
stage...") to use it.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/markers` into the game's `mods` folder. A
   built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Markers" on.
3. **The editor.** Options, mods, Enter on "Markers" (the mod's own page), "menu entries", then the entry
   "Markers on: Markers sample, forwards". The editor opens on the course at its start line. Press J and click
   on the road ahead: a pole with the name "Marker 1" stands there. Click again for more; the panel's section
   "Mod Markers - Markers" sets the height and colour of the next ones. Pick a row of that section to turn the
   camera to its marker. Ctrl+Z takes the last marker back, Ctrl+S saves the document to
   `mods/markers/markers/course-markers__sample_fwd.toml`.
4. **The race.** Start a single rally (or a time trial), and on the stage page press Left or Right on the
   rally's name until it says "Markers sample". Start it as any stage: the poles stand where the markers are.
   The arcade has it as a level after the game's six, driven the other way.

The stage editor's own list of stages has the course too, as its last item.

## The files

```
mods/markers/                       the mod: what the game loads
  mod.toml                          the manifest: the interface program, and the course builder
  rallies/sample.toml               the rally: one drive, on a course the course builder makes
  programs/markers.wasm             the interface program (built; not kept in git)
  programs/markers_builder.wasm     the course builder (built; not kept in git)
```

The programs' source is `tools/programs/markers/`. Its [README](../../tools/programs/markers/README.md) walks
through the rally, the manifest and the code, function by function, and says how to build it and how to start a mod
like it.

## Wiki

- [Editor modes](../../wiki/modding/Program-editor-modes.md)
- [Course builders](../../wiki/modding/Program-course-builders.md)
- [Interface programs](../../wiki/modding/Program-interface.md): pages and widgets
