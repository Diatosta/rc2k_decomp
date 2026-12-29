//! What a look (a stage's preferences, a `.look` file) says of the cars' lights.

use crate::race::look::dword;

const LIGHTS_AT: usize = 0x6A0;
/// Whether the cars' lights are on by default in the look.
pub fn cars_lights(prefs: &[u8]) -> bool {
    dword(prefs, LIGHTS_AT) & 1 != 0
}
