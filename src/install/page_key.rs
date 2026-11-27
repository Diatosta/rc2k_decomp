//! A key on the page's highlighted item (`rc2k_core::install::model::PageDef::key`), and what it
//! asks of the installer: the answer a key leaves the page with
//! is returned, the lack of room is ignored, the screenshot key takes a screenshot. Then the page's
//! own key, if the item took none.

use crate::errors::{BadInput, Refused};
use crate::install::page_state::FolderHost;
use rc2k_core::install::flow::{Answer, Page};
use rc2k_core::install::items::Key;
use rc2k_core::install::model::{self, Kind, PageDef};

pub(super) const PAST_ITEMS: BadInput = BadInput("an item past the items of a list");

/// The host of the folder field's keys, for the page's edit item (the folder's).
fn host(o: crate::owners::Owners<'static>, def: &PageDef) -> FolderHost {
    let most = def
        .items
        .iter()
        .find_map(|item| match &item.kind {
            Kind::Edit(edit) => Some(edit.most),
            _ => None,
        })
        .unwrap_or_default();
    FolderHost {
        so: o.string_owners(),
        gfx: o.gfx,
        most,
    }
}

/// What a key did to the page.
pub(super) struct Taken {
    /// The key did something.
    pub taken: bool,
    /// The page is left with this answer.
    pub leave: Option<Answer>,
}

/// The scan code `key` on item `highlight`.
pub(super) fn page_key(
    o: crate::owners::Owners<'static>,
    install: &'static crate::install::owner::Install,
    page: Page,
    def: &mut PageDef,
    highlight: usize,
    key: u8,
) -> Result<Taken, Refused> {
    if highlight >= def.items.len() {
        return Err(PAST_ITEMS.into());
    }
    let keyed = def.key(highlight, Key::Scan(key), &mut host(o, def))?;
    let mut leave = keyed.leave;
    if keyed.ignore_room {
        install.flags.ignore_room.set(true);
    }
    if keyed.other {
        crate::gfx::take_screenshot::take_screenshot_if_key(key, o)?;
    }
    let mut taken = keyed.taken;
    if !taken {
        // The page's own key, if the item took none.
        let answer = model::own_key(page, keyed.edit_ended);
        leave = answer.or(leave);
        taken = answer.is_some();
    }
    Ok(Taken { taken, leave })
}

/// The characters typed since the last frame go into the item `highlight` if it is an edit being
/// edited (as characters, not scan codes: the scan codes of printable keys are not read
/// meanwhile, see `input::typed_text`).
pub(super) fn type_into_edit(
    o: crate::owners::Owners<'static>,
    def: &mut PageDef,
    highlight: usize,
) -> Result<(), Refused> {
    let Some(item) = def.items.get(highlight) else {
        return Err(PAST_ITEMS.into());
    };
    if !matches!(&item.kind, Kind::Edit(edit) if edit.editing) {
        return Ok(());
    }
    let queued = crate::input::typed_text::take();
    for &c in &queued.chars {
        let mut host = host(o, def);
        def.key(highlight, Key::Typed(c), &mut host)?;
    }
    Ok(())
}
