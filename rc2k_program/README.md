# rc2k_program

What a mod's program for the game Rally Championship ([rc2k](https://github.com/Diatosta/rc2k_decomp)) is
written with.

A mod can hold a **program**: a WebAssembly module the game runs in a sandbox. It can add entries to the
game's menus, show pages of its own, draw pieces of the HUD, start races and be told how they ended, and build
a whole course. (It could also add a mode to the game's stage editor; the game has none any more, and that part
of the crate is kept only for programs written with it.)

## Start

With the game installed and Rust from [rustup](https://rustup.rs), in the game's folder:

```text
rc2k --new-mod my_mod --program
```

This makes the mod and a Rust project that uses this crate. Run the project's `build.sh` (or `build.cmd`),
then switch the mod on in the game at options, mods.

The crate's [documentation](https://docs.rs/rc2k_program) starts with a whole small program, and the
wiki has the guides: [Making a mod](https://github.com/Diatosta/rc2k_decomp/wiki/Making-a-mod) and
[Mod programs](https://github.com/Diatosta/rc2k_decomp/wiki/Mod-programs).

This is an early version: the API may still change before 1.0.

## Licence

This crate is under the [MIT licence](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), whichever
you choose, so a mod may have any licence. The game itself is under the GPL-3.0-or-later.
