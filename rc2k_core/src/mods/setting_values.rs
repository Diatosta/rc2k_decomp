//! The values the player has chosen for the settings of mods, each mod's in its own file
//! (`var\mods\<mod id>\settings.toml`):
//!
//! ```toml
//! format = 1
//!
//! [values]
//! night = true
//! grip = 6
//! sky = "wet"
//! ```
//!
//! A value that the mod's declaration no longer allows (the mod was changed, or the file was)
//! is not used: the setting has its default, which the caller is told of. What a file holds for
//! a setting that is not there stays, and so does the file of a mod that is not there, so a mod
//! put back brings its values back.

use super::fingerprint::{Fingerprint, combined};
use super::setting_def::{Def, Value, Variant};
use super::var_files::FORMAT;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The settings of one mod with the value each has, in the order the mod declares them.
pub type Resolved = Vec<(String, Value)>;

/// One mod's file: its settings' values as written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModValues {
    values: BTreeMap<String, toml::Value>,
}

/// The file's text as it is written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default)]
    values: BTreeMap<String, toml::Value>,
}

impl ModValues {
    /// The values `text` holds, or why it is not a file of values (a format this program does
    /// not read among the reasons).
    pub fn parse(text: &str) -> Result<ModValues, String> {
        let file: FileText =
            toml::from_str(text).map_err(|e| crate::mods::toml_error::first_line(&e))?;
        if file.format != FORMAT {
            return Err(format!(
                "format {} is not one this program reads (it reads {FORMAT})",
                file.format
            ));
        }
        Ok(ModValues {
            values: file.values,
        })
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let file = FileText {
            format: FORMAT,
            values: self.values.clone(),
        };
        // A table of plain values always serializes.
        toml::to_string(&file).expect("a table of plain values is written")
    }

    /// Whether nothing is kept (no file is needed).
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// What the files hold: for each mod, its settings' values as written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    mods: BTreeMap<String, ModValues>,
}

impl Saved {
    /// The values the file of the mod `mod_id` holds, in the place of any kept for it.
    pub fn put(&mut self, mod_id: &str, values: ModValues) {
        if values.is_empty() {
            self.mods.remove(mod_id);
        } else {
            self.mods.insert(mod_id.to_owned(), values);
        }
    }

    /// What is kept for the mod `mod_id`, as its file holds it: none when nothing is (no file
    /// is needed).
    pub fn of(&self, mod_id: &str) -> Option<&ModValues> {
        self.mods.get(mod_id)
    }

    /// Whether nothing is kept for any mod.
    pub fn is_empty(&self) -> bool {
        self.mods.is_empty()
    }

    /// The value `value` of the setting `setting` of the mod `mod_id` kept.
    pub fn set(&mut self, mod_id: &str, setting: &str, value: &Value) {
        let written = match value {
            Value::Switch(on) => toml::Value::Boolean(*on),
            Value::Number(n) => toml::Value::Integer(*n),
            Value::Choice(id) => toml::Value::String(id.clone()),
        };
        self.mods
            .entry(mod_id.to_owned())
            .or_default()
            .values
            .insert(setting.to_owned(), written);
    }

    /// Every value kept for the mod `mod_id` dropped: its settings have their defaults again.
    pub fn clear_mod(&mut self, mod_id: &str) {
        self.mods.remove(mod_id);
    }

    /// The settings `defs` of the mod `mod_id` with the values the file gives them; the notes
    /// say which values the file holds that the declaration does not allow.
    pub fn resolve(&self, mod_id: &str, defs: &[Def]) -> (Resolved, Vec<String>) {
        let kept = self.mods.get(mod_id).map(|m| &m.values);
        let mut notes = Vec::new();
        let resolved = defs
            .iter()
            .map(|def| {
                let value = kept.and_then(|k| k.get(&def.id)).and_then(|written| {
                    let value = match (&def.kind, written) {
                        (super::setting_def::Kind::Switch, toml::Value::Boolean(on)) => {
                            Some(Value::Switch(*on))
                        }
                        (super::setting_def::Kind::Slider { .. }, toml::Value::Integer(n)) => {
                            Some(Value::Number(*n))
                        }
                        (super::setting_def::Kind::Choice(_), toml::Value::String(id)) => {
                            Some(Value::Choice(id.clone()))
                        }
                        _ => None,
                    };
                    match value.filter(|v| def.allows(v)) {
                        Some(v) => Some(v),
                        None => {
                            notes.push(format!(
                                "the saved value of `{}` ({written}) is not one of its values",
                                def.id
                            ));
                            None
                        }
                    }
                });
                (def.id.clone(), value.unwrap_or_else(|| def.default.clone()))
            })
            .collect();
        (resolved, notes)
    }
}

/// The value `id` has in `values`.
pub fn value_of<'a>(values: &'a Resolved, id: &str) -> Option<&'a Value> {
    values.iter().find(|(k, _)| k == id).map(|(_, v)| v)
}

/// The variants of a mod that its settings' values switch in, in the order declared.
pub fn active<'a>(variants: &'a [Variant], values: &Resolved) -> Vec<&'a Variant> {
    variants
        .iter()
        .filter(|v| value_of(values, &v.setting) == Some(&v.value))
        .collect()
}

/// The settings that change play with their values as text, for a replay or a saved game; in
/// the order the mod declares them.
pub fn play_values(defs: &[Def], values: &Resolved) -> Vec<(String, String)> {
    defs.iter()
        .filter(|d| d.changes_play)
        .filter_map(|d| Some((d.id.clone(), value_of(values, &d.id)?.to_string())))
        .collect()
}

/// The fingerprint a mod's rallies and stages keep their records under: the mod's own, mixed with
/// the values of its settings that change play (the mod's own when it has none), so other values
/// have records of their own.
pub fn fingerprint_with(base: Fingerprint, defs: &[Def], values: &Resolved) -> Fingerprint {
    let play = play_values(defs, values);
    if play.is_empty() {
        return base;
    }
    let texts: Vec<String> = play.iter().map(|(id, v)| format!("{id}={v}")).collect();
    combined(base, texts.iter().map(|t| (t.as_str(), Fingerprint(0))))
}

/// `current` with the values a replay or a saved game kept (`play_values`) in the place of
/// those of the settings that change play; the reason when it names a setting the mod does not
/// have (or one that does not change play) or a value it does not allow, or leaves one out.
pub fn with_recorded(
    defs: &[Def],
    current: &Resolved,
    recorded: &[(String, String)],
) -> Result<Resolved, String> {
    for (id, _) in recorded {
        if !defs.iter().any(|d| d.id == *id && d.changes_play) {
            return Err(format!("the mod has no setting `{id}` that changes play"));
        }
    }
    defs.iter()
        .map(|def| {
            if !def.changes_play {
                let kept = value_of(current, &def.id).unwrap_or(&def.default);
                return Ok((def.id.clone(), kept.clone()));
            }
            let (_, text) = recorded
                .iter()
                .find(|(id, _)| *id == def.id)
                .ok_or_else(|| format!("no value is kept for the setting `{}`", def.id))?;
            Ok((def.id.clone(), def.parse_value(text)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn clearing_a_mod_drops_its_values_and_only_its_own() {
        let mut saved = Saved::default();
        saved.set("a", "x", &Value::Switch(true));
        saved.set("b", "y", &Value::Number(3));
        saved.clear_mod("a");
        let mut only_b = Saved::default();
        only_b.set("b", "y", &Value::Number(3));
        assert_eq!(saved, only_b);
        saved.clear_mod("b");
        assert!(saved.is_empty());
    }

    use super::*;
    use crate::mods::manifest::Manifest;

    /// `night` brings a looks-only variant; `grip` and `sky` change play, as a rally of the mod
    /// reads them (`assess` marks them so).
    fn defs() -> Vec<Def> {
        let mut defs = Manifest::parse(
            "id = \"m\"\nname = \"M\"\nversion = \"1.0.0\"\nauthor = \"A\"\n\
             [[settings]]\nid = \"night\"\nlabel = \"Night\"\nkind = \"switch\"\ndefault = false\n\
             [[settings]]\nid = \"grip\"\nlabel = \"Grip\"\nkind = \"slider\"\nmin = 0\nmax = 10\ndefault = 5\n\
             [[settings]]\nid = \"sky\"\nlabel = \"Sky\"\nkind = \"choice\"\nchoices = [{ id = \"dry\", label = \"Dry\" }, { id = \"wet\", label = \"Wet\" }]\ndefault = \"dry\"\n\
             [[files_if]]\nsetting = \"night\"\nvalue = true\nfolder = \"v/night\"\n",
        )
        .unwrap()
        .settings;
        crate::mods::setting_def::mark_bound_as_play(&mut defs, ["grip", "sky"]);
        defs
    }

    #[test]
    fn a_file_without_the_mod_gives_the_defaults() {
        let (values, notes) = Saved::default().resolve("m", &defs());
        assert!(notes.is_empty());
        assert_eq!(
            values,
            vec![
                ("night".into(), Value::Switch(false)),
                ("grip".into(), Value::Number(5)),
                ("sky".into(), Value::Choice("dry".into())),
            ]
        );
    }

    #[test]
    fn values_are_written_and_read_back() {
        let mut saved = Saved::default();
        saved.set("m", "night", &Value::Switch(true));
        saved.set("m", "grip", &Value::Number(7));
        saved.set("m", "sky", &Value::Choice("wet".into()));
        saved.set("other", "x", &Value::Number(1));
        let text = saved.of("m").unwrap().to_text();
        assert_eq!(
            text,
            "format = 1\n\n[values]\ngrip = 7\nnight = true\nsky = \"wet\"\n"
        );
        // Each mod's file holds its own values and no other's.
        assert!(!text.contains("x = 1"));
        let mut back = Saved::default();
        back.put("m", ModValues::parse(&text).unwrap());
        back.put(
            "other",
            ModValues::parse(&saved.of("other").unwrap().to_text()).unwrap(),
        );
        assert_eq!(back, saved);
        assert!(saved.of("absent").is_none());
        let (values, notes) = back.resolve("m", &defs());
        assert!(notes.is_empty());
        assert_eq!(values[0].1, Value::Switch(true));
        assert_eq!(values[1].1, Value::Number(7));
        assert_eq!(values[2].1, Value::Choice("wet".into()));
        assert!(Saved::default().is_empty() && !saved.is_empty());
    }

    #[test]
    fn a_value_the_declaration_does_not_allow_is_not_used() {
        let mut saved = Saved::default();
        saved.put(
            "m",
            ModValues::parse(
                "format = 1\n[values]\nnight = 3\ngrip = 11\nsky = \"fog\"\nold = 1\n",
            )
            .unwrap(),
        );
        let (values, notes) = saved.resolve("m", &defs());
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert_eq!(values, Saved::default().resolve("m", &defs()).0);
        // The entry of a setting no longer declared stays in the file.
        assert!(saved.of("m").unwrap().to_text().contains("old = 1"));
    }

    #[test]
    fn a_file_that_is_not_values_is_refused() {
        for bad in [
            "",
            "m = 3",
            "not toml =",
            "[values]\nnight = true\n",
            "format = 1\nnight = true\n",
            "format = 1\n[values]\n[other]\n",
        ] {
            assert!(ModValues::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(
            ModValues::parse("format = 1\n").unwrap(),
            ModValues::default()
        );
    }

    #[test]
    fn a_file_of_another_format_is_not_read() {
        for other in [0, 2, 3] {
            let why = ModValues::parse(&format!("format = {other}\n[values]\nnight = true\n"))
                .unwrap_err();
            assert!(why.contains(&format!("format {other}")), "{why}");
        }
    }

    #[test]
    fn a_mod_with_no_values_left_needs_no_file() {
        let mut saved = Saved::default();
        saved.put("m", ModValues::default());
        assert!(saved.is_empty() && saved.of("m").is_none());
        saved.set("m", "night", &Value::Switch(true));
        saved.put("m", ModValues::default());
        assert!(saved.of("m").is_none());
    }

    #[test]
    fn the_variants_in_force_are_those_of_the_values() {
        let manifest = Manifest::parse(
            "id = \"m\"\nname = \"M\"\nversion = \"1.0.0\"\nauthor = \"A\"\n\
             [[settings]]\nid = \"night\"\nlabel = \"Night\"\nkind = \"switch\"\ndefault = false\n\
             [[files_if]]\nsetting = \"night\"\nvalue = true\nfolder = \"v/n\"\n\
             [[files_if]]\nsetting = \"night\"\nvalue = false\nfolder = \"v/d\"\n",
        )
        .unwrap();
        let values = vec![("night".to_owned(), Value::Switch(true))];
        let on = active(&manifest.variants, &values);
        assert_eq!(on.len(), 1);
        assert_eq!(on[0].folder, "v/n");
        let off = vec![("night".to_owned(), Value::Switch(false))];
        assert_eq!(active(&manifest.variants, &off)[0].folder, "v/d");
    }

    #[test]
    fn only_the_settings_that_change_play_are_kept_for_a_replay() {
        let d = defs();
        let (values, _) = Saved::default().resolve("m", &d);
        assert_eq!(
            play_values(&d, &values),
            [
                ("grip".to_owned(), "5".to_owned()),
                ("sky".to_owned(), "dry".to_owned())
            ]
        );
    }

    #[test]
    fn records_are_kept_apart_by_the_values_that_change_play() {
        let d = defs();
        let base = Fingerprint(7);
        let (here, _) = Saved::default().resolve("m", &d);
        assert_eq!(fingerprint_with(base, &d[..1], &here[..1].to_vec()), base);
        let mut other = here.clone();
        other[1].1 = Value::Number(9);
        assert_ne!(fingerprint_with(base, &d, &here), base);
        assert_ne!(
            fingerprint_with(base, &d, &here),
            fingerprint_with(base, &d, &other)
        );
        // A value that only changes looks does not count.
        let mut looks = here.clone();
        looks[0].1 = Value::Switch(true);
        assert_eq!(
            fingerprint_with(base, &d, &here),
            fingerprint_with(base, &d, &looks)
        );
    }

    #[test]
    fn a_replays_values_replace_those_that_change_play_and_nothing_else() {
        let d = defs();
        let mut saved = Saved::default();
        saved.set("m", "night", &Value::Switch(true));
        let (here, _) = saved.resolve("m", &d);
        let kept = [
            ("grip".to_owned(), "9".to_owned()),
            ("sky".to_owned(), "wet".to_owned()),
        ];
        let used = with_recorded(&d, &here, &kept).unwrap();
        assert_eq!(used[0].1, Value::Switch(true));
        assert_eq!(used[1].1, Value::Number(9));
        assert_eq!(used[2].1, Value::Choice("wet".into()));
        for bad in [
            vec![("grip".to_owned(), "9".to_owned())],
            vec![
                ("grip".to_owned(), "11".to_owned()),
                ("sky".to_owned(), "wet".to_owned()),
            ],
            vec![
                ("night".to_owned(), "true".to_owned()),
                ("grip".to_owned(), "9".to_owned()),
                ("sky".to_owned(), "wet".to_owned()),
            ],
            vec![
                ("fog".to_owned(), "true".to_owned()),
                ("grip".to_owned(), "9".to_owned()),
                ("sky".to_owned(), "wet".to_owned()),
            ],
        ] {
            assert!(with_recorded(&d, &here, &bad).is_err(), "{bad:?}");
        }
    }
}
