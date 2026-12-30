//! The screen sizes the graphics page offers for the race: the game's own list (kept so old
//! configurations still read), the monitor's modes, the usual sizes of the common ratios that fit
//! the desktop, and a size set by hand in `rc2k.toml`. Each is shown with its ratio.

/// Sizes of the usual ratios (4:3, 16:10, 16:9, 21:9, 32:9), offered when they fit the desktop.
pub(crate) const COMMON: [(u32, u32); 21] = [
    (1280, 960),
    (1400, 1050),
    (1280, 800),
    (1440, 900),
    (1680, 1050),
    (1920, 1200),
    (2560, 1600),
    (1280, 720),
    (1366, 768),
    (1600, 900),
    (1920, 1080),
    (2560, 1440),
    (3840, 2160),
    (2560, 1080),
    (3440, 1440),
    (3840, 1600),
    (3840, 1080),
    (5120, 1440),
    (5120, 2160),
    (7680, 2160),
    (7680, 4320),
];

/// The ratios named, as (across, down).
const NAMED: [(u32, u32); 7] = [(4, 3), (5, 4), (3, 2), (16, 10), (16, 9), (21, 9), (32, 9)];

/// The smallest size offered at all (the game's own smallest).
pub(crate) const SMALLEST: (u32, u32) = (640, 480);

/// The ratio of a size as a text, e.g. "16:9": the nearest named ratio when the size is within
/// 6 percent of one (3440 x 1440 is "21:9"), else the size's own reduced ratio.
pub fn ratio(width: u32, height: u32) -> String {
    if width == 0 || height == 0 {
        return "0:0".into();
    }
    let value = f64::from(width) / f64::from(height);
    let near = NAMED
        .iter()
        .map(|&(a, b)| {
            let v = f64::from(a) / f64::from(b);
            ((value - v).abs() / v, (a, b))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0));
    match near {
        Some((off, (a, b))) if off < 0.06 => format!("{a}:{b}"),
        _ => {
            let (mut x, mut y) = (width, height);
            while y != 0 {
                (x, y) = (y, x % y);
            }
            format!("{}:{}", width / x, height / x)
        }
    }
}

/// The text a size is shown as: "2560 x 1080 (21:9)", or "custom 2560 x 1080" (`word` is the
/// language's "custom") for the size set by hand.
pub fn label(width: u32, height: u32, custom: Option<(u32, u32)>, word: &[u8]) -> Vec<u8> {
    if custom == Some((width, height)) {
        let mut text = word.to_vec();
        text.extend(format!(" {width} x {height}").bytes());
        text
    } else {
        format!("{width} x {height} ({})", ratio(width, height)).into_bytes()
    }
}

/// The text the window's own size is shown as: "1234 x 777 (window)" (`word` is the language's
/// "window", in lower case).
pub fn window_label(width: u32, height: u32, word: &[u8]) -> Vec<u8> {
    let mut text = format!("{width} x {height} (").into_bytes();
    text.extend(word.to_ascii_lowercase());
    text.push(b')');
    text
}

/// The sizes to offer besides the game's own `table`: the monitor's `modes`, the usual sizes that
/// fit the `desktop` (none when it is not known), and `custom`; none twice, none the table has,
/// in the list's order.
pub fn extra_sizes(
    table: &[(u32, u32)],
    modes: &[(u32, u32)],
    desktop: Option<(u32, u32)>,
    custom: Option<(u32, u32)>,
) -> Vec<(u32, u32)> {
    let fits = |(w, h): (u32, u32)| desktop.is_some_and(|(dw, dh)| w <= dw && h <= dh);
    let mut found: Vec<(u32, u32)> = Vec::new();
    let all = modes
        .iter()
        .copied()
        .chain(COMMON.into_iter().filter(|&s| fits(s)))
        .chain(custom);
    for size in all {
        let (w, h) = size;
        if w < SMALLEST.0 || h < SMALLEST.1 || table.contains(&size) || found.contains(&size) {
            continue;
        }
        found.push(size);
    }
    sort(&mut found);
    found
}

/// What the race's size was last settled for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Settled {
    /// A window: the size is the window's.
    #[default]
    Window,
    /// A display of this size, which the window covers.
    Display((u32, u32)),
    /// A display the options file does not name (a file written before it kept the size): the
    /// race's size may be one the player chose for it, or what a window left.
    Unnamed,
}

/// The size the race takes from the display when the window comes to cover it whole: the display's
/// own `desktop` size, or none to leave the race's `size`. A size settled for this display stays,
/// and so does one set by hand (`custom`); for an unnamed display the size stays when it is one of
/// those `offered`, which a window's own size hardly ever is.
pub fn size_from_display(
    desktop: Option<(u32, u32)>,
    settled: Settled,
    size: Option<(u32, u32)>,
    offered: &[(u32, u32)],
    custom: Option<(u32, u32)>,
) -> Option<(u32, u32)> {
    let desktop = desktop.filter(|_| custom.is_none())?;
    let stays = match settled {
        Settled::Window => false,
        Settled::Display(display) => display == desktop,
        Settled::Unnamed => size.is_some_and(|size| {
            size.0 <= desktop.0 && size.1 <= desktop.1 && offered.contains(&size)
        }),
    };
    (!stays).then_some(desktop)
}

/// The size a `desktop` wider than `max_width` is cut to for a renderer that cannot carry the
/// whole screen: `max_width` across, the desktop's ratio kept (an even height, at least 240);
/// none when the desktop is not known or already fits.
pub fn capped_desktop(desktop: Option<(u32, u32)>, max_width: u32) -> Option<(u32, u32)> {
    let (w, h) = desktop.filter(|&(w, h)| w > max_width && h > 0)?;
    let height = (u64::from(h) * u64::from(max_width) / u64::from(w)) as u32;
    Some((max_width, (height & !1).max(240)))
}

/// The widest frame a phone's own size is cut down to by default: the menus' canvas is drawn by
/// the processor and shown whole each frame, which a screen of three million pixels makes slow.
pub(crate) const PHONE_WIDEST: u32 = 1920;

/// The shares (numerator, denominator) of a screen's own size a small screen offers beside it:
/// fewer pixels to draw where the frame rate needs it.
const FRACTIONS: [(u32, u32); 4] = [(1, 1), (3, 4), (2, 3), (1, 2)];

/// A size scaled by a fraction, each side down to an even number.
fn scaled((w, h): (u32, u32), (n, d): (u32, u32)) -> (u32, u32) {
    let side = |v: u32| (u64::from(v) * u64::from(n) / u64::from(d)) as u32 & !1;
    (side(w), side(h))
}

/// The sizes a screen with no mode list of its own (a phone's, which is one size in pixels)
/// offers: the `native` size and its fractions, none below the smallest size.
pub fn native_fractions(native: (u32, u32)) -> Vec<(u32, u32)> {
    let mut sizes: Vec<(u32, u32)> = FRACTIONS
        .into_iter()
        .map(|f| scaled(native, f))
        .filter(|&(w, h)| w >= SMALLEST.0 && h >= SMALLEST.1)
        .collect();
    sizes.dedup();
    sort(&mut sizes);
    sizes
}

/// The size a phone's race starts at: the largest of the `native` size's fractions that is no
/// wider than `PHONE_WIDEST` (the native size itself when none is).
pub fn native_default(native: (u32, u32)) -> (u32, u32) {
    native_fractions(native)
        .into_iter()
        .rev()
        .find(|&(w, _)| w <= PHONE_WIDEST)
        .unwrap_or(native)
}

/// The place of a size in every list of sizes: by width, then height.
pub fn order(width: u32, height: u32) -> (u32, u32) {
    (width, height)
}

/// Sizes in the list's order (see `order`).
pub fn sort(sizes: &mut [(u32, u32)]) {
    sizes.sort_by_key(|&(w, h)| order(w, h));
}

/// The monitor's modes as sizes: each size once (its highest refresh being the mode that would
/// be set), in the list's order. `modes` are (width, height, refresh).
pub fn modes_as_sizes(modes: &[(u32, u32, f32)]) -> Vec<(u32, u32)> {
    let mut sizes: Vec<(u32, u32)> = Vec::new();
    for &(w, h, _) in modes {
        if w > 0 && h > 0 && !sizes.contains(&(w, h)) {
            sizes.push((w, h));
        }
    }
    sort(&mut sizes);
    sizes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_over_the_display_takes_its_size_once() {
        let (laptop, monitor) = ((2560, 1600), (1920, 1080));
        let offered = [(1280, 720), monitor, laptop];
        let taken = |desktop, settled, size| {
            size_from_display(Some(desktop), settled, Some(size), &offered, None)
        };
        // From a window, whatever its size.
        assert_eq!(taken(laptop, Settled::Window, (2560, 1506)), Some(laptop));
        assert_eq!(taken(laptop, Settled::Window, (1280, 720)), Some(laptop));
        // Another display than the last time.
        let on_laptop = Settled::Display(laptop);
        assert_eq!(taken(monitor, on_laptop, laptop), Some(monitor));
        // The same display: what the player chose on it stays.
        assert_eq!(taken(laptop, on_laptop, (1280, 720)), None);
        // An unknown display, and a size set by hand, change nothing.
        let none = size_from_display(None, on_laptop, Some(laptop), &offered, None);
        assert_eq!(none, None);
        let custom = Some((800, 600));
        let by_hand = size_from_display(Some(laptop), Settled::Window, custom, &offered, custom);
        assert_eq!(by_hand, None);
    }

    #[test]
    fn an_older_file_keeps_a_chosen_size_and_loses_a_windows() {
        let desktop = (1920, 1080);
        let offered = [(1280, 720), (1920, 1080), (2560, 1440)];
        let taken = |size| size_from_display(Some(desktop), Settled::Unnamed, size, &offered, None);
        assert_eq!(taken(Some((1280, 720))), None);
        assert_eq!(taken(Some((2560, 1506))), Some(desktop));
        assert_eq!(taken(Some((1920, 1017))), Some(desktop));
        // Offered, but larger than this display.
        assert_eq!(taken(Some((2560, 1440))), Some(desktop));
        assert_eq!(taken(None), Some(desktop));
    }

    #[test]
    fn a_wide_desktop_is_cut_to_the_width_with_its_ratio() {
        assert_eq!(capped_desktop(Some((2868, 1320)), 1280), Some((1280, 588)));
        assert_eq!(capped_desktop(Some((1280, 720)), 1280), None);
        assert_eq!(capped_desktop(Some((1920, 1080)), 1280), Some((1280, 720)));
        assert_eq!(capped_desktop(None, 1280), None);
    }

    #[test]
    fn ratios_are_named() {
        for (w, h, r) in [
            (1920, 1080, "16:9"),
            (1366, 768, "16:9"),
            (1280, 800, "16:10"),
            (2560, 1080, "21:9"),
            (3440, 1440, "21:9"),
            (3840, 1080, "32:9"),
            (5120, 1440, "32:9"),
            (1024, 768, "4:3"),
            (1280, 1024, "5:4"),
            (10, 1, "10:1"),
        ] {
            assert_eq!(ratio(w, h), r, "{w} x {h}");
        }
    }

    #[test]
    fn labels() {
        assert_eq!(label(2560, 1080, None, b"custom"), b"2560 x 1080 (21:9)");
        assert_eq!(
            label(2000, 700, Some((2000, 700)), b"custom"),
            b"custom 2000 x 700"
        );
    }

    #[test]
    fn a_phones_own_size_and_its_default() {
        let native = (2556, 1179);
        let all = native_fractions(native);
        assert_eq!(all.last(), Some(&(2556, 1178)));
        assert!(all.contains(&(1278, 588)) && all.contains(&(1704, 786)));
        // The widest of the fractions that fits 1920: three quarters.
        assert_eq!(native_default(native), (1917 & !1, 884));
        assert_eq!(native_default((1280, 720)), (1280, 720));
        assert_eq!(native_default((640, 480)), (640, 480));
    }

    #[test]
    fn the_window_label() {
        assert_eq!(window_label(1234, 777, b"Window"), b"1234 x 777 (window)");
    }

    #[test]
    fn the_extra_sizes_fit_and_are_not_repeated() {
        let table = [(800, 600), (1024, 768)];
        let modes = [(1920, 1080), (1024, 768), (1920, 1080), (1680, 1050)];
        let extra = extra_sizes(&table, &modes, Some((1920, 1200)), Some((2000, 500)));
        assert!(extra.contains(&(1280, 720)) && extra.contains(&(1920, 1200)));
        assert!(extra.contains(&(2000, 500)) && extra.contains(&(1680, 1050)));
        assert!(!extra.contains(&(2560, 1440)) && !extra.contains(&(1024, 768)));
        assert_eq!(extra.iter().filter(|&&s| s == (1920, 1080)).count(), 1);
        assert!(extra.windows(2).all(|p| p[0] < p[1]));
        // A desktop that is not known offers the monitor's modes and the custom size only.
        let extra = extra_sizes(&table, &modes, None, None);
        assert_eq!(extra, vec![(1680, 1050), (1920, 1080)]);
        assert_eq!(
            modes_as_sizes(&[(800, 600, 60.0), (800, 600, 75.0)]),
            vec![(800, 600)]
        );
    }

    #[test]
    fn a_phone_and_a_window_list_come_out_in_order_with_the_choice_kept() {
        let table = [(640, 480), (800, 600), (1024, 768), (1600, 1200)];
        // A phone: its screen in pixels and its fractions, and the usual sizes that fit.
        let phone = (2868, 1320);
        let fractions = [(2868, 1320), (2150, 990), (1912, 880), (1434, 660)];
        let extra = extra_sizes(&table, &fractions, Some(phone), None);
        // A page's window: its own size, not one of the usual ones.
        let web = extra_sizes(&table, &[(1273, 811)], Some((1273, 811)), Some((1400, 700)));
        for (extra, chosen) in [(extra, (1912, 880)), (web, (1273, 811))] {
            let mut all: Vec<(u32, u32)> = table.to_vec();
            all.extend(&extra);
            sort(&mut all);
            assert!(all.windows(2).all(|p| p[0] < p[1]), "{all:?}");
            assert!(all.contains(&chosen));
            // The choice is found by its size wherever the list puts it.
            let place = all.iter().position(|&s| s == chosen).unwrap();
            assert_eq!(all[place], chosen);
        }
        // Widths never go back, though the pixel counts of 1280 x 1024 and 1366 x 768 would.
        let mut mixed = vec![(1366, 768), (1280, 1024), (1600, 900), (1280, 720)];
        sort(&mut mixed);
        assert_eq!(mixed, [(1280, 720), (1280, 1024), (1366, 768), (1600, 900)]);
    }
}
