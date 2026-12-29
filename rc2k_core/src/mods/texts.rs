//! A mod's words in the player's language: `lang/<code>.toml`, one file for each language the mod
//! speaks, each a table of keys and texts. A player-facing text of the mod (its name, its
//! description, the names of its rallies and cars, the rows and notices of its interface program)
//! may name a key instead of holding the words: `text:<key>`. The host puts the text of the
//! player's language in its place. A text that holds figures names its key followed by the figures
//! after `|`s (`text:over|3|0:20`): the text's `{0}`, `{1}`, ... stand for them in order.
//!
//! Which language is shown: the game's own (`code_of`), else the mod's default language
//! (`default_language` of its manifest, else `en`). A key the shown language lacks is read in the
//! default language, then in any other the mod has; a key no language has refuses the mod (a
//! program's key, asked for while it runs, stops the program). A mod with no `lang/` folder has no
//! keys: a text that names one is refused.
//!
//! A file a mod gives in more than one language (a program's speech) is kept beside the language
//! files: the version of `programs/forest.wav` in Portuguese is `lang/pt/programs/forest.wav`
//! (`language_version`). Which is played follows the texts' order (`Texts::version_of`): the
//! game's language, the default language, the file with no language, then any other language.

use std::collections::BTreeMap;

/// Where a mod's language files are, and their ending.
pub const FOLDER: &str = "lang/";
pub const ENDING: &str = ".toml";
/// What a text begins with to name a key.
pub const KEY_PREFIX: &str = "text:";
/// What separates a key from the figures a text is given.
pub const ARGUMENT_MARK: char = '|';
/// The language a mod's texts are in when its manifest says no other is the default.
pub const DEFAULT_LANGUAGE: &str = "en";

/// The most bytes of a language file.
pub const MOST_FILE_BYTES: usize = 64 << 10;
/// The most keys of a language file.
pub const MOST_KEYS: usize = 1000;
/// The most languages a mod has files for.
pub const MOST_LANGUAGES: usize = 32;
/// The longest key, and the longest text of a key, in characters.
pub const MOST_KEY_CHARS: usize = 64;
pub const MOST_TEXT_CHARS: usize = 400;
/// The longest language code.
pub const MOST_CODE_CHARS: usize = 12;

/// The code the language files of a mod name the game's language by: the two letters of the
/// languages the game ships in, else the lower-case name of the game's own language file
/// (`portuges.loc`), which a mod may use for a language not listed here (and for a listed one:
/// `Texts::wanted`).
pub fn code_of(game_language: &str) -> String {
    let name = game_language.to_ascii_lowercase();
    match name.as_str() {
        "english" => "en",
        "portuges" | "portuguese" => "pt",
        "french" | "francais" => "fr",
        "german" | "deutsch" => "de",
        "italian" | "italiano" => "it",
        "spanish" | "espanol" => "es",
        "dutch" => "nl",
        "swedish" => "sv",
        "danish" => "da",
        "norwegian" => "no",
        "finnish" => "fi",
        "japanese" => "ja",
        "polish" => "pl",
        _ => return name,
    }
    .to_owned()
}

/// The file key `lang/<code>.toml` holds a language's texts under, when `key` is one.
pub fn code_of_key(key: &str) -> Option<&str> {
    let code = key.strip_prefix(FOLDER)?.strip_suffix(ENDING)?;
    (!code.contains('/')).then_some(code)
}

/// Whether `code` can name a language: lower-case letters, digits and `-`, as a file name.
fn code_problem(code: &str) -> Option<String> {
    let fits = !code.is_empty()
        && code.chars().count() <= MOST_CODE_CHARS
        && code
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    (!fits).then(|| {
        format!(
            "`{}` cannot name a language: lower-case letters, digits and - ({MOST_CODE_CHARS} at most)",
            super::clip(code)
        )
    })
}

/// Whether `key` can name a text: lower-case letters, digits, `_`, `-` and `.`.
fn key_problem(key: &str) -> Option<String> {
    let fits = !key.is_empty()
        && key.chars().count() <= MOST_KEY_CHARS
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.'));
    (!fits).then(|| {
        format!(
            "the key `{}` is not lower-case letters, digits, _, - and . ({MOST_KEY_CHARS} at most)",
            super::clip(key)
        )
    })
}

/// The keys of a table and their texts, a table inside a table adding its name and a dot.
fn flatten(
    table: &toml::Table,
    prefix: &str,
    into: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    for (name, value) in table {
        let key = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        };
        match value {
            toml::Value::String(text) => {
                if let Some(why) = key_problem(&key) {
                    return Err(why);
                }
                if text.chars().count() > MOST_TEXT_CHARS {
                    return Err(format!(
                        "the text of `{key}` is longer than {MOST_TEXT_CHARS} characters"
                    ));
                }
                if text.chars().any(char::is_control) {
                    return Err(format!("the text of `{key}` holds a control character"));
                }
                if text.starts_with(KEY_PREFIX) {
                    return Err(format!(
                        "the text of `{key}` begins with `{KEY_PREFIX}`: a text does not name another"
                    ));
                }
                if into.len() >= MOST_KEYS {
                    return Err(format!("more than {MOST_KEYS} keys"));
                }
                into.insert(key, text.clone());
            }
            toml::Value::Table(inner) => flatten(inner, &key, into)?,
            _ => return Err(format!("`{key}` is not a text")),
        }
    }
    Ok(())
}

/// The texts of one language file.
fn parse_file(text: &str) -> Result<BTreeMap<String, String>, String> {
    super::check_text_size(text, MOST_FILE_BYTES, "the file")?;
    let table: toml::Table =
        toml::from_str(text).map_err(|e| super::toml_error::located(&e, text))?;
    let mut keys = BTreeMap::new();
    flatten(&table, "", &mut keys)?;
    Ok(keys)
}

/// All the languages of a mod.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    /// The default language's code (set once the mod has any file).
    default: String,
    /// The languages, by code.
    languages: BTreeMap<String, BTreeMap<String, String>>,
}

/// The language shown for a mod.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub code: String,
    /// Whether the game's language has no file of the mod, so its default is shown.
    pub is_default: bool,
}

impl Texts {
    /// The texts of the files `files` (code and contents), `default` the manifest's default
    /// language (none: `en`). Refused, in words: a file or key past the limits, a text that is not
    /// plain, a default language with no file.
    pub fn from_files(default: Option<&str>, files: &[(String, String)]) -> Result<Texts, String> {
        if files.is_empty() {
            return match default {
                Some(code) => Err(format!(
                    "mod.toml: default_language `{}`: the mod has no {FOLDER} folder",
                    super::clip(code)
                )),
                None => Ok(Texts::default()),
            };
        }
        if files.len() > MOST_LANGUAGES {
            return Err(format!("{FOLDER}: at most {MOST_LANGUAGES} languages"));
        }
        let default = default.unwrap_or(DEFAULT_LANGUAGE);
        if let Some(why) = code_problem(default) {
            return Err(format!("mod.toml: default_language: {why}"));
        }
        let mut languages = BTreeMap::new();
        for (code, text) in files {
            if let Some(why) = code_problem(code) {
                return Err(format!("{FOLDER}{code}{ENDING}: {why}"));
            }
            let keys = parse_file(text).map_err(|e| format!("{FOLDER}{code}{ENDING}: {e}"))?;
            languages.insert(code.clone(), keys);
        }
        if !languages.contains_key(default) {
            return Err(format!(
                "the default language is `{default}` and the mod has no {FOLDER}{default}{ENDING}"
            ));
        }
        Ok(Texts {
            default: default.to_owned(),
            languages,
        })
    }

    /// Whether the mod has no language files.
    pub fn is_empty(&self) -> bool {
        self.languages.is_empty()
    }

    /// The codes of the languages the mod has, in order.
    pub fn codes(&self) -> impl Iterator<Item = &str> {
        self.languages.keys().map(String::as_str)
    }

    /// The code the mod has the game's language under: `code_of`, or the language file's name for
    /// a mod that uses it (one written before the language had two letters here).
    fn wanted(&self, game_language: &str) -> String {
        let code = code_of(game_language);
        let name = game_language.to_ascii_lowercase();
        if !self.languages.contains_key(&code) && self.languages.contains_key(&name) {
            name
        } else {
            code
        }
    }

    /// The language shown to a player whose game is in `game_language`; none for a mod with no
    /// language files.
    pub fn shown(&self, game_language: &str) -> Option<Shown> {
        if self.is_empty() {
            return None;
        }
        let wanted = self.wanted(game_language);
        Some(if self.languages.contains_key(&wanted) {
            Shown {
                code: wanted,
                is_default: false,
            }
        } else {
            Shown {
                code: self.default.clone(),
                is_default: true,
            }
        })
    }

    /// The text of `key` for a player whose game is in `game_language`: the shown language's, else
    /// the default's, else the first other language's that has it. Refused: a key no language has.
    pub fn text(&self, game_language: &str, key: &str) -> Result<&str, String> {
        if let Some(why) = key_problem(key) {
            return Err(why);
        }
        let shown = self.shown(game_language);
        shown
            .iter()
            .map(|s| s.code.as_str())
            .chain([self.default.as_str()])
            .chain(self.codes())
            .find_map(|code| self.languages.get(code)?.get(key))
            .map(String::as_str)
            .ok_or_else(|| {
                if self.is_empty() {
                    format!("the text key `{key}` is used and the mod has no {FOLDER} folder")
                } else {
                    format!("the text key `{key}` is in none of the mod's languages")
                }
            })
    }

    /// `text` as the player reads it: the text of the key a `text:<key>` names (with the figures
    /// that follow the key put in its `{n}` places), any other text as it is.
    pub fn resolve(&self, game_language: &str, text: &str) -> Result<String, String> {
        let Some(named) = text.strip_prefix(KEY_PREFIX) else {
            return Ok(text.to_owned());
        };
        let mut parts = named.split(ARGUMENT_MARK);
        let key = parts.next().unwrap_or_default();
        let mut shown = self.text(game_language, key)?.to_owned();
        for (n, argument) in parts.enumerate() {
            shown = shown.replace(&format!("{{{n}}}"), argument);
        }
        Ok(shown)
    }
}

/// The path of the version in the language `code` of a mod's file `path`: the file's own path
/// under the language's folder, `lang/<code>/<path>`.
pub fn language_version(code: &str, path: &str) -> String {
    format!("{FOLDER}{code}/{path}")
}

impl Texts {
    /// The files that may stand for the mod's file `path` for a player whose game is in
    /// `game_language`, in the order they are taken: its version in the game's language, in the
    /// mod's default language (`default_language`, else `en`), the file itself (with no
    /// language), then its version in each other language the mod has texts in.
    pub fn versions_of(&self, game_language: &str, path: &str) -> Vec<String> {
        let default = if self.default.is_empty() {
            DEFAULT_LANGUAGE
        } else {
            self.default.as_str()
        };
        let wanted = self.wanted(game_language);
        let mut versions = vec![
            language_version(&wanted, path),
            language_version(default, path),
            path.to_owned(),
        ];
        versions.extend(self.codes().map(|code| language_version(code, path)));
        let mut seen = std::collections::BTreeSet::new();
        versions.retain(|version| seen.insert(version.clone()));
        versions
    }

    /// The file that stands for the mod's file `path` for a player whose game is in
    /// `game_language`: the first of `versions_of` the mod holds (`holds`). None: the mod has
    /// the file in no language and not without one.
    pub fn version_of(
        &self,
        game_language: &str,
        path: &str,
        holds: impl Fn(&str) -> bool,
    ) -> Option<String> {
        self.versions_of(game_language, path)
            .into_iter()
            .find(|version| holds(version))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(c, t)| ((*c).to_owned(), (*t).to_owned()))
            .collect()
    }

    fn two() -> Texts {
        Texts::from_files(
            None,
            &files(&[
                (
                    "en",
                    "total = \"Total\"\nonly_en = \"Only\"\n[car]\nname = \"Car\"",
                ),
                ("pt", "total = \"Soma\"\nonly_pt = \"So\""),
            ]),
        )
        .unwrap()
    }

    #[test]
    fn a_key_is_given_its_figures() {
        let t = Texts::from_files(None, &files(&[("en", "over = \"{0} s over {1}\"")])).unwrap();
        assert_eq!(
            t.resolve("english", "text:over|30|0:20").unwrap(),
            "30 s over 0:20"
        );
        assert_eq!(t.resolve("english", "text:over").unwrap(), "{0} s over {1}");
        assert!(t.resolve("english", "text:none|1").is_err());
    }

    #[test]
    fn the_game_languages_have_codes() {
        assert_eq!(code_of("english"), "en");
        assert_eq!(code_of("PORTUGES"), "pt");
        assert_eq!(code_of("POLISH"), "pl");
        assert_eq!(code_of("Klingon"), "klingon");
    }

    #[test]
    fn a_language_is_found_by_its_letters_or_its_files_name() {
        for code in ["pl", "polish"] {
            let t = Texts::from_files(None, &files(&[("en", "a = \"A\""), (code, "a = \"Ą\"")]))
                .unwrap();
            assert_eq!(t.text("polish", "a").unwrap(), "Ą", "{code}");
            assert_eq!(
                t.versions_of("polish", "x.wav")[0],
                format!("lang/{code}/x.wav")
            );
        }
    }

    #[test]
    fn the_players_language_is_shown_when_the_mod_has_it() {
        let t = two();
        assert_eq!(t.text("portuges", "total").unwrap(), "Soma");
        assert_eq!(t.text("english", "total").unwrap(), "Total");
        assert_eq!(
            t.shown("portuges"),
            Some(Shown {
                code: "pt".into(),
                is_default: false
            })
        );
    }

    #[test]
    fn a_language_the_mod_lacks_shows_its_default() {
        let t = two();
        assert_eq!(t.text("german", "total").unwrap(), "Total");
        assert_eq!(
            t.shown("german"),
            Some(Shown {
                code: "en".into(),
                is_default: true
            })
        );
        let pt_default = Texts::from_files(
            Some("pt"),
            &files(&[("en", "a = \"A\""), ("pt", "a = \"Um\"")]),
        )
        .unwrap();
        assert_eq!(pt_default.text("german", "a").unwrap(), "Um");
    }

    #[test]
    fn a_key_missing_in_the_shown_language_is_read_in_the_default_then_any() {
        let t = two();
        assert_eq!(t.text("portuges", "car.name").unwrap(), "Car");
        assert_eq!(t.text("english", "only_pt").unwrap(), "So");
    }

    #[test]
    fn a_key_in_no_language_is_refused_naming_it() {
        let e = two().text("english", "nothing").unwrap_err();
        assert!(e.contains("nothing"), "{e}");
        let e = Texts::default().text("english", "k").unwrap_err();
        assert!(e.contains("no lang/ folder"), "{e}");
    }

    #[test]
    fn only_text_with_the_prefix_is_a_key() {
        let t = two();
        assert_eq!(t.resolve("portuges", "text:total").unwrap(), "Soma");
        assert_eq!(t.resolve("portuges", "Total").unwrap(), "Total");
        assert!(t.resolve("portuges", "text:Bad Key").is_err());
    }

    #[test]
    fn a_default_with_no_file_is_refused() {
        let e = Texts::from_files(None, &files(&[("pt", "a = \"b\"")])).unwrap_err();
        assert!(e.contains("lang/en.toml"), "{e}");
        let e = Texts::from_files(Some("en"), &[]).unwrap_err();
        assert!(e.contains("default_language"), "{e}");
    }

    #[test]
    fn files_past_the_limits_are_refused() {
        let big = "a = \"x\"\n".repeat(MOST_FILE_BYTES / 8 + 1);
        assert!(Texts::from_files(None, &files(&[("en", &big)])).is_err());
        let many: String = (0..=MOST_KEYS).map(|n| format!("k{n} = \"x\"\n")).collect();
        let e = Texts::from_files(None, &files(&[("en", &many)])).unwrap_err();
        assert!(e.contains("keys"), "{e}");
        let long = format!("a = \"{}\"", "x".repeat(MOST_TEXT_CHARS + 1));
        assert!(Texts::from_files(None, &files(&[("en", &long)])).is_err());
        let languages: Vec<(String, String)> = (0..=MOST_LANGUAGES)
            .map(|n| (format!("l{n}"), "a = \"b\"".into()))
            .collect();
        assert!(Texts::from_files(Some("l0"), &languages).is_err());
    }

    #[test]
    fn bad_texts_keys_and_codes_are_refused() {
        for bad in [
            "a = 3",
            "A = \"x\"",
            "a = \"tab\\there\"",
            "a = \"text:b\"",
            "a = [\"x\"]",
        ] {
            assert!(
                Texts::from_files(None, &files(&[("en", bad)])).is_err(),
                "{bad}"
            );
        }
        assert!(Texts::from_files(Some("en"), &files(&[("EN", "a = \"b\"")])).is_err());
    }

    #[test]
    fn a_key_of_a_file_names_its_language() {
        assert_eq!(code_of_key("lang/pt.toml"), Some("pt"));
        assert_eq!(code_of_key("lang/sub/pt.toml"), None);
        assert_eq!(code_of_key("lang/pt.txt"), None);
    }

    #[test]
    fn a_file_in_several_languages_is_taken_in_the_games_then_the_defaults_then_without_one() {
        let texts = two();
        let path = "programs/moor.wav";
        assert_eq!(language_version("pt", path), "lang/pt/programs/moor.wav");
        assert_eq!(
            texts.versions_of("portuges", path),
            [
                "lang/pt/programs/moor.wav",
                "lang/en/programs/moor.wav",
                "programs/moor.wav"
            ]
        );
        let holds = |keys: &'static [&'static str]| move |key: &str| keys.contains(&key);
        let all = &[
            "programs/moor.wav",
            "lang/pt/programs/moor.wav",
            "lang/en/programs/moor.wav",
        ];
        // The game's language first, then the default language's.
        assert_eq!(
            texts.version_of("portuges", path, holds(all)).as_deref(),
            Some("lang/pt/programs/moor.wav")
        );
        assert_eq!(
            texts.version_of("german", path, holds(all)).as_deref(),
            Some("lang/en/programs/moor.wav")
        );
        // One speech with no language stays valid, and is taken before another language's.
        let plain = &["programs/moor.wav", "lang/pt/programs/moor.wav"];
        assert_eq!(
            texts.version_of("german", path, holds(plain)).as_deref(),
            Some("programs/moor.wav")
        );
        // Only another language's: that one.
        let other = &["lang/pt/programs/moor.wav"];
        assert_eq!(
            texts.version_of("english", path, holds(other)).as_deref(),
            Some("lang/pt/programs/moor.wav")
        );
        assert_eq!(texts.version_of("english", path, holds(&[])), None);
        // A mod with no language files: the game's language, then English, then the file.
        let none = Texts::default();
        assert_eq!(
            none.versions_of("french", path),
            [
                "lang/fr/programs/moor.wav",
                "lang/en/programs/moor.wav",
                "programs/moor.wav"
            ]
        );
        // A default other than English comes before the file with no language.
        let pt_default = Texts::from_files(Some("pt"), &files(&[("pt", "a = \"A\"")])).unwrap();
        assert_eq!(
            pt_default.versions_of("english", path),
            [
                "lang/en/programs/moor.wav",
                "lang/pt/programs/moor.wav",
                "programs/moor.wav"
            ]
        );
    }
}
