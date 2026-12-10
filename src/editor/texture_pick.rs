//! A texture picked for a named place: a "Pick..." button in a panel arms the texture browser, the
//! next click on a texture there is given to that button (which puts it where it belongs), and
//! Escape gives the picking up. No chosen-texture state has to be carried between the browser and
//! the button.

/// Which button is picking, and the texture it was given.
#[derive(Debug, Default)]
pub struct TexturePick {
    /// The button waiting for a texture.
    armed: Option<String>,
    /// The texture a click gave and the button it is for, until that button takes it.
    given: Option<(String, u16)>,
}

impl TexturePick {
    /// The button `name` starts picking (or stops, when it was picking already).
    pub fn toggle(&mut self, name: &str) {
        if self.armed.as_deref() == Some(name) {
            self.armed = None;
        } else {
            self.armed = Some(name.to_owned());
        }
        self.given = None;
    }

    /// The name of the button that is picking.
    pub fn armed(&self) -> Option<&str> {
        self.armed.as_deref()
    }

    /// Picking is given up; true when it was on.
    pub fn disarm(&mut self) -> bool {
        self.given = None;
        self.armed.take().is_some()
    }

    /// A texture clicked in the browser: given to the button that is picking, which stops picking.
    /// False when no button was picking (the click goes where it goes otherwise).
    pub fn give(&mut self, texture: u16) -> bool {
        match self.armed.take() {
            Some(name) => {
                self.given = Some((name, texture));
                true
            }
            None => false,
        }
    }

    /// The texture given to the button `name`, once.
    pub fn take(&mut self, name: &str) -> Option<u16> {
        match &self.given {
            Some((to, _)) if to == name => self.given.take().map(|(_, texture)| texture),
            _ => None,
        }
    }

    /// A texture nobody took is dropped (the button was not drawn).
    pub fn forget_given(&mut self) {
        self.given = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_goes_to_the_button_that_is_picking_once() {
        let mut pick = TexturePick::default();
        assert!(!pick.give(5));
        pick.toggle("Verge");
        assert_eq!(pick.armed(), Some("Verge"));
        assert!(pick.give(7));
        assert_eq!(pick.armed(), None);
        assert_eq!(pick.take("Road"), None);
        assert_eq!(pick.take("Verge"), Some(7));
        assert_eq!(pick.take("Verge"), None);
    }

    #[test]
    fn toggling_twice_and_disarming_give_the_picking_up() {
        let mut pick = TexturePick::default();
        pick.toggle("Top");
        pick.toggle("Top");
        assert_eq!(pick.armed(), None);
        pick.toggle("Top");
        pick.toggle("Sides");
        assert_eq!(pick.armed(), Some("Sides"));
        assert!(pick.disarm());
        assert!(!pick.disarm());
    }
}
