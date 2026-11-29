//! `scene::kind_is_hidden`: with `in_credits` not 0 or the run kind at 2, whether the object is of
//! kind 0x30 or 0x4E (false without either setting). Refuses an object past 0xFF while a setting is
//! on.

use crate::errors::Refused;
use crate::memory::session::DrawPlain;
use crate::race::owner_shared::RaceShared;
use crate::scene::object_tables_store::ObjectKinds;
use rc2k_core::menu::flow::RaceKind;

/// Whether the object is hidden.
pub fn kind_is_hidden(
    shared: &RaceShared,
    object: u32,
    kinds: &DrawPlain<ObjectKinds>,
) -> Result<(bool, u32), Refused> {
    // Logic: `rc2k_core::scene::kinds::kind_is_hidden`.
    let settings = rc2k_core::scene::kinds::HideSettings {
        switch: shared.work().in_credits != 0,
        arcade: shared.vars().run_kind == RaceKind::Arcade.word(),
    };
    Ok(rc2k_core::scene::kinds::kind_is_hidden(
        settings,
        object,
        |n| kinds.borrow().object_kind(n as u32),
    )?)
}
