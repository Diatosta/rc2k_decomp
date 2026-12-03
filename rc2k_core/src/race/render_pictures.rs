//! The numbered pictures a replay render saves when there is no `ffmpeg` to make a video: how
//! much room they take and how many threads encode them.

/// The bytes a picture takes for each pixel, in tenths, as `png_write::encode_rgb_fast` makes
/// them from a race frame (measured at 1920 x 1080: 1.3 MB a frame, about 0.63 a pixel; a busy
/// frame takes more).
const BYTES_PER_PIXEL_TENTHS: u64 = 7;

/// About how many megabytes the pictures of a second of the replay take at `size`, `fps` frames
/// a second, rounded up to the next five.
pub fn picture_megabytes_per_second(size: (u32, u32), fps: u32) -> u32 {
    let pixels = u64::from(size.0) * u64::from(size.1);
    let bytes = pixels * BYTES_PER_PIXEL_TENTHS / 10 * u64::from(fps);
    let megabytes = bytes.div_ceil(1_000_000);
    (megabytes.div_ceil(5) * 5) as u32
}

/// The memory the frames waiting for the encoders and in their hands may take at most.
const FRAME_MEMORY: u64 = 1 << 30;

/// How many threads encode the pictures: one fewer than the processors (the game itself draws on
/// the other), at least one, and no more than the frames can fit in `FRAME_MEMORY` twice over
/// (those waiting and those being encoded), each `frame_bytes` long.
pub fn picture_workers(processors: usize, frame_bytes: usize) -> usize {
    let by_memory = (FRAME_MEMORY / 2 / frame_bytes.max(1) as u64).max(1) as usize;
    processors.saturating_sub(1).clamp(1, by_memory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_is_a_round_figure_that_grows_with_the_size() {
        // 1920 x 1080 at 60: 2 073 600 pixels, 0.7 byte each, 60 times.
        assert_eq!(picture_megabytes_per_second((1920, 1080), 60), 90);
        assert_eq!(picture_megabytes_per_second((1920, 1080), 30), 45);
        assert_eq!(picture_megabytes_per_second((640, 480), 30), 10);
        assert!(
            picture_megabytes_per_second((3840, 2160), 60)
                > 3 * picture_megabytes_per_second((1920, 1080), 60)
        );
        assert_eq!(picture_megabytes_per_second((0, 0), 60), 0);
    }

    #[test]
    fn one_processor_fewer_encode_the_pictures_within_the_memory() {
        let hd = 1920 * 1080 * 4;
        assert_eq!(picture_workers(16, hd), 15);
        assert_eq!(picture_workers(4, hd), 3);
        assert_eq!(picture_workers(1, hd), 1);
        assert_eq!(picture_workers(0, hd), 1);
        // A frame of 8K: 1 GiB / 2 holds only a few.
        let huge = 7680 * 4320 * 4;
        assert_eq!(picture_workers(32, huge), 4);
        assert_eq!(picture_workers(32, usize::MAX), 1);
    }
}
