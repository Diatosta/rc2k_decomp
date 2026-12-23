//! The connected mod's golden tests (`mods/connected`, built from `tools/programs/connected_*`).
//! They live with the mod and are compiled into the game's test build because they drive the
//! game's own program host (the interpreter, the course build, the game's files); the game's code
//! itself holds no expectation about this mod. Most need a game install and the built programs,
//! so they are ignored (the environment each takes is in its file's header).

mod connected_documents;
mod connected_golden;
mod connected_joins_golden;
mod connected_maps;
mod connected_overlay;
mod connected_route_bar;
mod connected_twins;
mod engines_alike;
