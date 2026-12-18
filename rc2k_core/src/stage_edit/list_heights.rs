//! The heights of an editor window's lists that grow with the window: the room left under what the
//! window shows above and below them is shared among the lists, each taking no more than shows all
//! its rows, and none less than a least height (or all its rows, when they take less), so that a
//! small window keeps every list usable and lets the window scroll instead.

/// The heights of lists that want `wants` (the height that shows all the rows of each) sharing
/// `room`, each at least `least` (or its want, when that is less). A list takes no more than its
/// want; what one leaves goes to the others, the smallest wants served first so that a short list
/// is never cut while a long one has room to spare.
pub fn share(room: f32, wants: &[f32], least: f32) -> Vec<f32> {
    let mut order: Vec<usize> = (0..wants.len()).collect();
    order.sort_by(|&a, &b| wants[a].total_cmp(&wants[b]));
    let mut heights = vec![0.0; wants.len()];
    let mut left = room.max(0.0);
    for (served, &n) in order.iter().enumerate() {
        let want = wants[n].max(0.0);
        let fair = left / (order.len() - served) as f32;
        let height = want.min(fair).max(least.min(want));
        heights[n] = height;
        left = (left - height).max(0.0);
    }
    heights
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_that_fit_take_their_want() {
        assert_eq!(share(500.0, &[100.0, 150.0], 40.0), vec![100.0, 150.0]);
    }

    #[test]
    fn a_short_list_leaves_its_room_to_the_long_one() {
        assert_eq!(share(500.0, &[100.0, 900.0], 40.0), vec![100.0, 400.0]);
        assert_eq!(share(500.0, &[900.0, 100.0], 40.0), vec![400.0, 100.0]);
    }

    #[test]
    fn two_long_lists_share_alike() {
        assert_eq!(share(500.0, &[800.0, 900.0], 40.0), vec![250.0, 250.0]);
    }

    #[test]
    fn a_small_window_keeps_the_least_height() {
        assert_eq!(share(30.0, &[800.0, 900.0], 40.0), vec![40.0, 40.0]);
        assert_eq!(share(-20.0, &[800.0], 40.0), vec![40.0]);
        // A list shorter than the least keeps its own height.
        assert_eq!(share(0.0, &[25.0, 900.0], 40.0), vec![25.0, 40.0]);
    }

    #[test]
    fn a_list_with_nothing_to_show_takes_nothing() {
        assert_eq!(share(500.0, &[0.0, 900.0], 40.0), vec![0.0, 500.0]);
    }
}
