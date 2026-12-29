# rebuild_test

**The sample of a course builder in two phases**: the builder makes the course, then applies the entries of the
drive's document to it (faces hidden, retextured and lifted, quads added), and a race drives the result. The
entries were made in a mode of the stage editor the game used to have; the game has no editor any more, so the
mod's interface program still registers the mode (which names the document), the mode is never opened, and the
document is written by hand. The game's test `src/programs/rebuild_test.rs` runs the builder.

## What the player sees

- A rally "Rebuild test" in the single rally, the time trial and the arcade, with one stage: a stage of the
  game, as a course the mod's course builder makes, with the document's edits.
- On the mods page, under "Rebuild test", an entry "Edit: Rebuild test, forwards". It used to open the stage
  editor; it now shows the notice "the game has no editor to open rebuild_test:course (...) in".

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/rebuild_test` into the game's `mods`
   folder. A built game (`./build.sh <target>`) has it already.
2. To race an edited course, write the document `mods/rebuild_test/edits/rebuild_test__sample_fwd.toml` (the
   kinds of entry are on [Editor modes](../../wiki/modding/Program-editor-modes.md#the-samples); the builder
   lifts a face by 10 m at the most).
3. Start the game, go to options, mods, and switch "Rebuild test" on.
4. **The race.** Start a single rally (or a time trial), and on the stage page press Left or Right on the
   rally's name until it says "Rebuild test". Start it as any stage: the course has the document's edits. The
   arcade has it as a level after the game's six, driven the other way.

## The files

```
mods/rebuild_test/            the mod: what the game loads
  mod.toml                    the manifest: the two programs
  rallies/sample.toml         the rally: one drive, on a course the course builder makes
  programs/*.wasm             the programs (built; not kept in git)
```

The programs' source is `tools/programs/rebuild_test/`. Its [README](../../tools/programs/rebuild_test/README.md)
walks through the rally, the manifest and the three crates, and says how to build them and how to start a mod like
it.

## Wiki

- [Editor modes](../../wiki/modding/Program-editor-modes.md)
- [Course builders](../../wiki/modding/Program-course-builders.md)
- [Course files](../../wiki/contributing/Course-files.md)
