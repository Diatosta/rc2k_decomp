# Sample mods

Each mod has a `README.md` that walks through it. The game does not look at it. These mods show what a mod can be, and they come with the game's builds (`dist/<target>/mods/`). To use one,
copy its folder into the game's `mods` folder (next to `files` and `var`; a built game's `mods` folder is already
filled), start the game and switch it on at options, mods. None of them holds anything of the original game. The
wiki's pages [Making a mod](../wiki/Making-a-mod.md), [Mods](../wiki/Mods.md) and
[Mod programs](../wiki/Mod-programs.md) describe the folder, the manifest and the programs.

| Folder | What it is | Program source |
| --- | --- | --- |
| [`sample_track`](sample_track/README.md) | One flat stage made with the stage editor, with a texture of its own and a switch for a second one. | none |
| [`sample_rally`](sample_rally/README.md) | A rally of the sample track's stage and five of the game's. Needs `sample_track`. | none |
| [`sample_car`](sample_car/README.md) | A new car (a quicker clone of car 3) and a stronger engine for car 7. | none |
| [`damage_hud`](damage_hud/README.md) | A small top-down car above the rev dial, its parts green, yellow and red as they are damaged. | `tools/programs/damage_hud` |
| [`dash_hud`](dash_hud/README.md) | Its own rev counter (a dial painted for the car in use, a turning needle), gear and map in place of the game's: pictures, a made picture and a font in a HUD drawing. | `tools/programs/dash_hud` |
| [`connected`](connected/README.md) | The connected rally: its road builder (a course builder program) and its join editor (a mode of the stage editor). | `tools/programs/connected_builder`, `tools/programs/connected_editor` |
| [`hires_sample`](hires_sample/README.md) | One 2048 x 2048 test card replacing a texture seen at a stage's start, to see what a high-resolution texture is. | `tools/hires_sample/make_picture.py` (the picture is kept in the mod) |
| [`rc2k_test_pack`](rc2k_test_pack/README.md) | An asset pack: three models (a crate, a traffic cone, a sign board on a post) a car hits, and three pictures (a checker, stripes, an arrow), for the stage editor's New object list and texture browser. | `tools/test_assets/make_pack.py` (Blender; the made files are kept in the mod) |
| [`widgets_gallery`](widgets_gallery/README.md) | One page with every widget a program's page can draw. | `tools/programs/widgets_gallery` |
| [`rc2k_test_car`](rc2k_test_car/README.md) | A made-up car with a model, pictures and sounds of its own. | `tools/test_assets/make_car.py` (Blender; the made files are kept in the mod) |
| [`career_test`](career_test/README.md) | A small career on the programs' API: a Career entry in the rally modes, money, a car and upgrades kept in the program's store, events with prizes, repair costs from the damage carried over. | `tools/programs/career_test` |

## The programs

A program is a WebAssembly file (`programs/<name>.wasm` in the mod's manifest) built from the Rust crate
`tools/programs/<name>/`. The built files are not kept in git. `./build.sh <target>` (and `build.cmd`) builds them with
the game's pinned toolchain and puts the mods, programs included, in `dist/<target>/mods/`. By hand:

```
rustup toolchain install 1.100.0 --target wasm32-unknown-unknown   # once
tools/programs/build_mods.sh                                        # every mod's programs, into mods/<id>/programs/
tools/programs/<name>/build.sh [OUT.wasm]                           # one program
```

Then copy the folder of the mod (`mods/<id>`, with its `programs/`) into the game's `mods` folder.
