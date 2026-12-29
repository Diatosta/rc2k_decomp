//! The wall and road presets a mod ships (`presets.toml` in the mod), which the stage editor lists
//! under the mod's name beside the ready-made ones and the player's own. The file's presets are
//! written as the player's files write theirs (`wall_preset`, `road_preset`), with a heading of each
//! kind:
//!
//! ```toml
//! format = 1
//!
//! [[wall]]
//! name = "Mod hedge"
//! make = "fence"
//! spacing = 8000
//!
//! [[wall.layer]]
//! height = 1500
//! columns = [{ texture = "added:mymod/hedge" }]
//!
//! [[stream]]
//! name = "Mod brook"
//! water = [{ texture = "added:mymod/water" }]
//! bed = [{ texture = "added:mymod/water" }]
//! banks = [{ texture = "added:mymod/moss" }, { texture = "game:5824" }]
//!
//! [[road]]
//! name = "Mod gravel"
//! pictures = [{ texture = "added:mymod/gravel1" }, { texture = "added:mymod/gravel2" }]
//! ```
//!
//! A mod is not trusted: the file is read within its limits (its size, the presets of each kind) and
//! one preset that cannot be laid refuses the whole file, with the reason.

/// The file's name in a mod's folder.
pub const FILE: &str = "presets.toml";
