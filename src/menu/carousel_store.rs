//! The menu carousel: the front end sets it up and turns it, the scene draws it and chooses its
//! pictures and textures. Plain fields behind one `RefCell` (the game's thread alone reads and
//! writes them, each borrow lasting one statement), owned by `Screens`.

use crate::memory::session::GameThread;
use crate::menu::lists_store::CarList;
use rc2k_core::menu::navigation::{Turn, Way};
use rc2k_core::scene::carousel::CarouselMenu;
use std::cell::{Ref, RefCell, RefMut};

/// How one entry of the carousel is shown when it is not one of its menu's own objects: an entry
/// a mod's program gave the rally modes menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryLook {
    /// A car on a menu of objects: it stands as the cars do on the car choice.
    Car {
        /// The car's number, for its pictures.
        number: u32,
    },
    /// A model a mod adds, turning in the place of an object (`menu::ring_models`).
    Model {
        /// The place of the model's pictures among the carousel's pictures.
        place: u32,
        /// The distance of the model's farthest point from its origin, in its own units.
        reach: u32,
    },
    /// No object is drawn: a flat picture stands at the entry's place (`menu::rally_mode_ring`).
    Picture,
}

/// The kinds of a carousel's entries, by entry: as many as were set, 0 for an entry past them (a list
/// of cars has as many entries as the mods in the menus make it).
#[derive(Clone, Debug, Default)]
pub struct EntryKinds(Vec<u32>);

impl EntryKinds {
    pub const fn new() -> Self {
        EntryKinds(Vec::new())
    }
}

impl std::ops::Index<usize> for EntryKinds {
    type Output = u32;
    fn index(&self, entry: usize) -> &u32 {
        self.0.get(entry).unwrap_or(&0)
    }
}

impl std::ops::IndexMut<usize> for EntryKinds {
    fn index_mut(&mut self, entry: usize) -> &mut u32 {
        if self.0.len() <= entry {
            self.0.resize(entry + 1, 0);
        }
        &mut self.0[entry]
    }
}

/// The menu carousel the front end keeps and the scene draws: the entry shown, the list, the
/// turn, the place of its entries, their kinds, and the menu's own numbers.
pub struct CarouselData {
    /// The kind of the entry being drawn.
    pub kind: u32,
    /// The menu's list of cars, none before one is set up; `Carousel::list`.
    pub entries: Option<CarList>,
    /// The way it turns: after right, after left, or at rest.
    pub direction: Way,
    /// The x spacing of the places.
    pub spacing: u32,
    /// The y of the places.
    pub y: u32,
    /// The z of the places.
    pub z: u32,
    /// The way forward (the front entry's step).
    pub forward: u32,
    /// The entries' kinds.
    pub kinds: EntryKinds,
    /// The menu whose carousel is up.
    pub menu: CarouselMenu,
    /// The entries.
    pub count: u32,
    /// The entry in front.
    pub front: u32,
    /// The turn's angle (0 after right, -1 after left).
    pub angle: u32,
    /// The clock at the last `menu::step_carousel`.
    pub last_clock: u32,
    /// The time since, held to 100.
    pub passed: u32,
    /// The carousel's pictures: four wanted, four shown, four held.
    pub pictures: CarouselPictures,
    /// The eight texture numbers of the carousel's menu (-1 none).
    pub textures: [u32; 8],
    /// The entries that are not shown as their menu's own objects are, by entry: none on every
    /// menu but the rally modes'. `scene::set_up_carousel` makes the list afresh.
    pub looks: Vec<(u32, EntryLook)>,
}

impl CarouselData {
    /// How the entry `entry` is shown, when not as its menu's own objects are.
    pub fn look_of(&self, entry: u32) -> Option<EntryLook> {
        self.looks
            .iter()
            .find(|(of, _)| *of == entry)
            .map(|(_, look)| *look)
    }

    /// The turn the carousel is in.
    pub fn turn(&self) -> Turn {
        Turn {
            count: self.count as i32,
            value: self.front as i32,
            way: self.direction,
            step: self.angle,
        }
    }

    /// `turn` kept as the carousel's turn.
    pub fn keep_turn(&mut self, turn: Turn) {
        self.front = turn.value as u32;
        self.direction = turn.way;
        self.angle = turn.step;
    }
}

/// The carousel's pictures: four wanted, four shown, four held.
pub struct CarouselPictures {
    /// The pictures wanted (`scene::draw_car_object`).
    pub wanted: [u32; 4],
    /// The pictures shown.
    pub shown: [u32; 4],
    /// The pictures held (`menu::clear_choice_marks` sets them to -1).
    pub held: [u32; 4],
}

/// The menu carousel.
pub struct Carousel(GameThread<RefCell<CarouselData>>);

impl Carousel {
    pub const fn new() -> Self {
        Carousel(GameThread::new(RefCell::new(CarouselData {
            kind: 0,
            entries: None,
            direction: Way::Still,
            spacing: 0,
            y: 0,
            z: 0,
            forward: 0,
            kinds: EntryKinds::new(),
            menu: CarouselMenu::MainMenu,
            count: 4,
            front: 3,
            angle: 0,
            last_clock: 0,
            passed: 0,
            pictures: CarouselPictures {
                wanted: [0; 4],
                shown: [0; 4],
                held: [0; 4],
            },
            textures: [0; 8],
            looks: Vec::new(),
        })))
    }

    /// The fields, for reading (one statement).
    pub fn read(&self) -> Ref<'_, CarouselData> {
        self.0.get().borrow()
    }

    /// The fields, for writing (one statement).
    pub fn write(&self) -> RefMut<'_, CarouselData> {
        self.0.get().borrow_mut()
    }

    /// The list the carousel shows, none before one is set up.
    pub fn list(&self) -> Option<CarList> {
        self.read().entries
    }

    pub fn set_list(&self, list: CarList) {
        self.write().entries = Some(list);
    }
}
