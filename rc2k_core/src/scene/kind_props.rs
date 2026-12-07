//! What an object kind's record says, by name: what a car does to the object and the object to the
//! car (`hit`, `reach`), the sound of the touch, and how far off the object is drawn.
//!
//! The record (`kind_records`, 0x80 bytes) has these fields the game reads for a roadside object:
//! the contact kind (byte 0x1C: what a touch does and whether the object's outline or only its
//! standing place is tried), the sound (the low four bits of byte 0x24) and the drawn distance
//! (the word at 0x22). The contact kinds the game's files use group into a response (`Hit`) and a
//! reach (`Reach`); the groups are what a mod's `assets.toml` names.

use crate::Invalid;
use serde::{Deserialize, Serialize};

/// The record's contact kind byte.
pub const CONTACT_KIND: usize = 0x1C;
/// The record's sound byte (the low four bits are the sound).
pub const SOUND: usize = 0x24;
/// The record's drawn distance, a little-endian word.
pub const FADES_AT: usize = 0x22;
/// The sounds the game has for objects: 0 and 1 are the same, 12 and up fall back to 0.
pub const SOUNDS: u8 = 12;

/// What a touch does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Hit {
    /// Nothing: a car passes through, unheard.
    None,
    /// A wall: the car is stopped and hurt.
    Solid,
    /// The car passes; the object shakes (turns about and settles) for a moment.
    Shakes,
    /// The car passes; the object is knocked away along the ground by the car's speed.
    Falls,
    /// The car passes; the object tilts up for a moment.
    Rises,
    /// The car passes; only the sound is made.
    Touches,
    /// A wall that also blinks when the car is fast.
    Flashes,
}

impl Hit {
    /// Every response, in the order a list shows them.
    pub const ALL: [Hit; 7] = [
        Hit::None,
        Hit::Solid,
        Hit::Shakes,
        Hit::Falls,
        Hit::Rises,
        Hit::Touches,
        Hit::Flashes,
    ];

    /// The name `assets.toml` uses.
    pub fn name(self) -> &'static str {
        match self {
            Hit::None => "none",
            Hit::Solid => "solid",
            Hit::Shakes => "shakes",
            Hit::Falls => "falls",
            Hit::Rises => "rises",
            Hit::Touches => "touches",
            Hit::Flashes => "flashes",
        }
    }

    /// What the response does, in a few words.
    pub fn describe(self) -> &'static str {
        match self {
            Hit::None => "a car passes through it",
            Hit::Solid => "a wall: the car is stopped and damaged",
            Hit::Shakes => "the car passes and the object shakes",
            Hit::Falls => "the car passes and knocks the object away along the ground",
            Hit::Rises => "the car passes and the object tilts up for a moment",
            Hit::Touches => "the car passes and only the sound is made",
            Hit::Flashes => "a wall that also blinks when the car is fast",
        }
    }
}

/// What is tried against the car.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reach {
    /// Only the place the object stands on: it reacts when that is under the car's body. What a
    /// small object needs; a wide one is driven alongside without a touch.
    Centre,
    /// Every point of the object's model: it reacts when any is under the car's body.
    Outline,
}

impl Reach {
    pub const ALL: [Reach; 2] = [Reach::Centre, Reach::Outline];

    pub fn name(self) -> &'static str {
        match self {
            Reach::Centre => "centre",
            Reach::Outline => "outline",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Reach::Centre => "only the place the object stands on is tried against the car",
            Reach::Outline => "every point of the object's model is tried against the car",
        }
    }
}

/// The contact kind that makes `hit` with `reach`, if the game has one.
pub fn contact_kind(hit: Hit, reach: Reach) -> Option<u8> {
    Some(match (hit, reach) {
        (Hit::None, _) => 0,
        (Hit::Solid, Reach::Outline) => 5,
        (Hit::Solid, Reach::Centre) => 10,
        (Hit::Shakes, Reach::Centre) => 3,
        (Hit::Shakes, Reach::Outline) => 8,
        (Hit::Falls, Reach::Centre) => 4,
        (Hit::Rises, Reach::Centre) => 2,
        (Hit::Touches, Reach::Centre) => 7,
        (Hit::Flashes, Reach::Centre) => 1,
        (Hit::Flashes, Reach::Outline) => 9,
        _ => return None,
    })
}

/// The reaches the game has for a response.
pub fn reaches_of(hit: Hit) -> Vec<Reach> {
    Reach::ALL
        .into_iter()
        .filter(|&r| contact_kind(hit, r).is_some())
        .collect()
}

/// The response and reach a contact kind byte makes; none for a byte the game gives no meaning (it
/// does nothing, as `Hit::None`).
pub fn of_contact_kind(byte: u8) -> Option<(Hit, Reach)> {
    Hit::ALL
        .into_iter()
        .flat_map(|h| Reach::ALL.into_iter().map(move |r| (h, r)))
        .find(|&(h, r)| contact_kind(h, r) == Some(byte))
        // The game's second solid kind does the same as the first.
        .or((byte == 6).then_some((Hit::Solid, Reach::Outline)))
}

/// A record's named properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Props {
    pub hit: Hit,
    pub reach: Reach,
    /// The sound of a touch, 0 .. `SOUNDS`.
    pub sound: u8,
    /// The distance, in the game's units, beyond which the object is not drawn; 0 for never.
    pub fades_at: u16,
}

impl Props {
    /// The properties a record holds. `unnamed` is the contact kind byte when the game's files give
    /// it a meaning the names do not cover (it then reads as `Hit::None`).
    pub fn of(record: &[u8]) -> Result<(Props, Option<u8>), Invalid> {
        if record.len() < 0x25 {
            return Err(Invalid("a kind record too short for its properties"));
        }
        let byte = record[CONTACT_KIND];
        let named = of_contact_kind(byte);
        let (hit, reach) = named.unwrap_or((Hit::None, Reach::Centre));
        Ok((
            Props {
                hit,
                reach,
                sound: record[SOUND] & 0xF,
                fades_at: u16::from_le_bytes([record[FADES_AT], record[FADES_AT + 1]]),
            },
            named.is_none().then_some(byte),
        ))
    }

    /// The properties written into `record` (the other bytes stay).
    pub fn put(&self, record: &mut [u8]) -> Result<(), Invalid> {
        if record.len() < 0x25 {
            return Err(Invalid("a kind record too short for its properties"));
        }
        let kind = contact_kind(self.hit, self.reach)
            .ok_or(Invalid("this response has no such reach in the game"))?;
        if self.sound >= SOUNDS {
            return Err(Invalid("a sound past the game's twelve"));
        }
        record[CONTACT_KIND] = kind;
        record[SOUND] = (record[SOUND] & 0xF0) | self.sound;
        record[FADES_AT..FADES_AT + 2].copy_from_slice(&self.fades_at.to_le_bytes());
        Ok(())
    }
}

/// Named properties to lay over a record: each given one changes it, the others stay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overrides {
    pub hit: Option<Hit>,
    pub reach: Option<Reach>,
    pub sound: Option<u8>,
    pub fades_at: Option<u16>,
}

impl Overrides {
    pub fn is_empty(&self) -> bool {
        *self == Overrides::default()
    }

    /// The properties the overrides make of `base`. A reach the new response has no kind for is
    /// refused when it was named, and replaced by the response's own when it was not.
    pub fn apply(&self, base: Props) -> Result<Props, String> {
        let hit = self.hit.unwrap_or(base.hit);
        let reach = match self.reach {
            Some(reach) => reach,
            None if contact_kind(hit, base.reach).is_some() => base.reach,
            // A response that has both reaches takes the outline, the one that has a size.
            None => *reaches_of(hit).last().unwrap_or(&Reach::Centre),
        };
        if contact_kind(hit, reach).is_none() {
            return Err(format!(
                "`{}` has no `{}` reach in the game (it has {})",
                hit.name(),
                reach.name(),
                reaches_of(hit)
                    .iter()
                    .map(|r| format!("`{}`", r.name()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let sound = self.sound.unwrap_or(base.sound);
        if sound >= SOUNDS {
            return Err(format!(
                "sound {sound} is past the game's sounds (0 to {})",
                SOUNDS - 1
            ));
        }
        Ok(Props {
            hit,
            reach,
            sound,
            fades_at: self.fades_at.unwrap_or(base.fades_at),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_game_contact_kind_reads_and_the_named_ones_write_back() {
        for byte in 0..=10u8 {
            let (hit, reach) = of_contact_kind(byte).expect("a kind the game uses");
            let kind = contact_kind(hit, reach).unwrap();
            // Kind 6 is the second name of kind 5.
            assert_eq!(kind, if byte == 6 { 5 } else { byte });
        }
        assert_eq!(of_contact_kind(11), None);
    }

    #[test]
    fn props_come_from_a_record_and_go_back_into_it() {
        let mut record = [0u8; 0x80];
        record[CONTACT_KIND] = 8;
        record[SOUND] = 0x37;
        record[FADES_AT] = 0x2C;
        record[FADES_AT + 1] = 0x01;
        let (props, unnamed) = Props::of(&record).unwrap();
        assert_eq!(unnamed, None);
        assert_eq!(
            props,
            Props {
                hit: Hit::Shakes,
                reach: Reach::Outline,
                sound: 7,
                fades_at: 300
            }
        );
        let mut other = [0xEE; 0x80];
        props.put(&mut other).unwrap();
        assert_eq!(other[CONTACT_KIND], 8);
        // The high bits of the sound byte stay.
        assert_eq!(other[SOUND], 0xE7);
        assert_eq!(Props::of(&other).unwrap().0, props);
    }

    #[test]
    fn an_unnamed_contact_kind_is_told() {
        let mut record = [0u8; 0x80];
        record[CONTACT_KIND] = 0xFF;
        let (props, unnamed) = Props::of(&record).unwrap();
        assert_eq!(props.hit, Hit::None);
        assert_eq!(unnamed, Some(0xFF));
    }

    #[test]
    fn overrides_keep_what_they_do_not_name_and_refuse_what_the_game_lacks() {
        let base = Props {
            hit: Hit::Shakes,
            reach: Reach::Outline,
            sound: 3,
            fades_at: 100,
        };
        let solid = Overrides {
            hit: Some(Hit::Solid),
            ..Default::default()
        };
        assert_eq!(solid.apply(base).unwrap().reach, Reach::Outline);
        // Falling has only the centre: not named, it is taken; named, it is refused.
        let falls = Overrides {
            hit: Some(Hit::Falls),
            ..Default::default()
        };
        assert_eq!(falls.apply(base).unwrap().reach, Reach::Centre);
        let wide = Overrides {
            hit: Some(Hit::Falls),
            reach: Some(Reach::Outline),
            ..Default::default()
        };
        assert!(wide.apply(base).unwrap_err().contains("no `outline` reach"));
        let loud = Overrides {
            sound: Some(12),
            ..Default::default()
        };
        assert!(loud.apply(base).unwrap_err().contains("past the game's"));
        assert!(Overrides::default().is_empty());
        assert_eq!(Overrides::default().apply(base).unwrap(), base);
    }
}
