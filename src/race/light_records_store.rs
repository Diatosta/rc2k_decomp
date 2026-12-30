//! The car models' records (`LightRecords`, `Frame::light_records`), one per car: where its eyes,
//! axles and windscreen are, which group of its model's faces is which part, and where its lights
//! are. The game's 34 are in this file (`FIRST_RECORDS`, but for the lights, which the stage's load
//! lays in from `ldata`: `race::copy_lights_data`); a car a mod brings with a model of its own gets
//! one made from its base car's (`LightRecords::lay_own`). They are called light records after the
//! last of what they hold.
//!
//! The game's thread writes them at a stage's load and reads them there; the drawing parts share the
//! records as they stood when their scope opened (`LightRecordsRef`).
//!
//! A model is a list of faces, and each face has a group number, 0 to 31. The numbers mean nothing
//! alone: each car's model has its own, so the record says that group 17 of the Seat Cordoba is its
//! rear bumper, and that is the group that goes when the bumper comes off.
//!
//! In a record x is to the side (the car's right is +), y up from the ground and z ahead, from the
//! car's middle. The eyes and the lights are in 1/65536 of a metre, the axles and the windscreen in
//! millimetres.

use crate::memory::session::{ArcRead, DrawArc};
use rc2k_core::race::car_def::FIRST_REPLACED_RECORD;
use rc2k_core::race::car_model::{GROUP_WORDS, GroupWord, NO_GROUP};

/// One model's record.
#[repr(C)]
#[derive(Clone)]
pub struct LightRecord {
    pub eyes: Eyes,
    pub axles: Axles,
    /// The windscreen's top and bottom right corners (the left ones mirror them), for the rain and
    /// the snow on it (`drive::set_listener`).
    pub windscreen: [[u32; 3]; 2],
    /// Which group each part is, and the groups three views draw, by `GroupWord`
    /// (`LightRecord::group`).
    pub groups: [u32; GROUP_WORDS],
    /// The lights' places, three words each: the head lamp, the three spot lamps, the brake lamp, the
    /// middle brake lamp, the side, the reversing and the fog lamp of the right side (the left ones
    /// mirror them), then three not used (`race::copy_lights_data`, `race::frame_draw`).
    pub lights: [u32; 36],
}

/// Where the views inside and on the car look from (`physics::update_camera`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Eyes {
    pub driver: [u32; 3],
    /// How far the driver's view looks down.
    pub driver_tilt: u32,
    /// The interior view's, between the seats.
    pub interior: [u32; 3],
    /// How far the interior view looks down.
    pub interior_tilt: u32,
    /// The bonnet view's: ahead of the car's middle, and in metres above the ground.
    pub bonnet_ahead: u32,
    pub bonnet_height: f32,
    /// In place of `bonnet_ahead`, in metres, for a car without inside views (`kind_has_views`).
    pub plain_bonnet_ahead: f32,
}

/// Where the wheels are (`race::car_parts`, `drive::share_car_state`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Axles {
    /// The front axle, ahead of the car's middle.
    pub front: u32,
    /// The rear axle, behind it.
    pub rear: u32,
    /// Each wheel to the side, less the 195 mm the game adds.
    pub track: u32,
    /// The wheels' centres above the ground.
    pub height: u32,
    /// Scaled with the others and read by nothing.
    pub unused: u32,
}

impl Axles {
    pub const fn from_words([front, rear, track, height, unused]: [u32; 5]) -> Self {
        Self {
            front,
            rear,
            track,
            height,
            unused,
        }
    }

    pub const fn words(self) -> [u32; 5] {
        [self.front, self.rear, self.track, self.height, self.unused]
    }
}

impl LightRecord {
    /// A record of a car that is not there.
    pub(crate) const EMPTY: Self = Self {
        eyes: Eyes {
            driver: [0; 3],
            driver_tilt: 0,
            interior: [0; 3],
            interior_tilt: 0,
            bonnet_ahead: 0,
            bonnet_height: 0.0,
            plain_bonnet_ahead: 0.0,
        },
        axles: Axles::from_words([0; 5]),
        windscreen: [[0; 3]; 2],
        groups: [0; GROUP_WORDS],
        lights: [0; 36],
    };

    /// A part's group, or a view's groups.
    pub fn group(&self, word: GroupWord) -> u32 {
        self.groups[word as usize]
    }
}

const _: () = assert!(core::mem::size_of::<LightRecord>() == 0x134);

/// A model's figures as the table below gives them (`LightRecord` says what each is).
struct ModelFigures {
    driver_eye: [i32; 3],
    interior_eye: [i32; 3],
    bonnet_eye_ahead: i32,
    bonnet_eye_height: f32,
    plain_bonnet_eye_ahead: f32,
    front_axle: u32,
    rear_axle: u32,
    track: u32,
    wheel_height: u32,
    windscreen_top: [u32; 3],
    windscreen_bottom: [u32; 3],
    parts: Parts,
    /// Masks: bit n is group n.
    far_groups: u32,
    inside_groups: u32,
    bonnet_groups: u32,
}

/// The group of each part (`GroupWord` says what each is).
struct Parts {
    /// Front left, front right, rear left, rear right.
    wheels: [u32; 4],
    windows: u32,
    night_lamps: u32,
    /// Right, left.
    wipers: [u32; 2],
    inside_wipers: [u32; 2],
    bonnet: u32,
    mirrors: [u32; 2],
    front_bumper: u32,
    rear_bumper: u32,
    spoiler: u32,
}

impl Parts {
    const NONE: Self = Self::wheels_alone([NO_GROUP; 4]);

    /// A model none of whose parts but the wheels is told from the rest: nothing comes off it.
    const fn wheels_alone(wheels: [u32; 4]) -> Self {
        Self {
            wheels,
            windows: NO_GROUP,
            night_lamps: NO_GROUP,
            wipers: [NO_GROUP; 2],
            inside_wipers: [NO_GROUP; 2],
            bonnet: NO_GROUP,
            mirrors: [NO_GROUP; 2],
            front_bumper: NO_GROUP,
            rear_bumper: NO_GROUP,
            spoiler: NO_GROUP,
        }
    }
}

/// Every group is drawn.
const ALL_GROUPS: u32 = u32::MAX;
/// How far the interior view of every car looks down (the driver's looks level).
const INTERIOR_TILT: u32 = 0x200;
/// The axle figure nothing reads, the same for every car.
const UNUSED_AXLE: u32 = 500;

impl ModelFigures {
    /// The model's record; its lights, which the stage loads, start at zero.
    const fn record(&self) -> LightRecord {
        const fn words([x, y, z]: [i32; 3]) -> [u32; 3] {
            [x as u32, y as u32, z as u32]
        }
        let p = &self.parts;
        LightRecord {
            eyes: Eyes {
                driver: words(self.driver_eye),
                driver_tilt: 0,
                interior: words(self.interior_eye),
                interior_tilt: INTERIOR_TILT,
                bonnet_ahead: self.bonnet_eye_ahead as u32,
                bonnet_height: self.bonnet_eye_height,
                plain_bonnet_ahead: self.plain_bonnet_eye_ahead,
            },
            axles: Axles {
                front: self.front_axle,
                rear: self.rear_axle,
                track: self.track,
                height: self.wheel_height,
                unused: UNUSED_AXLE,
            },
            windscreen: [self.windscreen_top, self.windscreen_bottom],
            // In the order of `GroupWord`.
            groups: [
                p.wheels[0],
                p.wheels[1],
                p.wheels[2],
                p.wheels[3],
                p.windows,
                p.night_lamps,
                p.wipers[0],
                p.wipers[1],
                p.inside_wipers[0],
                p.inside_wipers[1],
                p.bonnet,
                p.mirrors[0],
                p.mirrors[1],
                p.front_bumper,
                p.rear_bumper,
                p.spoiler,
                self.far_groups,
                self.inside_groups,
                self.bonnet_groups,
            ],
            lights: [0; 36],
        }
    }
}

/// The figures of the game's 34 cars, by car number.
const FIRST_RECORDS: [ModelFigures; 34] = [
    // 00 renault maxi megane
    ModelFigures {
        driver_eye: [-24064, 70656, -13056],
        interior_eye: [0, 71168, -32256],
        bonnet_eye_ahead: 23296,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1226,
        rear_axle: 1420,
        track: 619,
        wheel_height: 300,
        windscreen_top: [518, 1273, 228],
        windscreen_bottom: [656, 883, 809],
        parts: Parts {
            wheels: [9, 7, 8, 31],
            windows: 6,
            night_lamps: 1,
            wipers: [16, 17],
            inside_wipers: [29, 30],
            bonnet: 10,
            mirrors: [15, 14],
            front_bumper: 13,
            rear_bumper: 11,
            spoiler: 12,
        },
        far_groups: 0x8000FFE6,
        inside_groups: 0xE3F8C01C,
        bonnet_groups: 0x00000404,
    },
    // 01 Vauxhall Astra
    ModelFigures {
        driver_eye: [-23040, 75008, -6144],
        interior_eye: [0, 76032, -19968],
        bonnet_eye_ahead: 23296,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1264,
        rear_axle: 1382,
        track: 655,
        wheel_height: 300,
        windscreen_top: [536, 1258, 207],
        windscreen_bottom: [655, 896, 867],
        parts: Parts {
            wheels: [16, 14, 15, 13],
            windows: 9,
            night_lamps: 3,
            wipers: [26, 23],
            inside_wipers: [30, 29],
            bonnet: 11,
            mirrors: [6, 5],
            front_bumper: 12,
            rear_bumper: 4,
            spoiler: 10,
        },
        far_groups: 0xE481FF7F,
        inside_groups: ALL_GROUPS,
        bonnet_groups: 0x00000800,
    },
    // 02 Seat Cordoba
    ModelFigures {
        driver_eye: [-22784, 70144, -16640],
        interior_eye: [0, 69632, -34304],
        bonnet_eye_ahead: 9216,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1165,
        rear_axle: 1270,
        track: 623,
        wheel_height: 300,
        windscreen_top: [473, 1258, 80],
        windscreen_bottom: [680, 844, 717],
        parts: Parts {
            wheels: [23, 21, 22, 20],
            windows: 11,
            night_lamps: 25,
            wipers: [6, 7],
            inside_wipers: [30, 29],
            bonnet: 18,
            mirrors: [5, 4],
            front_bumper: 1,
            rear_bumper: 17,
            spoiler: 19,
        },
        far_groups: 0x62FE0DFF,
        inside_groups: 0xFE05B334,
        bonnet_groups: 0x00040404,
    },
    // 03 Hyundai Coupe
    ModelFigures {
        driver_eye: [-22272, 68096, -6144],
        interior_eye: [0, 66304, -26112],
        bonnet_eye_ahead: 10496,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1222,
        rear_axle: 1250,
        track: 623,
        wheel_height: 300,
        windscreen_top: [469, 1183, 172],
        windscreen_bottom: [610, 809, 722],
        parts: Parts {
            wheels: [15, 13, 14, 12],
            windows: 10,
            night_lamps: 24,
            wipers: [21, 22],
            inside_wipers: [29, 30],
            bonnet: 11,
            mirrors: [5, 4],
            front_bumper: 3,
            rear_bumper: 6,
            spoiler: 8,
        },
        far_groups: 0xE160FF7F,
        inside_groups: 0x6F860AB6,
        bonnet_groups: 0x0000080E,
    },
    // 04 Subaru Impreza
    ModelFigures {
        driver_eye: [-23808, 71680, -4608],
        interior_eye: [0, 69120, -32512],
        bonnet_eye_ahead: 27136,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1220,
        rear_axle: 1300,
        track: 623,
        wheel_height: 300,
        windscreen_top: [526, 1254, 165],
        windscreen_bottom: [716, 883, 748],
        parts: Parts {
            wheels: [15, 13, 14, 12],
            windows: 16,
            night_lamps: 24,
            wipers: [17, 18],
            inside_wipers: [29, 30],
            bonnet: 5,
            mirrors: [2, 3],
            front_bumper: 7,
            rear_bumper: 4,
            spoiler: 8,
        },
        far_groups: 0x6707F1FF,
        inside_groups: 0xF9380A6E,
        bonnet_groups: 0x01000022,
    },
    // 05 Peugeot 106
    ModelFigures {
        driver_eye: [-23040, 75264, -9216],
        interior_eye: [0, 75008, -26880],
        bonnet_eye_ahead: 13056,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1222,
        rear_axle: 1295,
        track: 654,
        wheel_height: 300,
        windscreen_top: [505, 1328, 196],
        windscreen_bottom: [690, 906, 776],
        parts: Parts {
            wheels: [14, 12, 13, 11],
            windows: 2,
            night_lamps: 26,
            wipers: [22, 23],
            inside_wipers: [29, 30],
            bonnet: 1,
            mirrors: [7, 6],
            front_bumper: 5,
            rear_bumper: 4,
            spoiler: 15,
        },
        far_groups: 0xE4C0FEFF,
        inside_groups: 0x772807C2,
        bonnet_groups: 0x00000002,
    },
    // 06 Citroen Maxo
    ModelFigures {
        driver_eye: [-22016, 73472, -12544],
        interior_eye: [0, 74240, -28416],
        bonnet_eye_ahead: 12288,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1222,
        rear_axle: 1295,
        track: 654,
        wheel_height: 300,
        windscreen_top: [505, 1328, 196],
        windscreen_bottom: [690, 906, 776],
        parts: Parts {
            wheels: [13, 11, 12, 10],
            windows: 22,
            night_lamps: 24,
            wipers: [21, 20],
            inside_wipers: [29, 30],
            bonnet: 6,
            mirrors: [4, 1],
            front_bumper: 3,
            rear_bumper: 7,
            spoiler: 5,
        },
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 07 Mitsubishi Lancer
    ModelFigures {
        driver_eye: [-24832, 72192, -18432],
        interior_eye: [0, 75776, -34560],
        bonnet_eye_ahead: 30208,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1235,
        rear_axle: 1306,
        track: 623,
        wheel_height: 300,
        windscreen_top: [503, 1343, 148],
        windscreen_bottom: [679, 905, 739],
        parts: Parts {
            wheels: [14, 12, 13, 11],
            windows: 15,
            night_lamps: 24,
            wipers: [22, 23],
            inside_wipers: [29, 30],
            bonnet: 7,
            mirrors: [5, 4],
            front_bumper: 1,
            rear_bumper: 6,
            spoiler: 9,
        },
        far_groups: 0x67C0FBF7,
        inside_groups: 0xF92501BC,
        bonnet_groups: 0x00000084,
    },
    // 08 VW Golf
    ModelFigures {
        driver_eye: [-25856, 71936, -14592],
        interior_eye: [0, 70656, -34304],
        bonnet_eye_ahead: 7936,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1165,
        rear_axle: 1372,
        track: 658,
        wheel_height: 300,
        windscreen_top: [506, 1274, 148],
        windscreen_bottom: [697, 903, 669],
        parts: Parts {
            wheels: [17, 15, 16, 14],
            windows: 12,
            night_lamps: 26,
            wipers: [2, 1],
            inside_wipers: [29, 30],
            bonnet: 13,
            mirrors: [22, 21],
            front_bumper: 18,
            rear_bumper: 20,
            spoiler: 19,
        },
        far_groups: 0xE47FFD07,
        inside_groups: 0x67E02E10,
        bonnet_groups: 0x00002000,
    },
    // 09 Nissan Almera
    ModelFigures {
        driver_eye: [-24576, 66304, -13568],
        interior_eye: [0, 68864, -35328],
        bonnet_eye_ahead: 18688,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1199,
        rear_axle: 1336,
        track: 643,
        wheel_height: 300,
        windscreen_top: [517, 1226, 165],
        windscreen_bottom: [723, 876, 730],
        parts: Parts {
            wheels: [13, 12, 14, 11],
            windows: 4,
            night_lamps: 24,
            wipers: [16, 15],
            inside_wipers: [29, 30],
            bonnet: 6,
            mirrors: [8, 9],
            front_bumper: 5,
            rear_bumper: 10,
            spoiler: 18,
        },
        far_groups: 0xE105FF7F,
        inside_groups: 0x7F7803CA,
        bonnet_groups: 0x00000044,
    },
    // 10 Proton Wira
    ModelFigures {
        driver_eye: [24832, 75520, -10496],
        interior_eye: [0, 74240, -31744],
        bonnet_eye_ahead: 33024,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1202,
        rear_axle: 1306,
        track: 623,
        wheel_height: 300,
        windscreen_top: [523, 1346, 187],
        windscreen_bottom: [751, 917, 749],
        parts: Parts {
            wheels: [15, 13, 14, 12],
            windows: 4,
            night_lamps: 23,
            wipers: [21, 22],
            inside_wipers: [29, 30],
            bonnet: 5,
            mirrors: [10, 9],
            front_bumper: 3,
            rear_bumper: 8,
            spoiler: 11,
        },
        far_groups: 0xF0E0FFFB,
        inside_groups: 0x639F0FA6,
        bonnet_groups: 0x00000020,
    },
    // 11 Citroen Saxo
    ModelFigures {
        driver_eye: [-22016, 73472, -12544],
        interior_eye: [0, 74240, -28416],
        bonnet_eye_ahead: 12288,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1222,
        rear_axle: 1295,
        track: 654,
        wheel_height: 300,
        windscreen_top: [505, 1328, 196],
        windscreen_bottom: [690, 906, 776],
        parts: Parts {
            wheels: [13, 11, 12, 10],
            windows: 22,
            night_lamps: 24,
            wipers: [21, 20],
            inside_wipers: [29, 30],
            bonnet: 6,
            mirrors: [4, 1],
            front_bumper: 3,
            rear_bumper: 7,
            spoiler: 5,
        },
        far_groups: 0xE1F03EFF,
        inside_groups: 0x6E8A4352,
        bonnet_groups: 0x000002C4,
    },
    // 12 Honda Civic
    ModelFigures {
        driver_eye: [22272, 75264, -8448],
        interior_eye: [0, 74496, -26624],
        bonnet_eye_ahead: 31232,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1375,
        rear_axle: 1362,
        track: 610,
        wheel_height: 300,
        windscreen_top: [579, 1328, 212],
        windscreen_bottom: [734, 907, 834],
        parts: Parts {
            wheels: [17, 15, 16, 14],
            windows: 7,
            night_lamps: 24,
            wipers: [9, 10],
            inside_wipers: [29, 30],
            bonnet: 5,
            mirrors: [13, 13],
            front_bumper: 2,
            rear_bumper: 3,
            spoiler: 18,
        },
        far_groups: 0xE187E7BF,
        inside_groups: 0x7F482970,
        bonnet_groups: 0x00000020,
    },
    // 13 Nissan Micra
    ModelFigures {
        driver_eye: [-20736, 68864, 2560],
        interior_eye: [0, 72704, -11264],
        bonnet_eye_ahead: 11776,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1222,
        rear_axle: 1152,
        track: 560,
        wheel_height: 300,
        windscreen_top: [503, 1248, 417],
        windscreen_bottom: [602, 863, 817],
        parts: Parts {
            wheels: [16, 14, 15, 13],
            windows: 9,
            night_lamps: 26,
            wipers: [12, 11],
            inside_wipers: [29, 30],
            bonnet: 3,
            mirrors: [6, 5],
            front_bumper: 2,
            rear_bumper: 4,
            spoiler: 22,
        },
        far_groups: 0x4741FAFF,
        inside_groups: 0x7C8601EA,
        bonnet_groups: 0x0000008A,
    },
    // 14 Peugeot 206
    ModelFigures {
        driver_eye: [-23040, 72448, -6656],
        interior_eye: [0, 74752, -22016],
        bonnet_eye_ahead: 22528,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1222,
        rear_axle: 1232,
        track: 654,
        wheel_height: 300,
        windscreen_top: [492, 1267, 191],
        windscreen_bottom: [700, 902, 792],
        parts: Parts {
            wheels: [13, 11, 12, 10],
            windows: 9,
            night_lamps: 28,
            wipers: [15, 16],
            inside_wipers: [29, 30],
            bonnet: 14,
            mirrors: [7, 8],
            front_bumper: 2,
            rear_bumper: 4,
            spoiler: 23,
        },
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 15 Ford Escort RS2000
    ModelFigures {
        driver_eye: [-22016, 72192, -11520],
        interior_eye: [0, 72960, -29440],
        bonnet_eye_ahead: 14592,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1261,
        rear_axle: 1327,
        track: 591,
        wheel_height: 300,
        windscreen_top: [516, 1291, 172],
        windscreen_bottom: [663, 893, 758],
        parts: Parts {
            wheels: [15, 13, 14, 12],
            windows: 11,
            night_lamps: 4,
            wipers: [17, 18],
            inside_wipers: [29, 30],
            bonnet: 16,
            mirrors: [3, 3],
            front_bumper: 5,
            rear_bumper: 6,
            spoiler: 10,
        },
        far_groups: 0xF007FFF9,
        inside_groups: 0x6F31031E,
        bonnet_groups: 0x00010080,
    },
    // 16 Skoda Octavia
    ModelFigures {
        driver_eye: [-23040, 74496, -6912],
        interior_eye: [0, 75520, -26368],
        bonnet_eye_ahead: 29440,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1256,
        rear_axle: 1262,
        track: 603,
        wheel_height: 300,
        windscreen_top: [508, 1343, 256],
        windscreen_bottom: [656, 902, 837],
        parts: Parts {
            wheels: [16, 14, 15, 13],
            windows: 4,
            night_lamps: 24,
            wipers: [23, 22],
            inside_wipers: [29, 30],
            bonnet: 8,
            mirrors: [6, 7],
            front_bumper: 2,
            rear_bumper: 5,
            spoiler: 12,
        },
        far_groups: 0xE1C1F3FF,
        inside_groups: 0x7F0A0FC2,
        bonnet_groups: 0x00000100,
    },
    // 17 Seat Ibiza
    ModelFigures {
        driver_eye: [-22784, 70144, -16640],
        interior_eye: [0, 70912, -26112],
        bonnet_eye_ahead: 5632,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1165,
        rear_axle: 1270,
        track: 623,
        wheel_height: 300,
        windscreen_top: [473, 1246, 80],
        windscreen_bottom: [680, 844, 717],
        parts: Parts {
            wheels: [23, 25, 22, 24],
            windows: 6,
            night_lamps: 5,
            wipers: [8, 7],
            inside_wipers: [29, 30],
            bonnet: 21,
            mirrors: [3, 4],
            front_bumper: 13,
            rear_bumper: 12,
            spoiler: 9,
        },
        far_groups: 0x6BE03FFB,
        inside_groups: 0x783E483C,
        bonnet_groups: 0x00200400,
    },
    // 18 Skoda Felicia
    ModelFigures {
        driver_eye: [-22784, 79360, -6656],
        interior_eye: [0, 79104, -25856],
        bonnet_eye_ahead: 24320,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1178,
        rear_axle: 1289,
        track: 590,
        wheel_height: 300,
        windscreen_top: [533, 1403, 260],
        windscreen_bottom: [709, 966, 699],
        parts: Parts {
            wheels: [22, 20, 16, 21],
            windows: 23,
            night_lamps: 1,
            wipers: [19, 18],
            inside_wipers: [29, 30],
            bonnet: 25,
            mirrors: [7, 6],
            front_bumper: 8,
            rear_bumper: 3,
            spoiler: 24,
        },
        far_groups: 0xE3FD03FB,
        inside_groups: 0x7E00E6F4,
        bonnet_groups: 0x02000000,
    },
    // 19 Proton Compact
    ModelFigures {
        driver_eye: [-23296, 76544, -9728],
        interior_eye: [0, 76544, -26624],
        bonnet_eye_ahead: 27136,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1222,
        rear_axle: 1214,
        track: 582,
        wheel_height: 300,
        windscreen_top: [534, 1339, 142],
        windscreen_bottom: [749, 915, 741],
        parts: Parts {
            wheels: [20, 22, 19, 21],
            windows: 9,
            night_lamps: 3,
            wipers: [24, 23],
            inside_wipers: [29, 30],
            bonnet: 6,
            mirrors: [18, 18],
            front_bumper: 5,
            rear_bumper: 1,
            spoiler: 4,
        },
        far_groups: 0xF1FC03FF,
        inside_groups: 0x6604CDC8,
        bonnet_groups: 0x00000040,
    },
    // 20 Ford Maxi
    ModelFigures {
        driver_eye: [-22016, 72192, -11520],
        interior_eye: [0, 72960, -29440],
        bonnet_eye_ahead: 17664,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1261,
        rear_axle: 1319,
        track: 673,
        wheel_height: 300,
        windscreen_top: [516, 1291, 172],
        windscreen_bottom: [663, 893, 758],
        parts: Parts {
            wheels: [28, 26, 27, 25],
            windows: 9,
            night_lamps: 1,
            wipers: [13, 14],
            inside_wipers: [29, 30],
            bonnet: 24,
            mirrors: [12, 10],
            front_bumper: 2,
            rear_bumper: 5,
            spoiler: 6,
        },
        far_groups: 0xFF00377F,
        inside_groups: 0x61F31D92,
        bonnet_groups: 0x01000018,
    },
    // 21 Ford Puma
    ModelFigures {
        driver_eye: [-22016, 72192, -11520],
        interior_eye: [0, 72960, -29440],
        bonnet_eye_ahead: 11520,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1267,
        rear_axle: 1191,
        track: 633,
        wheel_height: 300,
        windscreen_top: [462, 1199, 196],
        windscreen_bottom: [671, 859, 798],
        parts: Parts {
            wheels: [11, 9, 10, 8],
            windows: 14,
            night_lamps: 2,
            wipers: [19, 20],
            inside_wipers: [30, 16],
            bonnet: 5,
            mirrors: [17, 1],
            front_bumper: 3,
            rear_bumper: 4,
            spoiler: 29,
        },
        far_groups: 0xE01B7F7F,
        inside_groups: 0x564390E6,
        bonnet_groups: 0x00002020,
    },
    // 22 Mitsubishi EVO 4
    ModelFigures {
        driver_eye: [24832, 72192, -18432],
        interior_eye: [0, 75776, -34560],
        bonnet_eye_ahead: 30208,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1235,
        rear_axle: 1306,
        track: 623,
        wheel_height: 300,
        windscreen_top: [503, 1343, 148],
        windscreen_bottom: [679, 905, 739],
        parts: Parts {
            wheels: [14, 12, 13, 11],
            windows: 15,
            night_lamps: 24,
            wipers: [22, 23],
            inside_wipers: [29, 30],
            bonnet: 7,
            mirrors: [5, 4],
            front_bumper: 1,
            rear_bumper: 6,
            spoiler: 9,
        },
        far_groups: 0x67C0FBF7,
        inside_groups: 0xF92501BC,
        bonnet_groups: 0x00000084,
    },
    // 23 MF Supercar
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 0.43,
        plain_bonnet_eye_ahead: 0.75,
        front_axle: 1158,
        rear_axle: 1200,
        track: 670,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts::wheels_alone([12, 10, 11, 9]),
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 24 MF Boyota
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.47,
        front_axle: 1231,
        rear_axle: 1309,
        track: 628,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts {
            wheels: [12, 13, 11, 14],
            windows: 4,
            wipers: [23, 24],
            inside_wipers: [29, 30],
            ..Parts::NONE
        },
        far_groups: ALL_GROUPS,
        inside_groups: 0x6E658642,
        bonnet_groups: 0x00000040,
    },
    // 25 Pug 309
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.47,
        front_axle: 1185,
        rear_axle: 1287,
        track: 628,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts::wheels_alone([8, 6, 7, 5]),
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 26 Skip
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 1.23,
        plain_bonnet_eye_ahead: 0.65,
        front_axle: 759,
        rear_axle: 736,
        track: 546,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts::wheels_alone([4, 2, 3, 1]),
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 27 Potato
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 1.16,
        plain_bonnet_eye_ahead: -0.17,
        front_axle: 727,
        rear_axle: 703,
        track: 628,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts::wheels_alone([4, 2, 3, 1]),
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 28 Cow
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 1.16,
        plain_bonnet_eye_ahead: 0.39,
        front_axle: 537,
        rear_axle: 610,
        track: 372,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts::wheels_alone([6, 4, 5, 3]),
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 29 Sheep
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 0.6,
        plain_bonnet_eye_ahead: -0.23,
        front_axle: 439,
        rear_axle: 367,
        track: 372,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts::wheels_alone([6, 4, 5, 3]),
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 30 RC Ibiza
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 0.54,
        plain_bonnet_eye_ahead: 1.52,
        front_axle: 1606,
        rear_axle: 1486,
        track: 748,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts::wheels_alone([5, 7, 4, 6]),
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 31 Volvo Estate
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 0.54,
        plain_bonnet_eye_ahead: 1.52,
        front_axle: 1606,
        rear_axle: 1486,
        track: 748,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts::wheels_alone([5, 7, 4, 6]),
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 32 Local Shop
    ModelFigures {
        driver_eye: [-23040, 72448, -14848],
        interior_eye: [0, 74752, -34304],
        bonnet_eye_ahead: 30720,
        bonnet_eye_height: 1.85,
        plain_bonnet_eye_ahead: 0.6,
        front_axle: 1246,
        rear_axle: 1426,
        track: 631,
        wheel_height: 300,
        windscreen_top: [496, 1309, 112],
        windscreen_bottom: [679, 893, 717],
        parts: Parts::wheels_alone([4, 2, 3, 1]),
        far_groups: ALL_GROUPS,
        inside_groups: ALL_GROUPS,
        bonnet_groups: ALL_GROUPS,
    },
    // 33 Renault Sport Clio
    ModelFigures {
        driver_eye: [-24064, 70656, -13056],
        interior_eye: [0, 71168, -32256],
        bonnet_eye_ahead: 23296,
        bonnet_eye_height: 0.71,
        plain_bonnet_eye_ahead: 0.0,
        front_axle: 1201,
        rear_axle: 1390,
        track: 619,
        wheel_height: 300,
        windscreen_top: [540, 1332, 180],
        windscreen_bottom: [658, 945, 757],
        parts: Parts {
            wheels: [9, 7, 8, 31],
            windows: 6,
            night_lamps: 1,
            wipers: [16, 17],
            inside_wipers: [29, 30],
            bonnet: 10,
            mirrors: [15, 14],
            front_bumper: 13,
            rear_bumper: 11,
            spoiler: 12,
        },
        far_groups: 0x8000FFE6,
        inside_groups: 0xE3F8C01C,
        bonnet_groups: 0x00000404,
    },
];

/// The models' records: the game's 34, then (from `FIRST_REPLACED_RECORD`, after the place a kind that
/// is none of the known ones is read from) the records of the cars with a model of their own: those of
/// the game with another model, then those mods add (`FIRST_OWN_RECORD`), as many as there are.
#[derive(Clone)]
pub struct LightRecords {
    pub records: [LightRecord; 34],
    /// The own records laid, up to the last one (those between that no car has are empty).
    pub own: Vec<LightRecord>,
}

impl LightRecords {
    /// The 34 models' records as the game starts.
    pub const fn new() -> Self {
        let mut records = [const { LightRecord::EMPTY }; 34];
        let mut k = 0;
        while k < 34 {
            records[k] = FIRST_RECORDS[k].record();
            k += 1;
        }
        LightRecords {
            records,
            own: Vec::new(),
        }
    }

    /// The record of model `place`: one of the game's 34, or a car's own (`FIRST_REPLACED_RECORD`
    /// on); none past the last one laid.
    pub fn record(&self, place: u32) -> Option<&LightRecord> {
        match place.checked_sub(FIRST_REPLACED_RECORD) {
            None => self.records.get(place as usize),
            Some(own) => self.own.get(own as usize),
        }
    }

    /// The record of each car with a model of its own made from its base car's (the figures the model
    /// does not name, the lights' places among them) and the model's figures. The list of own
    /// records grows to hold it. A place before the own records' is left alone.
    pub fn lay_own(&mut self, base: usize, own: &rc2k_core::race::car_model::OwnModel) {
        let Some(at) = own.record.checked_sub(FIRST_REPLACED_RECORD) else {
            return;
        };
        let Some(base) = self.records.get(base).cloned() else {
            return;
        };
        let at = at as usize;
        if self.own.len() <= at {
            self.own.resize(at + 1, LightRecord::EMPTY);
        }
        let record = &mut self.own[at];
        *record = base;
        record.axles = Axles::from_words(own.axles);
        record.groups = rc2k_core::race::car_model::group_words(own.cabin.is_some());
        if let Some(eye) = own.driver_eye {
            record.eyes.driver = eye;
        }
        if let Some(eye) = own.interior_eye {
            record.eyes.interior = eye;
        }
        if let Some(windscreen) = &own.windscreen {
            record.windscreen = windscreen.record_words();
        }
        if let Some(lights) = &own.lights {
            record.lights.fill(0);
            for (place, light) in record.lights.as_chunks_mut::<3>().0.iter_mut().zip(lights) {
                *place = *light;
            }
        }
    }
}

/// The records as one reader finds them: the game's thread's own (read through the store when
/// used), or a drawing part's share of them.
#[derive(Clone, Copy)]
pub enum LightRecordsRef<'a> {
    Store(&'a DrawArc<LightRecords>),
    Copy(&'a LightRecords),
}

impl LightRecordsRef<'_> {
    /// `f` on the records as they stand (a short read: nothing in `f` may write the store).
    pub fn read<R>(self, f: impl FnOnce(&LightRecords) -> R) -> R {
        match self {
            Self::Store(store) => f(&store.borrow()),
            Self::Copy(records) => f(records),
        }
    }

    /// `LightRecords::record` of the model `place`, as it stands.
    pub fn of_model<R>(self, place: u32, f: impl FnOnce(&LightRecord) -> R) -> Option<R> {
        self.read(|records| records.record(place).map(f))
    }

    /// `LightRecords::group_at` on the records as they stand.
    pub fn group_at(
        self,
        gear: &crate::physics::gear_store::GearFigures,
        index: u32,
        word: GroupWord,
    ) -> Result<u32, crate::errors::BadInput> {
        self.read(|records| records.group_at(gear, index, word))
    }
}

impl<'a> From<&'a ArcRead<LightRecords>> for LightRecordsRef<'a> {
    fn from(share: &'a ArcRead<LightRecords>) -> Self {
        Self::Copy(share)
    }
}

impl LightRecords {
    /// A part's group (or a view's groups) of model `index`. The index is not bounded: the place after
    /// the 34 records (the one a kind none of the known ones gets) reads on into the gear figures,
    /// where the record's groups fall on the test drive's speed samples; anything further is refused.
    pub fn group_at(
        &self,
        gear: &crate::physics::gear_store::GearFigures,
        index: u32,
        word: GroupWord,
    ) -> Result<u32, crate::errors::BadInput> {
        const PAST: &str = "a model's record past the light records";
        if let Some(record) = self.record(index) {
            return Ok(record.group(word));
        }
        if index as usize != self.records.len() {
            return Err(crate::errors::BadInput(PAST));
        }
        // The word's place from the start of the record that is not there; the word that followed the
        // records is skipped, and the figures' samples start 14 words before the groups.
        const GROUPS_AT: usize = core::mem::offset_of!(LightRecord, groups) / 4;
        const SAMPLES_AT: usize = 0x38 / 4;
        gear.test_speeds
            .get(GROUPS_AT + word as usize - 1 - SAMPLES_AT)
            .map(|speed| speed.to_bits())
            .ok_or(crate::errors::BadInput(PAST))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts that can come off a car are outside it, so each is among the groups drawn from
    /// afar; the Seat Cordoba's rear bumper was once its roll cage, which is not.
    #[test]
    fn the_parts_that_come_off_are_outside_the_car() {
        const CARS_WITH_PARTS: usize = 23;
        let records = LightRecords::new();
        for (car, record) in records.records[..CARS_WITH_PARTS].iter().enumerate() {
            for part in [
                GroupWord::NightLamps,
                GroupWord::Bonnet,
                GroupWord::MirrorA,
                GroupWord::MirrorB,
                GroupWord::FrontBumper,
                GroupWord::RearBumper,
                GroupWord::Spoiler,
            ] {
                let drawn_far = record.group(GroupWord::FarGroups) >> record.group(part) & 1 != 0;
                assert!(drawn_far, "car {car}, {part:?}");
            }
        }
        assert_eq!(records.records[2].group(GroupWord::RearBumper), 17);
    }

    #[test]
    fn a_record_past_the_last_reads_on_into_the_gear_figures_and_no_further() {
        // The furthest part read: the spoiler of the kind past the 34 (`scene::load_object`).
        let gear = &*crate::test_support::own::race().physics.gear();
        let records = LightRecords::new();
        assert!(records.group_at(gear, 34, GroupWord::Spoiler).is_ok());
        assert_eq!(
            records.group_at(gear, 34, GroupWord::WheelFrontLeft).ok(),
            Some(gear.test_speeds[7].to_bits())
        );
        // An own record is there once laid, however far, and none past the last.
        let mut records = records;
        let far = FIRST_REPLACED_RECORD + 500;
        assert!(
            records
                .group_at(gear, far, GroupWord::WheelFrontLeft)
                .is_err()
        );
        records.own.resize(501, LightRecord::EMPTY);
        assert!(
            records
                .group_at(gear, far, GroupWord::WheelFrontLeft)
                .is_ok()
        );
        assert!(
            records
                .group_at(gear, far + 1, GroupWord::WheelFrontLeft)
                .is_err()
        );
    }
}
