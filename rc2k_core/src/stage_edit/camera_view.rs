//! A camera view as text, to share and to go back to: "x y z yaw pitch" (the place in metres, the
//! yaw and the pitch in degrees; yaw 0 looks along +z).

/// The text of a view.
pub fn text(place: [f64; 3], yaw: f64, pitch: f64) -> String {
    format!(
        "{:.3} {:.3} {:.3} {:.2} {:.2}",
        place[0], place[1], place[2], yaw, pitch
    )
}

/// The view a text names: five numbers (spaces or commas between them), none of them infinite.
pub fn parse(text: &str) -> Option<([f64; 3], f64, f64)> {
    let numbers: Vec<f64> = text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [x, y, z, yaw, pitch] = numbers[..] else {
        return None;
    };
    numbers
        .iter()
        .all(|n| n.is_finite())
        .then_some(([x, y, z], yaw, pitch))
}

/// Whether the camera is still to be put behind the car once a course has been (re)loaded into
/// the open editor: when it was asked for and not yet done (a course loaded again before the
/// first frame must not lose the first view: the camera would stay where it starts, outside the
/// course), or when the loaded course is a new blank one.
pub fn behind_car_after_load(still_asked: bool, fresh_blank: bool) -> bool {
    still_asked || fresh_blank
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_view_not_yet_made_survives_a_reload() {
        assert!(behind_car_after_load(true, false));
        assert!(behind_car_after_load(false, true));
        assert!(behind_car_after_load(true, true));
        // A view the player moved is kept by an ordinary reload.
        assert!(!behind_car_after_load(false, false));
    }

    #[test]
    fn a_view_reads_back_what_was_written() {
        let t = text([1534.3, 55.4, -1387.7], 224.9, -11.5);
        assert_eq!(t, "1534.300 55.400 -1387.700 224.90 -11.50");
        assert_eq!(parse(&t), Some(([1534.3, 55.4, -1387.7], 224.9, -11.5)));
        assert_eq!(parse("1, 2, 3, 4, 5"), Some(([1.0, 2.0, 3.0], 4.0, 5.0)));
    }

    #[test]
    fn what_is_not_five_numbers_is_refused() {
        for bad in ["", "1 2 3 4", "1 2 3 4 5 6", "a b c d e", "1 2 3 inf 5"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
