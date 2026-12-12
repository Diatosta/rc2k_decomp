//! The damage HUD: a top-down car at the bottom left, above the rev dial. Each part is coloured
//! from green (whole) through yellow to red (gone) by the car's damage gauges, with a short label
//! and the figure for the main parts. One list for the viewed car, valid until a damage gauge
//! changes, so the game calls this a few times a race, not every frame.
#![deny(unsafe_code)]

mod layout;
#[cfg(target_arch = "wasm32")]
mod program;
