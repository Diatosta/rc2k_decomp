//! A car with a model of its own: the `[model]` section of a new car's file (`cars/<id>.toml`) or of
//! a change to a car (`cars/<NN>.toml`, `cars/<mod>/<car>.toml`), the checks of the model files it
//! names, and the figures the game's tables get from it.
//!
//! ```toml
//! [car]
//! name = "Box Racer"
//! model = 3                      # the base car: sounds, mud-less spec, lights' places, menu backgrounds
//!
//! [model]
//! body = "box_body"              # models of the mod's assets.toml (a bare name is the mod's own)
//! dented = "box_dent"            # optional: the body with its points moved (same points and faces)
//! hull = "box_hull"              # the collision points, 2 to 55, none below 0.14 m
//! pictures = ["box_0", "box_1", "box_2", "box_3", "box_4", "box_5", "box_6", "box_7"]   # exactly 8
//!
//! [model.wheels]                 # metres
//! track = 0.8                    # the wheels' distance from the middle, sideways
//! front = 1.3                    # the front axle ahead of the middle
//! rear = 1.3                     # the rear axle behind it
//! height = 0.3                   # the wheel's centre above the ground
//!
//! [model.views]                  # optional, metres (x sideways, y above the ground, z forward)
//! driver_eye = [-0.37, 1.08, -0.2]
//! interior_eye = [0.0, 1.1, -0.1]
//! bonnet_eye = [0.0, 1.2, 0.35]
//! bumper_eye = [0.0, 0.55, 1.75]
//!
//! [model.lights]                 # optional, metres as above: the right one of each pair
//! head = [0.55, 0.62, 1.9]       # also spot_1, spot_2, spot_3, brake, brake_middle, tail, reverse, fog
//!
//! [model.gravel_pictures]        # optional: a picture above -> the one in its place on gravel and snow tyres
//! box_1 = "box_1_gravel"
//! ```
//!
//! Also optional: `exhaust = [x, y, z]` in `[model]`, where the exhaust's smoke and flames come out
//! (metres as above), `rev_display = 1000`, the revs from one look of the dashboard's rev display to
//! the next (left out: what the base car's shows), `[model.windscreen]` (`car_windscreen`) and
//! `[model.cabin]` (`car_cabin`).
//!
//! The parts of the car are told by the group of the faces (the low five bits of a face's byte +7),
//! in one numbering for every model (`Role`). A face names its picture by place 0 to 7 in the car's
//! `pictures` (or a picture of the game by its number, 1000 and up); the game puts the numbers in when
//! it reads the file (`patch_pictures`).
//!
//! A face may be one look of a thing that changes on the car (its race number, a lamp, a cracked
//! window): its variant says which thing, its look when it is drawn (`looks_of`).

use super::car_cabin::{CabinSpec, RawCabin};
use super::car_windscreen::{RawWindscreen, Windscreen};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The pictures a car has.
pub const PICTURES: usize = 8;
/// The most collision points the game keeps for a car (its tables hold 0x40, two of them made from the rest).
const MOST_GAME_POINTS: usize = 62;
/// The points the game adds to a car's hull (`add_contact_points`): the four wheels' contact points and three
/// clearance points.
pub const ADDED_HULL_POINTS: usize = 7;
/// The most collision points a hull has.
pub const MOST_HULL_POINTS: usize = MOST_GAME_POINTS - ADDED_HULL_POINTS;
/// The height of the added clearance points, and the lowest a hull's point may be, in metres. The game reads
/// the four lowest points of a car as its wheels' contact points and the seventh lowest as the height the
/// springs are set from, as the game's own hulls make them (about 0.14 m).
pub const HULL_FLOOR_M: f64 = 0.14;
/// The fewest collision points (the game reads two as the front and rear pairs).
pub const LEAST_HULL_POINTS: usize = 2;
/// A group no face has (the game's "no group" word).
pub const NO_GROUP: u32 = 0xFFFF_FFFF;
/// The highest group number a face of a model may have: 31 is the game's "no group" cell.
pub const LAST_GROUP: u32 = 30;
/// How far from its axle a wheel's group may have its centre, in metres.
pub const WHEEL_SLACK: f64 = 0.25;
/// The game's pictures begin here: a face's picture from 8 up to this is refused.
const GAME_PICTURES: u32 = 1000;
/// The pictures' numbers end here (a texture's place is below 4000).
const PICTURES_END: u32 = 4000;
/// 1/65536 of a metre: the files' and the tables' unit.
const UNIT: f64 = 65536.0;
/// The side of the wheel track the game's axle value leaves out, in millimetres.
const TRACK_OFFSET_MM: i32 = 195;

/// What a group of faces is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The shell: whatever stays on the car.
    Body,
    /// Seats, dashboard: drawn only near and from inside.
    Interior,
    /// The glass, drawn see-through.
    Windows,
    WheelFrontLeft,
    WheelFrontRight,
    WheelRearLeft,
    WheelRearRight,
    FrontBumper,
    Bonnet,
    RearBumper,
    Spoiler,
    /// The night lamps on the bonnet: drawn, and able to come off, only where it is night.
    Lamps,
    MirrorA,
    MirrorB,
    /// The wipers as the outside views show them.
    WiperRight,
    WiperLeft,
    /// The wipers as the driver's and the interior view show them, in place of the other two: in the rain
    /// and the snow they sweep the windscreen.
    InsideWiperA,
    InsideWiperB,
    /// What only the views from outside and from the bonnet show: from the seats it would be in the way.
    Outside,
    /// The steering wheel, which turns as the car steers. This one and the three after it are parts only
    /// of a car whose file has `[model.cabin]` (`car_cabin`).
    SteeringWheel,
    /// The driver's body and head, left out of the views from inside with the arms by the player's choice.
    Driver,
    /// The driver's arms, each with its hand, which holds the wheel.
    DriverArmLeft,
    DriverArmRight,
}

impl Role {
    pub const ALL: [Role; 23] = [
        Role::Body,
        Role::Interior,
        Role::Windows,
        Role::WheelFrontLeft,
        Role::WheelFrontRight,
        Role::WheelRearLeft,
        Role::WheelRearRight,
        Role::FrontBumper,
        Role::Bonnet,
        Role::RearBumper,
        Role::Spoiler,
        Role::Lamps,
        Role::MirrorA,
        Role::MirrorB,
        Role::WiperRight,
        Role::WiperLeft,
        Role::InsideWiperA,
        Role::InsideWiperB,
        Role::Outside,
        Role::SteeringWheel,
        Role::Driver,
        Role::DriverArmLeft,
        Role::DriverArmRight,
    ];

    /// The driver.
    pub const DRIVER: [Role; 3] = [Role::Driver, Role::DriverArmLeft, Role::DriverArmRight];

    /// The group number of the role's faces: the role's place in `ALL`.
    pub fn group(self) -> u32 {
        Role::ALL.iter().position(|&r| r == self).unwrap_or(0) as u32
    }

    /// The name the exporter and the wiki use.
    pub fn name(self) -> &'static str {
        match self {
            Role::Body => "body",
            Role::Interior => "interior",
            Role::Windows => "windows",
            Role::WheelFrontLeft => "wheel_fl",
            Role::WheelFrontRight => "wheel_fr",
            Role::WheelRearLeft => "wheel_rl",
            Role::WheelRearRight => "wheel_rr",
            Role::FrontBumper => "front_bumper",
            Role::Bonnet => "bonnet",
            Role::RearBumper => "rear_bumper",
            Role::Spoiler => "spoiler",
            Role::Lamps => "lamps",
            Role::MirrorA => "mirror_a",
            Role::MirrorB => "mirror_b",
            Role::WiperRight => "wiper_right",
            Role::WiperLeft => "wiper_left",
            Role::InsideWiperA => "inside_wiper_a",
            Role::InsideWiperB => "inside_wiper_b",
            Role::Outside => "outside",
            Role::SteeringWheel => "steering_wheel",
            Role::Driver => "driver",
            Role::DriverArmLeft => "driver_arm_left",
            Role::DriverArmRight => "driver_arm_right",
        }
    }

    /// Whether a model must have faces of the role.
    pub fn required(self) -> bool {
        matches!(
            self,
            Role::Body
                | Role::WheelFrontLeft
                | Role::WheelFrontRight
                | Role::WheelRearLeft
                | Role::WheelRearRight
        )
    }
}

/// The wheels' places, in metres.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wheels {
    /// Each wheel's distance from the middle, sideways.
    pub track: f64,
    /// The front axle's place ahead of the middle.
    pub front: f64,
    /// The rear axle's place behind the middle.
    pub rear: f64,
    /// The wheels' centres above the ground.
    pub height: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawModel {
    body: String,
    dented: Option<String>,
    hull: String,
    pictures: Vec<String>,
    #[serde(default)]
    gravel_pictures: BTreeMap<String, String>,
    wheels: Wheels,
    #[serde(default)]
    views: Views,
    lights: Option<RawLights>,
    exhaust: Option<[f64; 3]>,
    rev_display: Option<u32>,
    windscreen: Option<RawWindscreen>,
    cabin: Option<RawCabin>,
}

/// The revs a step of a car's own rev display may have: at least what one picture of the game's has.
const REV_STEPS: std::ops::RangeInclusive<u32> = 250..=5000;
/// The last look a rev display can have (the first is 0).
const LAST_REV_LOOK: u32 = 35;

/// The look of a rev display with a look every `step` revs, at `revs`.
pub fn rev_look(step: u32, revs: i32) -> u32 {
    (revs.max(0) as u32 / step.max(1)).min(LAST_REV_LOOK)
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Views {
    driver_eye: Option<[f64; 3]>,
    interior_eye: Option<[f64; 3]>,
    bonnet_eye: Option<[f64; 3]>,
    bumper_eye: Option<[f64; 3]>,
}

/// Where a car's lights glow from, each optional: a light not named has no glow.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLights {
    head: Option<[f64; 3]>,
    spot_1: Option<[f64; 3]>,
    spot_2: Option<[f64; 3]>,
    spot_3: Option<[f64; 3]>,
    brake: Option<[f64; 3]>,
    brake_middle: Option<[f64; 3]>,
    tail: Option<[f64; 3]>,
    reverse: Option<[f64; 3]>,
    fog: Option<[f64; 3]>,
}

/// The lights a car's record has places for, in its order: the head lamp, the three spot lamps of a
/// night stage, the brake lamp, the middle brake lamp, the tail, the reversing and the rear fog lamp.
/// All but the middle one are pairs, given by the right one.
pub const LIGHTS: usize = 9;
/// The middle brake lamp's place among the lights. The game draws it as the left one of a pair.
const BRAKE_MIDDLE: usize = 5;

impl RawLights {
    fn places(&self) -> [Option<[f64; 3]>; LIGHTS] {
        [
            self.head,
            self.spot_1,
            self.spot_2,
            self.spot_3,
            self.brake,
            self.brake_middle,
            self.tail,
            self.reverse,
            self.fog,
        ]
    }
}

/// The `[model]` of a new car: the names it gives, checked in themselves. Places are kept in whole
/// millimetres.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModelSpec {
    pub body: String,
    pub dented: Option<String>,
    pub hull: String,
    pub pictures: Vec<String>,
    /// Of `pictures`, those with another in their place while the car is on gravel or snow tyres.
    pub gravel_pictures: BTreeMap<String, String>,
    /// The track, front axle, rear axle and wheel height.
    pub wheels_mm: [i32; 4],
    pub driver_eye_mm: Option<[i32; 3]>,
    pub interior_eye_mm: Option<[i32; 3]>,
    pub bonnet_eye_mm: Option<[i32; 3]>,
    pub bumper_eye_mm: Option<[i32; 3]>,
    /// The lights' places, all 0 for a light the car does not have; `None`: the base car's lights.
    pub lights_mm: Option<[[i32; 3]; LIGHTS]>,
    /// Where the exhaust ends; `None`: at the base car's.
    pub exhaust_mm: Option<[i32; 3]>,
    /// The revs from one look of the rev display to the next; `None`: as the base car's shows them.
    pub rev_display: Option<u32>,
    /// The windscreen; `None`: the base car's.
    pub windscreen: Option<Windscreen>,
    /// The steering wheel and the driver; `None`: the car has none of its own.
    pub cabin: Option<CabinSpec>,
}

/// The id of the asset a car's file names: `name` when it names another mod's (`mod/name`), else
/// the mod's own.
pub fn asset_id(mod_id: &crate::mods::id::ModId, name: &str) -> String {
    if name.contains('/') {
        name.to_owned()
    } else {
        format!("{mod_id}/{name}")
    }
}

impl ModelSpec {
    /// The ids of the assets the model is made of, for a car of the mod `mod_id`: the body, its dented
    /// twin, the hull and the pictures, those for gravel tyres too.
    pub fn asset_ids(&self, mod_id: &crate::mods::id::ModId) -> Vec<String> {
        let models = [Some(&self.body), self.dented.as_ref(), Some(&self.hull)];
        let names = models.into_iter().flatten().chain(self.all_pictures());
        names.map(|name| asset_id(mod_id, name)).collect()
    }

    /// The names of all the pictures the car may wear: its eight, then those for gravel tyres.
    pub fn all_pictures(&self) -> impl Iterator<Item = &String> {
        self.pictures.iter().chain(self.gravel_pictures.values())
    }
}

pub(super) fn millimetres(metres: f64) -> i32 {
    (metres * 1000.0).round() as i32
}

pub(super) fn finite_in(name: &str, value: f64, low: f64, high: f64) -> Result<(), String> {
    if value.is_finite() && (low..=high).contains(&value) {
        Ok(())
    } else {
        Err(format!("{name}: {value} is not between {low} and {high}"))
    }
}

impl ModelSpec {
    pub(crate) fn from_raw(raw: RawModel) -> Result<ModelSpec, String> {
        let w = raw.wheels;
        finite_in("model.wheels.track", w.track, 0.3, 1.5)?;
        finite_in("model.wheels.front", w.front, 0.1, 3.0)?;
        finite_in("model.wheels.rear", w.rear, 0.1, 3.0)?;
        finite_in("model.wheels.height", w.height, 0.1, 0.8)?;
        if raw.pictures.len() != PICTURES {
            return Err(format!(
                "model.pictures: {PICTURES} pictures are expected, this lists {}",
                raw.pictures.len()
            ));
        }
        if let Some(name) = raw
            .gravel_pictures
            .keys()
            .find(|name| !raw.pictures.contains(name))
        {
            return Err(format!(
                "model.gravel_pictures: {} is not one of model.pictures",
                crate::mods::clip(name)
            ));
        }
        let views = [
            ("driver_eye", raw.views.driver_eye),
            ("interior_eye", raw.views.interior_eye),
            ("bonnet_eye", raw.views.bonnet_eye),
            ("bumper_eye", raw.views.bumper_eye),
        ];
        for (view, eye) in views {
            for v in eye.into_iter().flatten() {
                finite_in(&format!("model.views.{view}"), v, -5.0, 5.0)?;
            }
        }
        let lights = raw.lights.map(|lights| lights.places());
        for v in lights.iter().flatten().flatten().flatten() {
            finite_in("model.lights", *v, -5.0, 5.0)?;
        }
        for v in raw.exhaust.iter().flatten() {
            finite_in("model.exhaust", *v, -5.0, 5.0)?;
        }
        if let Some(step) = raw.rev_display.filter(|step| !REV_STEPS.contains(step)) {
            return Err(format!(
                "model.rev_display: {step} is not between {} and {}",
                REV_STEPS.start(),
                REV_STEPS.end()
            ));
        }
        let windscreen = raw.windscreen.map(Windscreen::from_raw).transpose()?;
        let cabin = raw.cabin.map(CabinSpec::from_raw).transpose()?;
        for name in [Some(&raw.body), raw.dented.as_ref(), Some(&raw.hull)]
            .into_iter()
            .flatten()
            .chain(&raw.pictures)
            .chain(raw.gravel_pictures.values())
        {
            let checked = match name.split_once('/') {
                Some(_) => crate::mods::added::check_id(name),
                None => crate::mods::id::check_name(name),
            };
            checked.map_err(|e| format!("model: {}: {e}", crate::mods::clip(name)))?;
        }
        let eye = |e: Option<[f64; 3]>| e.map(|e| e.map(millimetres));
        Ok(ModelSpec {
            body: raw.body,
            dented: raw.dented,
            hull: raw.hull,
            pictures: raw.pictures,
            gravel_pictures: raw.gravel_pictures,
            wheels_mm: [w.track, w.front, w.rear, w.height].map(millimetres),
            driver_eye_mm: eye(raw.views.driver_eye),
            interior_eye_mm: eye(raw.views.interior_eye),
            bonnet_eye_mm: eye(raw.views.bonnet_eye),
            bumper_eye_mm: eye(raw.views.bumper_eye),
            lights_mm: lights.map(|l| l.map(|place| eye(place).unwrap_or_default())),
            exhaust_mm: eye(raw.exhaust),
            rev_display: raw.rev_display,
            windscreen,
            cabin,
        })
    }

    /// The five axle words of a car's light record (millimetres): the front axle ahead, the rear
    /// behind, the track less the part the game adds, the wheels' height, and the last (not read).
    pub fn axle_words(&self) -> [u32; 5] {
        let [track, front, rear, height] = self.wheels_mm;
        [
            front as u32,
            rear as u32,
            (track - TRACK_OFFSET_MM) as u32,
            height as u32,
            height as u32,
        ]
    }

    /// The wheels' places in metres: the track, the front and rear axles, the height.
    fn wheels_m(&self) -> [f64; 4] {
        self.wheels_mm.map(|mm| f64::from(mm) / 1000.0)
    }
}

/// The pieces of the light record a car with a model of its own writes over its base car's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnModel {
    /// The object kinds of the body, its dented twin and its hull.
    pub kinds: [u32; 3],
    /// The numbers of the car's eight pictures.
    pub pictures: [u32; PICTURES],
    /// The numbers of the pictures in their places on gravel and snow tyres: the same ones where the car
    /// has no other.
    pub gravel_pictures: [u32; PICTURES],
    pub axles: [u32; 5],
    /// The wheels' places (millimetres): the track, the front and rear axles, the height.
    pub wheels_mm: [i32; 4],
    /// The driver's and the interior view's eye places (16.16), where the car gives them.
    pub driver_eye: Option<[u32; 3]>,
    pub interior_eye: Option<[u32; 3]>,
    /// The bonnet's and the bumper view's (16.16, the height above the ground), where the car gives
    /// them.
    pub bonnet_eye: Option<[u32; 3]>,
    pub bumper_eye: Option<[u32; 3]>,
    /// The lights' places as a light record has them (16.16), where the car gives them.
    pub lights: Option<[[u32; 3]; LIGHTS]>,
    /// Where the exhaust ends (millimetres: to the right, above the ground, ahead), where the car gives it.
    pub exhaust_mm: Option<[i32; 3]>,
    /// The revs from one look of the rev display to the next, where the car gives them.
    pub rev_display: Option<u32>,
    /// The windscreen, where the car gives it.
    pub windscreen: Option<Windscreen>,
    /// The steering wheel and the driver, where the car has them as parts.
    pub cabin: Option<CabinSpec>,
    /// The place of the car's record among the models' records (`car_def::cars_with_new` sets it).
    pub record: u32,
}

impl OwnModel {
    /// The picture in place of the car's picture `number` while it is on gravel or snow tyres; none for a
    /// number that is not one of the car's, or has no other.
    pub fn gravel_picture(&self, number: u32) -> Option<u32> {
        let place = self.pictures.iter().position(|&p| p == number)?;
        Some(self.gravel_pictures[place]).filter(|&other| other != number)
    }

    /// `pictures` and `gravel_pictures` are the numbers of the car's eight pictures, as it is and on gravel
    /// tyres.
    pub fn new(
        spec: &ModelSpec,
        kinds: [u32; 3],
        pictures: [u32; PICTURES],
        gravel_pictures: [u32; PICTURES],
    ) -> OwnModel {
        let units = |mm: i32| (f64::from(mm) / 1000.0 * UNIT).round() as i32 as u32;
        let eye = |e: Option<[i32; 3]>| e.map(|e| e.map(units));
        let lights = spec.lights_mm.map(|mut lights| {
            lights[BRAKE_MIDDLE][0] = -lights[BRAKE_MIDDLE][0];
            lights.map(|place| place.map(units))
        });
        OwnModel {
            kinds,
            pictures,
            gravel_pictures,
            axles: spec.axle_words(),
            wheels_mm: spec.wheels_mm,
            driver_eye: eye(spec.driver_eye_mm),
            interior_eye: eye(spec.interior_eye_mm),
            bonnet_eye: eye(spec.bonnet_eye_mm),
            bumper_eye: eye(spec.bumper_eye_mm),
            lights,
            exhaust_mm: spec.exhaust_mm,
            rev_display: spec.rev_display,
            windscreen: spec.windscreen,
            cabin: spec.cabin,
            record: 0,
        }
    }

    /// Whether the object kind is one of the car's three models.
    pub fn has_kind(&self, kind: u32) -> bool {
        self.kinds.contains(&kind)
    }
}

/// The words of a light record's groups, in their order: the group of the model's faces each part is (or
/// `NO_GROUP`: the car has no such part, or it cannot be told from the rest), then three masks of groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum GroupWord {
    WheelFrontLeft,
    WheelFrontRight,
    WheelRearLeft,
    WheelRearRight,
    /// The glass, drawn see-through.
    Windows,
    /// The lamps on the bonnet: drawn, and able to come off, only on a night stage.
    NightLamps,
    /// The wipers as the outside views show them.
    WiperRight,
    WiperLeft,
    /// The wipers as the driver's and the interior view show them, in place of the other two.
    InsideWiperA,
    InsideWiperB,
    Bonnet,
    MirrorA,
    MirrorB,
    FrontBumper,
    RearBumper,
    Spoiler,
    /// The groups drawn from afar: all but what is inside the car.
    FarGroups,
    /// The groups drawn in the driver's and the interior view.
    InsideGroups,
    /// The groups drawn in the bonnet view.
    BonnetGroups,
}

/// How many words a light record's groups are.
pub const GROUP_WORDS: usize = GroupWord::BonnetGroups as usize + 1;

/// The mask of the groups of `roles`.
pub fn groups_of(roles: &[Role]) -> u32 {
    roles.iter().fold(0, |mask, role| mask | 1 << role.group())
}

/// The group words of a light record for the standard numbering (`Role::group`): the far groups all but
/// the interior. `has_cabin`: the steering wheel and the driver are parts of the car (`car_cabin`), drawn
/// from inside and, as the game's cars' are, from near outside.
pub fn group_words(has_cabin: bool) -> [u32; GROUP_WORDS] {
    let mut words = [NO_GROUP; GROUP_WORDS];
    for (word, role) in [
        (GroupWord::WheelFrontLeft, Role::WheelFrontLeft),
        (GroupWord::WheelFrontRight, Role::WheelFrontRight),
        (GroupWord::WheelRearLeft, Role::WheelRearLeft),
        (GroupWord::WheelRearRight, Role::WheelRearRight),
        (GroupWord::Windows, Role::Windows),
        (GroupWord::NightLamps, Role::Lamps),
        (GroupWord::Bonnet, Role::Bonnet),
        (GroupWord::MirrorA, Role::MirrorA),
        (GroupWord::MirrorB, Role::MirrorB),
        (GroupWord::FrontBumper, Role::FrontBumper),
        (GroupWord::RearBumper, Role::RearBumper),
        (GroupWord::Spoiler, Role::Spoiler),
        (GroupWord::WiperRight, Role::WiperRight),
        (GroupWord::WiperLeft, Role::WiperLeft),
        (GroupWord::InsideWiperA, Role::InsideWiperA),
        (GroupWord::InsideWiperB, Role::InsideWiperB),
    ] {
        words[word as usize] = role.group();
    }
    let every_group = (0..=LAST_GROUP).fold(0u32, |m, n| m | 1 << n);
    words[GroupWord::FarGroups as usize] =
        every_group & !groups_of(&[Role::Interior, Role::InsideWiperA, Role::InsideWiperB]);
    words[GroupWord::InsideGroups as usize] = groups_of(&[
        Role::Body,
        Role::Interior,
        Role::Bonnet,
        Role::MirrorA,
        Role::MirrorB,
        Role::InsideWiperA,
        Role::InsideWiperB,
    ]);
    words[GroupWord::BonnetGroups as usize] = groups_of(&[Role::Body, Role::Bonnet, Role::Outside]);
    if has_cabin {
        let cabin = groups_of(&[Role::SteeringWheel]) | groups_of(&Role::DRIVER);
        words[GroupWord::FarGroups as usize] &= !cabin;
        words[GroupWord::InsideGroups as usize] |= cabin;
    }
    words
}

// ---- the looks ----

/// The looks a face of variant `variant` may be, `None` for a variant no car's state answers to. A
/// variant is a thing on the car that changes, and its faces are drawn while the car's state gives
/// their look (`scene::face_drop_rules`):
///
/// - 0: nothing, the face is always drawn (its look is not read);
/// - 1 to 4: a wheel's rim (front left, rear left, rear right, front right), slow or turning fast;
/// - 5: the rev display on the dashboard, a digit or a letter;
/// - 6, 7 and 9: the race number's tens, units, and the one digit of a number below 10;
/// - 8: the rally's plate, 0 to 6;
/// - 10 to 20 and 22 to 27: a lamp, dark or lit;
/// - 28: the cracks of a window: the windscreen, the front and rear left, the back, the rear and
///   front right.
pub fn looks_of(variant: u8) -> Option<core::ops::RangeInclusive<u8>> {
    match variant {
        0 => Some(0..=u8::MAX),
        1..=4 | 10..=20 | 22..=27 => Some(0..=1),
        5 => Some(0..=35),
        6 | 7 | 9 => Some(0..=9),
        8 => Some(0..=6),
        28 => Some(1..=6),
        _ => None,
    }
}

// ---- the files ----

const HEADER: usize = 0x2C;

/// One face of a model file, as far as the checks read it.
struct Face {
    group: u32,
    variant: u8,
    /// Which look of its variant the face is.
    look: u8,
    picture: u16,
    /// The offset of the face in the file.
    at: usize,
    points: Vec<u32>,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// The points (in metres, as the file has them) and the faces of a model file.
fn read(bytes: &[u8], what: &str) -> Result<(Vec<[f64; 3]>, Vec<Face>), String> {
    let cut = || format!("{what} is cut short");
    let points = word(bytes, 4).ok_or_else(cut)? as usize;
    let faces = word(bytes, 8).ok_or_else(cut)? as usize;
    if points == 0 || faces == 0 {
        return Err(format!("{what} has no points or no faces"));
    }
    let mut out = Vec::with_capacity(points.min(0x1000));
    for n in 0..points {
        let at = n
            .checked_mul(12)
            .and_then(|o| o.checked_add(HEADER))
            .ok_or_else(cut)?;
        let c = |k: usize| word(bytes, at + 4 * k).map(|w| f64::from(w as i32) / UNIT);
        out.push([
            c(0).ok_or_else(cut)?,
            c(1).ok_or_else(cut)?,
            c(2).ok_or_else(cut)?,
        ]);
    }
    let mut at = HEADER + points * 12;
    let mut list = Vec::with_capacity(faces.min(0x1000));
    for _ in 0..faces {
        let corners = word(bytes, at).ok_or_else(cut)? as usize;
        let head = word(bytes, at + 4).ok_or_else(cut)?;
        let rest = word(bytes, at + 8).ok_or_else(cut)?;
        if !(3..=64).contains(&corners) {
            return Err(format!("{what} has a face of {corners} corners (3 to 64)"));
        }
        let mut face = Face {
            group: head >> 24 & 0x1F,
            variant: (head >> 16) as u8,
            look: (rest >> 24) as u8,
            picture: head as u16,
            at,
            points: Vec::with_capacity(corners),
        };
        for k in 0..corners {
            let point = word(bytes, at + 0x10 + 0x10 * k).ok_or_else(cut)?;
            if point as usize >= points {
                return Err(format!(
                    "{what} has a face that names the point {point} of {points}"
                ));
            }
            face.points.push(point);
        }
        at += 0x10 + 0x10 * corners;
        list.push(face);
    }
    Ok((out, list))
}

fn check_pictures(faces: &[Face], what: &str) -> Result<(), String> {
    for f in faces {
        let p = u32::from(f.picture);
        if p >= PICTURES as u32 && !(GAME_PICTURES..PICTURES_END).contains(&p) {
            return Err(format!(
                "{what} has a face of picture {p}: 0 to {} are the car's pictures, {GAME_PICTURES} to {} the game's",
                PICTURES - 1,
                PICTURES_END - 1
            ));
        }
    }
    Ok(())
}

/// The model files of a car checked against its `[model]`: the body's groups and wheels, the dented twin
/// and the hull. The first reason one is not usable.
pub fn check_files(
    spec: &ModelSpec,
    body: &[u8],
    dented: Option<&[u8]>,
    hull: &[u8],
) -> Result<(), String> {
    let (points, faces) = read(body, "the body")?;
    check_pictures(&faces, "the body")?;
    if let Some(f) = faces.iter().find(|f| f.group > LAST_GROUP) {
        return Err(format!(
            "the body has a face of group {} (a model's groups are 0 to {LAST_GROUP})",
            f.group
        ));
    }
    for f in &faces {
        match looks_of(f.variant) {
            None => {
                return Err(format!(
                    "the body has a face of variant {} (0 to 20 and 22 to 28)",
                    f.variant
                ));
            }
            Some(looks) if !looks.contains(&f.look) => {
                return Err(format!(
                    "the body has a face of variant {} and look {} (its looks are {} to {})",
                    f.variant,
                    f.look,
                    looks.start(),
                    looks.end()
                ));
            }
            Some(_) => {}
        }
    }
    for role in Role::ALL {
        if role.required() && !faces.iter().any(|f| f.group == role.group()) {
            return Err(format!(
                "the body has no face of group {} ({}): the model needs it",
                role.group(),
                role.name()
            ));
        }
    }
    // A wheel's centre (the game's axes: x sideways, y up, z ahead from the file's z, y, -x) is near
    // its axle.
    let [track, front, rear, height] = spec.wheels_m();
    let places = [
        (Role::WheelFrontLeft, -track, front),
        (Role::WheelFrontRight, track, front),
        (Role::WheelRearLeft, -track, -rear),
        (Role::WheelRearRight, track, -rear),
    ];
    for (role, x, z) in places {
        let mut low = [f64::MAX; 3];
        let mut high = [f64::MIN; 3];
        for f in faces.iter().filter(|f| f.group == role.group()) {
            for &p in &f.points {
                let [fx, fy, fz] = points[p as usize];
                for (k, v) in [fz, fy, -fx].into_iter().enumerate() {
                    low[k] = low[k].min(v);
                    high[k] = high[k].max(v);
                }
            }
        }
        let centre = [0, 1, 2].map(|k| (low[k] + high[k]) / 2.0);
        let off = |a: f64, b: f64| (a - b).abs() > WHEEL_SLACK;
        if off(centre[0], x) || off(centre[1], height) || off(centre[2], z) {
            return Err(format!(
                "the {} group is centred at ({:.2}, {:.2}, {:.2}) m but the wheels' places say ({x:.2}, {height:.2}, {z:.2}); it must lie within {WHEEL_SLACK} m",
                role.name(),
                centre[0],
                centre[1],
                centre[2]
            ));
        }
    }
    if let Some(cabin) = &spec.cabin {
        cabin.check(|role| {
            let own = faces.iter().filter(|f| f.group == role.group());
            own.flat_map(|f| &f.points)
                .map(|&p| {
                    let [fx, fy, fz] = points[p as usize];
                    [fz, fy, -fx]
                })
                .collect()
        })?;
    }
    if let Some(dented) = dented {
        let (dented_points, dented_faces) = read(dented, "the dented body")?;
        check_pictures(&dented_faces, "the dented body")?;
        if dented_points.len() != points.len() || dented_faces.len() != faces.len() {
            return Err(format!(
                "the dented body has {} points and {} faces; the body has {} and {}: they must match",
                dented_points.len(),
                dented_faces.len(),
                points.len(),
                faces.len()
            ));
        }
        let look = |f: &Face| (f.variant, if f.variant == 0 { 0 } else { f.look });
        if faces.iter().map(look).ne(dented_faces.iter().map(look)) {
            return Err(
                "the dented body's faces have other variants or looks than the body's: they must match"
                    .into(),
            );
        }
    }
    let (hull_points, hull_faces) = read(hull, "the hull")?;
    check_pictures(&hull_faces, "the hull")?;
    if !(LEAST_HULL_POINTS..=MOST_HULL_POINTS).contains(&hull_points.len()) {
        return Err(format!(
            "the hull has {} points ({LEAST_HULL_POINTS} to {MOST_HULL_POINTS})",
            hull_points.len()
        ));
    }
    // The floor as a file holds it, which is a hair under 0.14 m.
    let floor = (HULL_FLOOR_M * UNIT).round() / UNIT;
    if let Some([_, y, _]) = hull_points.iter().find(|p| p[1] < floor) {
        return Err(format!(
            "the hull has a point {y:.3} m above the ground; the game takes the lowest points for the wheels' contacts, so every point must be at least {HULL_FLOOR_M} m up"
        ));
    }
    Ok(())
}

/// A car's hull file with the points the game needs added after its own: the four wheels' contact points on
/// the ground (the game reads the four lowest points as the wheels') and three clearance points on the middle line
/// at `HULL_FLOOR_M` (the seventh lowest sets the ride height), so a hull needs only the shape the car hits things
/// with. Refuses a file cut short or with no room for the added points.
pub fn add_contact_points(hull: &[u8], wheels_mm: [i32; 4]) -> Result<Vec<u8>, String> {
    let (points, _) = read(hull, "the hull")?;
    if points.len() + ADDED_HULL_POINTS > MOST_GAME_POINTS {
        return Err(format!(
            "the hull has {} points (at most {MOST_HULL_POINTS})",
            points.len()
        ));
    }
    let [track, front, rear, _] = wheels_mm.map(|mm| f64::from(mm) / 1000.0);
    // The file's axes: x towards the back, y up, z to the right.
    let added = [
        [-front, 0.0, -track],
        [-front, 0.0, track],
        [rear, 0.0, -track],
        [rear, 0.0, track],
        [-front, HULL_FLOOR_M, 0.0],
        [0.0, HULL_FLOOR_M, 0.0],
        [rear, HULL_FLOOR_M, 0.0],
    ];
    let end = HEADER + points.len() * 12;
    let mut out = hull[..end].to_vec();
    for point in added {
        for v in point {
            out.extend(((v * UNIT).round() as i32).to_le_bytes());
        }
    }
    out.extend_from_slice(&hull[end..]);
    let count = (points.len() + added.len()) as u32;
    out[4..8].copy_from_slice(&count.to_le_bytes());
    Ok(out)
}

/// A model file's faces naming their pictures by place (0 to 7) get the car's pictures' numbers.
/// Refuses a file cut short or a place past the car's pictures.
pub fn patch_pictures(bytes: &mut [u8], numbers: &[u32; PICTURES]) -> Result<(), String> {
    let (_, faces) = read(bytes, "a car's model")?;
    for f in faces {
        let place = usize::from(f.picture);
        if place < PICTURES {
            let number = numbers[place] as u16;
            bytes[f.at + 4..f.at + 6].copy_from_slice(&number.to_le_bytes());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model file: boxes (one face of four corners each is enough for the checks) as (group, picture,
    /// centre in the file's axes), each a square of side 0.2 m round its centre.
    fn file(boxes: &[(u32, u16, [f64; 3])]) -> Vec<u8> {
        let fixed = |v: f64| (v * UNIT).round() as i32;
        let mut out = vec![0u8; HEADER];
        out[4..8].copy_from_slice(&(4 * boxes.len() as u32).to_le_bytes());
        out[8..12].copy_from_slice(&(boxes.len() as u32).to_le_bytes());
        for (_, _, [x, y, z]) in boxes {
            for (dx, dz) in [(-0.1, -0.1), (0.1, -0.1), (0.1, 0.1), (-0.1, 0.1)] {
                for v in [x + dx, *y, z + dz] {
                    out.extend(fixed(v).to_le_bytes());
                }
            }
        }
        for (n, (group, picture, _)) in boxes.iter().enumerate() {
            out.extend(4u32.to_le_bytes());
            out.extend((u32::from(*picture) | group << 24).to_le_bytes());
            out.extend(0u32.to_le_bytes());
            out.extend(0u32.to_le_bytes());
            for k in 0..4u32 {
                out.extend((4 * n as u32 + k).to_le_bytes());
                out.extend([0u8; 12]);
            }
        }
        out
    }

    const SPEC: &str = r#"
        body = "b"
        hull = "h"
        pictures = ["p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7"]
        [wheels]
        track = 0.8
        front = 1.3
        rear = 1.2
        height = 0.3
    "#;

    fn spec() -> ModelSpec {
        ModelSpec::from_raw(toml::from_str(SPEC).unwrap()).unwrap()
    }

    /// The body of the sample: a shell, four wheels at the spec's places (the file turns the game's
    /// x, z to z, -x).
    fn body() -> Vec<u8> {
        file(&[
            (0, 0, [0.0, 0.7, 0.0]),
            (3, 1, [-1.3, 0.3, -0.8]),
            (4, 1, [-1.3, 0.3, 0.8]),
            (5, 1, [1.2, 0.3, -0.8]),
            (6, 1, [1.2, 0.3, 0.8]),
        ])
    }

    #[test]
    fn a_picture_may_have_another_in_its_place_on_gravel_tyres() {
        let with = |table: &str| {
            let text = SPEC.replace("[wheels]", &format!("{table}\n[wheels]"));
            ModelSpec::from_raw(toml::from_str(&text).unwrap())
        };
        let spec = with("gravel_pictures = { p2 = \"p2_gravel\" }").unwrap();
        assert_eq!(spec.all_pictures().last().unwrap(), "p2_gravel");
        let ids = spec.asset_ids(&"box".parse().unwrap());
        assert_eq!(ids.last().unwrap(), "box/p2_gravel");
        let e = with("gravel_pictures = { p9 = \"p2_gravel\" }").unwrap_err();
        assert!(e.contains("gravel_pictures") && e.contains("p9"), "{e}");
        assert!(with("gravel_pictures = { p2 = \"No Name\" }").is_err());

        // Pictures 10 to 17, the third 30 on gravel; a car may list a picture in several places.
        let (mut on_tarmac, mut on_gravel) = ([10, 11, 12, 13, 14, 15, 16, 17], [0; PICTURES]);
        on_tarmac[7] = 12;
        on_gravel.copy_from_slice(&on_tarmac);
        (on_gravel[2], on_gravel[7]) = (30, 30);
        let own = OwnModel::new(&spec, [0; 3], on_tarmac, on_gravel);
        assert_eq!(own.gravel_picture(12), Some(30));
        assert_eq!(
            (own.gravel_picture(11), own.gravel_picture(99)),
            (None, None)
        );
    }

    #[test]
    fn the_sample_model_is_accepted_and_its_figures_are_the_games() {
        let spec = spec();
        let hull = file(&[(0, 0, [0.0, 0.5, 0.0]), (0, 0, [1.0, 0.5, 0.0])]);
        // 4 points a box: a hull of 8 points.
        assert_eq!(check_files(&spec, &body(), None, &hull), Ok(()));
        assert_eq!(spec.axle_words(), [1300, 1200, 605, 300, 300]);
        let words = group_words(false);
        assert_eq!(words[0..6], [3, 4, 5, 6, 2, Role::Lamps.group()]);
        assert_eq!(
            words[GroupWord::FrontBumper as usize],
            Role::FrontBumper.group()
        );
        // The wipers; the bonnet view shows the body and the bonnet.
        assert_eq!(words[6..10], [14, 15, 16, 17]);
        assert_eq!(words[18], 1 | 1 << 8 | 1 << Role::Outside.group());
        // Far away what is inside is left out, the rest of the 31 groups stays.
        assert_eq!(words[16], 0x7FFF_FFFF & !(2 | 3 << 16));
        // From inside, the inside wipers and not the outside ones.
        assert_eq!(words[17] >> 14 & 0xF, 0b1100);
        // The seats look over the bonnet; what is outside only is not in their view.
        assert_eq!(words[17] >> Role::Bonnet.group() & 1, 1);
        assert_eq!(words[17] >> Role::Outside.group() & 1, 0);
    }

    #[test]
    fn the_wheel_and_the_driver_are_parts_only_of_a_car_that_says_so() {
        let cabin = 0b1111 << Role::SteeringWheel.group();
        let (without, with) = (group_words(false), group_words(true));
        for (word, has, had) in [
            (GroupWord::FarGroups, 0, cabin),
            (GroupWord::InsideGroups, cabin, 0),
            (GroupWord::BonnetGroups, 0, 0),
        ] {
            assert_eq!(without[word as usize] & cabin, had);
            assert_eq!(with[word as usize] & cabin, has);
            assert_eq!((without[word as usize] ^ with[word as usize]) & !cabin, 0);
        }
        // A wheel among the faces, its figures in the file or not.
        let hull = file(&[(0, 0, [0.0, 0.5, 0.0]), (0, 0, [1.0, 0.5, 0.0])]);
        let mut boxes = vec![
            (0, 0, [0.0, 0.7, 0.0]),
            (3, 1, [-1.3, 0.3, -0.8]),
            (4, 1, [-1.3, 0.3, 0.8]),
            (5, 1, [1.2, 0.3, -0.8]),
            (6, 1, [1.2, 0.3, 0.8]),
        ];
        let read = |cabin: &str| {
            ModelSpec::from_raw(toml::from_str(&format!("{SPEC}{cabin}")).unwrap()).unwrap()
        };
        let own =
            read("[cabin]\nsteering_wheel = { hub = [0.3, 0.9, 0.2], axis = [0.0, 0.3, -0.9] }\n");
        let why = check_files(&own, &file(&boxes), None, &hull).unwrap_err();
        assert!(why.contains("steering_wheel"), "{why}");
        boxes.push((Role::SteeringWheel.group(), 1, [-0.2, 0.9, 0.3]));
        assert_eq!(check_files(&own, &file(&boxes), None, &hull), Ok(()));
        assert_eq!(check_files(&spec(), &file(&boxes), None, &hull), Ok(()));
        let why = check_files(&read("[cabin]\n"), &file(&boxes), None, &hull).unwrap_err();
        assert!(why.contains("group 19"), "{why}");
    }

    /// `body` with its first face made look `look` of variant `variant`.
    fn body_with_look(variant: u8, look: u8) -> Vec<u8> {
        let mut out = body();
        let first_face = HEADER + 12 * 20;
        out[first_face + 6] = variant;
        out[first_face + 0xB] = look;
        out
    }

    #[test]
    fn a_face_may_be_a_look_the_cars_state_has_and_no_other() {
        let spec = spec();
        let hull = file(&[(0, 0, [0.0, 0.5, 0.0]), (0, 0, [1.0, 0.5, 0.0])]);
        for (variant, look) in [(1, 1), (5, 13), (6, 9), (8, 6), (9, 0), (18, 1), (28, 6)] {
            let body = body_with_look(variant, look);
            assert_eq!(check_files(&spec, &body, Some(&body), &hull), Ok(()));
        }
        for (variant, look) in [(1, 2), (6, 10), (8, 7), (10, 2), (28, 0), (28, 7)] {
            let why = check_files(&spec, &body_with_look(variant, look), None, &hull).unwrap_err();
            assert!(why.contains(&format!("look {look}")), "{why}");
        }
        for variant in [21, 29, 255] {
            let why = check_files(&spec, &body_with_look(variant, 0), None, &hull).unwrap_err();
            assert!(why.contains(&format!("variant {variant}")), "{why}");
        }
        let (body, dented) = (body_with_look(6, 1), body_with_look(6, 2));
        let why = check_files(&spec, &body, Some(&dented), &hull).unwrap_err();
        assert!(why.contains("variants or looks"), "{why}");
    }

    #[test]
    fn a_car_gives_its_own_lights_or_has_its_base_cars() {
        let own = |text: &str| {
            let spec = ModelSpec::from_raw(toml::from_str(text).unwrap()).unwrap();
            OwnModel::new(&spec, [0; 3], [0; PICTURES], [0; PICTURES]).lights
        };
        assert_eq!(own(SPEC), None);
        let lights = own(&format!(
            "{SPEC}[lights]\nhead = [0.5, 0.75, 2.0]\nbrake_middle = [0.25, 1.0, -1.5]\n"
        ))
        .unwrap();
        let units = |metres: f64| (metres * UNIT) as i32 as u32;
        assert_eq!(lights[0], [units(0.5), units(0.75), units(2.0)]);
        // The game draws the middle lamp as the left one of a pair, so its side is turned.
        assert_eq!(lights[5], [units(-0.25), units(1.0), units(-1.5)]);
        // A light not named has no glow.
        assert_eq!(lights[8], [0; 3]);
        let far = format!("{SPEC}[lights]\nfog = [0.5, 0.75, 9.0]\n");
        let why = ModelSpec::from_raw(toml::from_str(&far).unwrap()).unwrap_err();
        assert!(why.contains("model.lights"), "{why}");
        assert!(
            toml::from_str::<RawModel>(&format!("{SPEC}[lights]\nhorn = [0, 0, 0]\n")).is_err()
        );
    }

    #[test]
    fn a_model_places_the_eyes_of_the_views_it_names() {
        let own = |views: &str| {
            let text = format!("{SPEC}[views]\n{views}");
            ModelSpec::from_raw(toml::from_str(&text).unwrap())
                .map(|spec| OwnModel::new(&spec, [0; 3], [0; PICTURES], [0; PICTURES]))
        };
        let units = |metres: f64| (metres * UNIT) as i32 as u32;
        let views = "bonnet_eye = [0.0, 1.25, 0.5]\nbumper_eye = [-0.5, 0.75, 2.0]\n";
        let model = own(views).unwrap();
        assert_eq!(model.bonnet_eye, Some([0.0, 1.25, 0.5].map(units)));
        assert_eq!(model.bumper_eye, Some([-0.5, 0.75, 2.0].map(units)));
        assert_eq!((model.driver_eye, model.interior_eye), (None, None));
        let why = own("bumper_eye = [0.0, 0.75, 6.0]\n").unwrap_err();
        assert!(why.contains("model.views.bumper_eye"), "{why}");
    }

    #[test]
    fn a_model_places_its_exhaust_and_its_windscreen_or_has_its_base_cars() {
        let own = |more: &str| {
            let text = SPEC.replace("[wheels]", &format!("{more}\n[wheels]"));
            ModelSpec::from_raw(toml::from_str(&text).unwrap())
                .map(|spec| OwnModel::new(&spec, [0; 3], [0; PICTURES], [0; PICTURES]))
        };
        let plain = own("").unwrap();
        assert_eq!((plain.exhaust_mm, plain.windscreen), (None, None));
        let model = own("exhaust = [-0.5, 0.25, -2.0]").unwrap();
        assert_eq!(model.exhaust_mm, Some([-500, 250, -2000]));
        let why = own("exhaust = [-0.5, 0.25, -7.0]").unwrap_err();
        assert!(why.contains("model.exhaust"), "{why}");
        let glass = "windscreen = { top = [0.5, 1.2, 0.2], bottom = [0.6, 0.9, 0.8] }";
        let windscreen = own(glass).unwrap().windscreen.unwrap();
        assert_eq!(windscreen.top, [500, 1200, 200]);
    }

    #[test]
    fn a_rev_display_has_a_look_every_so_many_revs() {
        let own = |more: &str| {
            let text = SPEC.replace("[wheels]", &format!("{more}\n[wheels]"));
            ModelSpec::from_raw(toml::from_str(&text).unwrap()).map(|spec| spec.rev_display)
        };
        assert_eq!(own(""), Ok(None));
        assert_eq!(own("rev_display = 1000"), Ok(Some(1000)));
        for wrong in [0, 249, 5001] {
            let why = own(&format!("rev_display = {wrong}")).unwrap_err();
            assert!(why.contains("model.rev_display"), "{why}");
        }
        let looks = [-5, 999, 1000, 6400, 7000, 90_000].map(|revs| rev_look(1000, revs));
        assert_eq!(looks, [0, 0, 1, 6, 7, LAST_REV_LOOK]);
    }

    #[test]
    fn a_wheel_away_from_its_axle_or_a_missing_part_is_refused_with_the_reason() {
        let spec = spec();
        let hull = file(&[(0, 0, [0.0, 0.5, 0.0]), (0, 0, [1.0, 0.5, 0.0])]);
        let moved = file(&[
            (0, 0, [0.0, 0.7, 0.0]),
            (3, 1, [-1.3, 0.3, -0.8]),
            (4, 1, [-1.3, 0.3, 0.8]),
            (5, 1, [1.2, 0.3, -0.8]),
            (6, 1, [2.2, 0.3, 0.8]),
        ]);
        let why = check_files(&spec, &moved, None, &hull).unwrap_err();
        assert!(why.contains("wheel_rr"), "{why}");
        let no_wheel = file(&[(0, 0, [0.0, 0.7, 0.0])]);
        let why = check_files(&spec, &no_wheel, None, &hull).unwrap_err();
        assert!(why.contains("wheel_fl"), "{why}");
        let group_31 = file(&[(31, 0, [0.0, 0.7, 0.0])]);
        assert!(check_files(&spec, &group_31, None, &hull).is_err());
    }

    #[test]
    fn a_dented_twin_must_match_and_a_hull_must_have_two_to_fifty_five_points() {
        let spec = spec();
        let hull = file(&[(0, 0, [0.0, 0.5, 0.0]), (0, 0, [1.0, 0.5, 0.0])]);
        let other = file(&[(0, 0, [0.0, 0.7, 0.0])]);
        let why = check_files(&spec, &body(), Some(&other), &hull).unwrap_err();
        assert!(why.contains("dented"), "{why}");
        assert_eq!(check_files(&spec, &body(), Some(&body()), &hull), Ok(()));
        let big = file(&vec![(0, 0, [0.0, 0.5, 0.0]); 17]);
        let why = check_files(&spec, &body(), None, &big).unwrap_err();
        assert!(why.contains("68 points"), "{why}");
    }

    #[test]
    fn a_hull_point_below_the_floor_is_refused_with_the_reason() {
        let spec = spec();
        let low = file(&[(0, 0, [0.0, 0.5, 0.0]), (0, 0, [1.0, 0.05, 0.0])]);
        let why = check_files(&spec, &body(), None, &low).unwrap_err();
        assert!(why.contains("at least 0.14 m"), "{why}");
        // A point on the floor itself is let through, though its file holds it a hair lower.
        let on_floor = file(&[(0, 0, [0.0, 0.5, 0.0]), (0, 0, [1.0, 0.14, 0.0])]);
        check_files(&spec, &body(), None, &on_floor).unwrap();
    }

    #[test]
    fn the_wheels_contact_points_and_the_clearance_are_added_to_the_hull() {
        let spec = spec();
        let hull = file(&[(0, 0, [0.0, 0.5, 0.0]), (0, 0, [1.0, 0.3, 0.0])]);
        let made = add_contact_points(&hull, spec.wheels_mm).unwrap();
        let (points, faces) = read(&made, "x").unwrap();
        assert_eq!(points.len(), 8 + ADDED_HULL_POINTS);
        // The faces keep their places in the points and follow them in the file.
        assert_eq!(faces.len(), 2);
        assert_eq!(faces[1].points, [4, 5, 6, 7]);
        assert_eq!(made.len(), hull.len() + ADDED_HULL_POINTS * 12);
        // What the game does with them: sorted from the lowest, the four wheels, then the clearance.
        let mut low: Vec<[f64; 3]> = points.clone();
        low.sort_by(|a, b| a[1].total_cmp(&b[1]));
        let wheels: Vec<[f64; 2]> = low[..4].iter().map(|p| [p[0], p[2]]).collect();
        for (x, z) in [(-1.3, -0.8), (-1.3, 0.8), (1.2, -0.8), (1.2, 0.8)] {
            assert!(
                wheels
                    .iter()
                    .any(|w| (w[0] - x).abs() < 1e-3 && (w[1] - z).abs() < 1e-3),
                "{wheels:?}"
            );
        }
        assert!(low[..4].iter().all(|p| p[1] == 0.0));
        assert!((low[6][1] - HULL_FLOOR_M).abs() < 1e-3);
        // A hull with no room left is refused.
        let full = file(&vec![(0, 0, [0.0, 0.5, 0.0]); 15]);
        assert!(add_contact_points(&full, spec.wheels_mm).is_err());
    }

    #[test]
    fn pictures_name_places_and_the_games_pictures_and_nothing_between() {
        let spec = spec();
        let hull = file(&[(0, 0, [0.0, 0.5, 0.0]), (0, 0, [1.0, 0.5, 0.0])]);
        let named = |picture| {
            file(&[
                (0, picture, [0.0, 0.7, 0.0]),
                (3, 1, [-1.3, 0.3, -0.8]),
                (4, 1, [-1.3, 0.3, 0.8]),
                (5, 1, [1.2, 0.3, -0.8]),
                (6, 1, [1.2, 0.3, 0.8]),
            ])
        };
        assert!(check_files(&spec, &named(1826), None, &hull).is_ok());
        assert!(check_files(&spec, &named(500), None, &hull).is_err());
        let mut bytes = named(5);
        let numbers = [3000, 3001, 3002, 3003, 3004, 3005, 3006, 3007];
        patch_pictures(&mut bytes, &numbers).unwrap();
        let (_, faces) = read(&bytes, "x").unwrap();
        assert_eq!(faces[0].picture, 3005);
        assert_eq!(faces[1].picture, 3001);
        // The group stays.
        assert_eq!(faces[1].group, 3);
        let mut game = named(1826);
        patch_pictures(&mut game, &numbers).unwrap();
        assert_eq!(read(&game, "x").unwrap().1[0].picture, 1826);
    }

    #[test]
    fn a_model_section_with_a_wrong_figure_is_refused_with_its_name() {
        let bad = SPEC.replace("track = 0.8", "track = 9.0");
        let why = ModelSpec::from_raw(toml::from_str(&bad).unwrap()).unwrap_err();
        assert!(why.contains("model.wheels.track"), "{why}");
        let few = SPEC.replace(r#", "p7""#, "");
        let why = ModelSpec::from_raw(toml::from_str(&few).unwrap()).unwrap_err();
        assert!(why.contains("8 pictures"), "{why}");
        let bad_name = SPEC.replace(r#"body = "b""#, r#"body = "B B""#);
        assert!(ModelSpec::from_raw(toml::from_str(&bad_name).unwrap()).is_err());
    }
}
