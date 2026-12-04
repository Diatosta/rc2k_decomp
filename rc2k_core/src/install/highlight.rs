//! The highlight on an installer page: where an arrow key moves it, and how it passes the items
//! that cannot be chosen.

use super::items::Arrow;

/// Which direction a search through a page's items goes. The items wrap round at the ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Towards the first item.
    Backward,
    /// Towards the last item.
    Forward,
}

impl Direction {
    /// The direction a key searches: the up and left arrows go backward, every other key forward.
    pub fn of(arrow: Option<Arrow>) -> Direction {
        match arrow {
            Some(Arrow::Up | Arrow::Left) => Direction::Backward,
            _ => Direction::Forward,
        }
    }
}

/// The item after `item` in `direction` on a page of `count` items.
fn next(item: usize, count: usize, direction: Direction) -> usize {
    match direction {
        Direction::Backward => item.checked_sub(1).unwrap_or(count.saturating_sub(1)),
        Direction::Forward if item + 1 < count => item + 1,
        Direction::Forward => 0,
    }
}

/// The item `arrow` moves the highlight to from `from` on a page of `count` items, or `None`
/// when it does not move it: the up and down arrows move one item, the left and right arrows
/// none (the pages have no neighbours table).
pub fn moved_by(arrow: Arrow, from: usize, count: usize) -> Option<usize> {
    match arrow {
        Arrow::Up => Some(next(from, count, Direction::Backward)),
        Arrow::Down => Some(next(from, count, Direction::Forward)),
        Arrow::Left | Arrow::Right => None,
    }
}

/// `from` if `usable` says it can be chosen, else the first item after it in `direction` that can;
/// `None` when no item can. `usable` fails for an item the page does not have.
pub fn first_usable<E>(
    from: usize,
    count: usize,
    direction: Direction,
    mut usable: impl FnMut(usize) -> Result<bool, E>,
) -> Result<Option<usize>, E> {
    let mut item = from;
    for _ in 0..count.max(1) {
        if usable(item)? {
            return Ok(Some(item));
        }
        item = next(item, count, direction);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_move_up_and_down_round_the_ends() {
        assert_eq!(moved_by(Arrow::Up, 0, 4), Some(3));
        assert_eq!(moved_by(Arrow::Up, 2, 4), Some(1));
        assert_eq!(moved_by(Arrow::Down, 3, 4), Some(0));
        assert_eq!(moved_by(Arrow::Down, 1, 4), Some(2));
        assert_eq!(moved_by(Arrow::Left, 1, 4), None);
        assert_eq!(moved_by(Arrow::Right, 1, 4), None);
    }

    #[test]
    fn the_up_and_left_arrows_search_back_and_the_rest_on() {
        assert_eq!(Direction::of(Some(Arrow::Up)), Direction::Backward);
        assert_eq!(Direction::of(Some(Arrow::Left)), Direction::Backward);
        assert_eq!(Direction::of(Some(Arrow::Down)), Direction::Forward);
        assert_eq!(Direction::of(Some(Arrow::Right)), Direction::Forward);
        assert_eq!(Direction::of(None), Direction::Forward);
    }

    #[test]
    fn the_search_passes_what_cannot_be_chosen() {
        let usable = |n: usize| Ok::<_, ()>([false, true, false, false, true][n]);
        assert_eq!(first_usable(1, 5, Direction::Forward, usable), Ok(Some(1)));
        assert_eq!(first_usable(2, 5, Direction::Forward, usable), Ok(Some(4)));
        assert_eq!(first_usable(2, 5, Direction::Backward, usable), Ok(Some(1)));
        // Round the end, either direction.
        assert_eq!(first_usable(0, 5, Direction::Backward, usable), Ok(Some(4)));
        let only_first = |n: usize| Ok::<_, ()>(n == 0);
        assert_eq!(
            first_usable(3, 5, Direction::Forward, only_first),
            Ok(Some(0))
        );
    }

    #[test]
    fn a_page_with_nothing_to_choose_has_no_item() {
        assert_eq!(
            first_usable(0, 3, Direction::Forward, |_| Ok::<_, ()>(false)),
            Ok(None)
        );
        let mut asked = 0;
        let none = first_usable(1, 3, Direction::Backward, |_| {
            asked += 1;
            Ok::<_, ()>(false)
        });
        assert_eq!(none, Ok(None));
        assert_eq!(asked, 3);
    }

    #[test]
    fn an_item_the_page_lacks_is_the_callers_error() {
        let past = |n: usize| if n < 2 { Ok(false) } else { Err("past") };
        assert_eq!(first_usable(2, 2, Direction::Forward, past), Err("past"));
    }
}
