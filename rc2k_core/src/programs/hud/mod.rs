//! A mod's HUD, the rules that need no screen: where a view's HUD units lie on the real screen
//! (`view`), what a checked draw list is as filled shapes and texts on it (`geometry`, `text`), when a list is
//! called for again (`timing`) and what the player chose for each piece (`options`) and which pieces of the game's own HUD a piece may replace (`replace`).
//!
//! The program never learns the real resolution. Each player's view (the whole screen, or a part of
//! a split screen) is a screen of its own `UNITS_HIGH` units high; its width follows the part's
//! shape inside the box the player chose for the HUD, so a piece anchored to the right edge stays
//! on it at any width.

pub mod geometry;
pub mod measure;
pub mod options;
pub mod replace;
pub mod text;
pub mod timing;
pub mod view;
