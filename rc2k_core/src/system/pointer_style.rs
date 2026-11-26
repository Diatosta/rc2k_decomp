//! How the player points: with a mouse (and a keyboard) or with a finger on a touch screen.
//! The names are the ones `--pointer` and the options file's `pointer` key take.

/// How the player points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PointerStyle {
    /// A mouse or a pad, with the keyboard's keys.
    Mouse,
    /// A finger on the screen.
    Touch,
}

impl PointerStyle {
    /// Both styles, the names' order.
    pub const ALL: [PointerStyle; 2] = [PointerStyle::Mouse, PointerStyle::Touch];

    /// The name the options file and the command line use.
    pub fn name(self) -> &'static str {
        match self {
            PointerStyle::Mouse => "mouse",
            PointerStyle::Touch => "touch",
        }
    }

    /// The style a name means (case and spaces around it ignored); `None` for any other word.
    pub fn of(name: &str) -> Option<PointerStyle> {
        let name = name.trim().to_ascii_lowercase();
        PointerStyle::ALL.into_iter().find(|s| s.name() == name)
    }

    /// The names, as a message lists the choices.
    pub fn names() -> String {
        PointerStyle::ALL.map(PointerStyle::name).join(" or ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_is_found_by_its_name() {
        for style in PointerStyle::ALL {
            assert_eq!(PointerStyle::of(style.name()), Some(style));
        }
        assert_eq!(PointerStyle::of(" Touch "), Some(PointerStyle::Touch));
        assert_eq!(PointerStyle::of("finger"), None);
        assert_eq!(PointerStyle::of(""), None);
    }

    #[test]
    fn the_file_keeps_the_name() {
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct Holder {
            pointer: PointerStyle,
        }
        for style in PointerStyle::ALL {
            let text = toml::to_string(&Holder { pointer: style }).unwrap();
            assert_eq!(text.trim(), format!("pointer = \"{}\"", style.name()));
            assert_eq!(toml::from_str::<Holder>(&text).unwrap().pointer, style);
        }
        assert!(toml::from_str::<Holder>("pointer = \"finger\"").is_err());
    }

    #[test]
    fn the_names_are_listed() {
        assert_eq!(PointerStyle::names(), "mouse or touch");
    }
}
