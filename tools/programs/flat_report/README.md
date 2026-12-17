# flat_report: a course builder that builds nothing

A test program for the game's program host. It is a course builder in the raw form (`program!`) that reads one
file of a stage (`files/levels/level41/localdat`), moves the loading bar, writes a line to the log and answers a
report (the file's size and how many times it has been called) in place of a course. The count shows that a
program's memory stays between calls. The game's test `src/programs/tests.rs` builds it with `cargo` for the
`wasm32-unknown-unknown` target and runs it.

It is not part of any mod: `tools/programs/build_mods.sh` builds it with the other programs, and no manifest
names it. A course builder to learn from is `rebuild_test/builder` ([README](../rebuild_test/README.md)).
