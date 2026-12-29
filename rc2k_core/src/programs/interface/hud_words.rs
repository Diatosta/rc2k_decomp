//! The words of a HUD piece in the player's language: a `text:<key>` of a draw list's text (or of
//! a text-width ask, which sizes what lies behind the text) is replaced by the words of the mod's
//! texts. Each key is looked up once and kept (`HudWords`): a program is made again when the mods
//! or the language change, so a kept word is never stale, and a frame costs a map read.
//!
//! The words are checked as a program's own drawn texts are: a language file that puts a letter
//! the game's fonts lack in a label is refused, naming the key.

use super::draw::DrawList;
use super::text::check_text;
use crate::programs::Refusal;
use crate::programs::hud::text::first_unsupported;
use rc2k_program::draw::DrawCmd;
use rc2k_program::limits::MAX_DRAW_TEXT_CHARS;
use std::collections::HashMap;

/// The start of a text that names a key of the mod's texts.
const KEY_PREFIX: &str = "text:";

/// What turns a `text:<key>` into the words (`mods::texts::Texts::resolve`).
pub type Resolve<'a> = &'a dyn Fn(&str) -> Result<String, String>;

/// A resolver a service keeps: the mod's texts in the player's language.
pub type OwnedResolve = Box<dyn Fn(&str) -> Result<String, String> + Send>;

/// The keys already looked up, with their words.
#[derive(Debug, Default)]
pub struct HudWords {
    kept: HashMap<String, String>,
}

impl HudWords {
    /// The words `text` stands for, or `None` when it is no key (it is used as it is). Refused:
    /// a key no language of the mod has, or words the fonts cannot draw (`game_font`: the game's
    /// own fonts, which have the Latin-1 letters and those of the installed language; a font file of the mod takes any).
    pub fn words(
        &mut self,
        text: &str,
        game_font: bool,
        resolve: Resolve<'_>,
    ) -> Result<Option<&str>, Refusal> {
        if !text.starts_with(KEY_PREFIX) {
            return Ok(None);
        }
        if !self.kept.contains_key(text) {
            let words = resolve(text)
                .map_err(|why| Refusal::new(format!("has a text that cannot be shown: {why}")))?;
            check_text("drawn text", &words, MAX_DRAW_TEXT_CHARS, false, false)
                .map_err(|why| Refusal::new(format!("has the text `{text}`, whose words {why}")))?;
            self.kept.insert(text.to_owned(), words);
        }
        let words = self.kept.get(text).map(String::as_str);
        if game_font && let Some(c) = words.and_then(first_unsupported) {
            return Err(Refusal::new(format!(
                "has the text `{text}`, whose words have the character U+{:04X}, which the game's fonts have not",
                u32::from(c)
            )));
        }
        Ok(words)
    }

    /// Puts the words in the texts of `list`; the list's cost in vertices follows the words.
    pub fn resolve_list(
        &mut self,
        list: &mut DrawList,
        resolve: Resolve<'_>,
    ) -> Result<(), Refusal> {
        for command in &mut list.commands {
            let DrawCmd::Text { text, font, .. } = command else {
                continue;
            };
            let game_font = matches!(font, rc2k_program::draw::Font::Game(_));
            if let Some(words) = self.words(text, game_font, resolve)? {
                let cost = |t: &str| 4 * u32::try_from(t.chars().count()).unwrap_or(0);
                list.vertices = list
                    .vertices
                    .saturating_sub(cost(text))
                    .saturating_add(cost(words));
                *text = words.to_owned();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::interface::draw::{DrawContext, decode_draw_list};
    use rc2k_program::block::BlockWriter;
    use rc2k_program::draw::{Point, TextAlign, write_draw_list};
    use std::cell::Cell;

    fn text(t: &str) -> DrawCmd {
        DrawCmd::Text {
            font: rc2k_program::draw::Font::Game(1),
            text: t.into(),
            at: Point { x: 0.0, y: 0.0 },
            size: 20.0,
            align: TextAlign::Left,
            color: [255; 4],
        }
    }

    fn texts_of(list: &DrawList) -> Vec<&str> {
        list.commands
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    fn list(commands: &[DrawCmd]) -> DrawList {
        let mut block = BlockWriter::new();
        write_draw_list(commands, &mut block).unwrap();
        decode_draw_list(
            &block.finish(),
            &DrawContext {
                fonts: 2,
                inputs: rc2k_program::hud::HudInputs::ALL,
            },
        )
        .unwrap()
    }

    #[test]
    fn keys_become_words_and_plain_texts_stay() {
        let mut words = HudWords::default();
        let resolve = |t: &str| match t {
            "text:motor" => Ok("MOTOR".to_owned()),
            _ => Err(format!("no key {t}")),
        };
        let mut l = list(&[text("text:motor"), text("100")]);
        let before = l.vertices;
        words.resolve_list(&mut l, &resolve).unwrap();
        assert_eq!(texts_of(&l), ["MOTOR", "100"]);
        // "text:motor" is 10 characters, "MOTOR" 5.
        assert_eq!(l.vertices, before - 20);
    }

    #[test]
    fn a_missing_key_refuses_and_a_letter_the_fonts_lack_refuses() {
        let mut words = HudWords::default();
        let missing = |t: &str| Err::<String, _>(format!("no key {t}"));
        let mut l = list(&[text("text:nope")]);
        assert!(words.resolve_list(&mut l, &missing).is_err());
        let polish = |_: &str| Ok("\u{142}".to_owned());
        let mut l = list(&[text("text:l")]);
        assert!(words.resolve_list(&mut l, &polish).is_err());
        let accents = |_: &str| Ok("C\u{e2}mbio".to_owned());
        let mut l = list(&[text("text:c")]);
        words.resolve_list(&mut l, &accents).unwrap();
        assert_eq!(texts_of(&l), ["C\u{e2}mbio"]);
        // A font file of the mod's takes the letter the game's fonts lack.
        let mut l = list(&[text("text:l")]);
        for command in &mut l.commands {
            if let DrawCmd::Text { font, .. } = command {
                *font = rc2k_program::draw::Font::File("programs/a.ttf".into());
            }
        }
        words.resolve_list(&mut l, &polish).unwrap();
        assert_eq!(texts_of(&l), ["\u{142}"]);
    }

    #[test]
    fn a_key_is_looked_up_once() {
        let mut words = HudWords::default();
        let asked = Cell::new(0);
        let resolve = |_: &str| {
            asked.set(asked.get() + 1);
            Ok("A".to_owned())
        };
        for _ in 0..3 {
            let mut l = list(&[text("text:a"), text("text:a")]);
            words.resolve_list(&mut l, &resolve).unwrap();
        }
        assert_eq!(asked.get(), 1);
    }
}
