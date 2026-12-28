//! Where each car's exhaust ends: the place its smoke comes from, and the flames of a gear change.

/// A place as the effects use it, in millimetres: how far behind the car's middle, above the ground, to
/// the right.
pub type ExhaustPlace = [f32; 3];

/// The game's 34 cars'.
#[rustfmt::skip]
const PLACES: [ExhaustPlace; 34] = [
    [2070.1, 265.6, -572.5],
    [2055.2, 271.4, -453.4],
    [2167.5, 229.9, -463.5],
    [2232.2, 265.9, 472.5],
    [2204.0, 275.5, 427.5],
    [2012.3, 182.2, -486.1],
    [2132.9, 296.0, 476.5],
    [2384.4, 236.3, -547.2],
    [2184.4, 173.5, -411.8],
    [2200.1, 252.0, 396.1],
    [2444.9, 259.8, -458.9],
    [2019.6, 240.2, -513.8],
    [2128.0, 232.8, 476.5],
    [1874.5, 244.1, 392.2],
    [2037.8, 203.6, -538.7],
    [2243.2, 263.7, -538.6],
    [2343.1, 319.1, -501.5],
    [2135.3, 220.0, -414.0],
    [1947.3, 340.3, -548.3],
    [2029.5, 220.0, -454.1],
    [2238.6, 299.3, -264.7],
    [2024.5, 224.5, 405.7],
    [2365.3, 236.1, -542.2],
    [1850.0, 350.0, -400.0],
    [2060.0, 280.0, 480.0],
    [2120.0, 260.0, -520.0],
    [1120.0, 180.0, 0.0],
    [1120.0, 1120.0, 0.0],
    [950.0, 1600.0, -300.0],
    [800.0, 1000.0, -300.0],
    [2500.0, 250.0, 0.0],
    [1450.0, 2800.0, -0.0],
    [1450.0, 2800.0, -0.0],
    [1929.0, 307.0, -174.0],
];

/// The place for a car: its own model's (millimetres: to the right, above the ground, ahead), or that of
/// the game's car `model`; `None` past the game's cars.
pub fn exhaust_place(own_mm: Option<[i32; 3]>, model: u32) -> Option<ExhaustPlace> {
    match own_mm {
        Some([right, up, ahead]) => Some([-ahead, up, right].map(|mm| mm as f32)),
        None => PLACES.get(model as usize).copied(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_of_its_own_places_the_exhaust_and_the_rest_have_the_games() {
        assert_eq!(exhaust_place(None, 0), Some([2070.1, 265.6, -572.5]));
        assert_eq!(exhaust_place(None, 33), Some([1929.0, 307.0, -174.0]));
        assert_eq!(exhaust_place(None, 34), None);
        assert_eq!(
            exhaust_place(Some([-500, 250, -2000]), 7),
            Some([2000.0, 250.0, -500.0])
        );
    }
}
