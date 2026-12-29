//! The players' names over their cars in a network race and its replay: which place a name has on
//! the screen, in which colour it is written, and how names that would cover one another are piled.

use crate::stage_edit::view::Projection;

/// One metre in the cars' places (16.16 fixed point).
const METRE: f64 = 65536.0;
/// How high over the car's place its name's line ends, in metres.
const ABOVE: f64 = 1.5;
/// A name farther than this from the viewed car is not shown, in metres.
const FARTHEST: f64 = 250.0;
/// A name's height at the viewed car and at `FARTHEST`, on a screen `LAYOUT_HEIGHT` pixels high.
const HEIGHTS: [f64; 2] = [20.0, 11.0];
const LAYOUT_HEIGHT: f64 = 600.0;
/// How wide a letter is taken to be, in its line's heights.
const LETTER: f32 = 0.7;
/// The least brightness (of 255) a name's colour has: a darker one is not read over the woods.
const LEAST_BRIGHT: u32 = 130;

/// A name's place on the screen, in its pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    /// The middle of the line's top.
    pub at: [f32; 2],
    /// The line's height.
    pub height: f32,
}

/// The place of the name over the car at `car`, seen by `view` with the viewed car at `own`, on a
/// screen of `screen` pixels; none for a car behind the view, off the screen or too far away.
pub fn label(view: &Projection, own: [i32; 3], car: [i32; 3], screen: [f32; 2]) -> Option<Label> {
    let metres = crate::race::ghost::distance(own, car) as f64 / METRE;
    if metres > FARTHEST {
        return None;
    }
    let mut over = car.map(f64::from);
    over[1] += ABOVE * METRE;
    let [x, foot] = view.project(over)?;
    let [width, height] = screen.map(f64::from);
    let tall =
        (HEIGHTS[0] + (HEIGHTS[1] - HEIGHTS[0]) * metres / FARTHEST) * height / LAYOUT_HEIGHT;
    let top = foot - tall;
    ((0.0..width).contains(&x) && foot >= 0.0 && top <= height).then_some(Label {
        at: [x as f32, top as f32],
        height: tall as f32,
    })
}

/// The names (each with its number of letters) in the order of the race, from the last car to the
/// leader's, piled: one that would cover a name before it goes over that one, so the leader is on
/// top. A pile higher than the screen comes down as one.
pub fn pile(labels: &mut [(Label, usize)]) {
    let half = |label: &Label, letters: usize| label.height * LETTER * letters as f32 / 2.0;
    for n in 1..labels.len() {
        let (below, rest) = labels.split_at_mut(n);
        let (own, letters) = &mut rest[0];
        for (other, others) in below.iter() {
            if (other.at[0] - own.at[0]).abs() < half(own, *letters) + half(other, *others) {
                own.at[1] = own.at[1].min(other.at[1] - own.height);
            }
        }
    }
    let highest = labels.iter().fold(0.0, |top: f32, (l, _)| top.min(l.at[1]));
    for (label, _) in labels {
        label.at[1] -= highest;
    }
}

/// How far a car is through the stage, as the places of a split screen are told
/// (`drive::places`): its checkpoint, then the way along the road from it (16.16 metres).
#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub checkpoint: u32,
    pub along: i32,
}

/// A car passes the one before it in the names' order once it is this far ahead, in metres: the
/// names of two abreast would change places with every frame.
const PASSES: f64 = 0.5;

/// The order `order` of the cars, the leader first, brought up to date. `progress` is none for a
/// car not in the race, which goes last.
pub fn update_order(order: &mut [u8; 8], progress: impl Fn(u8) -> Option<Progress>) {
    let ahead = |a: u8, b: u8| match (progress(a), progress(b)) {
        (Some(a), Some(b)) if a.checkpoint == b.checkpoint => {
            f64::from(a.along) - f64::from(b.along) > PASSES * METRE
        }
        (Some(a), Some(b)) => a.checkpoint > b.checkpoint,
        (a, b) => a.is_some() && b.is_none(),
    };
    for _ in 1..order.len() {
        for n in 1..order.len() {
            if ahead(order[n], order[n - 1]) {
                order.swap(n, n - 1);
            }
        }
    }
}

/// The colour a player's name is written in: their marker's on the map and the stage bar
/// (`marker`), a dark one paler, so that it is read over the course.
pub fn colour(marker: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = marker.map(u32::from);
    let bright = (299 * r + 587 * g + 114 * b) / 1000;
    if bright >= LEAST_BRIGHT {
        return marker;
    }
    // As much white in it as brings it to the least.
    let (white, of) = (LEAST_BRIGHT - bright, 255 - bright);
    marker.map(|c| (u32::from(c) + (255 - u32::from(c)) * white / of) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: [f32; 2] = [800.0, 600.0];

    /// A view from the world's middle along z.
    fn view() -> Projection {
        let mut matrix = [0.0; 16];
        for k in [0, 5, 10, 15] {
            matrix[k] = 1.0;
        }
        Projection::new(matrix, 400.0, [400.0, 300.0])
    }

    fn metres(place: [f64; 3]) -> [i32; 3] {
        place.map(|m| (m * METRE) as i32)
    }

    fn at(place: [f64; 3]) -> Option<Label> {
        label(&view(), [0; 3], metres(place), SCREEN)
    }

    #[test]
    fn a_name_stands_over_its_car_and_gets_smaller_with_the_way() {
        let near = at([0.0, 0.0, 10.0]).unwrap();
        let far = at([0.0, 0.0, 200.0]).unwrap();
        assert_eq!(near.at[0], 400.0);
        assert!(near.at[1] + near.height < 300.0);
        assert!(far.height < near.height && far.at[1] > near.at[1]);
    }

    #[test]
    fn no_name_behind_the_view_beside_the_screen_or_far_away() {
        assert_eq!(at([0.0, 0.0, -10.0]), None);
        assert_eq!(at([30.0, 0.0, 10.0]), None);
        assert_eq!(at([0.0, 0.0, FARTHEST + 1.0]), None);
    }

    #[test]
    fn names_in_one_place_are_piled_with_the_leader_on_top() {
        let one = Label {
            at: [100.0, 300.0],
            height: 20.0,
        };
        let aside = Label {
            at: [600.0, 300.0],
            ..one
        };
        let mut labels = [(one, 5), (one, 5), (aside, 5), (one, 5)];
        pile(&mut labels);
        assert_eq!(labels.map(|(l, _)| l.at[1]), [300.0, 280.0, 300.0, 260.0]);
    }

    #[test]
    fn a_pile_stays_on_the_screen() {
        let low = Label {
            at: [100.0, 10.0],
            height: 20.0,
        };
        let mut labels = [(low, 5); 3];
        pile(&mut labels);
        assert_eq!(labels.map(|(l, _)| l.at[1]), [40.0, 20.0, 0.0]);
    }

    #[test]
    fn a_car_goes_up_in_the_order_only_when_clearly_ahead() {
        let mut order = [0, 1, 2, 3, 4, 5, 6, 7];
        let run = |order: &mut [u8; 8], second: f64| {
            update_order(order, |car| {
                let along = match car {
                    0 => 10.0,
                    1 => second,
                    2 => 0.0,
                    _ => return None,
                };
                Some(Progress {
                    checkpoint: 4 + u32::from(car == 2),
                    along: (along * METRE) as i32,
                })
            });
        };
        run(&mut order, 10.4);
        assert_eq!(order, [2, 0, 1, 3, 4, 5, 6, 7]);
        run(&mut order, 10.6);
        assert_eq!(order, [2, 1, 0, 3, 4, 5, 6, 7]);
        run(&mut order, 10.0);
        assert_eq!(order, [2, 1, 0, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn a_dark_colour_is_written_paler() {
        assert_eq!(colour([255, 255, 255]), [255, 255, 255]);
        assert_eq!(colour([0xF0, 0xFF, 0]), [0xF0, 0xFF, 0]);
        let blue = colour([0x27, 0, 0xFF]);
        assert!(blue[2] == 255 && blue[0] > 100 && blue[1] > 80 && blue[1] < 140);
    }
}
