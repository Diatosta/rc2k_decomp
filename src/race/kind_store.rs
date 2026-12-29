//! The known-kind tables: the per-kind tables of the cars in force, the game's 34 and those mods
//! add, a row a car, made from the cars' data (`rc2k_core::race::car_def`; `race::active_cars` holds
//! the ones in force) (pictures, object kinds, file and icon numbers, view, wheel, hit and part flags).

#[derive(Clone)]
pub struct KindTables {
    /// A known kind's first picture, the cars (`scene::known_kind_picture`).
    pub known_kind_pictures: Vec<u32>,
    /// Each car's eight pictures (`race::set_all_plates`, `scene::set_up_front_end_scene`): the first
    /// and the seven after it for the game's cars, the eight the mod gave for a car of its own model.
    pub car_pictures: Vec<[u32; 8]>,
    /// The known kinds of the cars (`scene::known_kind`, `scene::load_object`,
    /// `scene::list_object_face`).
    pub known_object_kinds: Vec<u32>,
    /// Per kind, the first of the two kind tables a car's objects use (`race::objects`).
    pub kind_10_table: Vec<u32>,
    /// Per kind, the second of the two kind tables a car's objects use (`race::objects`).
    pub kind_11_table: Vec<u32>,
    /// Each known kind's file number (`race::mud`).
    pub car_file_numbers: Vec<u32>,
    /// Per car kind, the index of its light record (`race::frame_draw::scene_objects` picks
    /// the record by it).
    pub kind_light_records: Vec<u32>,
    /// Each known kind's icon number (`scene::car_icon_number`).
    pub car_icon_numbers: Vec<u32>,
    /// Per kind, non-zero when it has views / keeps the light figure
    /// (`drive::next_camera_view`, `physics::update_camera`, `race::race_shell`).
    pub kind_has_views: Vec<u32>,
    /// Per kind, non-zero when the car collects mud (`physics::accumulate_mud` adds the mud
    /// amounts only for such kinds; the amounts are `mud_thrown_in` / `mud_splashes_in`, used by
    /// `race::update_mud_texture`).
    pub kind_gets_mud: Vec<u32>,
    /// Per kind, non-zero when its hits sound (`physics::sound_hit_parts`).
    pub kind_hit_sounds: Vec<u32>,
    /// Per kind, non-zero when its parts show (`race::frame_draw`).
    pub kind_shows_parts: Vec<u32>,
}

impl KindTables {
    /// The tables of `cars`: the game's 34 and the cars mods add.
    pub fn of(cars: &[rc2k_core::race::car_def::CarDef]) -> Self {
        let column = |read: fn(&rc2k_core::race::car_def::KindRow) -> u32| -> Vec<u32> {
            cars.iter().map(|car| read(&car.kinds)).collect()
        };
        KindTables {
            known_kind_pictures: column(|k| k.picture),
            car_pictures: cars
                .iter()
                .map(|car| {
                    car.own.map_or_else(
                        || rc2k_core::race::stage_objects::car_pictures(car.kinds.picture),
                        |own| own.pictures,
                    )
                })
                .collect(),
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
