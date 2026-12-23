#![no_main]

use rc2k_core::programs::editor::overlay3::{Prim, decode_overlay};
use rc2k_program::limits::*;

// Any bytes `editor.overlay` returns are refused or give a drawing inside the limits: the caps of
// commands and vertices, polygons of 3 to 16 corners, and every place finite and within the course.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Ok(overlay) = decode_overlay(data) else {
        return;
    };
    assert!(overlay.prims.len() <= MAX_OVERLAY_COMMANDS);
    assert!(overlay.vertices <= MAX_OVERLAY_VERTICES);
    let fine = |p: &[f64; 3]| p.iter().all(|v| v.is_finite() && v.abs() <= MAX_OVERLAY_METRES);
    for prim in &overlay.prims {
        match prim {
            Prim::Line { a, b, width, .. } => {
                assert!(fine(a) && fine(b));
                assert!((1..=MAX_OVERLAY_LINE_PX).contains(width));
            }
            Prim::Poly { points, .. } => {
                assert!((3..=MAX_OVERLAY_POLY_POINTS).contains(&points.len()));
                assert!(points.iter().all(fine));
            }
            Prim::Marker { at, size, .. } => {
                assert!(fine(at));
                assert!((1..=MAX_OVERLAY_MARKER_PX).contains(size));
            }
            Prim::Label { at, text, .. } => {
                assert!(fine(at));
                assert!(text.chars().count() <= MAX_OVERLAY_LABEL_CHARS);
            }
        }
    }
});
