//! The known-kind tables: the per-kind tables of 34 known cars, made from the cars' data
//! (`rc2k_core::race::car_def`; `mods::cars` holds the ones in force) (pictures, object kinds, file and
//! icon numbers, view, wheel, hit and part flags).

use rc2k_core::race::car_def::MAX_CARS;

#[derive(Clone, Copy)]
pub struct KindTables {
    /// A known kind's first picture, the cars (`scene::known_kind_picture`).
    pub known_kind_pictures: [u32; MAX_CARS],
    /// Each car's eight pictures (`race::set_all_plates`, `scene::set_up_front_end_scene`): the first
    /// and the seven after it for the game's cars, the eight the mod gave for a car of its own model.
    pub car_pictures: [[u32; 8]; MAX_CARS],
    /// The known kinds of the cars (`scene::known_kind`, `scene::load_object`,
    /// `scene::list_object_face`).
    pub known_object_kinds: [u32; MAX_CARS],
    /// Per kind, the first of the two kind tables a car's objects use (`race::objects`).
    pub kind_10_table: [u32; MAX_CARS],
    /// Per kind, the second of the two kind tables a car's objects use (`race::objects`).
    pub kind_11_table: [u32; MAX_CARS],
    /// Each known kind's file number (`race::mud`).
    pub car_file_numbers: [u32; MAX_CARS],
    /// Per car kind, the index of its light record (`race::frame_draw::scene_objects` picks
    /// the record by it).
    pub kind_light_records: [u32; MAX_CARS],
    /// Each known kind's icon number (`scene::car_icon_number`).
    pub car_icon_numbers: [u32; MAX_CARS],
    /// Per kind, non-zero when it has views / keeps the light figure
    /// (`drive::next_camera_view`, `physics::update_camera`, `race::race_shell`).
    pub kind_has_views: [u32; MAX_CARS],
    /// Per kind, non-zero when the car collects mud (`physics::accumulate_mud` adds the mud
    /// amounts only for such kinds; the amounts are `mud_thrown_in` / `mud_splashes_in`, used by
    /// `race::update_mud_texture`).
    pub kind_gets_mud: [u32; MAX_CARS],
    /// Per kind, non-zero when its hits sound (`physics::sound_hit_parts`).
    pub kind_hit_sounds: [u32; MAX_CARS],
    /// Per kind, non-zero when its parts show (`race::frame_draw`).
    pub kind_shows_parts: [u32; MAX_CARS],
}

impl KindTables {
    /// The tables of `cars`: the game's 34 and the cars mods add (the rows after them are empty).
    pub fn of(cars: &[rc2k_core::race::car_def::CarDef]) -> Self {
        let column = |read: fn(&rc2k_core::race::car_def::KindRow) -> u32| {
            let mut column = [0; MAX_CARS];
            for (to, car) in column.iter_mut().zip(cars) {
                *to = read(&car.kinds);
            }
            column
        };
        KindTables {
            known_kind_pictures: column(|k| k.picture),
            car_pictures: {
                let mut rows = [[0; 8]; MAX_CARS];
                for (to, car) in rows.iter_mut().zip(cars) {
                    *to = car.own.map_or_else(
                        || rc2k_core::race::stage_objects::car_pictures(car.kinds.picture),
                        |own| own.pictures,
                    );
                }
                rows
            },
            known_object_kinds: column(|k| k.object),
            kind_10_table: column(|k| k.table_10),
            kind_11_table: column(|k| k.table_11),
            car_file_numbers: column(|k| k.file_number),
            kind_light_records: column(|k| k.light_record),
            car_icon_numbers: column(|k| k.icon),
            kind_has_views: column(|k| k.has_views),
            kind_gets_mud: column(|k| k.gets_mud),
            kind_hit_sounds: column(|k| k.hit_sounds),
            kind_shows_parts: column(|k| k.shows_parts),
        }
    }
}
