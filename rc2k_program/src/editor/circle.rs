//! The circle that holds a set of places, for the one question that finds the faces round them all
//! (`EditorQuery::FacesNear` asks for the faces with a corner in a circle).

/// A circle on the plan: its middle and its radius, in thousandths of a metre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Circle {
    pub x_mm: i64,
    pub z_mm: i64,
    pub radius_mm: i64,
}

/// Course units to thousandths of a metre, rounded.
fn millimetres(units: i32) -> i64 {
    (i64::from(units) * 1000 + 32768).div_euclid(65536)
}

/// The circle round `places` (course units, `[x, y, z]`) with `margin_mm` to spare, the middle of
/// their bounding box its middle. `None`: no place, or the circle would be wider than `widest_mm`.
pub fn round(places: &[[i32; 3]], margin_mm: i64, widest_mm: i64) -> Option<Circle> {
    if places.is_empty() {
        return None;
    }
    let (mut low, mut high) = ([i64::MAX; 2], [i64::MIN; 2]);
    for place in places {
        for (k, axis) in [0, 2].into_iter().enumerate() {
            low[k] = low[k].min(millimetres(place[axis]));
            high[k] = high[k].max(millimetres(place[axis]));
        }
    }
    // Half the bounding box's diagonal, rounded up (whole numbers: the library has no `std`).
    let (wide, deep) = (
        u128::from((high[0] - low[0]).unsigned_abs()),
        u128::from((high[1] - low[1]).unsigned_abs()),
    );
    let squared = wide * wide + deep * deep;
    let mut diagonal = squared.isqrt();
    if diagonal * diagonal < squared {
        diagonal += 1;
    }
    let radius_mm = i64::try_from(diagonal.div_ceil(2))
        .ok()?
        .checked_add(margin_mm)?;
    (radius_mm <= widest_mm).then_some(Circle {
        x_mm: (low[0] + high[0]).div_euclid(2),
        z_mm: (low[1] + high[1]).div_euclid(2),
        radius_mm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const METRE: i32 = 65536;

    #[test]
    fn one_place_is_a_circle_of_the_margin() {
        let c = round(&[[3 * METRE, 7, -2 * METRE]], 40, 1000).unwrap();
        assert_eq!(
            c,
            Circle {
                x_mm: 3000,
                z_mm: -2000,
                radius_mm: 40
            }
        );
    }

    #[test]
    fn the_circle_holds_every_place_with_the_margin() {
        let places = [
            [0, 0, 0],
            [6 * METRE, 5, 0],
            [0, 0, 8 * METRE],
            [6 * METRE, 0, 8 * METRE],
        ];
        let c = round(&places, 40, 20_000).unwrap();
        assert_eq!((c.x_mm, c.z_mm), (3000, 4000));
        // The box's corners are 5 m from its middle.
        assert_eq!(c.radius_mm, 5040);
        for p in places {
            let (dx, dz) = (millimetres(p[0]) - c.x_mm, millimetres(p[2]) - c.z_mm);
            assert!(((dx * dx + dz * dz) as f64).sqrt() <= c.radius_mm as f64);
        }
    }

    #[test]
    fn places_too_far_apart_or_none_have_no_circle() {
        assert_eq!(round(&[], 40, 1000), None);
        assert_eq!(round(&[[0; 3], [100 * METRE, 0, 0]], 40, 10_000), None);
    }
}
