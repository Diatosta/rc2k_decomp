//! The installer's made texts (`strings::string_table::InstallMadeTexts`): the drive rows, the
//! languages found and the credits, built from the installer's own values.

use crate::install::owner::Install;
use crate::install::store::CREDIT_TEXTS;
use crate::strings::string_table::{InstallMadeTexts, MadeText};

impl InstallMadeTexts for Install {
    fn text(&self, text: MadeText) -> Option<Vec<u8>> {
        match text {
            MadeText::DriveRow(row) => self.drive_rows.text(row),
            // A language past those found has no text (the page hides its item).
            MadeText::Language(number) => Some(
                self.names
                    .language(number)
                    .map(|language| language.name)
                    .unwrap_or_default(),
            ),
            MadeText::Credit(number) => CREDIT_TEXTS.get(number).map(|text| text.to_vec()),
            MadeText::Notice(_) | MadeText::StageHeading(_) | MadeText::PageNumber(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::install::config::Language;

    #[test]
    fn the_texts_are_the_rows_the_languages_found_and_the_credits() {
        let install = Install::new();
        assert_eq!(install.text(MadeText::DriveRow(2)).unwrap(), b"c:");
        install.drive_rows.set(0, b'c', b" 5MB");
        assert_eq!(install.text(MadeText::DriveRow(0)).unwrap(), b"c: 5MB");
        assert_eq!(install.text(MadeText::Language(0)).unwrap(), b"");
        install.names.set_languages(vec![Language {
            name: b"English".to_vec(),
            directory: b"en".to_vec(),
        }]);
        assert_eq!(install.text(MadeText::Language(0)).unwrap(), b"English");
        assert_eq!(install.text(MadeText::Language(1)).unwrap(), b"");
        assert_eq!(
            install.text(MadeText::Credit(3)).unwrap(),
            b"Craig Griffiths"
        );
        assert!(install.text(MadeText::Credit(12)).is_none());
        assert!(install.text(MadeText::PageNumber(0)).is_none());
    }
}
