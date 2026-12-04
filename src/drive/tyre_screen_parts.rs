//! The tyre-change screen's fixed parts: the title's one or two quads (from the title's own
//! texture, `race::draw_tyre_change`) and nine more
//! (`drive::tyre_quad`, place 2) from texture rectangles set in `texture_rect` and screen
//! rectangles in `screen_rect`, placed from the layout (`TyreChange::parts`, `wheel`, the car's
//! half by `player`).

use crate::errors::Refused;
use crate::race::owner::Race;
use rc2k_core::drive::tyre_screen::{fixed_parts, prompt_parts, title_parts};

/// Its quads (`drive::tyre_quad`).
pub fn tyre_screen_parts(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    system: &crate::system::owner::System,
) -> Result<(), Refused> {
    let shared = &race.shared;
    let (parts, wheel, title_width, main_texture, title_texture, half, prompt_width) = {
        let tyre = shared.tyre_change();
        let half = u32::from(tyre.player != 0);
        (
            tyre.parts,
            tyre.wheel,
            tyre.title_width,
            tyre.device_texture,
            tyre.title_device_texture,
            half,
            tyre.prompt_width[half as usize],
        )
    };
    let part = scene.scratch.game_scratch();
    let title = title_parts(parts, title_width);
    crate::drive::tyre_parts::set_texture(part, title_texture);
    let mut quads = fixed_parts(parts, wheel, half != 0).to_vec();
    // The prompt, when it is the one shown, is on the title texture in place of the three strips
    // of the tyre change texture.
    let prompt = if prompt_width > 0 {
        quads.drain(2..5);
        prompt_parts(parts, prompt_width, half)
    } else {
        Vec::new()
    };
    let mut title_quads = title.len() + prompt.len();
    for (n, (uv, rect)) in title.into_iter().chain(prompt).chain(quads).enumerate() {
        if n == title_quads {
            // The rest are on the tyre change texture again.
            crate::drive::tyre_parts::set_texture(part, main_texture);
            title_quads = usize::MAX;
        }
        let scales = {
            let mut panel = race.viewer_panel_mut();
            panel.texture_rect = uv;
            panel.screen_rect = rect;
            panel.quad_scales()
        };
        crate::drive::tyre_quad::quad_of(
            uv,
            rect,
            0xFF_FFFF,
            scales,
            system,
            part,
            crate::drive::tyre_parts::Spread::Centred,
        )?;
    }
    Ok(())
}
