# Mod programs

*Category: Getting started*

A mod will be able to bring a program: a WebAssembly module the game runs in a sandbox, to make something
the mod's files alone cannot, first a course built from several stages (a joined rally). **This page
is a stub: only the first pieces exist, the game does not run programs yet.** What exists so far is
what the game checks and what the game and a program say to each other.

## The rule: nothing a program returns is trusted

A program is attacker-supplied code as far as the game is concerned. The design is that it cannot
read the player's files, use the network or the clock, start anything, or hold more than its share of
time and memory; and that every byte it returns is read as strictly as a file from the internet.
The limits are named constants in `rc2k_core::programs::limits`: a result's course at most 64 MB,
its report 64 KB, a run's memory 768 MB, its time 120 seconds, its reads 4096 calls and 512 MB, its log
1000 lines.

## What exists

- The `rc2k_program` crate: what a program and the game say to each other, with no dependencies and no
  std beyond alloc, so a program's own crate can use it. The **block** (`RC2P`, version 1) is the one
  format of a program's input and output: `u32` magic and version, then records of a `u16` tag, a `u32`
  length and the bytes; integers are little-endian, floats their IEEE bits; a reader skips tags it does
  not know. The **kinds** of program (`course_builder` so far), the **API** version 1 (the module `rc2k`
  with five functions to import, `read`, `size`, `log`, `progress` and `fail`; five exports; the closed list of
  error codes) and the **records** of the course builder's input and result.
- `rc2k_core::programs`: the checks a result passes. `validate_course` reads a course image as
  strictly as the stage editor reads a made stage and more: every count against the bytes, every index
  against what it names, the cell records' ranges, the coordinates against the world, the normals'
  floats finite, the routes bounded and ended, the textures against the stage's table, the object kinds.
  `decode_course_result` takes a whole result into typed values (the course, the banks, the sections, the
  timed places, the report) and refuses anything that is not exactly what the format says, never
  clamping. All of the game's own rally stages pass `validate_course`.
- The cache key (`programs::key`): SHA-256 over the kind, the API version, the module, the game's host
  revision and the input block, then over the files the program read and their hashes. A cached build is
  used only while every file still hashes the same.
- The check round runs `cargo audit` over the game's dependencies and prints how many advisories there
  are, and the fuzz targets `program_block`, `program_course` and `program_result` (in `fuzz/`) feed the
  block reader and both checks arbitrary bytes.

## What comes next

The runtime that runs a module with those limits, the functions it may call, a worker thread with a cancel
button, the manifest's `[[programs]]` table, the cache on disk and the replays' record of the module's hash.
