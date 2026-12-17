# dep_test: a mod that depends on another

A test mod with no program source of its own. Its manifest says `depends = { connected = ">= 1.0" }`, so it
needs the sample mod [connected](../../../mods/connected/README.md), and it has a rally "Wales joined forward"
whose course is built by the mod's own copy of the connected course builder (`dep_test:course_builder`).
It is for checking that a mod that depends on another gets the other mod's HUD piece (the route bar) and debug
section on its own rally, and that the game's stages do not.

`tools/programs/build_mods.sh` builds the copy of the builder from the package `connected_builder` into
`mod/programs/connected_builder.wasm` and copies the connected rally's joins documents beside it. To try it, copy
`mod/` into the game's `mods` folder as `dep_test` with `mods/connected` also there, switch both on at options,
mods, and start the rally.
