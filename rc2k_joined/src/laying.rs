//! How a face lays a picture on its corners, and how a picture laid one way is laid the other
//! way, so that the second picture of a fading face runs along the road as it does in its own
//! stage.

use super::profile::pattern_place;
use crate::game::CORNER_UV_OFFSETS;

/// How a face lays a texture: the corner pattern its corners are in (`Style::pattern`, where each
/// corner is on the road) and the order of its picture (`Style::orders`, which record corner each
/// face corner takes its picture position from).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Laying {
    pub pattern: u8,
    pub order: u8,
}

impl Laying {
    /// The record corner (0 .. 3) the picture position of the face's corner `k` is the record's.
    fn record_corner(self, k: usize) -> usize {
        CORNER_UV_OFFSETS[usize::from(self.order & 7) * 4 + k] as usize / 4
    }

    /// The face corner of this laying that is at `place` of the face.
    fn corner_at(self, place: (usize, usize)) -> Option<usize> {
        (0..4).find(|&k| pattern_place(self.pattern, k) == place)
    }

    /// The order a face whose corners are in `pattern` gives this laying's picture so that the
    /// picture runs as this laying runs it: the order whose corner `k` takes the record corner
    /// this laying has at the place of corner `k`. None where no order does.
    pub fn order_on(self, pattern: u8) -> Option<u8> {
        let wanted: Vec<usize> = (0..4)
            .map(|k| {
                self.corner_at(pattern_place(pattern, k))
                    .map(|j| self.record_corner(j))
            })
            .collect::<Option<_>>()?;
        (0..8u8).find(|&order| {
            let own = Self { order, pattern };
            (0..4).all(|k| own.record_corner(k) == wanted[k])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_laying_carries_over_to_another_corner_pattern() {
        // The patterns that put the four corners at the four places.
        let patterns: Vec<u8> = (0..=255u8)
            .filter(|p| (0..4).fold(0u8, |seen, k| seen | 1 << ((p >> (2 * k)) & 3)) == 0b1111)
            .collect();
        assert_eq!(patterns.len(), 24);
        let mut carried = 0;
        for &pattern in &patterns {
            for order in 0..8u8 {
                let laying = Laying { pattern, order };
                // On its own pattern a laying is its own order.
                assert_eq!(laying.order_on(pattern), Some(order));
                for &other in &patterns {
                    let Some(on) = laying.order_on(other) else {
                        continue;
                    };
                    carried += 1;
                    // The picture's record corner at each place of the face is the same.
                    let moved = Laying {
                        pattern: other,
                        order: on,
                    };
                    for k in 0..4 {
                        let place = pattern_place(other, k);
                        let j = laying.corner_at(place).unwrap();
                        assert_eq!(moved.record_corner(k), laying.record_corner(j));
                    }
                }
            }
        }
        assert!(carried > 0);
    }
}
