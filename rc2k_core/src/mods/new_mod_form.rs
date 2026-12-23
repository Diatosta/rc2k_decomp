//! The Mods page's "new mod" form: the page it shows (an id, a name, whether the mod has a
//! program, and a row that makes the mod) and what a change on it does. The page is one of the
//! game's own, shown by the screen that shows the pages of the mods' programs.

use super::new_mod::Request;
use rc2k_program::page::{MAX_ENTRY_CHARS, Page, PageValue, Widget};

/// The rows of the form, as the page's tokens.
pub mod token {
    pub const ID: u32 = 1;
    pub const NAME: u32 = 2;
    pub const PROGRAM: u32 = 3;
    pub const MAKE: u32 = 4;
}

/// The words of the page, in the player's language.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    /// What an id is, over the rows.
    pub help: String,
    pub id: String,
    pub name: String,
    pub program: String,
    /// What a mod with a program needs, under its row.
    pub program_help: String,
    pub make: String,
}

/// What the player has filled in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    pub id: String,
    pub name: String,
    pub program: bool,
    /// Why the last try made no mod, shown under the rows until the form changes.
    pub refusal: String,
}

/// What a change on the page asks of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The form took the change: the page is shown again.
    Edited,
    /// The mod is to be made of what the form holds.
    Make,
    /// Not a row of the form.
    Nothing,
}

impl Form {
    /// The page. `programs`: whether this build offers a mod with a program (a machine a program
    /// can be built on).
    pub fn page(&self, words: &Words, programs: bool) -> Page {
        let mut widgets = vec![
            Widget::Text(words.help.clone()),
            Widget::Entry {
                token: token::ID,
                label: words.id.clone(),
                text: self.id.clone(),
                max: MAX_ENTRY_CHARS,
            },
            Widget::Entry {
                token: token::NAME,
                label: words.name.clone(),
                text: self.name.clone(),
                max: MAX_ENTRY_CHARS,
            },
        ];
        if programs {
            widgets.push(Widget::Toggle {
                token: token::PROGRAM,
                label: words.program.clone(),
                on: self.program,
            });
            widgets.push(Widget::State {
                token: token::PROGRAM,
                enabled: true,
                highlight: false,
                tick: true,
                help: words.program_help.clone(),
                tip: String::new(),
            });
        }
        widgets.push(Widget::Button {
            token: token::MAKE,
            label: words.make.clone(),
        });
        if !self.refusal.is_empty() {
            widgets.push(Widget::Text(self.refusal.clone()));
        }
        Page {
            title: words.title.clone(),
            widgets,
        }
    }

    /// A change the player made on the row `token`.
    pub fn change(&mut self, token: u32, value: &PageValue) -> Change {
        match (token, value) {
            // An id is lower-case: what the game's text entry gave in capitals is the same id.
            (token::ID, PageValue::Text(text)) => self.id = text.trim().to_lowercase(),
            (token::NAME, PageValue::Text(text)) => text.trim().clone_into(&mut self.name),
            (token::PROGRAM, PageValue::Bool(on)) => self.program = *on,
            (token::MAKE, _) => return Change::Make,
            _ => return Change::Nothing,
        }
        self.refusal.clear();
        Change::Edited
    }

    /// What the form asks to be made. `programs` as for `page`: a build that does not offer a
    /// program makes none.
    pub fn request(&self, programs: bool) -> Request<'_> {
        Request {
            id: &self.id,
            name: Some(&self.name),
            author: None,
            description: None,
            program: self.program && programs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::new_mod::NewMod;

    fn words() -> Words {
        Words {
            title: "New mod".into(),
            help: "help".into(),
            id: "id".into(),
            name: "name".into(),
            program: "with a program".into(),
            program_help: "needs Rust".into(),
            make: "make the mod".into(),
        }
    }

    fn tokens(page: &Page) -> Vec<u32> {
        page.widgets
            .iter()
            .filter_map(|widget| match widget {
                Widget::Entry { token, .. }
                | Widget::Toggle { token, .. }
                | Widget::Button { token, .. } => Some(*token),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_page_has_the_forms_rows_and_the_program_row_only_where_one_can_be_built() {
        let form = Form::default();
        let page = form.page(&words(), true);
        assert_eq!(page.title, "New mod");
        assert_eq!(
            tokens(&page),
            [token::ID, token::NAME, token::PROGRAM, token::MAKE]
        );
        let page = form.page(&words(), false);
        assert_eq!(tokens(&page), [token::ID, token::NAME, token::MAKE]);
        // The page is one the game's page screen takes.
        assert!(page.block().is_ok());
    }

    #[test]
    fn what_is_typed_and_switched_is_kept_and_asked_for() {
        let mut form = Form::default();
        assert_eq!(
            form.change(token::ID, &PageValue::Text(" Night-HUD ".into())),
            Change::Edited
        );
        assert_eq!(
            form.change(token::NAME, &PageValue::Text("Night HUD".into())),
            Change::Edited
        );
        assert_eq!(
            form.change(token::PROGRAM, &PageValue::Bool(true)),
            Change::Edited
        );
        assert_eq!(form.change(token::MAKE, &PageValue::None), Change::Make);
        assert_eq!(form.change(99, &PageValue::None), Change::Nothing);
        let new = NewMod::checked(&form.request(true)).unwrap();
        assert_eq!(new.id.as_str(), "night-hud");
        assert_eq!(new.name, "Night HUD");
        assert!(new.program);
        // Where no program can be built, none is made, whatever the form held.
        assert!(!NewMod::checked(&form.request(false)).unwrap().program);
    }

    #[test]
    fn a_refusal_is_shown_until_the_form_changes() {
        let mut form = Form {
            refusal: "an id cannot be empty".into(),
            ..Form::default()
        };
        let page = form.page(&words(), false);
        assert_eq!(
            page.widgets.last(),
            Some(&Widget::Text("an id cannot be empty".into()))
        );
        form.change(token::ID, &PageValue::Text("x".into()));
        assert!(form.refusal.is_empty());
        // A name left empty is the id.
        assert_eq!(NewMod::checked(&form.request(false)).unwrap().name, "x");
    }
}
