//! The options a mod offers, declared in its manifest, and the files that depend on them:
//!
//! ```toml
//! [[settings]]
//! id = "night"                 # what the saved values and the replays call it
//! label = "Night texture"      # what the settings page shows
//! kind = "switch"              # a switch, a slider or a choice
//! default = false
//!
//! [[settings]]
//! id = "grip"
//! label = "Grip"
//! kind = "slider"
//! min = 0
//! max = 10
//! step = 2                     # optional, 1 when missing
//! default = 4
//!
//! [[settings]]
//! id = "weather"
//! label = "Weather"
//! kind = "choice"
//! choices = [{ id = "dry", label = "Dry" }, { id = "wet", label = "Wet" }]
//! default = "dry"
//!
//! [[files_if]]                 # the files of a folder that stand in for the mod's own while
//! setting = "night"            # the setting has the value
//! value = true
//! folder = "variants/night"    # `variants/night/files/a/tx0001.pcx` stands for `files/a/tx0001.pcx`
//! ```

use super::id::check_name;
use serde::Deserialize;
use std::fmt;

/// The most settings a mod declares (the settings page lists them on one screen).
pub const MOST_SETTINGS: usize = rc2k_program::limits::MAX_MOD_SETTINGS;
/// The most choices of a choice setting.
pub const MOST_CHOICES: usize = 16;
/// The most `files_if` entries a mod has (every value of every setting may have a folder).
pub const MOST_VARIANTS: usize = MOST_SETTINGS * MOST_CHOICES;
/// The most a slider's values may reach from zero, either way.
pub const MOST_MAGNITUDE: i64 = 1_000_000;

/// The value of a setting.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    Switch(bool),
    Number(i64),
    /// The id of the choice.
    Choice(String),
}

impl fmt::Display for Value {
    /// The text a file keeps the value as: `true`, a number or the choice's id.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Switch(on) => write!(f, "{on}"),
            Value::Number(n) => write!(f, "{n}"),
            Value::Choice(id) => f.write_str(id),
        }
    }
}

/// How a setting is chosen and what it may be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Switch,
    /// The numbers `min`, `min + step`, .. `max`.
    Slider {
        min: i64,
        max: i64,
        step: i64,
    },
    /// The ids and labels of the choices, in the order they are stepped through.
    Choice(Vec<(String, String)>),
}

/// A setting a mod declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Def {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    pub default: Value,
    /// Whether the value decides how the game plays: it is kept with a replay or a saved game
    /// and counts in the mod's fingerprint and its records. Worked out by what can reach a race,
    /// never declared: a setting changes play when a folder of its `files_if` holds a file of a
    /// kind that decides play, or when a rally of the mod reads it (`"@id"` in its rules or its
    /// course builder's arguments); `assess` marks both. What a program reads of a setting does
    /// not count: everything a program can do to a race is in the race's own record.
    pub changes_play: bool,
}

impl Def {
    /// The label and the choices' labels as the player reads them: `shown` gives the text a
    /// label names (a key of the mod's texts, or the label itself), which is held to a label's
    /// rules again.
    pub(super) fn show_labels(
        &mut self,
        shown: impl Fn(&str) -> Result<String, String>,
    ) -> Result<(), String> {
        let at = |why: String| format!("mod.toml: setting `{}`: {why}", self.id);
        self.label = shown(&self.label).map_err(at)?;
        label_ok(&self.label, "the label").map_err(at)?;
        if let Kind::Choice(choices) = &mut self.kind {
            for (_, label) in choices {
                *label = shown(label).map_err(at)?;
                label_ok(label, "a choice's label").map_err(at)?;
            }
        }
        Ok(())
    }

    /// Whether `value` is one of the values the setting can have.
    pub fn allows(&self, value: &Value) -> bool {
        match (&self.kind, value) {
            (Kind::Switch, Value::Switch(_)) => true,
            (Kind::Slider { min, max, step }, Value::Number(n)) => {
                (*min..=*max).contains(n) && (n - min) % step == 0
            }
            (Kind::Choice(choices), Value::Choice(id)) => choices.iter().any(|(c, _)| c == id),
            _ => false,
        }
    }

    /// The value `text` (as `Value`'s `Display` writes it) names for this setting, or why it is
    /// none of its values.
    pub fn parse_value(&self, text: &str) -> Result<Value, String> {
        let value = match &self.kind {
            Kind::Switch => match text {
                "true" => Value::Switch(true),
                "false" => Value::Switch(false),
                _ => return Err(format!("`{text}` is not true or false")),
            },
            Kind::Slider { .. } => Value::Number(
                text.parse()
                    .map_err(|_| format!("`{text}` is not a whole number"))?,
            ),
            Kind::Choice(_) => Value::Choice(text.to_owned()),
        };
        if self.allows(&value) {
            Ok(value)
        } else {
            Err(format!(
                "`{text}` is not a value of the setting `{}`",
                self.id
            ))
        }
    }

    /// The value a program's number names for this setting: a switch's 0 (off) or 1 (on), a
    /// slider's own number, a choice's place in its list (from 0). Refused: a number that is none
    /// of the setting's values.
    pub fn value_from_number(&self, number: i64) -> Result<Value, String> {
        let value = match &self.kind {
            Kind::Switch => match number {
                0 => Value::Switch(false),
                1 => Value::Switch(true),
                _ => return Err(format!("{number} is not 0 or 1, the values of a switch")),
            },
            Kind::Slider { .. } => Value::Number(number),
            Kind::Choice(choices) => {
                let id = usize::try_from(number)
                    .ok()
                    .and_then(|at| choices.get(at))
                    .map(|(id, _)| id.clone())
                    .ok_or_else(|| {
                        format!("{number} is not one of the {} choices", choices.len())
                    })?;
                Value::Choice(id)
            }
        };
        if self.allows(&value) {
            Ok(value)
        } else {
            Err(format!(
                "{number} is not a value of the setting `{}`",
                self.id
            ))
        }
    }

    /// The value one step from `value` (up: later, a switch turns over): the ends stay, except that
    /// a choice goes round. A value the setting does not allow gives the default.
    pub fn stepped(&self, value: &Value, up: bool) -> Value {
        if !self.allows(value) {
            return self.default.clone();
        }
        match (&self.kind, value) {
            (Kind::Switch, Value::Switch(on)) => Value::Switch(!on),
            (Kind::Slider { min, max, step }, Value::Number(n)) => Value::Number(if up {
                (n + step).min(*max)
            } else {
                (n - step).max(*min)
            }),
            (Kind::Choice(choices), Value::Choice(id)) => {
                let at = choices.iter().position(|(c, _)| c == id).unwrap_or(0);
                let next = if up {
                    (at + 1) % choices.len()
                } else {
                    (at + choices.len() - 1) % choices.len()
                };
                Value::Choice(choices[next].0.clone())
            }
            _ => self.default.clone(),
        }
    }

    /// What the page shows for `value`: on / off words are the program's, so a switch has none
    /// here (`None`); a slider its number; a choice its label.
    pub fn shown(&self, value: &Value) -> Option<String> {
        match (&self.kind, value) {
            (Kind::Slider { .. }, Value::Number(n)) => Some(n.to_string()),
            (Kind::Choice(choices), Value::Choice(id)) => choices
                .iter()
                .find(|(c, _)| c == id)
                .map(|(_, label)| label.clone()),
            _ => None,
        }
    }

    /// The setting as its declaration reads, for the fingerprint of a mod with settings that
    /// change play: whatever the declaration says changes what the values mean.
    pub fn declaration(&self) -> String {
        let kind = match &self.kind {
            Kind::Switch => "switch".to_owned(),
            Kind::Slider { min, max, step } => format!("slider {min} {max} {step}"),
            Kind::Choice(choices) => format!(
                "choice {}",
                choices
                    .iter()
                    .map(|(id, _)| id.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        };
        format!("{} {kind} default {}", self.id, self.default)
    }
}

/// Files that stand in for the mod's own while a setting has a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    /// The id of the setting.
    pub setting: String,
    pub value: Value,
    /// The folder, as a file key (lower case, `/`).
    pub folder: String,
}

impl Variant {
    /// The key a file of the variant's folder stands for, if `key` is inside it.
    pub fn stands_for<'a>(&self, key: &'a str) -> Option<&'a str> {
        key.strip_prefix(&self.folder)?.strip_prefix('/')
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawChoice {
    id: String,
    label: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawSetting {
    id: String,
    label: String,
    kind: String,
    default: toml::Value,
    min: Option<i64>,
    max: Option<i64>,
    step: Option<i64>,
    choices: Option<Vec<RawChoice>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawVariant {
    setting: String,
    value: toml::Value,
    folder: String,
}

fn label_ok(label: &str, what: &str) -> Result<(), String> {
    if label.trim().is_empty() {
        return Err(format!("{what} is empty"));
    }
    if label.chars().count() > super::manifest::MOST_TEXT_LEN || label.chars().any(char::is_control)
    {
        return Err(format!("{what} is too long or holds a control character"));
    }
    Ok(())
}

fn only(setting: &RawSetting, fields: &[(&str, bool)]) -> Result<(), String> {
    match fields.iter().find(|(_, present)| *present) {
        Some((name, _)) => Err(format!(
            "`{name}` is not a field of a {} setting",
            setting.kind
        )),
        None => Ok(()),
    }
}

/// The setting `raw` declares, or the reason it is not one.
fn def_of(raw: RawSetting) -> Result<Def, String> {
    check_name(&raw.id).map_err(|e| format!("setting `{}`: {e}", super::clip(&raw.id)))?;
    let at = |why: String| format!("setting `{}`: {why}", super::clip(&raw.id));
    label_ok(&raw.label, "the label").map_err(at)?;
    let bad_default = |what: &str| at(format!("`default` must be {what}"));
    let (kind, default) = match raw.kind.as_str() {
        "switch" => {
            only(
                &raw,
                &[
                    ("min", raw.min.is_some()),
                    ("max", raw.max.is_some()),
                    ("step", raw.step.is_some()),
                    ("choices", raw.choices.is_some()),
                ],
            )
            .map_err(at)?;
            let on = raw
                .default
                .as_bool()
                .ok_or_else(|| bad_default("true or false"))?;
            (Kind::Switch, Value::Switch(on))
        }
        "slider" => {
            only(&raw, &[("choices", raw.choices.is_some())]).map_err(at)?;
            let (Some(min), Some(max)) = (raw.min, raw.max) else {
                return Err(at("a slider needs `min` and `max`".into()));
            };
            let step = raw.step.unwrap_or(1);
            if min >= max || step < 1 || min < -MOST_MAGNITUDE || max > MOST_MAGNITUDE {
                return Err(at(format!(
                    "a slider needs min < max (within {MOST_MAGNITUDE} of zero) and a step of 1 or more"
                )));
            }
            if (max - min) % step != 0 {
                return Err(at(format!(
                    "`max` is not a whole number of steps of {step} from `min`"
                )));
            }
            let n = raw
                .default
                .as_integer()
                .ok_or_else(|| bad_default("a whole number"))?;
            (Kind::Slider { min, max, step }, Value::Number(n))
        }
        "choice" => {
            only(
                &raw,
                &[
                    ("min", raw.min.is_some()),
                    ("max", raw.max.is_some()),
                    ("step", raw.step.is_some()),
                ],
            )
            .map_err(at)?;
            let choices = raw
                .choices
                .as_ref()
                .ok_or_else(|| at("a choice needs `choices`".into()))?;
            if !(2..=MOST_CHOICES).contains(&choices.len()) {
                return Err(at(format!("a choice has 2 to {MOST_CHOICES} choices")));
            }
            let mut kept: Vec<(String, String)> = Vec::new();
            for c in choices {
                check_name(&c.id)
                    .map_err(|e| at(format!("choice `{}`: {e}", super::clip(&c.id))))?;
                label_ok(&c.label, "a choice's label").map_err(at)?;
                if kept.iter().any(|(id, _)| *id == c.id) {
                    return Err(at(format!("the choice `{}` is there twice", c.id)));
                }
                kept.push((c.id.clone(), c.label.clone()));
            }
            let id = raw
                .default
                .as_str()
                .ok_or_else(|| bad_default("the id of a choice"))?;
            (Kind::Choice(kept), Value::Choice(id.to_owned()))
        }
        other => {
            return Err(at(format!(
                "the kind `{other}` is not known (switch, slider or choice)"
            )));
        }
    };
    let def = Def {
        id: raw.id,
        label: raw.label,
        kind,
        default,
        changes_play: false,
    };
    if !def.allows(&def.default) {
        return Err(format!(
            "setting `{}`: the default `{}` is not one of its values",
            def.id, def.default
        ));
    }
    Ok(def)
}

/// The settings `raw` declares, checked: at most `MOST_SETTINGS`, ids not repeated.
pub(super) fn defs_of(raw: Vec<RawSetting>) -> Result<Vec<Def>, String> {
    if raw.len() > MOST_SETTINGS {
        return Err(format!("a mod declares at most {MOST_SETTINGS} settings"));
    }
    let mut defs: Vec<Def> = Vec::new();
    for setting in raw {
        let def = def_of(setting)?;
        if defs.iter().any(|d| d.id == def.id) {
            return Err(format!("the setting `{}` is declared twice", def.id));
        }
        defs.push(def);
    }
    Ok(defs)
}

/// The variants `raw` declares, checked against the settings `defs`: a setting that exists, a
/// value that suits it, a folder that is a plain path no other variant's folder is inside.
pub(super) fn variants_of(raw: Vec<RawVariant>, defs: &[Def]) -> Result<Vec<Variant>, String> {
    let mut variants: Vec<Variant> = Vec::new();
    for v in raw {
        let at = |why: String| format!("files_if `{}`: {why}", super::clip(&v.folder));
        let def = defs
            .iter()
            .find(|d| d.id == v.setting)
            .ok_or_else(|| at(format!("the mod has no setting `{}`", v.setting)))?;
        let value = match (&def.kind, &v.value) {
            (Kind::Switch, toml::Value::Boolean(on)) => Value::Switch(*on),
            (Kind::Slider { .. }, toml::Value::Integer(n)) => Value::Number(*n),
            (Kind::Choice(_), toml::Value::String(id)) => Value::Choice(id.clone()),
            _ => {
                return Err(at(format!(
                    "`value` is not of the kind of the setting `{}`",
                    def.id
                )));
            }
        };
        if !def.allows(&value) {
            return Err(at(format!(
                "`{value}` is not a value of the setting `{}`",
                def.id
            )));
        }
        let folder = super::overlay::key(v.folder.as_bytes())
            .filter(|k| *k == v.folder)
            .ok_or_else(|| at("`folder` is not a plain folder path (lower case, `/`)".into()))?;
        let inside = |a: &str, b: &str| a == b || a.starts_with(&format!("{b}/"));
        if let Some(other) = variants
            .iter()
            .find(|o| inside(&folder, &o.folder) || inside(&o.folder, &folder))
        {
            return Err(at(format!(
                "the folder is the same as or inside the folder `{}` of another",
                other.folder
            )));
        }
        variants.push(Variant {
            setting: v.setting,
            value,
            folder,
        });
    }
    Ok(variants)
}

/// Marks as changing play the settings named in `bound`: those a rally's rules or a course
/// builder's arguments read (`"@id"`). The others keep what `assess` makes of their variants'
/// files.
pub fn mark_bound_as_play<'a>(defs: &mut [Def], bound: impl IntoIterator<Item = &'a str>) {
    for id in bound {
        if let Some(def) = defs.iter_mut().find(|d| d.id == id) {
            def.changes_play = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defs(text: &str) -> Result<Vec<Def>, String> {
        #[derive(Deserialize)]
        struct File {
            #[serde(default)]
            settings: Vec<RawSetting>,
        }
        let file: File =
            toml::from_str(text).map_err(|e| crate::mods::toml_error::first_line(&e))?;
        defs_of(file.settings)
    }

    const SWITCH: &str =
        "[[settings]]\nid = \"night\"\nlabel = \"Night\"\nkind = \"switch\"\ndefault = false\n";
    const SLIDER: &str = "[[settings]]\nid = \"grip\"\nlabel = \"Grip\"\nkind = \"slider\"\nmin = 0\nmax = 10\nstep = 2\ndefault = 4\n";
    const CHOICE: &str = "[[settings]]\nid = \"sky\"\nlabel = \"Sky\"\nkind = \"choice\"\nchoices = [{ id = \"dry\", label = \"Dry\" }, { id = \"wet\", label = \"Wet\" }]\ndefault = \"dry\"\n";

    #[test]
    fn the_three_kinds_are_read() {
        let all = defs(&format!("{SWITCH}{SLIDER}{CHOICE}")).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].default, Value::Switch(false));
        assert!(!all[0].changes_play);
        assert_eq!(
            all[1].kind,
            Kind::Slider {
                min: 0,
                max: 10,
                step: 2
            }
        );
        assert_eq!(all[2].default, Value::Choice("dry".into()));
    }

    #[test]
    fn a_programs_number_names_a_value_of_each_kind_or_is_refused() {
        let all = defs(&format!("{SWITCH}{SLIDER}{CHOICE}")).unwrap();
        assert_eq!(all[0].value_from_number(1), Ok(Value::Switch(true)));
        assert_eq!(all[0].value_from_number(0), Ok(Value::Switch(false)));
        assert!(all[0].value_from_number(2).is_err());
        assert_eq!(all[1].value_from_number(6), Ok(Value::Number(6)));
        assert!(all[1].value_from_number(5).is_err());
        assert!(all[1].value_from_number(12).is_err());
        assert!(all[1].value_from_number(i64::MIN).is_err());
        assert_eq!(all[2].value_from_number(1), Ok(Value::Choice("wet".into())));
        assert!(all[2].value_from_number(2).is_err());
        assert!(all[2].value_from_number(-1).is_err());
    }

    #[test]
    fn a_setting_is_checked_with_its_reason() {
        for (text, word) in [
            (SWITCH.replace("false", "3"), "default"),
            (SWITCH.replace("switch", "knob"), "kind"),
            (
                SWITCH.replace("id = \"night\"", "id = \"Night\""),
                "setting",
            ),
            (SWITCH.replace("Night", " "), "label"),
            (format!("{SWITCH}min = 1"), "min"),
            (SLIDER.replace("default = 4", "default = 5"), "default"),
            (SLIDER.replace("default = 4", "default = 12"), "default"),
            (SLIDER.replace("max = 10", "max = 9"), "steps"),
            (SLIDER.replace("max = 10", "max = 0"), "min < max"),
            (SLIDER.replace("step = 2", "step = 0"), "min < max"),
            (SLIDER.replace("min = 0\n", ""), "min"),
            (
                CHOICE.replace("default = \"dry\"", "default = \"fog\""),
                "default",
            ),
            (CHOICE.replace("\"wet\", label", "\"dry\", label"), "twice"),
            (
                CHOICE.replace(
                    "choices = [{ id = \"dry\", label = \"Dry\" }, ",
                    "choices = [",
                ),
                "choices",
            ),
            (format!("{CHOICE}step = 1"), "step"),
            (format!("{SWITCH}colour = 1"), "colour"),
            (format!("{SWITCH}{SWITCH}"), "twice"),
        ] {
            let why = defs(&text).unwrap_err();
            assert!(why.contains(word), "{word}: {why}");
        }
    }

    #[test]
    fn at_most_five_settings() {
        let many: String = (0..=MOST_SETTINGS)
            .map(|n| SWITCH.replace("night", &format!("s{n}")))
            .collect();
        assert!(defs(&many).unwrap_err().contains("at most"));
        assert!(defs(&many.replacen("[[settings]]", "#", 1)).is_ok());
    }

    #[test]
    fn values_are_allowed_parsed_and_stepped() {
        let all = defs(&format!("{SWITCH}{SLIDER}{CHOICE}")).unwrap();
        let (night, grip, sky) = (&all[0], &all[1], &all[2]);
        assert_eq!(night.parse_value("true"), Ok(Value::Switch(true)));
        assert!(night.parse_value("yes").is_err());
        assert_eq!(grip.parse_value("6"), Ok(Value::Number(6)));
        assert!(grip.parse_value("5").is_err() && grip.parse_value("12").is_err());
        assert!(grip.parse_value("x").is_err());
        assert_eq!(sky.parse_value("wet"), Ok(Value::Choice("wet".into())));
        assert!(sky.parse_value("fog").is_err());
        // Steps: a switch turns, a slider stops at its ends, a choice goes round.
        assert_eq!(
            night.stepped(&Value::Switch(false), true),
            Value::Switch(true)
        );
        assert_eq!(grip.stepped(&Value::Number(4), true), Value::Number(6));
        assert_eq!(grip.stepped(&Value::Number(10), true), Value::Number(10));
        assert_eq!(grip.stepped(&Value::Number(0), false), Value::Number(0));
        assert_eq!(
            sky.stepped(&Value::Choice("wet".into()), true),
            Value::Choice("dry".into())
        );
        assert_eq!(
            sky.stepped(&Value::Choice("dry".into()), false),
            Value::Choice("wet".into())
        );
        assert_eq!(grip.stepped(&Value::Number(5), true), grip.default);
        assert_eq!(grip.shown(&Value::Number(6)).as_deref(), Some("6"));
        assert_eq!(
            sky.shown(&Value::Choice("wet".into())).as_deref(),
            Some("Wet")
        );
        assert_eq!(night.shown(&Value::Switch(true)), None);
    }

    #[test]
    fn the_declaration_says_what_changes_the_meaning_of_the_values() {
        let all = defs(&format!("{SLIDER}{CHOICE}")).unwrap();
        assert_eq!(all[0].declaration(), "grip slider 0 10 2 default 4");
        assert_eq!(all[1].declaration(), "sky choice dry wet default dry");
    }

    fn variants(text: &str) -> Result<Vec<Variant>, String> {
        #[derive(Deserialize)]
        struct File {
            #[serde(default)]
            settings: Vec<RawSetting>,
            #[serde(default)]
            files_if: Vec<RawVariant>,
        }
        let file: File = toml::from_str(&format!("{SWITCH}{CHOICE}{text}")).unwrap();
        let defs = defs_of(file.settings)?;
        variants_of(file.files_if, &defs)
    }

    fn rule(setting: &str, value: &str, folder: &str) -> String {
        format!("[[files_if]]\nsetting = \"{setting}\"\nvalue = {value}\nfolder = \"{folder}\"\n")
    }

    #[test]
    fn a_variant_names_a_setting_a_value_and_a_folder() {
        let v = variants(&format!(
            "{}{}",
            rule("night", "true", "variants/night"),
            rule("sky", "\"wet\"", "variants/wet")
        ))
        .unwrap();
        assert_eq!(v[0].value, Value::Switch(true));
        assert_eq!(v[1].value, Value::Choice("wet".into()));
        assert_eq!(
            v[0].stands_for("variants/night/files/a/x.pcx"),
            Some("files/a/x.pcx")
        );
        assert_eq!(v[0].stands_for("variants/nightly/files/a/x.pcx"), None);
        assert_eq!(v[0].stands_for("variants/night"), None);
    }

    #[test]
    fn a_variant_that_cannot_work_is_refused() {
        for (text, word) in [
            (rule("dark", "true", "v/a"), "no setting"),
            (rule("night", "1", "v/a"), "kind"),
            (rule("sky", "\"fog\"", "v/a"), "not a value"),
            (rule("night", "true", "V/a"), "folder"),
            (rule("night", "true", "v//a"), "folder"),
            (rule("night", "true", "../a"), "folder"),
            (
                format!(
                    "{}{}",
                    rule("night", "true", "v/a"),
                    rule("night", "false", "v/a/b")
                ),
                "inside",
            ),
            (
                format!(
                    "{}{}",
                    rule("night", "true", "v/a"),
                    rule("night", "false", "v/a")
                ),
                "inside",
            ),
        ] {
            let why = variants(&text).unwrap_err();
            assert!(why.contains(word), "{word}: {why}");
        }
        // The same prefix text that is no folder of the other is fine.
        assert!(
            variants(&format!(
                "{}{}",
                rule("night", "true", "v/a"),
                rule("night", "false", "v/ab")
            ))
            .is_ok()
        );
    }
}
