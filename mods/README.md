# Sample mods

Each mod has a `README.md`: what the mod does and how to try it. The game does not look at it. A mod with a program has a second one beside the program's source (`tools/programs/<name>/README.md`), which walks through the code function by function. They come with a build of your own (`dist/<target>/mods/`); a release has each as a zip, `<id>.zip`. To use one,
copy its folder into the game's `mods` folder (next to `files` and `var`; a built game's `mods` folder is already
filled), start the game and switch it on at options, mods. None of them holds anything of the original game. The
wiki's pages [Making a mod](../wiki/modding/Making-a-mod.md), [Mods](../wiki/modding/Mods.md) and
[Mod programs](../wiki/modding/Mod-programs.md) describe the folder, the manifest and the programs.

| Folder | What it is | Program source |
| --- | --- | --- |
| [`sample_track`](sample_track/README.md) | One flat stage made with the stage editor, with a texture of its own and a switch for a second one. | none |
| [`track_mod`](track_mod/README.md) | A whole stage made with the stage editor: "Mod Track", its roads, side roads, junctions, fences and barriers, with its lines kept so that the editor can go on with it, and a rally that drives it. | none |
| [`sample_rally`](sample_rally/README.md) | A rally of the sample track's stage (twice, once reversed) and four of the game's, three of them in rain, at night and in snow. Needs `sample_track`. | none |
| [`sample_car`](sample_car/README.md) | A new car (a quicker clone of car 3) and a stronger engine for car 7. | none |
| [`damage_hud`](damage_hud/README.md) | A small top-down car above the rev dial, its parts green, yellow and red as they are damaged. | [`tools/programs/damage_hud`](../tools/programs/damage_hud/README.md), with the walk through the code |
| [`dash_hud`](dash_hud/README.md) | Its own rev counter (a dial painted for the car in use, a turning needle), gear and map in place of the game's: pictures, a made picture and a font in a HUD drawing. | [`tools/programs/dash_hud`](../tools/programs/dash_hud/README.md), with the walk through the code |
| [`connected`](connected/README.md) | The connected rally: its road builder (a course builder program) and its join editor (a mode of the stage editor). | [`tools/programs/connected_builder`](../tools/programs/connected_builder/README.md), [`tools/programs/connected_editor`](../tools/programs/connected_editor/README.md), each with the walk through its code |
| [`hires_sample`](hires_sample/README.md) | One 2048 x 2048 test card replacing a texture seen at a stage's start, to see what a high-resolution texture is. | `tools/hires_sample/make_picture.py` (the picture is kept in the mod) |
| [`rc2k_test_pack`](rc2k_test_pack/README.md) | An asset pack: three models (a crate, a traffic cone, a sign board on a post) a car hits, and three pictures (a checker, stripes, an arrow), for the stage editor's New object list and texture browser. | `tools/blender/samples/rc2k_test_pack.blend` exported (made by `tools/test_assets/make_pack.py`; the exported files are kept in the mod) |
| [`widgets_gallery`](widgets_gallery/README.md) | One page with every widget a program's page can draw. | [`tools/programs/widgets_gallery`](../tools/programs/widgets_gallery/README.md), with the walk through the code |
| [`rc2k_test_car`](rc2k_test_car/README.md) | A made-up car with a model, pictures and sounds of its own. | `tools/blender/samples/rc2k_test_car.blend` exported (made by `tools/test_assets/make_car.py`; the exported files are kept in the mod) |
| [`markers`](markers/README.md) | A mode of the stage editor: named markers on a course, with a tool, commands, a panel section and an overlay. Its rally "Markers sample" is the course the mode opens on, and its course builder stands a pole at each marker, in the editor and in a race. | [`tools/programs/markers`](../tools/programs/markers/README.md), with the walk through the code |
| [`rebuild_test`](rebuild_test/README.md) | A course builder in two phases and the editor mode whose entries it applies: two programs that share a crate. Its rally "Rebuild test" is raced on the builder's course with the mode's edits. | [`tools/programs/rebuild_test`](../tools/programs/rebuild_test/README.md), with the walk through the code |
| [`race_probe`](race_probe/README.md) | Six entries on the mods page that start races set up by the program (car, tyres, set-up, gearbox, rivals, a fragile car, a rally of a list of stages, a look and rain, another mod's built course), and the race's events told back. | [`tools/programs/race_probe`](../tools/programs/race_probe/README.md), with the walk through the code |
| [`career_test`](career_test/README.md) | A small career on the programs' API: a Career entry in the rally modes, money, a car and upgrades kept in the program's store, events with prizes, repair costs from the damage carried over. | [`tools/programs/career_test`](../tools/programs/career_test/README.md), with the walk through the code |
| [`championship_sample`](championship_sample/README.md) | A championship of three rallies of the mod's own (the game's stages and the sample track's, services with the mod's times) run on the game's championship screens, with the game's drivers of every class and its points; progress kept in the program's store and continued from the menu. | [`tools/programs/championship_sample`](../tools/programs/championship_sample/README.md), with the walk through the code |

## The programs

A program is a WebAssembly file (`programs/<name>.wasm` in the mod's manifest) built from the Rust crate
`tools/programs/<name>/`. The built files are not kept in git. `./build.sh <target>` (and `build.cmd`) builds
them and puts the mods, programs included, in `dist/<target>/mods/`. By hand:

```
tools/programs/build_mods.sh                 # every program, each copied into its mod's programs/
tools/programs/build_mods.sh -p damage_hud   # one program (the words after the script's name go to cargo)
```

Rust comes from [rustup](https://rustup.rs); the first build installs the version and the WebAssembly target the
repository's `rust-toolchain.toml` names. Then copy the folder of the mod (`mods/<id>`, with its `programs/`)
into the game's `mods` folder.

`tools/programs/` is one cargo workspace: open that folder in an editor (RustRover, VS Code with rust-analyzer)
and every sample is one project, with the API crate `rc2k_program` they are written against a click away. Its
`.cargo/config.toml` builds for WebAssembly, so the editor checks the code as the game runs it. The samples'
own tests run on your machine: `cargo test --target <your machine's target>` there (`rustc -vV` prints the
target as `host`).

The samples name `rc2k_program` by its path because they live in the game's repository. A mod of your own
starts from `rc2k --new-mod <id> --program`, in the game's folder: it makes the mod and a project of its own
that takes the crate by its version. Build that project with its `build.sh` or `build.cmd`, not with
`cargo build`: cargo only compiles, and the script also copies the program into the mod and has the game check
it ([Making a mod](../wiki/modding/Making-a-mod.md)).

## Test code

Three folders of `tools/programs/` hold test code and no mod to play, each with a short `README.md`:
[`connected_goldens`](../tools/programs/connected_goldens/README.md) (the game's tests of the connected rally),
[`dep_test`](../tools/programs/dep_test/README.md) (a mod that depends on another) and
[`flat_report`](../tools/programs/flat_report/README.md) (a program the game's tests run).
