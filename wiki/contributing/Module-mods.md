# Modules: mods, programs and the stage editor

*Category: [Module reference](Modules)*

Where the code behind each modding page is. The pages themselves ([Modding](Modding)) are written
for people who make mods and name no source file; this page is their index into the source.

| Folder | What it is |
| --- | --- |
| `rc2k_core/src/mods/` | The rules of mods, with their tests: the manifest, ids, settings, the checks of a whole mod, the fingerprint, archives, what replays and saves keep. |
| `src/mods/` | The game's side: reading the folders and archives (`scan.rs`), adding and replacing a mod (`install.rs`), the set in force and its reload, the mods of a network game (`online.rs`), a mod's store (`store.rs`). |
| `rc2k_program/` | The crate a mod program is written against: types, limits, the `guest` side. |
| `rc2k_core/src/programs/` | The limits of a program's run and every check of what a program returns. |
| `src/programs/` | The interpreter (`interpreter.rs`, every system's) and the compiled engine (`compiled.rs`, the 64-bit desktop systems' own, the cfg `compiled_programs`), the worker thread and the calls a program can make. |
| `rc2k_core/src/stage_edit/` | The stage editor's rules: the course file in lists, the edit list, undo and redo, lines and roads, picking, the view's projection. |
| `src/editor/` | The stage editor's windows, loop, loading and saving. |
| `tools/programs/` | The sample programs' sources. |

## Mods

| Page | Code |
| --- | --- |
| [Mods (the mods page)](Mods) | `rc2k_core/src/mods/` (the rules), `src/mods/` (reading the folders and archives), `rc2k_core/src/options/advanced.rs`, `src/menu/advanced_items.rs`, `src/menu/mods_install.rs`, `src/screens/advanced_page.rs` (the page), `src/debug/console.rs`. |
| [mod.toml](Mod-manifest) | `rc2k_core/src/mods/manifest.rs` (the keys and their checks), `rc2k_core/src/mods/setting_def.rs` (settings and variants), `rc2k_core/src/mods/id.rs` (ids), `rc2k_core/src/mods/depends.rs` (the needs and the order), `rc2k_core/src/stage_edit/mod_folder.rs` (the editor's manifest). |
| [What goes in a mod folder](Mod-folder) | `rc2k_core/src/mods/` (`overlay.rs` names, `assess.rs` the checks of a whole mod, `looks.rs` pictures, sounds and models, `fingerprint.rs` kinds and the hash, `play_set.rs` what puts the game's records aside, `zip.rs` the archive), `src/mods/scan.rs` (reading the folders and archives). |
| [Replacing the game's files](Replacing-the-games-files) | `rc2k_core/src/files/paths.rs` and `src/files/resolve_path.rs` (a mod's file before the game's), `rc2k_core/src/mods/looks.rs` (the checks), `rc2k_core/src/mods/fingerprint.rs` (looks and behaviour). |
| [Settings and variants](Mod-settings) | `rc2k_core/src/mods/setting_def.rs` (the declarations and the variants), `rc2k_core/src/mods/setting_values.rs` (the file of values), `rc2k_core/src/mods/settings.rs` (the values in force), `rc2k_core/src/mods/assess.rs` (which settings change play). |
| [Stages of a mod](Mod-stages) | `rc2k_core/src/mods/stage.rs` (the stage folder and `stage.toml`), `rc2k_core/src/mods/id.rs` (ids), `rc2k_core/src/mods/sections.rs` (the sections file), `rc2k_core/src/mods/assess.rs` (the checks when a mod is read), `rc2k_core/src/stage_edit/` (`edits.rs` the edit list, `merge.rs` several mods' lists, `check.rs` the course check, `lines.rs` the lines, `mod_folder.rs` the manifest the editor writes, `references.rs` the pictures), `src/editor/save.rs` (what the editor writes). |
| [Course sections](Course-sections) | `rc2k_core/src/race/sections.rs` (the table, the look at a checkpoint, the ledger of crossings), `rc2k_core/src/race/look.rs` (the look and how two looks mix), `rc2k_core/src/mods/sections.rs` (the file), `src/race/sections.rs` (the race: the look written before each tick, the table's set-up). For a course of several stages: `rc2k_core/src/race/course_rules.rs` and `src/race/course_rules.rs` (the wear share, the stand-still rule, the tyres by stage), `src/race/course_splits.rs` (the places past the car's own room, the record of what each car crossed, the highest split), `rc2k_core/src/race/route_reference.rs` and `src/race/route_made_runs.rs` (the made drives the time trial compares with), `src/race/game_map.rs` (`loaded_from_built`: the program's map), `rc2k_core/src/mods/rally.rs` (`CourseRules`, `[course.rules]`). |
| [Rallies and cars](Mod-rallies-and-cars) | `rc2k_core/src/mods/rally.rs`, `rc2k_core/src/mods/id.rs`, `rc2k_core/src/mods/assess.rs`, `rc2k_core/src/mods/switch.rs`, `rc2k_core/src/race/car_def.rs`. |
| [Car files](Car-files) | `rc2k_core/src/race/car_def.rs` (a car as data, `CarDef`: its spec record and its row of the kind tables, and the patch's rules; the game's 34 cars are `car_data` there, bit for bit the game's tables, held by checksums in the tests), `rc2k_core/src/mods/assess.rs`, `rc2k_core/src/mods/switch.rs`, `src/race/active_cars.rs` (the cars in force as the tables the race reads, and each car's model, `model_of`: the tables are read by a car's number, what is the model's (pictures, sounds, lights, the Clio's special cases, the parts that fall off) by its model). A replay in the program's own format keeps a new car by its model in the car's entry and its content id in the `CARX` section. |
| [Packaging and sharing](Packaging-a-mod) | `rc2k_core/src/mods/install.rs` and `src/mods/install.rs` (adding and replacing a mod), `rc2k_core/src/mods/zip.rs` (the archive), `rc2k_core/src/mods/manifest.rs` (versions). |
| [Testing a mod](Testing-a-mod) | `src/mods/` (`scan.rs`, `mod.rs`, `pick.rs`), `src/menu/mods_install.rs`, `src/debug/console.rs`, `src/programs/interface.rs`, `src/race/snapshot.rs`, `rc2k_core/src/mods/` (`record.rs`, `fingerprint.rs`), `rc2k_core/tests/wiki_examples.rs`, `tools/remote.py`. The tests: [Testing](Testing#testing-mods). |
| [Why a mod is refused](Mod-refusals) | `rc2k_core/src/mods/` (`manifest.rs`, `setting_def.rs`, `assess.rs`, `overlay.rs`, `looks.rs`, `zip.rs`, `stage.rs`, `sections.rs`, `rally.rs`, `added.rs`, `depends.rs`, `switch.rs`, `install.rs`, `id.rs`, `record.rs`), `rc2k_core/src/race/car_def.rs`, `rc2k_core/src/stage_edit/` (`edits.rs`, `merge.rs`, `check.rs`), `src/mods/` (`scan.rs`, `install.rs`, `mod.rs`), `src/programs/` (`interpreter.rs`, `interface.rs`, `runtime.rs`). |
| [Mods in play](Mods-in-play) | `rc2k_core/src/mods/` (`record.rs` what replays and saves keep and the check, `play_set.rs` and `rally_records.rs` the records, `switch.rs` the mods in force), `rc2k_core/src/net/mod_sync.rs` and `src/mods/online.rs` (the network), `src/mods/` (the rest). |

## Programs

| Page | Code |
| --- | --- |
| [Mod programs](Mod-programs) | `rc2k_program/` (the crate a program uses: types, limits, the `guest` side), `rc2k_core/src/programs/` (the limits and every check of what a program returns), `src/programs/` (the interpreter, the worker thread, the calls). |
| [The API](Program-API) | `rc2k_program/src/` (`api.rs` the names, signatures and codes; `block.rs`; `tags.rs`; `limits.rs`; `guest.rs` the Rust side), `rc2k_core/src/programs/` (`limits.rs`, `reads.rs` what may be read, `host.rs` the calls' checks, `output.rs` a course result's checks, `interface/calls.rs` the interface's budgets), `src/programs/interpreter.rs` (loading a module and running it). |
| [Course builders](Program-course-builders) | `rc2k_program/src/builder.rs` (the typed input and course), `tags.rs` and `built.rs` (the records), `rc2k_core/src/programs/` (`output.rs` the input and the result's checks, `prepared.rs` the result made ready for the race, `key.rs` and `cache.rs` the kept build, `record.rs` the replay's section), `src/programs/course_build.rs` (the build). |
| [Interface programs](Program-interface) | `rc2k_program/src/` (`handlers.rs`, `event.rs`, `registration.rs`, `menu.rs`, `action.rs`, `page.rs`, `query.rs`, `draw.rs`, `hud.rs`, `debug.rs`, `limits.rs`), `rc2k_core/src/programs/interface/`, `rc2k_core/src/programs/hud/`, `rc2k_core/src/mods/manifest.rs`, `src/programs/` (`menus.rs`, `hud.rs`, `debug_section.rs`, `interface.rs`), `tools/programs/damage_hud/`, `tools/programs/dash_hud/`. |
| [Editor modes](Program-editor-modes) | `rc2k_program/src/editor/` (`mode.rs`, `entry.rs`, `calls.rs`, `ops.rs`, `query.rs`, `overlay3.rs`, `build_in.rs`, `keys.rs`), `rc2k_program/src/limits.rs`, `rc2k_core/src/programs/editor/`, `rc2k_core/src/stage_edit/document/`, `src/editor/` (`document_file.rs`, `mod_ui.rs`, `program.rs`, `run.rs`), `src/mods/store.rs`, `tools/programs/markers/`, `tools/programs/rebuild_test/`. |

## The stage editor

| Page | Code |
| --- | --- |
| [Stage editor: saving, maps, new stages](Stage-editor-stages) | `rc2k_core/src/stage_edit/` (the rules: the course file in lists, the edit list, undo and redo, several mods' lists put together (`merge.rs`), the move handle's geometry (`handle.rs`), the gamepad's mapping (`pad.rs`), the words, picking and the view's projection; `build.rs` makes the new faces and walls, `look.rs` is a face's look and an added face), `src/mods/` (reads the mods' lists at start), `src/editor/` (`load.rs`: applying the list as a stage loads; `run.rs`: opening it, the loop and loading the stage again; `panel.rs`: what the mouse and keys do and the overlay; `layout.rs`, `item_panel.rs`, `tool_ui.rs`, `stage_ui.rs` and `help.rs`: the windows; `state.rs`: what the scene was made from; `save.rs`: writing into the mod). |

## Related pages

[Modules](Modules), [rc2k_core and rc2k_derive](Module-rc2k-core), [Testing](Testing),
[The connected rally, internals](Connected-rally-internals).
