//! `draw_calls::texture_store::copy_screen_to_texture`: while the frame's `mirror_wanted` is set (the view's mirror
//! picture wanted), the back surface is copied, stretched, into the mirror picture's system texture
//! (`draw_calls::texture_store::mirror_copy::copy_screen_to_system_texture`), where the card keeps it when it can.
use crate::race::owner_frame::Frame;
use crate::scene::owner::Scene;

pub fn copy_screen_to_texture(
    frame: &Frame,
    scene: &Scene,
    screen: &crate::memory::session::Screen,
) {
    if frame.frame_work.borrow().mirror_wanted {
        crate::draw_calls::texture_store::mirror_copy::copy_screen_to_system_texture(
            scene.drawing.scene.borrow().mirror_picture,
            scene.textures.first_textures()[200],
            screen,
        );
    }
}
