//! Where a test drive from the editor starts: at the checkpoint nearest the camera when the camera
//! is looking at the road, else on the start line.

/// How far from the nearest checkpoint, along the ground, the camera's focus may be and still ask
/// to start there, in the editor's units. Farther, the focus is not on the road (it is over the
/// ground, the sky's side or another part of the stage), and the drive starts on the line.
pub const NEAR_ROAD: f64 = 60.0;

/// The checkpoint a test drive starts from: the one of `places` (each checkpoint's first point on
/// the plan, x and z in raw units of `unit` to a unit of the editor) nearest the focus `focus`
/// (x and z in units), when it is within `NEAR_ROAD`. `None` is the start line.
pub fn start_checkpoint(places: &[(i32, i32)], focus: [f64; 2], unit: f64) -> Option<u32> {
    let mut best: Option<(u32, f64)> = None;
    for (n, &(x, z)) in places.iter().enumerate() {
        let (dx, dz) = (
            f64::from(x) / unit - focus[0],
            f64::from(z) / unit - focus[1],
        );
        let squared = dx * dx + dz * dz;
        if best.is_none_or(|(_, least)| squared < least) {
            best = Some((u32::try_from(n).ok()?, squared));
        }
    }
    best.filter(|&(_, squared)| squared <= NEAR_ROAD * NEAR_ROAD)
        .map(|(n, _)| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: f64 = 100.0;

    fn line(count: i32) -> Vec<(i32, i32)> {
        // A road along x, a checkpoint every 10 units.
        (0..count).map(|n| (n * 10 * UNIT as i32, 0)).collect()
    }

    #[test]
    fn the_checkpoint_nearest_the_focus_is_chosen() {
        let places = line(20);
        assert_eq!(start_checkpoint(&places, [52.0, 5.0], UNIT), Some(5));
        assert_eq!(start_checkpoint(&places, [-3.0, 0.0], UNIT), Some(0));
        assert_eq!(start_checkpoint(&places, [190.0, -4.0], UNIT), Some(19));
    }

    #[test]
    fn a_focus_off_the_road_starts_on_the_line() {
        let places = line(20);
        assert_eq!(start_checkpoint(&places, [50.0, 200.0], UNIT), None);
        assert_eq!(start_checkpoint(&places, [500.0, 0.0], UNIT), None);
        assert_eq!(start_checkpoint(&[], [0.0, 0.0], UNIT), None);
    }
}
