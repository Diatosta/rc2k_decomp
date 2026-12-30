//! The car a view is seen from inside, with its driver left out (the graphics page's choice; off, the
//! car is drawn as the game draws it): the driver's groups of faces are not drawn and the steering
//! wheel turns as far as the player's own does.
//!
//! What a view needs is made on the game's thread before its drawing (`prepare`): the wheel's place
//! and its turn. Every frame has its own: a steering wheel is read when the frame is drawn, not when
//! the race last took a step. A car steered by anything but a steering wheel (a gamepad, keys, the
//! computer, a replay, another machine) turns its wheel as the car steers. Nothing but the drawing
//! reads any of it.
//!
//! The views from outside keep the driver, and so does a car with a model of its own, whose parts say
//! nothing of a driver or a steering wheel.

use crate::errors::{BadInput, Refused};
use crate::race::owner::Race;
use rc2k_core::race::cabin::{Cabin, EasedAngle, WheelTurn, cabin_of, steered_angle};
use rc2k_core::race::cars::DriverKind;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The player's choice.
static DRIVER_HIDDEN: AtomicBool = AtomicBool::new(false);

/// Whether the driver is left out of the car seen from inside.
pub fn driver_hidden() -> bool {
    DRIVER_HIDDEN.load(Relaxed)
}

pub fn set_driver_hidden(hidden: bool) {
    DRIVER_HIDDEN.store(hidden, Relaxed);
}

/// The view's car without its driver.
#[derive(Clone)]
struct Driverless {
    cabin: Cabin,
    turn: WheelTurn,
    /// The angle the wheel is seen at (radians, to the right positive).
    #[cfg(feature = "remote")]
    angle: f32,
}

/// A view's car seen from inside: empty while the driver is drawn.
pub struct CabinView {
    driverless: RefCell<Option<Driverless>>,
    /// Whether the body of that car is being drawn.
    inside: Cell<bool>,
    eased: Cell<EasedAngle>,
}

impl CabinView {
    pub const fn new() -> Self {
        Self {
            driverless: RefCell::new(None),
            inside: Cell::new(false),
            eased: Cell::new(EasedAngle::NEW),
        }
    }

    pub fn copy_from(&self, other: &Self) {
        self.driverless.replace(other.driverless.borrow().clone());
        self.inside.set(other.inside.get());
        self.eased.set(other.eased.get());
    }

    /// The groups of faces left out of the car the view is inside: its driver's.
    pub fn hidden_groups(&self) -> u32 {
        let driverless = self.driverless.borrow();
        driverless.as_ref().map_or(0, |car| car.cabin.driver)
    }

    /// The body of the car the view is inside is drawn from now on.
    pub fn enter_car(&self) {
        self.inside.set(true);
        #[cfg(feature = "remote")]
        if let Some(car) = self.driverless.borrow().as_ref() {
            DRAWN_ANGLE.store(car.angle.to_bits(), Relaxed);
        }
    }

    /// The car's body is drawn.
    pub fn leave_car(&self) {
        self.inside.set(false);
    }

    /// The turn of the wheel of the object being drawn, when it is that car's body.
    pub fn wheel(&self) -> Option<WheelTurn> {
        if !self.inside.get() {
            return None;
        }
        self.driverless
            .borrow()
            .as_ref()
            .map(|car| car.turn.clone())
    }
}

/// The angle a wheel was last drawn at, for the test driver (an `f32`'s bits, radians).
#[cfg(feature = "remote")]
static DRAWN_ANGLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The angle a steering wheel was last drawn at with its driver left out, in radians to the right.
#[cfg(feature = "remote")]
pub fn drawn_angle() -> f32 {
    f32::from_bits(DRAWN_ANGLE.load(Relaxed))
}

/// What the wheels are read from.
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub race: &'a Race,
    pub scene: &'a crate::scene::owner::Scene,
    pub system: &'a crate::system::owner::System,
    pub input: &'a crate::input::owner::Input,
    pub net: &'a crate::net::owner::Net,
}

/// The `views` views of the frame about to be drawn made ready (on the game's thread).
pub fn prepare(o: Sources<'_>, views: u32) -> Result<(), Refused> {
    for n in 0..crate::race::view_scratch::PART_SLOTS {
        let slot = &o.scene.scratch.main_view(n).cabin;
        let driverless = if driver_hidden() && (n as u32) < views {
            driverless(o, n, slot)?
        } else {
            None
        };
        slot.driverless.replace(driverless);
    }
    Ok(())
}

/// View `n`'s car without its driver; none for a car with no inside or a model of its own.
fn driverless(o: Sources<'_>, n: usize, slot: &CabinView) -> Result<Option<Driverless>, Refused> {
    let race = o.race;
    let number = race.shared.view().drawn_view_car(n as u32)?;
    if !race.shared.work().has_car_block(number as usize) {
        return Ok(None);
    }
    let block = race.shared.work().block_number(number as usize)?;
    let (kind, steering, driver) = {
        let car = race.frame.cars.car(block)?;
        (car.car_kind, car.steer_angle_visual as i32, car.driver_kind)
    };
    if crate::race::active_cars::own_model_of(kind).is_some() {
        return Ok(None);
    }
    let Some(cabin) = cabin_of(crate::race::active_cars::shape_of(kind)) else {
        return Ok(None);
    };
    let now = crate::clock::tick_count::tick_count(&o.system.session.picture_clock).get();
    let mut eased = slot.eased.get();
    let angle = match own_wheel(o, number, driver) {
        Some(Some(angle)) => eased.at(angle, now),
        // Just being read by the input thread: as it was a frame ago.
        Some(None) => eased.shown().unwrap_or(0.0),
        None => eased.towards(steered_angle(steering), now),
    };
    slot.eased.set(eased);
    let object = body_object(number);
    let hub = cabin.hub(crate::physics::figures::GROUND_DROP);
    let stands_at = turned_by_the_game(race, object, cabin.wheel)?;
    let points = wheel_points(race, o.scene, object, cabin.wheel)?;
    Ok(Some(Driverless {
        cabin,
        turn: WheelTurn::new(hub, angle - stands_at, points),
        #[cfg(feature = "remote")]
        angle,
    }))
}

/// The angle of the steering wheel in the hands of the player who drives car `number`; none when the
/// car is driven by anything else, `Some(None)` when it cannot be read just now.
fn own_wheel(o: Sources<'_>, number: u32, driver: DriverKind) -> Option<Option<f32>> {
    let replayed = rc2k_core::drive::replay_frames::plays_inputs(o.race.course.replay_mode());
    if replayed || driver != DriverKind::Player || crate::drive::pilot::on() {
        return None;
    }
    let device = crate::drive::car_input_words::device_of(o.race, o.net, number)?;
    crate::input::profiles::race_wheel_angle(o.input, device as usize)
}

/// The object of car `number`'s body.
fn body_object(number: u32) -> usize {
    (number.wrapping_mul(0x14).wrapping_add(0x50) & 0xFF) as usize
}

/// How far (radians) the game itself has turned the wheel's points of car body `object`: a little, with
/// the steering, on the one car the windscreen's effects are made for.
fn turned_by_the_game(race: &Race, object: usize, wheel: u32) -> Result<f32, Refused> {
    let effects = race.effects.get();
    if race.effects_settings().first_object as usize != object {
        return Ok(0.0);
    }
    Ok(crate::effects::wheel_turned(effects, wheel)?.unwrap_or(0.0))
}

/// The places in the points' memory of the points of group `wheel` of car body `object`, in order.
fn wheel_points(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    object: usize,
    wheel: u32,
) -> Result<Arc<[u32]>, Refused> {
    /// A face's group is the low five bits of this byte of it; its points follow the header, the
    /// point's number the first word of each.
    const GROUP_BYTE: u32 = 7;
    const GROUP_BITS: u8 = 0x1F;
    const POINTS: u32 = 0x10;
    const POINT_LEN: u32 = 0x10;
    /// The bytes of a point in the points' memory.
    const PLACE_LEN: u32 = 12;
    let (first, count) = {
        let slots = scene.objects.slots.borrow();
        (slots.first_face[object], slots.face_counts[object])
    };
    let end = first
        .checked_add(count)
        .filter(|&end| end <= crate::scene::objects::FACES)
        .ok_or(BadInput("a car's faces past the faces"))?;
    let table = race.course.lists.borrow().object_points;
    let faces = &race.course.stage.object_faces;
    let numbers = race.shared.buffers.faces.borrow();
    let mut places = Vec::new();
    for &face in &numbers.faces[first as usize..end as usize] {
        if u32::from(faces.byte(face + GROUP_BYTE)? & GROUP_BITS) != wheel {
            continue;
        }
        for k in 0..faces.word(face)? {
            let number = faces.word(face + POINTS + POINT_LEN * k)?;
            places.push(number.wrapping_mul(PLACE_LEN).wrapping_add(table));
        }
    }
    places.sort_unstable();
    places.dedup();
    Ok(places.into())
}
