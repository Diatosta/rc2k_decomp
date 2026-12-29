//! Object kinds: the 0x22 known kinds of car, each with an object kind, a first picture and an
//! icon number, and the kind of each of the scene's 0x100 objects.

use crate::Invalid;

/// The known kinds of car.
pub const KNOWN_KINDS: u32 = 0x22;
/// The scene's objects.
pub const OBJECTS: u32 = 0x100;
/// The object kinds a hiding setting hides.
pub const HIDDEN_KINDS: [u32; 2] = [0x30, 0x4E];

/// The entry of a known kind's tables a number asks for: held to the `cars` cars of the tables
/// (the game's and the new ones; a new car's row is its model's), signed.
pub fn known_place(which: u32, cars: usize) -> usize {
    crate::race::cars::table_entry(which, cars)
}

/// The place of the first known kind whose object kind (`known(place)`), or that plus 1, is
/// `kind`; `KNOWN_KINDS` for none.
pub fn find_known(known: impl Fn(usize) -> u32, kind: u32) -> u32 {
    (0..KNOWN_KINDS)
        .find(|&n| {
            let k = known(n as usize);
            kind == k || kind == k.wrapping_add(1)
        })
        .unwrap_or(KNOWN_KINDS)
}

/// The first object (1 .. 0xFF; object 0 is never looked at) whose kind (`kind_of`) is
/// `kind`, 0 for none.
pub fn first_of_kind(kind_of: impl Fn(usize) -> u32, kind: u32) -> u32 {
    (1..OBJECTS)
        .find(|&n| kind_of(n as usize) == kind)
        .unwrap_or(0)
}

/// The two settings under which some kinds are not drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HideSettings {
    pub switch: bool,
    /// The race is the arcade's (run kind 2).
    pub arcade: bool,
}

impl HideSettings {
    /// Whether kinds are hidden at all: the switch on, or an arcade race.
    pub fn on(self) -> bool {
        self.switch || self.arcade
    }
}

/// Whether `object` is hidden by its kind (`kind_of`, asked only with the settings on), and
/// the number looked at. Refuses an object past the table with the settings on.
pub fn kind_is_hidden(
    settings: HideSettings,
    object: u32,
    kind_of: impl FnOnce(usize) -> u32,
) -> Result<(bool, u32), Invalid> {
    if !settings.on() {
        return Ok((false, object));
    }
    if object >= OBJECTS {
        return Err(Invalid("an object past g_objectKinds (0x100)"));
    }
    let kind = kind_of(object as usize);
    Ok((HIDDEN_KINDS.contains(&kind), kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known() {
        assert_eq!(
            [0, 5, 0x21, 0x22, 0x30, 0x8000_0000, u32::MAX, 0x7FFF_FFFF]
                .map(|which| known_place(which, 0x30)),
            [0, 5, 0x21, 0x22, 0x2F, 0, 0, 0x2F]
        );
        assert_eq!(known_place(0x150, 400), 0x150);
        let table = |n: usize| 10 * n as u32;
        assert_eq!(find_known(table, 30), 3);
        assert_eq!(find_known(table, 31), 3);
        assert_eq!(find_known(table, 32), KNOWN_KINDS);
        assert_eq!(find_known(|_| u32::MAX, 0), 0);
    }

    #[test]
    fn objects() {
        let kinds = |n: usize| (n as u32) % 7;
        assert_eq!(first_of_kind(kinds, 0), 7);
        assert_eq!(first_of_kind(kinds, 3), 3);
        assert_eq!(first_of_kind(kinds, 9), 0);
        let off = HideSettings {
            switch: false,
            arcade: false,
        };
        let on = HideSettings {
            switch: false,
            arcade: true,
        };
        assert_eq!(
            kind_is_hidden(off, 0x123, |_| unreachable!()),
            Ok((false, 0x123))
        );
        assert!(kind_is_hidden(on, 0x100, |_| 0).is_err());
        assert_eq!(kind_is_hidden(on, 4, |_| 0x4E), Ok((true, 0x4E)));
        assert_eq!(
            kind_is_hidden(
                HideSettings {
                    switch: true,
                    arcade: false
                },
                4,
                |_| 0x31
            ),
            Ok((false, 0x31))
        );
    }
}
