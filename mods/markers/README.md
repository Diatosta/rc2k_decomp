# markers

**A sample of a course builder that reads a document of entries**: named markers kept in a file of the mod, and a
course builder that stands a pole at each marker, so a race shows them. The mod was made as the sample of a mode of
the stage editor the game used to have (a tool, commands, a popup menu, a panel section and an overlay that put the
markers on the course); the game has no editor any more, so its interface program still registers the mode, the
mode is never opened, and the markers are written into the document by hand. The game's tests run the program
(`src/programs/interface_tests.rs`).

## What the player sees

- A rally "Markers sample" in the single rally, the time trial and the arcade, with one stage: a stage of the
  game, as a course the mod's course builder makes, with a pole at each marker of its document, as tall as the
  marker and of its colour (red, yellow or blue).
- On the mods page, under "Markers", an entry "Markers on: Markers sample, forwards". It used to open the stage
  editor; it now shows the notice "the game has no editor to open markers:course (...) in".

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/markers` into the game's `mods` folder. A
   built game (`./build.sh <target>`) has it already.
2. Write the document `mods/markers/markers/course-markers__sample_fwd.toml` with a marker or two (the format is on
   [Editor modes](../../wiki/modding/Program-editor-modes.md#documents-on-disk), with this mod's document as the
   example; `at` is a place in course units, 65 536 to a metre).
3. Start the game, go to options, mods, and switch "Markers" on.
4. **The race.** Start a single rally (or a time trial), and on the stage page press Left or Right on the
   rally's name until it says "Markers sample". Start it as any stage: the poles stand where the markers are.
   The arcade has it as a level after the game's six, driven the other way.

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
