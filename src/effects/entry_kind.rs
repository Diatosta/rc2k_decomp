//! The kinds of the ring's entries (`Entry::kind`): which emitter made the entry, and so how
//! `run_ring` steps and draws it.

/// Rolling dust, from a wheel (`emit_rolling_dust`).
pub const ROLLING_DUST: u32 = 1;
/// Spray from a slipping wheel (`emit_slip_spray`).
pub const SLIP_SPRAY: u32 = 5;
/// A wheel's dust cloud (`emit_wheel_dust_cloud`).
pub const WHEEL_DUST_CLOUD: u32 = 6;
/// Snow thrown by a slipping wheel (`emit_slip_snow_cloud`).
pub const SLIP_SNOW_CLOUD: u32 = 0xB;
/// The thin smoke behind the exhaust (`emit_exhaust_smoke`).
pub const EXHAUST_SMOKE: u32 = 0xD;
/// The second half of a wheel's grit burst (`emit_wheel_grit_bursts`).
pub const GRIT_BURST_SECOND: u32 = 0x10;
/// The first half of a wheel's grit burst.
pub const GRIT_BURST_FIRST: u32 = 0x11;
/// A streak, from a body contact (`emit_body_contact_particles`).
pub const STREAK: u32 = 0x12;
/// The first twin particle (`emit_twin_particle_first`).
pub const TWIN_FIRST: u32 = 0x13;
/// Rolling dust at the rated size (`emit_rolling_particles_rated`).
pub const ROLLING_RATED: u32 = 0x15;
/// The second twin particle (`emit_twin_particle_second`).
pub const TWIN_SECOND: u32 = 0x16;
