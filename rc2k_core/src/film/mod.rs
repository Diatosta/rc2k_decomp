//! The films' decoders in plain Rust, giving what FFmpeg's decoders give bit for bit: MPEG-1
//! video and MPEG audio layer II (the two `.MPG` films), and Indeo 4 (the `.AVI` logo). Packets of
//! a film's streams in, pictures and samples out.

pub mod indeo4;
pub mod mp2;
mod mp2_tables;
pub mod mpeg1_video;
mod mpeg1_video_tables;
mod mpeg_bits;
pub mod mpeg_film;
pub mod pacing;

pub use mpeg_bits::FilmError;

/// The largest picture side the video decoders take (MPEG-1 allows 4,095 and Indeo 65,535; the
/// buffers for those would be hundreds of megabytes to gigabytes).
pub(crate) const LARGEST_SIDE: usize = 2048;
