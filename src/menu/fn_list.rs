//! A screen's function list by handle: the five list pointers
//! (the unread list .. the scene list, `menu::flow_store`) hold a `FnList`, and `menu::run_list`
//! and the frame callbacks walk its functions. The lists are the typed tables' (`LISTS`,
//! named by `menu::draw_lists_store`); a screen's list may start inside one (at its end
//! mark: the in-game options' `in_game_options_list.from(2)`), and the menus' last list
//! (the menus' last draw list, empty) is `FnList::Menus`.

use crate::errors::BadInput;
use rc2k_core::menu::tables::{LISTS, ScreenFn};
use std::cell::Cell;

/// A function list: its first function's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FnList {
    /// `LISTS[list]`'s functions from number `from` on.
    Draw { list: u16, from: u16 },
    /// `MenuLists.draw_list[0]`, the menus' last draw list (no functions).
    Menus,
}

impl FnList {
    /// The list `LISTS[list]` from its function `from` on.
    pub fn draw(list: u16, from: usize) -> FnList {
        assert!(from <= LISTS[list as usize].functions.len());
        FnList::Draw {
            list,
            from: from as u16,
        }
    }

    /// The list's functions from its first on, to the end mark that ends it.
    pub fn functions(self) -> &'static [ScreenFn] {
        match self {
            FnList::Draw { list, from } => &LISTS[list as usize].functions[from as usize..],
            FnList::Menus => &[],
        }
    }

    fn code(self) -> u32 {
        match self {
            FnList::Draw { list, from } => ((list as u32) << 16 | from as u32) + 1,
            FnList::Menus => MENUS_CODE,
        }
    }
}

/// The code of the menus' own list in a list pointer.
const MENUS_CODE: u32 = u32::MAX;

/// A list pointer: none (0, as the image starts) or a list.
pub struct ListCell(Cell<u32>);

impl ListCell {
    pub const fn new() -> Self {
        ListCell(Cell::new(0))
    }

    pub fn get(&self) -> Result<FnList, BadInput> {
        match self.0.get() {
            0 => Err(BadInput("a screen's function list not set")),
            MENUS_CODE => Ok(FnList::Menus),
            n => {
                let n = n - 1;
                Ok(FnList::Draw {
                    list: (n >> 16) as u16,
                    from: n as u16,
                })
            }
        }
    }

    pub fn set(&self, list: FnList) {
        self.0.set(list.code());
    }
}

impl Default for ListCell {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::draw_lists_store::DRAW_LISTS;

    #[test]
    fn lists_by_handle() {
        let l = DRAW_LISTS.in_game_options_list.from(2);
        assert!(l.functions().is_empty());
        assert_eq!(DRAW_LISTS.in_game_options_list.id().functions().len(), 2);
        let c = ListCell::new();
        assert!(c.get().is_err());
        c.set(l);
        assert_eq!(c.get().unwrap(), l);
        c.set(FnList::Menus);
        assert_eq!(c.get().unwrap(), FnList::Menus);
        assert!(FnList::Menus.functions().is_empty());
    }
}
