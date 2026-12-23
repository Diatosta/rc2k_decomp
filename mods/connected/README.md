# connected

The connected rally: six drives, each of six of the game's stages joined into one long road with generated road
between them. It is the largest sample mod. It has a course builder program, an interface program, a rally of
"drives" and a mode of the stage editor that work together. This page says what the player sees and how to try
it. How the mod works is in [Connected rally, internals](../../wiki/contributing/Connected-rally-internals.md).

## What the player sees

- A rally called "Connected" in the single rally and the time trial, with six drives: Wales, Kielder, Scotland,
  Jim Clark, Ireland and Isle of Man. Each drive is one country, its six stages driven whole as a single course.
- The simulation drives each one forwards, the arcade backwards.
- In the arcade each drive is a level ("Connected 1" to "Connected 6") against ten more rivals than
  the game's level its country is in, up to the most a level can have (Isle of Man 60 rivals, Ireland 65, Jim Clark
  40, Scotland 80, Kielder 89, Wales 89), the first on the grid at the full pace and the last at 0.8 of it (`[arcade]` in `rallies/connected.toml`). The player climbs the field stage by stage, as through a level's six stages.
  Each drive's clock (`[drive.arcade]`, `clock`) takes away the extra time the game gives each stage for its
  difficulty, which would add up over the six (Isle of Man 0.84 of the game's clock, Ireland 0.85, Jim Clark
  0.88, Scotland 0.91, Kielder 0.92, Wales 0.96): a drive is given about its stages' own seconds, the pace of
  the game's fastest class, times the car's own time factor.
- A setting, "Damage", says how fast the car wears over the six stages: as one stage (a sixth), a
  third (the default), a half, or in full.
- The co-driver calls the whole drive: each stage's calls where the stage alone says them, "finish" only at the
  last stage's finish, and the bends of the roads between the stages (`road_calls` in `programs/joins.toml`:
  `"shape"`, the default, or `"none"`).
- A "Route bar" on the HUD instead of the game's progress bar: a window of the course with the car a third in,
  and a thin bar of the whole.
- The mod's name, its setting and its HUD piece are in English and Portuguese (`lang/en.toml`, `lang/pt.toml`).
- On the mods page, one entry for each drive and way ("Joins: Connected: Wales, forwards") opens the stage editor in
  the join editor.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/connected` into the game's `mods` folder.
   A built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Connected rally" on.
3. **The race.** Start a single rally (or a time trial), and on the stage page press Left or Right on the
   rally's name until it says "Connected". Pick a drive. The first time, the game shows "building the route"
   while the course builder joins the six stages; the next time the kept course loads quickly.
4. **The join editor.** Options, mods, Enter on "Connected rally" (the mod's own page), "menu entries", then an
   entry such as "Joins: Connected: Wales, forwards". The stage editor opens on that drive's course in the join
   editor. Its status line names the keys: Ctrl+J merges places, Del deletes faces, Ctrl+T gives a picture.
   Ctrl+S saves the drive's document.

## The files

```
mods/connected/                     the mod: what the game loads
  mod.toml                          the manifest: a setting, two programs, a HUD piece
  rallies/connected.toml            the rally: six drives, each a course a program builds
  programs/joins.toml               the builder's file of hand-fixed joins (only the format, in comments)
  programs/joins/<drive>_fwd.toml   the join editor's document of a drive, driven forwards
  programs/joins/<drive>_back.toml  and driven backwards (twelve files: manx, scotland, wales, ireland, kielder, jimclark)
  programs/lines/<drive>_<way>.toml the lines (walls, fences) drawn in the join editor, where a drive has any
  programs/connected_builder.wasm   the course builder (built, not kept in git)
  programs/connected_editor.wasm    the interface program with the editor mode (built, not kept in git)
```

The twelve documents hold the hand work done in the join editor for this mod: merged corners, faces taken away, pictures
changed where the stages meet. Saving in the join editor writes over them. The format of
an entry is in the wiki.

The programs' source is `tools/programs/connected_builder/` and `tools/programs/connected_editor/`. Their READMEs,
[the course builder's](../../tools/programs/connected_builder/README.md) and
[the join editor's](../../tools/programs/connected_editor/README.md), walk through the manifest, the rally and
the code, function by function, and say how to build them and how to start a mod like it. The road builder both
programs use is the crate `rc2k_joined` at the root of the repository.

## Wiki

- [Connected rally, internals](../../wiki/contributing/Connected-rally-internals.md): the builder
- [The join editor](../../wiki/modding/Connected-join-editor.md): the editor mode and its documents
- [Course builders](../../wiki/modding/Program-course-builders.md)
- [Editor modes](../../wiki/modding/Program-editor-modes.md)
- [Rallies and cars](../../wiki/modding/Mod-rallies-and-cars.md): the drives
- [Mod programs](../../wiki/modding/Mod-programs.md), [The API](../../wiki/modding/Program-API.md), [Settings and variants](../../wiki/modding/Mod-settings.md)
