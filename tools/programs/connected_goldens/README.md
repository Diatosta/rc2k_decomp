# connected_goldens: the connected mod's tests

Tests of the sample mod [connected](../../../mods/connected/README.md), kept beside the programs it is built
from (`connected_builder`, `connected_editor`) and compiled into the game's own test build: `src/programs/mod.rs`
includes `mod.rs` of this folder with `#[path]`. They drive the game's program host (the interpreter, the course
build, the game's files), which is why they are not in a crate of their own.

One file for each check:

- `connected_documents.rs`: the document names of the twelve drives, made from the mod's rally file, are the names
  saved documents are kept under.
- `connected_golden.rs`: for each of the game's six rallies, both ways, the builder program's output is the bytes
  the native build of `rc2k_joined` gives.
- `connected_joins_golden.rs`: a document of entries of every kind gives, through the builder, the bytes the
  joins file gives for the same entries; a saved document's two phases run in the program give the native bytes
  and are timed (`RC2K_DOCS`, `RC2K_TARGET`; `RC2K_PROGRAM_ENGINE` chooses the engine).
- `connected_maps.rs`: every drive of the connected rally, each way, built as the game builds it (the mod's joins file and the
  document's hand work before the build), has a map of its own placed from its first checkpoint to its last, and the
  stage page's picture of it is made with both markers.
- `connected_overlay.rs`: no call of the join editor's overlay runs more instructions than a fraction of the
  allowance while a face is grabbed.
- `engines_alike.rs`: every course the repository's mods build (the connected rally's twelve drives and the two
  sample builders' rallies) is the same bytes on the interpreter and on the compiled engine, and has the hash a
  file of another machine's run holds (`RC2K_COURSE_HASHES`), so an x86 and an ARM machine can be compared.
- `connected_twins.rs`: twin faces (two drawn faces with the same corner points) in the connected courses.

Most need a game install and the built programs (`tools/programs/build_mods.sh`), so they are marked ignored.
The header of each file has the command and the environment variables it takes, for example
`RC2K_GOLDEN_INSTALL=/path/to/install cargo test --release --lib connected_twins -- --ignored --nocapture`.
