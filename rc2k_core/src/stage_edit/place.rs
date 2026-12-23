//! Where the editors may stand the car: the rules of the place mode's click. The car is put on the
//! face the click hits, so the face has to be one a car can stand on, and the ground the game finds
//! under the place has to be that face's, not another level's or none.

use super::describe::Class;

/// How far the car's settled height may differ from the height of the face clicked, in units
/// (metres): a car stands a little above the ground, and a ground found far from the face is not
/// the one clicked.
pub const REACH: f64 = 3.0;

/// Why the car cannot stand on a face of this class, or none when it can.
pub fn refusal(class: Class) -> Option<&'static str> {
    match class {
        Class::Road | Class::Ground => None,
        Class::Wall => Some("that is a wall, click the ground or the road"),
        Class::Fence => Some("that is a fence, click the ground or the road"),
        Class::Scenery => Some("the car does not drive on that face, click the ground or the road"),
        _ => Some("that is not a face of the ground, click the ground or the road"),
    }
}

/// Whether the car settled at `settled` (height in units, metres) stands on the face clicked at
/// `clicked`.
pub fn stands_on(clicked: f64, settled: f64) -> bool {
    (settled - clicked).abs() <= REACH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_and_the_road_take_the_car() {
        assert_eq!(refusal(Class::Road), None);
        assert_eq!(refusal(Class::Ground), None);
    }

    #[test]
    fn walls_fences_scenery_and_markers_are_refused_with_a_reason() {
        for class in [
            Class::Wall,
            Class::Fence,
            Class::Scenery,
            Class::Object(5),
            Class::Lamp,
        ] {
            assert!(refusal(class).is_some(), "{class:?}");
        }
    }

    #[test]
    fn a_ground_far_from_the_face_is_not_the_one_clicked() {
        assert!(stands_on(50.0, 50.9));
        assert!(stands_on(50.0, 48.0));
        assert!(!stands_on(50.0, 60.0));
        assert!(!stands_on(50.0, -4000.0));
    }
}
