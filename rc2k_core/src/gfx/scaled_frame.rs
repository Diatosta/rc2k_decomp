//! The passes of a 3D drawn at another size than the screen's, one description for every
//! backend (`render_scale` has the arithmetic): which targets a flush's 3D goes through, how
//! large they are and in what order they are drawn and brought together. A backend only makes
//! the targets and records what the steps say.
//!
//! Two kinds of frame exist. A race's 3D at a share of the screen (`Small`): the screen's
//! picture made the drawn size, the 3D over it, the result brought back over the screen (the
//! nearest pixel when enlarging, or the sharp filter of `sharp_scaling` when that is chosen; the
//! bilinear filter when reducing). A menu's 3D at the size
//! the window shows the frame (`High`): the picture so far enlarged, or merged with what an
//! earlier flush of the frame left, the 3D over it, the same 3D again in the frame's own
//! picture (which the 2D after it is drawn over), and that picture kept to tell where the 2D is.

use super::render_scale::scaled;

/// A width and a height in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSize {
    pub width: u32,
    pub height: u32,
}

impl FrameSize {
    pub fn new(width: u32, height: u32) -> Self {
        FrameSize { width, height }
    }

    /// The size at `percent` of this one (`render_scale::scaled` of each side).
    pub fn scaled(self, percent: u32) -> Self {
        FrameSize {
            width: scaled(self.width as usize, percent) as u32,
            height: scaled(self.height as usize, percent) as u32,
        }
    }

    /// The width and height each the larger of the two sizes'.
    pub fn at_least(self, other: Self) -> Self {
        FrameSize {
            width: self.width.max(other.width),
            height: self.height.max(other.height),
        }
    }
}

/// Which of the 3D's target sets a target belongs to (a backend keeps its multisampled targets
/// by this).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The screen's own colour target.
    Screen,
    /// The target of a 3D drawn at a share of the screen's size.
    Small,
    /// The targets of a menu's larger 3D.
    High,
}

impl Slot {
    /// How many slots there are.
    pub const COUNT: usize = 3;

    /// The slot's place among them, for a backend's array.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A colour target the steps name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// The screen's own.
    Screen,
    /// The small target (`Slot::Small`).
    Small,
    /// One of the two larger targets, `0` or `1` (`Slot::High`).
    High(usize),
}

impl Surface {
    pub fn slot(self) -> Slot {
        match self {
            Surface::Screen => Slot::Screen,
            Surface::Small => Slot::Small,
            Surface::High(_) => Slot::High,
        }
    }
}

/// How a picture is resampled when it is copied to a target of another size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Nearest,
    Linear,
    /// The nearest pixel where a pixel's width is covered whole, blended across its edges
    /// (`sharp_scaling`); only for a picture enlarged.
    Sharp,
}

/// One pass of a scaled frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The screen's picture copied, made the size of `into`'s drawn part.
    ScreenInto { into: Surface, filter: Filter },
    /// The larger picture `held` merged with the screen's picture into the other larger one.
    Merge { held: usize, into: usize },
    /// The batches drawn into `target` at `percent` of the screen's size (viewport and
    /// rectangles scaled with it).
    Draw { target: Surface, percent: u32 },
    /// What `from` holds brought back over the screen's picture.
    ScreenFrom { from: Surface, filter: Filter },
    /// The screen's picture kept as the 3D left it; `into` is now the larger picture that holds
    /// the frame in progress.
    Keep { into: usize },
}

/// A 3D drawn at a share of the screen's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmallFrame {
    pub percent: u32,
    /// The part of the target the 3D takes.
    pub drawn: FrameSize,
    /// The target's size: large enough for the screen's picture too (a share under 100 draws in
    /// a corner of it).
    pub target: FrameSize,
    /// The 3D is enlarged back over the screen with sharp scaling (`Filter::Sharp`) in place of
    /// the nearest pixel; never above 100 percent, where it is reduced.
    pub sharp: bool,
}

/// A menu's 3D drawn larger than the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighFrame {
    pub percent: u32,
    /// The larger targets' size.
    pub size: FrameSize,
}

/// How a flush's 3D is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaledFrame {
    /// At the screen's own size, in the screen's target.
    Whole,
    Small(SmallFrame),
    High(HighFrame),
}

/// What decides how a flush's 3D is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub screen: FrameSize,
    /// The percent of the screen's size the flush's 3D takes (100 outside a race).
    pub share: u32,
    /// The percent of the frame's size a menu's 3D is drawn at when that is above the frame's.
    pub menu_high: Option<u32>,
    /// Whether the 3D may go through other targets: it has something to draw, and no debug cut or
    /// check asks for it drawn whole.
    pub through_targets: bool,
    /// Whether a 3D drawn smaller than the screen is enlarged with `Filter::Sharp` in place of
    /// the nearest pixel.
    pub sharp: bool,
}

impl ScaledFrame {
    /// The way the flush `request` describes is drawn: a share other than 100 goes through the
    /// small target, a menu's larger 3D through the larger ones, anything else whole.
    pub fn plan(request: &Request) -> Self {
        let Request {
            screen,
            share,
            menu_high,
            through_targets,
            sharp,
        } = *request;
        if !through_targets {
            return ScaledFrame::Whole;
        }
        if share != 100 {
            let drawn = screen.scaled(share);
            return ScaledFrame::Small(SmallFrame {
                percent: share,
                drawn,
                target: drawn.at_least(screen),
                sharp: sharp && share < 100,
            });
        }
        match menu_high {
            Some(percent) if percent > 100 => ScaledFrame::High(HighFrame {
                percent,
                size: screen.scaled(percent),
            }),
            _ => ScaledFrame::Whole,
        }
    }

    /// The passes in order. `held` is which larger target holds the frame in progress when an
    /// earlier flush of the frame drew a menu's 3D (the merge then reads it), else `None`.
    /// A whole frame has none: its 3D is drawn with the screen's own passes.
    pub fn steps(&self, held: Option<usize>) -> Vec<Step> {
        match *self {
            ScaledFrame::Whole => Vec::new(),
            ScaledFrame::Small(small) => vec![
                Step::ScreenInto {
                    into: Surface::Small,
                    filter: Filter::Nearest,
                },
                Step::Draw {
                    target: Surface::Small,
                    percent: small.percent,
                },
                Step::ScreenFrom {
                    from: Surface::Small,
                    filter: match (small.percent > 100, small.sharp) {
                        (true, _) => Filter::Linear,
                        (false, true) => Filter::Sharp,
                        (false, false) => Filter::Nearest,
                    },
                },
            ],
            ScaledFrame::High(high) => {
                let (seed, into) = match held {
                    None => (
                        Step::ScreenInto {
                            into: Surface::High(0),
                            filter: Filter::Linear,
                        },
                        0,
                    ),
                    Some(held) => (
                        Step::Merge {
                            held,
                            into: 1 - held,
                        },
                        1 - held,
                    ),
                };
                vec![
                    seed,
                    Step::Draw {
                        target: Surface::High(into),
                        percent: high.percent,
                    },
                    Step::Draw {
                        target: Surface::Screen,
                        percent: 100,
                    },
                    Step::Keep { into },
                ]
            }
        }
    }

    /// The size of the part of `surface` the 3D takes, the screen being `screen`.
    pub fn drawn(&self, surface: Surface, screen: FrameSize) -> FrameSize {
        match (*self, surface) {
            (ScaledFrame::Small(small), Surface::Small) => small.drawn,
            (ScaledFrame::High(high), Surface::High(_)) => high.size,
            _ => screen,
        }
    }

    /// The slots a backend's multisampled targets are needed for when the 3D is drawn
    /// multisampled, with the size each is made at.
    pub fn multisampled(&self, screen: FrameSize) -> Vec<(Slot, FrameSize)> {
        match *self {
            ScaledFrame::Whole => vec![(Slot::Screen, screen)],
            ScaledFrame::Small(small) => vec![(Slot::Small, small.target)],
            ScaledFrame::High(high) => {
                vec![(Slot::High, high.size), (Slot::Screen, screen)]
            }
        }
    }
}

/// A rectangle in whole pixels, left, top, right and bottom, from the top.
pub type Rectangle = [i32; 4];

/// The rectangle `rect` of the screen's picture placed in a picture drawn at `percent` of its
/// size: the near edges rounded down, the far ones up, so nothing it covers is left out.
pub fn scaled_rectangle(rect: Rectangle, percent: u32) -> Rectangle {
    let percent = i64::from(percent);
    let down = |n: i32| (i64::from(n) * percent / 100) as i32;
    let up = |n: i32| ((i64::from(n) * percent + 99) / 100) as i32;
    let [left, top, right, bottom] = rect;
    [down(left), down(top), up(right), up(bottom)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: FrameSize = FrameSize {
        width: 640,
        height: 480,
    };

    fn request(share: u32, menu_high: Option<u32>) -> Request {
        Request {
            screen: SCREEN,
            share,
            menu_high,
            through_targets: true,
            sharp: false,
        }
    }

    #[test]
    fn a_whole_frame_has_no_passes() {
        let whole = ScaledFrame::plan(&request(100, None));
        assert_eq!(whole, ScaledFrame::Whole);
        assert!(whole.steps(None).is_empty());
        // The larger menu size is ignored in the very frame that would be drawn smaller.
        assert_eq!(ScaledFrame::plan(&request(100, Some(100))), whole);
    }

    #[test]
    fn nothing_goes_through_targets_when_a_cut_or_check_forbids_it() {
        for (share, high) in [(50, None), (200, None), (100, Some(300))] {
            let forbidden = Request {
                through_targets: false,
                ..request(share, high)
            };
            assert_eq!(ScaledFrame::plan(&forbidden), ScaledFrame::Whole);
        }
    }

    #[test]
    fn a_smaller_share_draws_in_the_corner_of_a_target_the_screens_size() {
        let ScaledFrame::Small(small) = ScaledFrame::plan(&request(50, None)) else {
            panic!("a share under 100 is drawn small");
        };
        assert_eq!(small.drawn, FrameSize::new(320, 240));
        assert_eq!(small.target, SCREEN);
        assert_eq!(small.percent, 50);
        let ScaledFrame::Small(odd) = ScaledFrame::plan(&Request {
            screen: FrameSize::new(1366, 768),
            ..request(75, None)
        }) else {
            panic!("small");
        };
        // Rounded up, so every screen pixel has a source.
        assert_eq!(odd.drawn, FrameSize::new(1025, 576));
    }

    #[test]
    fn a_larger_share_has_a_target_as_large_as_the_share() {
        let ScaledFrame::Small(small) = ScaledFrame::plan(&request(200, None)) else {
            panic!("a share over 100 is drawn small too");
        };
        assert_eq!(small.drawn, FrameSize::new(1280, 960));
        assert_eq!(small.target, small.drawn);
    }

    #[test]
    fn the_race_takes_the_share_before_a_menus_larger_size() {
        let ScaledFrame::Small(_) = ScaledFrame::plan(&request(150, Some(300))) else {
            panic!("a share other than 100 is drawn small");
        };
    }

    fn small_steps(percent: u32) -> Vec<Step> {
        ScaledFrame::plan(&request(percent, None)).steps(None)
    }

    #[test]
    fn a_small_frame_is_shrunk_nearest_drawn_and_brought_back() {
        let back = |filter| Step::ScreenFrom {
            from: Surface::Small,
            filter,
        };
        for percent in [50, 75] {
            assert_eq!(
                small_steps(percent),
                [
                    Step::ScreenInto {
                        into: Surface::Small,
                        filter: Filter::Nearest
                    },
                    Step::Draw {
                        target: Surface::Small,
                        percent
                    },
                    back(Filter::Nearest),
                ]
            );
        }
        // Reducing uses the bilinear filter (the mean of four pixels at 200 percent).
        for percent in [125, 200] {
            assert_eq!(small_steps(percent)[2], back(Filter::Linear));
        }
    }

    #[test]
    fn the_sharp_filter_takes_the_place_of_the_nearest_pixel_when_enlarging_only() {
        let sharp = |percent| {
            ScaledFrame::plan(&Request {
                sharp: true,
                ..request(percent, None)
            })
            .steps(None)[2]
        };
        let back = |filter| Step::ScreenFrom {
            from: Surface::Small,
            filter,
        };
        for percent in [50, 75] {
            assert_eq!(sharp(percent), back(Filter::Sharp));
        }
        // Reducing is not helped by it; nor is the menus' enlarged 3D.
        for percent in [125, 200] {
            assert_eq!(sharp(percent), back(Filter::Linear));
        }
        let menu = ScaledFrame::plan(&Request {
            sharp: true,
            ..request(100, Some(250))
        });
        assert!(menu.steps(None).iter().all(|step| !matches!(
            step,
            Step::ScreenFrom {
                filter: Filter::Sharp,
                ..
            }
        )));
    }

    #[test]
    fn a_menus_first_larger_3d_starts_from_the_enlarged_picture() {
        let frame = ScaledFrame::plan(&request(100, Some(250)));
        let ScaledFrame::High(high) = frame else {
            panic!("the menu's 3D is drawn larger");
        };
        assert_eq!(high.size, FrameSize::new(1600, 1200));
        assert_eq!(
            frame.steps(None),
            [
                Step::ScreenInto {
                    into: Surface::High(0),
                    filter: Filter::Linear
                },
                Step::Draw {
                    target: Surface::High(0),
                    percent: 250
                },
                Step::Draw {
                    target: Surface::Screen,
                    percent: 100
                },
                Step::Keep { into: 0 },
            ]
        );
    }

    #[test]
    fn a_later_flush_of_the_frame_merges_into_the_other_target() {
        let frame = ScaledFrame::plan(&request(100, Some(250)));
        for held in [0, 1] {
            let steps = frame.steps(Some(held));
            assert_eq!(
                steps[0],
                Step::Merge {
                    held,
                    into: 1 - held
                }
            );
            assert_eq!(
                steps[1],
                Step::Draw {
                    target: Surface::High(1 - held),
                    percent: 250
                }
            );
            assert_eq!(steps[3], Step::Keep { into: 1 - held });
        }
    }

    #[test]
    fn multisampled_targets_follow_the_frame() {
        let screen = |request| ScaledFrame::plan(&request).multisampled(SCREEN);
        assert_eq!(screen(request(100, None)), [(Slot::Screen, SCREEN)]);
        assert_eq!(screen(request(50, None)), [(Slot::Small, SCREEN)]);
        assert_eq!(
            screen(request(200, None)),
            [(Slot::Small, FrameSize::new(1280, 960))]
        );
        assert_eq!(
            screen(request(100, Some(200))),
            [
                (Slot::High, FrameSize::new(1280, 960)),
                (Slot::Screen, SCREEN)
            ]
        );
    }

    #[test]
    fn each_surface_draws_in_its_own_size() {
        let small = ScaledFrame::plan(&request(50, None));
        assert_eq!(
            small.drawn(Surface::Small, SCREEN),
            FrameSize::new(320, 240)
        );
        assert_eq!(small.drawn(Surface::Screen, SCREEN), SCREEN);
        let high = ScaledFrame::plan(&request(100, Some(200)));
        let large = FrameSize::new(1280, 960);
        assert_eq!(high.drawn(Surface::High(1), SCREEN), large);
        assert_eq!(high.drawn(Surface::Screen, SCREEN), SCREEN);
    }

    #[test]
    fn wide_screens_scale_each_side() {
        let wide = FrameSize::new(2560, 1080);
        let drawn = |percent| wide.scaled(percent);
        assert_eq!(drawn(50), FrameSize::new(1280, 540));
        assert_eq!(drawn(200), FrameSize::new(5120, 2160));
        assert_eq!(drawn(125), FrameSize::new(3200, 1350));
    }

    #[test]
    fn rectangles_round_outwards() {
        assert_eq!(scaled_rectangle([10, 20, 640, 30], 100), [10, 20, 640, 30]);
        assert_eq!(scaled_rectangle([10, 21, 641, 31], 50), [5, 10, 321, 16]);
        assert_eq!(scaled_rectangle([3, 3, 5, 5], 200), [6, 6, 10, 10]);
    }
}
