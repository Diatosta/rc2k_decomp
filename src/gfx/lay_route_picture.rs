//! A course's own map laid over the picture that was loaded: the stage page's map of a course a
//! program built (`rc2k_core::programs::route_picture`), put at the picture's top left where the
//! stages' map overlays go, each pixel mixed into the picture by its own share.

use crate::errors::{BadInput, Refused};
use crate::gfx::picture::with_picture;
use rc2k_core::programs::route_picture::RoutePicture;

/// Lays `route` over the loaded picture. Refused: no picture, or one too small for it.
pub fn lay_route_picture_in(
    gfx: &crate::gfx::owner::Gfx,
    route: &RoutePicture,
) -> Result<(), Refused> {
    let row = gfx.pictures.picture.row_bytes.get() as usize;
    let laid = with_picture(&gfx.pictures, |to| {
        if route.height == 0 || to.len() < (route.height - 1) * row + route.width * 4 {
            return Err(BadInput("a route picture past the picture"));
        }
        for y in 0..route.height {
            for x in 0..route.width {
                let alpha = u32::from(route.alpha[y * route.width + x]);
                if alpha == 0 {
                    continue;
                }
                let at = y * row + x * 4;
                let under = u32::from_le_bytes(to[at..at + 4].try_into().expect("four bytes"));
                let over = route.pixels[y * route.width + x];
                to[at..at + 4].copy_from_slice(&mix(under, over, alpha).to_le_bytes());
            }
        }
        Ok(())
    })
    .and_then(|r| r);
    Ok(laid?)
}

/// `over` (`0xRRGGBB`) on `under` by `alpha` of 255, channel by channel.
fn mix(under: u32, over: u32, alpha: u32) -> u32 {
    let channel = |shift: u32| {
        let (u, o) = ((under >> shift) & 0xFF, (over >> shift) & 0xFF);
        (u * (255 - alpha) + o * alpha + 127) / 255
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

#[cfg(test)]
mod tests {
    use super::mix;

    #[test]
    fn a_pixel_is_mixed_by_its_share() {
        assert_eq!(mix(0x102030, 0xFFFFFF, 0), 0x102030);
        assert_eq!(mix(0x102030, 0xFFFFFF, 255), 0xFFFFFF);
        assert_eq!(mix(0x000000, 0xFF8000, 128), 0x804000);
    }
}
