//! The game's menus and its screens' draw lists as Rust data: functions are the enums `ItemFn` and
//! `ScreenFn`, fonts are `MenuFont`. The data is in `tables_data.rs`.
//!
//! These tables are the one source of the menus and the lists: the game's crate keeps, per item,
//! only the fields that change in play (string id, font, `behind`, sprite, skip mark and highlight
//! font: `menu::menus_store::MenuItem`, starting as the table has them) and names a menu or list by
//! its number here.

pub use super::item_params::{EventStart, OptionSwitch, StageCounter, VolumeKind};
use super::navigation::Link;
pub use super::tables_data::{ItemFn, LISTS, MENUS, MenuFont, ScreenFn};
use crate::screens::menus::Behind;

/// A menu: its labels (texts that are not items) and its items.
#[derive(Debug)]
pub struct Menu {
    /// Whether anything names it (eight menus follow another's end mark and nothing refers
    /// to them).
    pub referenced: bool,
    /// Which of the label lists holds its labels as they change in play (None: no labels).
    pub label_list: Option<u8>,
    pub labels: &'static [MenuLabel],
    pub items: &'static [MenuItem],
}

/// A label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuLabel {
    pub x: i32,
    pub y: i32,
    pub font: MenuFont,
    pub string: u32,
}

/// What is drawn behind an item: a sprite by its number (and its palette), or for a button
/// one of the sprite lists (the button's look in each state).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemSprite {
    Sprite(u32),
    List(usize),
    /// No sprite.
    None,
}

/// An item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItem {
    pub x: i32,
    pub y: i32,
    pub width_or_text_x: i32,
    pub alignment_or_text_y: i32,
    /// The number that highlights and links name the item by.
    pub id: u32,
    /// The string id as the game starts; changed in play.
    pub string: u32,
    /// The font as the game starts; changed in play (`menu::disable_item` / `enable_item`).
    pub font: MenuFont,
    /// The item's backdrop as the game starts; changed in play.
    pub behind: Behind,
    pub sprites: ItemSprite,
    /// The items up, down, left and right of this one, by `id`.
    pub links: [Link; 4],
    /// What a key does on it: up, down, left, right.
    pub on_key: [ItemFn; 4],
    /// What choosing it does.
    pub action: ItemFn,
    /// Whether the moves up and down pass over the item as the game starts; changed in play.
    pub passed_over: bool,
    pub measuring_font: MenuFont,
    pub highlight_font: MenuFont,
    /// What `menu::run_item_action` hands the action: 1, or `STAYING_ACTION` for an action that
    /// leaves the screen as it is.
    pub action_value: u32,
    pub spaced: u32,
}

/// The `action_value` of an item whose action leaves the screen as it is: the loop goes on with the
/// next frame instead of setting the screen up again.
pub const STAYING_ACTION: u32 = 2;

/// A screen's list of functions, run in order (`menu::run_list`).
#[derive(Debug)]
pub struct DrawList {
    /// Whether anything names it (ten follow another's end mark and nothing refers to them).
    pub referenced: bool,
    pub functions: &'static [ScreenFn],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(MENUS.len(), 99);
        assert_eq!(MENUS.iter().map(|m| m.items.len()).sum::<usize>(), 622);
        assert_eq!(MENUS.iter().filter(|m| !m.referenced).count(), 8);
        assert_eq!(LISTS.len(), 305);
        assert_eq!(LISTS.iter().filter(|l| !l.referenced).count(), 10);
    }

    /// The FNV-1a hash of a text.
    fn digest(text: &str) -> u64 {
        crate::checksum::fnv1a(text.as_bytes())
    }

    /// The menus and the lists are as they were frozen: every field of every menu, label, item
    /// and list, by the hash of their debug text.
    #[test]
    fn tables_are_as_frozen() {
        let menus = digest(&format!("{MENUS:?}"));
        let lists = digest(&format!("{LISTS:?}"));
        assert_eq!(
            (menus, lists),
            (FROZEN_MENUS, FROZEN_LISTS),
            "{menus:#018x} {lists:#018x}"
        );
    }

    // The menus' hash changed with the typed fields (`Behind`, `Link`, `passed_over`: their debug
    // text differs; the list screens' page steps name what the screen is for); every item's words were compared with the numbers the table had before and
    // are the same. It changed again with the graphics page's added items (anisotropic filtering,
    // anti-aliasing and sharp scaling rows, the button to the page's second part) and the buttons
    // pages' default controls item. The lists' hash did not change. Then the arcade menu got six
    // more items, for the mods' rallies, and the options menu one, the mods' page. It changed again with
    // the video card row's keys (previous and next card), and again with the mods' six arcade items
    // taking Up and Down as the level choice's page steps. Then the rally modes menu got three
    // items, for the mods' programs' entries, before its way back. Then the car choice's name
    // button took `ChooseCar` (Enter takes the car, as `GoBack` does, unless a mod's picker is open
    // and the car may not be chosen) and its draw list `DrawCarNote` (nothing unless a picker is open). The advanced screen got a scene list of its own
    // (`DrawPageRing`, the ring of a mod's page carousel). Its "apply" item then became a mod page's
    // page selector too (left and right asked of `AdvancedScreen`). The lists' hash changed with
    // `DrawProgramScreen` at the end of the "leave?" question's draw list and as the welcome
    // screen's (empty before): a mod's program's question and picture screens (nothing unless
    // one is open). Then the rally modes menu's three items for the mods' entries became one
    // (`ModRallyMode`, the entry in front on the ring), the way back item 7 again, and the lists'
    // hash changed with `DrawProgramScreen` at the end of the rally modes', the single rally's
    // players' and the stage choice's draw lists (a program's ring, players and stage choice).
    // The advanced screen's turn button then became the mods' list's selector (left and right
    // asked of `AdvancedPart`). The lists' hash changed with `DrawProgramScreen` at the end of
    // the stage pages' (the next stage's and the service area's) and the itinerary's draw lists
    // (a program's stage page and itinerary), and again with it at the end of the overall rally
    // results' draw list (a program's results table), and again with it at the end of the stage
    // result's and the arcade's level end's draw lists (a program's result page and banner), and
    // again with it at the end of the players' results' draw lists, with points and without (a
    // program's players' results), and again with it at the end of the time trial's best times'
    // draw list (a program's best times), and again with it at the end of the overall best
    // scores' draw list (a program's best scores), and again with it in the single rally review's
    // draw list (a program's review). Then the arcade's six mod items became one (`ModArcade`,
    // the mods' level in front on the carousel, Left and Right turning through them), the way
    // back item 8, and its Up and Down lead nowhere. Then the four keyboard pages got a 12th
    // key, the names over the cars online. Then the graphics page's second part got the row of
    // the driver seen from inside. Then the two car choices got the row of categories (its text the
    // stage heading's buffer), left out unless the advanced page's switch is on.
    const FROZEN_MENUS: u64 = 0x92d8_5808_849e_74b6;
    const FROZEN_LISTS: u64 = 0x98dc_8453_7f04_e411;

    /// A list screen's page steps know what the screen is for: the menus whose items name a save
    /// step by saving, the others by loading.
    #[test]
    fn page_steps_follow_what_the_list_screen_is_for() {
        use crate::saves::auto_slots::ListUse;
        let mut seen = [0usize; 2];
        for menu in MENUS.iter() {
            let saves = menu.items.iter().any(|i| {
                matches!(
                    i.action,
                    ItemFn::BeginSavegameName | ItemFn::BeginReplayName
                )
            });
            let loads = menu
                .items
                .iter()
                .any(|i| matches!(i.action, ItemFn::LoadSavegame));
            for item in menu.items.iter() {
                for key in item.on_key {
                    if let ItemFn::SavegamePage { using, .. } | ItemFn::ReplayRange { using, .. } =
                        key
                    {
                        seen[usize::from(using == ListUse::Saving)] += 1;
                        if saves {
                            assert_eq!(using, ListUse::Saving);
                        }
                        if loads {
                            assert_eq!(using, ListUse::Loading);
                        }
                    }
                }
            }
        }
        // Two page steps (back, on) on each of the four list screens.
        assert_eq!(seen, [4, 4]);
    }

    /// The options menu: its items from advanced to back follow in both directions.
    #[test]
    fn the_options_menu_runs_advanced_save_code_mods_back() {
        let menu = MENUS
            .iter()
            .find(|m| m.items.iter().any(|i| i.action == ItemFn::SaveCodeLoop))
            .unwrap();
        let by = |action| menu.items.iter().find(|i| i.action == action).unwrap();
        let (advanced, save, mods, back) = (
            by(ItemFn::AdvancedLoop),
            by(ItemFn::SaveCodeLoop),
            by(ItemFn::ModsLoop),
            by(ItemFn::GoBack),
        );
        let to = |id| Link::To(id);
        assert_eq!(advanced.links[..2], [to(advanced.id - 1), to(save.id)]);
        assert_eq!(save.links[..2], [to(advanced.id), to(mods.id)]);
        assert_eq!(mods.links[..2], [to(save.id), to(back.id)]);
        assert_eq!(back.links[..2], [to(mods.id), to(1)]);
        assert_eq!(menu.items[0].links[0], to(back.id));
        // Items are named by their place in the menu (item `n` is the nth).
        assert_eq!([advanced.id, save.id, mods.id, back.id], [7, 8, 9, 10]);
        for (n, item) in menu.items.iter().enumerate() {
            assert_eq!(item.id as usize, n + 1);
            assert!(
                item.links[..2]
                    .iter()
                    .all(|&l| (1..=10).contains(&l.word()))
            );
        }
        // Up from an item is the one above it, down the one below, with the ends joined.
        for (n, item) in menu.items.iter().enumerate() {
            let len = menu.items.len();
            assert_eq!(item.links[0].word() as usize, (n + len - 1) % len + 1);
            assert_eq!(item.links[1].word() as usize, (n + 1) % len + 1);
        }
    }

    /// The marks the data uses, by count: what is behind the items' texts, the links that ask
    /// the item or lead nowhere, the items passed over and the one item without a sprite.
    #[test]
    fn the_items_marks_are_counted() {
        let items = || MENUS.iter().flat_map(|m| m.items);
        let behind = |b| items().filter(|i| i.behind == b).count();
        assert_eq!(behind(Behind::NothingEither), 278);
        assert_eq!(behind(Behind::RightButton), 177);
        assert_eq!(behind(Behind::Nothing), 159);
        assert_eq!(behind(Behind::CentredButton), 8);
        assert_eq!(behind(Behind::OwnButton) + behind(Behind::Sprite), 0);
        let links = |l| items().flat_map(|i| i.links).filter(|&k| k == l).count();
        // The rally modes menu's one item for the mods' entries and the arcade's one item for the
        // mods' levels lead nowhere up or down.
        // The advanced screen's turn button asks its left and right keys too (2 links).
        assert_eq!(links(Link::Ask), 288);
        assert_eq!(links(Link::None), 662);
        assert_eq!(items().filter(|i| i.passed_over).count(), 2);
        assert_eq!(items().filter(|i| i.sprites == ItemSprite::None).count(), 1);
    }

    #[test]
    fn the_advanced_pages_apply_item_is_reached_sideways_for_the_page_selector() {
        // The item between the turn button and "back" is a mod page's selector: its left and right
        // keys are asked of its function, and the cursor reaches it from both buttons.
        let page = MENUS.last().unwrap();
        let item = |id: u32| page.items.iter().find(|i| i.id == id).unwrap();
        let apply = item(0xe);
        assert_eq!(apply.action, ItemFn::ApplyAdvanced);
        assert_eq!(apply.links[2..], [Link::Ask, Link::Ask]);
        assert_eq!(apply.on_key[2], ItemFn::AdvancedScreen { up: false });
        assert_eq!(apply.on_key[3], ItemFn::AdvancedScreen { up: true });
        // The turn button above it is the mods' list's selector: the same keys, its own function.
        let turn = item(0xf);
        assert_eq!(turn.links[2..], [Link::Ask, Link::Ask]);
        assert_eq!(turn.on_key[2], ItemFn::AdvancedPart { up: false });
        assert_eq!(turn.on_key[3], ItemFn::AdvancedPart { up: true });
        assert_eq!(item(0xf).links[1], Link::To(0xe));
        assert_eq!(apply.links[0], Link::To(0xf));
        assert_eq!(apply.links[1], Link::To(0x1));
    }

    #[test]
    fn the_lists_of_all_are_whole() {
        let used_item: std::collections::HashSet<_> = MENUS
            .iter()
            .flat_map(|m| m.items)
            .flat_map(|i| i.on_key.into_iter().chain([i.action]))
            .collect();
        assert!(used_item.iter().all(|f| ItemFn::ALL.contains(f)));
        let used_screen: std::collections::HashSet<_> =
            LISTS.iter().flat_map(|l| l.functions).collect();
        assert!(used_screen.iter().all(|f| ScreenFn::ALL.contains(f)));
        assert_eq!(MenuFont::ALL.len(), 12);
    }
}
