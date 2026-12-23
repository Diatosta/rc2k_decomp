# Sample mods

*Category: [Modding](Modding)*

The repository's `mods/` folder holds mods to read and to copy from. Each has a `README.md` at the root of its
folder. It says what the mod does and how to try it; a mod with no program also walks through its files and says how
to make a mod like it. A mod with a program has a second `README.md` beside the program's source
([The programs' source](#the-programs-source)), which walks through the code, function by function.
This wiki may be read apart from the repository, so each README's path in the repository is given here. A built game
carries the same folders in its own `mods` folder, all switched off. None holds anything of the original game.

The game does not look at a `README.md` at a mod's root: it is not a file of the mod and does not change its
fingerprint ([What goes in a mod folder](Mod-folder#the-tree)). Keep one in your own mod too.

## The mods

| Mod | What it is | README in the repository |
| --- | --- | --- |
| `sample_track` | A stage with a texture and co-driver calls of its own, and a switch for a second picture. | `mods/sample_track/README.md` |
| `track_mod` | A whole stage made with the stage editor ("Mod Track": roads, side roads, junctions, fences, barriers, pace notes, its own map), with the editor's lines kept, and a rally that drives it. |
| `sample_rally` | A rally of that stage and four of the game's, three of them in rain, at night and in snow; `depends` on another mod. | `mods/sample_rally/README.md` |
| `sample_car` | A new car that borrows a game car's model, and more power for one of the game's. | `mods/sample_car/README.md` |
| `hires_sample` | One 2048 x 2048 picture in place of a texture. | `mods/hires_sample/README.md` |
| `damage_hud` | A piece of HUD drawn by an interface program (WebAssembly). | `mods/damage_hud/README.md` |
| `dash_hud` | Pieces that replace the game's rev counter, gear, map, pause notice, question to retire, tyre change and overview map: pictures, a picture the program paints, a font of the mod; the map's cars in the game's colours, and a setting that hides the computer's cars. | `mods/dash_hud/README.md` |
| `widgets_gallery` | One page with every widget a program's page can draw, and a page whose buttons show the game's own question, welcome picture, choice of players, ring of objects, stage choice, stage page, itinerary, results table (also with a points column), driver's result page, banner, players' results, best times, best scores and review menu (after a stage the gallery starts) with the mod's words, picture and offer, and the game's own best times of a stage (read with a query) on its best times page. | `mods/widgets_gallery/README.md` |
| `career_test` | A small career on the programs' API: a store, pages, races with upgrades, prizes. | `mods/career_test/README.md` |
| `championship_sample` | A championship of three rallies of the mod's own (the game's stages and the sample track's, services with the mod's times), run on the game's championship screens with the game's drivers and points, for one to four players in turn, with welcome pictures and speeches of its own; resumed from the store, from its menus or from the load screen's Mods page; its own best scores pages at the end. | `mods/championship_sample/README.md` |
| `race_probe` | Six entries that start races set up by the program (rivals, a set-up, a fragile car, a rally of a list of stages, dusk and rain, another mod's built course), and the race's events told back. | `mods/race_probe/README.md` |
| `markers` | A small mode of the stage editor (a tool, commands, a panel section, an overlay), a rally whose course it opens on, and a course builder that stands a pole at each marker, raced too. | `mods/markers/README.md` |
| `rebuild_test` | A small course builder in two phases, its rally, and the editor mode whose entries it applies; a race drives the edited course. | `mods/rebuild_test/README.md` |
| `connected` | A course builder that joins stages into one course, a join editor mode, a HUD piece. | `mods/connected/README.md` |
| `rc2k_test_car` | A test fixture: a made-up car with a model, pictures and sounds of its own. Its source is a Blender file to start from, `tools/blender/samples/rc2k_test_car.blend`. | `mods/rc2k_test_car/README.md` |
| `rc2k_test_pack` | A test fixture: an asset pack of three models and three pictures. Its source is a Blender file to start from, `tools/blender/samples/rc2k_test_pack.blend`. | `mods/rc2k_test_pack/README.md` |

The folder `mods/` has a `README.md` of its own, `mods/README.md`, with the list and the build commands.

The two Blender samples' sources are Blender files to open and start from, in `tools/blender/samples/`
(`rc2k_test_car.blend`, `rc2k_test_pack.blend`, with a `README.md`): each is laid out as the exporter wants it, says
what each part is in a Text block, and exported unchanged gives its mod's files ([Making a car](Making-a-car),
[Adding models and pictures](Adding-models-and-pictures)).

To use them, install the Blender extension that holds both add-ons: `python3 tools/blender/build_extension.py` writes `dist/rc2k_blender-<version>.zip`, and in Blender (4.2 or later) Edit > Preferences > Get Extensions, the arrow menu at the top right > Install from Disk takes the zip.

## Where to start

| You want to | Read |
| --- | --- |
| Change a picture | `hires_sample`, then [Your first mod](Your-first-mod) |
| Add a stage, a rally, a car | `sample_track`, `sample_rally`, `sample_car` |
| Add a car with a model of its own | `rc2k_test_car` (open `tools/blender/samples/rc2k_test_car.blend`) |
| Add models and pictures for stage makers | `rc2k_test_pack` (open `tools/blender/samples/rc2k_test_pack.blend`) |
| Draw on the HUD | `damage_hud` |
| Replace a piece of the game's HUD, draw pictures | `dash_hud` |
| Read a setting of the mod from a program | `dash_hud` (`show_computer_cars`) |
| Make a page of your own | `widgets_gallery`, then `career_test` |
| Show the game's own screens (a question, a picture, players, a ring, a stage choice, a stage page, an itinerary, a results table, a driver's result page, a banner, players' results, best times, best scores, the review menu) | `widgets_gallery` |
| Read a stage's best times (`Topic::Records`, `QueryArgs::stage_times`) | `widgets_gallery` |
| Start a race from a program | `race_probe`, then `career_test` |
| Run a championship of your own rallies | `championship_sample` |
| Build a course by program, or add an editor mode | `rebuild_test` and `markers`, then `connected` |

## The programs' source

A program mod's source is in `tools/programs/<name>/`: `damage_hud`, `dash_hud`, `widgets_gallery`, `career_test`,
`championship_sample`, `markers`, `rebuild_test`, `race_probe`, `connected_builder` and `connected_editor`. The mod's README says what the mod does and how
to try it; the walk through the code, function by function, is `tools/programs/<name>/README.md`.

`tools/programs/` is one cargo workspace, and `tools/programs/build_mods.sh` builds every program in it and copies each
into its mod. The samples name the API crate by its path, because they live in the repository. A mod of your own starts
from `rc2k --new-mod <id> --program` ([Making a mod](Making-a-mod#a-mod-with-a-program)) and is built with its project's
`build.sh` or `build.cmd`, not with `cargo build`: cargo only compiles, and the script also copies the program into the
mod and has the game check it. See [Mod programs](Mod-programs).
