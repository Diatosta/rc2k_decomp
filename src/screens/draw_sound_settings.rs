//! The sound page: the settings' names (quality, channels, Dolby: a string picked by each value;
//! the fourth, sound while the window is not in front) are drawn in the item font.

use crate::errors::Refused;
use crate::menu::owner::Menus;
use crate::text::draw_text::Canvas;

/// (the setting, its first string).
fn names(menus: &Menus) -> [(u32, u32); 3] {
    let work = menus.options.read();
    [
        (work.audio_quality, 0x54B),
        (work.channels, 0x554),
        (work.dolby, 0x56D),
    ]
}

pub fn draw_sound_settings(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let menus = o.menus;
    // The logic is in `rc2k_core::screens::settings_pages::sound`.
    use crate::screens::game_screen::SettingsScreen;
    let mut ids = names(menus)
        .map(|(setting, first)| setting.wrapping_add(first))
        .to_vec();
    // The last, sound while the window is not in front, shows the game's "off" and "on".
    let background =
        crate::platform::sound::SOUND_IN_BACKGROUND.load(std::sync::atomic::Ordering::Relaxed);
    ids.push(0x56D + u32::from(background));
    let ids: [u32; 4] = ids.try_into().expect("four names");
    rc2k_core::screens::settings_pages::sound(&mut SettingsScreen::new(canvas, o), ids)?;
    Ok(())
}
