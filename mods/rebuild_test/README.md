# rebuild_test

**The sample of a course builder in two phases**, with the mode of the stage editor whose entries it applies: two
programs that work together. The mode's commands hide, retexture and lift faces of the course and add quads; the
builder makes the course and applies the edits to it, in the editor and in a race. To see it: options, mods, switch
"Rebuild test" on, Enter on "Rebuild test", "menu entries", "Edit: Rebuild test, forwards"; click a face of the
road, press 8 (it stands 1.5 m higher), then Ctrl+S. Race the rally "Rebuild test" (single rally or time trial):
the face is lifted there too. The game's test `src/programs/rebuild_test.rs` runs the builder.

## What the player sees

- A rally "Rebuild test" in the single rally, the time trial and the arcade, with one stage: a stage of the
  game, as a course the mod's course builder makes.
- On the mods page, under "Rebuild test", an entry "Edit: Rebuild test, forwards". It opens the stage editor on
  that course, in the mode "Rebuild test".

In the mode, with faces picked, key 6 hides them, 7 gives them another texture and 8 lifts them by 1.5 m; with
a corner picked, 9 adds a quad there. Each is an entry of the mode's document, with undo, redo and saving.

A race on the rally drives the course with the saved edits: the faces hidden, retextured and lifted, the quads
added.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/rebuild_test` into the game's `mods`
   folder. A built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Rebuild test" on.
3. **The editor.** Options, mods, Enter on "Rebuild test" (the mod's own page), "menu entries", then the entry
   "Edit: Rebuild test, forwards". The editor opens on the course at its start line. Click a face of the road
   to pick it, then press 8: the face stands 1.5 m higher. Pick others and press 7 for another texture, 6 to
   hide them. The panel's section "Mod Rebuild test - Entries" lists the edits. Ctrl+Z takes the last one
   back. Press 8 seven times on one face and the builder turns the seventh down (it allows 10 m): the editor
   takes that entry back and says why in its status line. Ctrl+S saves the document to
   `mods/rebuild_test/edits/rebuild_test__sample_fwd.toml`.
4. **The race.** Start a single rally (or a time trial), and on the stage page press Left or Right on the
   rally's name until it says "Rebuild test". Start it as any stage: the course has the saved edits. The arcade
   has it as a level after the game's six, driven the other way.

The stage editor's own list of stages has the course too, as its last item.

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
