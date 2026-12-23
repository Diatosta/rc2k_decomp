#![no_main]

use rc2k_core::programs::interface::draw::{DrawContext, decode_draw_list};
use rc2k_program::draw::DrawCmd;
use rc2k_program::limits::{MAX_COORDINATE, MAX_DRAW_COMMANDS, MAX_VERTICES_PER_VIEW};

// Any bytes a program returns for a frame are refused or give a draw list inside every limit: the
// numbers finite and in range, the pictures and fonts there, the clips balanced.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let context = DrawContext {
        pictures: 4,
        fonts: 3,
    };
    if let Ok(list) = decode_draw_list(data, &context) {
        assert!(list.commands.len() <= MAX_DRAW_COMMANDS);
        assert!(list.vertices <= MAX_VERTICES_PER_VIEW);
        let ok = |v: f32| v.is_finite() && v.abs() <= MAX_COORDINATE;
        let mut depth = 0i32;
        for command in &list.commands {
            match command {
                DrawCmd::Rect { rect, .. } | DrawCmd::Clip(rect) => {
                    assert!(ok(rect.x) && ok(rect.y) && ok(rect.w) && ok(rect.h));
                    assert!(rect.w >= 0.0 && rect.h >= 0.0);
                    depth += i32::from(matches!(command, DrawCmd::Clip(_)));
                }
                DrawCmd::EndClip => depth -= 1,
                DrawCmd::Poly { points, .. } => {
                    assert!(points.iter().all(|p| ok(p.x) && ok(p.y)));
                }
                DrawCmd::Sprite { picture, .. } => assert!(*picture < 4),
                DrawCmd::Text { font, .. } => assert!(*font < 3),
                _ => {}
            }
            assert!(depth >= 0);
        }
        assert_eq!(depth, 0);
    }
});
