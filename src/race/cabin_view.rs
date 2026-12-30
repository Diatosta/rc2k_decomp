//! The insides of the cars as a view draws them: the steering wheel and the driver's arms where the
//! wheel's turn puts them, and the car the view is inside with its driver left out (the graphics page's
//! choice; off, a car of the game is drawn as the game draws it).
//!
//! With its driver left out, a car's groups of faces that are the driver are not drawn and the steering
//! wheel turns as far as the player's own does. How far is found on the game's thread before the view's
//! drawing (`prepare`), for every frame: a steering wheel is read when the frame is drawn, not when the
//! race last took a step. A car steered by anything but a steering wheel (a gamepad, keys, the computer,
//! a replay, another machine) turns its wheel as the car steers.
//!
//! The views from outside keep the driver. A car of the game turns its wheel and bends its arms itself
//! (`effects::run_splines`). A car with a model of its own whose file says where they are
//! (`car_cabin`) has them turned and bent here, as much, in every view near enough to show them; one
//! whose file does not is drawn as it is.
//!
//! What moves is worked out as each car's body is drawn (`enter_car`) and kept with that view, so no two
//! cars and no two views share any of it. Nothing but the drawing reads it.

use crate::errors::{BadInput, Refused};
use crate::race::owner::Race;
use crate::race::view_scratch::DrawCtx;
use rc2k_core::race::cabin::{
    ArmBend, EasedAngle, Hub, PartMove, WheelTurn, cabin_of, held_angle, steered_angle,
};
use rc2k_core::race::car_model::{OwnModel, Role, groups_of};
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

/// A steering wheel in a car's points: its group of faces and where it turns.
#[derive(Clone, Copy)]
struct CabinWheel {
    group: u32,
    hub: Hub,
}

/// The view's car without its driver.
#[derive(Clone, Copy)]
struct Driverless {
    /// The driver's groups, as a mask.
    driver: u32,
    /// The wheel and how far it turns from where its points are; none for a car whose own model has a
    /// driver and no wheel.
    wheel: Option<(CabinWheel, WheelTurn)>,
    /// The angle the wheel is seen at (radians, to the right positive).
    #[cfg(feature = "remote")]
    angle: f32,
}

/// A part of the car being drawn whose points are moved, and their places in the points' memory, in order.
pub struct MovedPart {
    pub how: PartMove,
    pub places: Vec<u32>,
}

/// A view's cars' insides.
pub struct CabinView {
    /// The car the view is inside: empty while its driver is drawn.
    driverless: Cell<Option<Driverless>>,
    /// The moved parts of the car body being drawn, if it has any.
    moved: RefCell<Option<Arc<[MovedPart]>>>,
    eased: Cell<EasedAngle>,
}

impl CabinView {
    pub const fn new() -> Self {
        Self {
            driverless: Cell::new(None),
            moved: RefCell::new(None),
            eased: Cell::new(EasedAngle::NEW),
        }
    }

    pub fn copy_from(&self, other: &Self) {
        self.driverless.set(other.driverless.get());
        self.moved.replace(other.moved.borrow().clone());
        self.eased.set(other.eased.get());
    }

    /// The groups of faces left out of the car the view is inside: its driver's.
    pub fn hidden_groups(&self) -> u32 {
        self.driverless.get().map_or(0, |car| car.driver)
    }

    /// The body of car `car` is drawn from now on, the groups `shown` of its faces; `sits_in`: the view
    /// is inside it.
    pub fn enter_car(
        &self,
        ctx: &DrawCtx<'_>,
        car: usize,
        sits_in: bool,
        shown: u32,
    ) -> Result<(), Refused> {
        let parts = match self.driverless.get().filter(|_| sits_in) {
            Some(driverless) => {
                #[cfg(feature = "remote")]
                DRAWN_ANGLE.store(driverless.angle.to_bits(), Relaxed);
                let wheel = driverless.wheel.into_iter();
                wheel
                    .map(|(wheel, turn)| (wheel.group, PartMove::Wheel(turn)))
                    .collect()
            }
            None => {
                let car = ctx.reads.frame_cars.car(car)?;
                let own = crate::race::active_cars::own_model_of(car.car_kind);
                own.map_or_else(Vec::new, |own| {
                    held_parts(&own, car.steer_angle_visual as i32)
                })
            }
        };
        let seen = parts
            .into_iter()
            .filter(|(group, _)| shown >> group & 1 != 0);
        let moved = seen
            .map(|(group, how)| {
                let places = group_places(ctx, group)?;
                Ok(MovedPart { how, places })
            })
            .collect::<Result<Vec<_>, Refused>>()?;
        self.moved
            .replace((!moved.is_empty()).then(|| moved.into()));
        Ok(())
    }

    /// The car's body is drawn.
    pub fn leave_car(&self) {
        self.moved.replace(None);
    }

    /// The parts of the object being drawn whose points are moved: none but in a car's body.
    pub fn moved_parts(&self) -> Option<Arc<[MovedPart]>> {
        self.moved.borrow().clone()
    }
}

/// The steering wheel of a car's own model, if it has one.
fn own_wheel_of(own: &OwnModel) -> Option<CabinWheel> {
    let wheel = own.cabin?.steering_wheel?;
    Some(CabinWheel {
        group: Role::SteeringWheel.group(),
        hub: wheel.hub(crate::physics::figures::GROUND_DROP),
    })
}

/// The groups of a car's own model that move with its driver seen, the car steering by `steering`: the
/// wheel, and the arms that hold it.
fn held_parts(own: &OwnModel, steering: i32) -> Vec<(u32, PartMove)> {
    let (Some(cabin), Some(wheel)) = (own.cabin, own_wheel_of(own)) else {
        return Vec::new();
    };
    let turn = WheelTurn::new(wheel.hub, held_angle(steering));
    let arms = cabin.given_arms().map(|(role, arm)| {
        let reach = arm.reach(crate::physics::figures::GROUND_DROP);
        (role.group(), PartMove::Arm(ArmBend::new(reach, turn)))
    });
    std::iter::once((wheel.group, PartMove::Wheel(turn)))
        .chain(arms)
        .collect()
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

/// View `n`'s car without its driver; none for a car with no inside and for a model of its own that has
/// neither a steering wheel nor a driver.
fn driverless(o: Sources<'_>, n: usize, slot: &CabinView) -> Result<Option<Driverless>, Refused> {
    let race = o.race;
    let number = race.shared.view().drawn_view_car(n as u32)?;
    if !race.shared.work().has_car_block(number as usize) {
        return Ok(None);
    }
    let block = race.shared.work().block_number(number as usize)?;
    let (kind, steering, player) = {
        let car = race.frame.cars.car(block)?;
        (car.car_kind, car.steer_angle_visual as i32, car.driver_kind)
    };
    let (driver, wheel, stands_at) = match crate::race::active_cars::own_model_of(kind) {
        Some(own) if own.cabin.is_none() => return Ok(None),
        Some(own) => (groups_of(&Role::DRIVER), own_wheel_of(&own), 0.0),
        None => {
            let Some(cabin) = cabin_of(crate::race::active_cars::shape_of(kind)) else {
                return Ok(None);
            };
            let wheel = CabinWheel {
                group: cabin.wheel,
                hub: cabin.hub(crate::physics::figures::GROUND_DROP),
            };
            let stands_at = turned_by_the_game(race, body_object(number), cabin.wheel)?;
            (cabin.driver, Some(wheel), stands_at)
        }
    };
    let now = crate::clock::tick_count::tick_count(&o.system.session.picture_clock).get();
    let mut eased = slot.eased.get();
    let angle = match own_wheel(o, number, player) {
        Some(Some(angle)) => eased.at(angle, now),
        // Just being read by the input thread: as it was a frame ago.
        Some(None) => eased.shown().unwrap_or(0.0),
        None => eased.towards(steered_angle(steering), now),
    };
    slot.eased.set(eased);
    Ok(Some(Driverless {
        driver,
        wheel: wheel.map(|wheel| (wheel, WheelTurn::new(wheel.hub, angle - stands_at))),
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

/// The places in the points' memory of the points of group `group` of the object being drawn, in order.
fn group_places(ctx: &DrawCtx<'_>, group: u32) -> Result<Vec<u32>, Refused> {
    /// A face's group is the low five bits of this byte of it; its points follow the header, the
    /// point's number the first word of each.
    const GROUP_BYTE: u32 = 7;
    const GROUP_BITS: u8 = 0x1F;
    const POINTS: u32 = 0x10;
    const POINT_LEN: u32 = 0x10;
    /// The bytes of a point in the points' memory.
    const PLACE_LEN: u32 = 12;
    let object = ctx.view.cars.borrow().object_number as usize;
    let slots = ctx.reads.object_slots;
    let (first, count) = (slots.first_face(object), slots.face_count(object));
    let end = first
        .checked_add(count)
        .filter(|&end| end <= crate::scene::objects::FACES)
        .ok_or(BadInput("a car's faces past the faces"))?;
    let table = ctx.reads.course_lists.object_points();
    let faces = &ctx.reads.stage.object_faces;
    let mut places = Vec::new();
    ctx.reads.faces.read(|numbers| -> Result<(), BadInput> {
        for &face in &numbers.faces[first as usize..end as usize] {
            if u32::from(faces.byte(face + GROUP_BYTE)? & GROUP_BITS) != group {
                continue;
            }
            for k in 0..faces.word(face)? {
                let number = faces.word(face + POINTS + POINT_LEN * k)?;
                places.push(number.wrapping_mul(PLACE_LEN).wrapping_add(table));
            }
        }
        Ok(())
    })?;
    places.sort_unstable();
    places.dedup();
    Ok(places)
}
