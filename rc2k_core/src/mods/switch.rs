//! Switching the mods on, off or in another order while the menus are up, with no restart.
//!
//! The overlay is swapped and what the game read once from files a mod can replace is read again:
//! only what the changed mods have files for. This module says which reads those are
//! (`Reloads::for_areas`), which mods a change touched (`changed_areas`) and how many rallies the
//! mods in force may add (`room_for_rallies`). Doing the reads is the program's.

use super::fingerprint::Area;
use super::id::ModId;

/// What is read again after a change of the mods in force.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reloads {
    /// The language's texts, units and keyboard (`files/locale`).
    pub language: bool,
    /// The fonts and the menu's button sprites (`files/d/fnt`, `files/d/gfx`, `files/g/graphics/sprites`).
    pub fonts: bool,
    /// The menu's sounds (`files/d/snd`); a race loads its own sounds when it starts.
    pub sounds: bool,
    /// The front end's scene: its models, textures and the kinds' tables.
    pub scene: bool,
    /// The engine's list of the courses that are there.
    pub courses: bool,
}

impl Reloads {
    /// What the files of `areas` (`Area::bit`s) are read for. Pictures, models and tables are
    /// read when the front end's scene is set up; a screen's picture, a film, a tune and a map
    /// are read each time they are shown, and a race reads its course, its models, its tables and
    /// its sounds when it starts, so those need nothing here.
    pub fn for_areas(areas: u32) -> Reloads {
        let has = |area: Area| areas & area.bit() != 0;
        Reloads {
            language: has(Area::Language),
            fonts: has(Area::Pictures),
            sounds: has(Area::Sounds),
            scene: has(Area::Pictures)
                || has(Area::Models)
                || has(Area::CarModels)
                || has(Area::SceneryModels)
                || has(Area::Courses)
                || has(Area::Tables),
            courses: has(Area::Courses),
        }
    }

    /// Whether anything is read again.
    pub fn any(&self) -> bool {
        *self != Reloads::default()
    }
}

/// The areas of the mods a change of the mods in force touched: those that are in one list and
/// not the other, and, when the mods in both are in another order, those that moved. Each mod is
/// its id and its areas' bits (`Area::bit`).
pub fn changed_areas(before: &[(ModId, u32)], after: &[(ModId, u32)]) -> u32 {
    let common = |list: &[(ModId, u32)], other: &[(ModId, u32)]| -> Vec<(ModId, u32)> {
        list.iter()
            .filter(|(id, _)| other.iter().any(|(o, _)| o == id))
            .cloned()
            .collect()
    };
    let (kept_before, kept_after) = (common(before, after), common(after, before));
    let mut areas = 0;
    for (id, bits) in before.iter().chain(after) {
        let in_both = kept_before.iter().any(|(k, _)| k == id);
        let place = |list: &[(ModId, u32)]| list.iter().position(|(k, _)| k == id);
        if !in_both || place(&kept_before) != place(&kept_after) {
            areas |= bits;
        }
    }
    areas
}

/// The most rallies the mods in force may add: each has a text id of its own for its name, and
/// six for its drives' names (`strings::own::MOD_RALLIES`).
pub const MOST_RALLIES: usize = crate::strings::own::MOD_RALLIES as usize;

/// What a refusal says when the run was started with no mods (`--no-mods`).
pub const SAFE_MODE: &str = "safe mode: started with --no-mods";

/// `why` (a refusal of something that needs mods) with safe mode named as the cause.
pub fn in_safe_mode(why: &str) -> String {
    format!("{SAFE_MODE}: {why}")
}

/// Whether a mod adding `adds` rallies fits after the `have` already in force; else why not.
pub fn room_for_rallies(have: usize, adds: usize) -> Result<(), String> {
    if have + adds <= MOST_RALLIES {
        return Ok(());
    }
    Err(format!(
        "its {adds} rallies do not fit: the mods before it add {have} and the game has room for {MOST_RALLIES} in all"
    ))
}

/// Whether a mod that gives `adds` more added cars a model of their own (its cars, or another mod's it
/// changes) fits after the `have` already in force.
pub fn room_for_own_models(have: usize, adds: usize) -> Result<(), String> {
    let most = crate::race::car_model::MOST_OWN_MODELS;
    if have + adds <= most {
        return Ok(());
    }
    Err(format!(
        "its {adds} cars with a model of their own do not fit: the mods before it have {have} and the menus have room for {most} in all"
    ))
}

/// Whether a mod adding `adds` cars fits after the `have` already in force; else why not.
pub fn room_for_cars(have: usize, adds: usize) -> Result<(), String> {
    let most = crate::race::car_def::MOST_NEW_CARS;
    if have + adds <= most {
        return Ok(());
    }
    Err(format!(
        "its {adds} new cars do not fit: the mods before it add {have} and the game has room for {most} in all"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, areas: &[Area]) -> (ModId, u32) {
        (
            ModId::new(id).unwrap(),
            areas.iter().fold(0, |bits, a| bits | a.bit()),
        )
    }

    #[test]
    fn each_area_reads_what_it_is_read_for() {
        let r = |areas: &[Area]| Reloads::for_areas(areas.iter().fold(0, |b, a| b | a.bit()));
        assert!(!Reloads::for_areas(0).any());
        assert_eq!(
            r(&[Area::Language]),
            Reloads {
                language: true,
                ..Reloads::default()
            }
        );
        assert_eq!(
            r(&[Area::Sounds]),
            Reloads {
                sounds: true,
                ..Reloads::default()
            }
        );
        let pictures = r(&[Area::Pictures]);
        assert!(pictures.fonts && pictures.scene && !pictures.sounds && !pictures.courses);
        let courses = r(&[Area::Courses]);
        assert!(courses.scene && courses.courses && !courses.fonts);
        for area in [
            Area::CarModels,
            Area::SceneryModels,
            Area::Models,
            Area::Tables,
        ] {
            assert!(r(&[area]).scene, "{area:?}");
        }
        // Read when shown or when a race starts.
        for area in [Area::Music, Area::Films, Area::Maps, Area::Unread] {
            assert!(!r(&[area]).any(), "{area:?}");
        }
    }

    #[test]
    fn a_mod_that_comes_or_goes_touches_its_own_areas_only() {
        let (a, b) = (m("a", &[Area::Sounds]), m("b", &[Area::Pictures]));
        assert_eq!(changed_areas(&[], &[]), 0);
        assert_eq!(
            changed_areas(std::slice::from_ref(&a), std::slice::from_ref(&a)),
            0
        );
        assert_eq!(
            changed_areas(std::slice::from_ref(&a), &[a.clone(), b.clone()]),
            b.1
        );
        assert_eq!(
            changed_areas(&[a.clone(), b.clone()], std::slice::from_ref(&b)),
            a.1
        );
        assert_eq!(
            changed_areas(std::slice::from_ref(&a), std::slice::from_ref(&b)),
            a.1 | b.1
        );
    }

    #[test]
    fn mods_in_another_order_touch_the_ones_that_moved() {
        let (a, b, c) = (
            m("a", &[Area::Sounds]),
            m("b", &[Area::Pictures]),
            m("c", &[Area::Language]),
        );
        let (abc, bac) = (
            [a.clone(), b.clone(), c.clone()],
            [b.clone(), a.clone(), c.clone()],
        );
        assert_eq!(changed_areas(&abc, &bac), a.1 | b.1);
        // A mod that arrives in front moves nobody else among those in both lists.
        assert_eq!(
            changed_areas(std::slice::from_ref(&b), &[a.clone(), b.clone()]),
            a.1
        );
    }

    #[test]
    fn a_refusal_in_safe_mode_names_the_switch() {
        let why = in_safe_mode("the replay was made with a mod");
        assert!(why.starts_with(SAFE_MODE) && why.ends_with("with a mod"));
        assert!(why.contains("--no-mods"));
    }

    #[test]
    fn the_rallies_have_room_for_their_text_ids() {
        // The ids after the rallies' names are the level names' and the made rally's.
        assert_eq!(MOST_RALLIES, 248);
        assert!(room_for_rallies(242, 6).is_ok());
        let why = room_for_rallies(242, 7).unwrap_err();
        assert!(why.contains("248") && why.contains("242") && why.contains('7'));
    }

    #[test]
    fn the_new_cars_have_room_for_their_slots_and_names() {
        assert!(room_for_cars(10, 4).is_ok());
        let why = room_for_cars(10, 5).unwrap_err();
        assert!(why.contains("14") && why.contains("10") && why.contains('5'));
        // Each has a text id for its name.
        let ids = crate::strings::own::MOD_CAR_LAST - crate::strings::own::MOD_CAR_FIRST + 1;
        assert!(ids as usize >= crate::race::car_def::MOST_NEW_CARS);
        // And the seven lines of its description, past the names.
        let names_end =
            crate::strings::own::MOD_CAR_FIRST + crate::race::car_def::MOST_NEW_CARS as u32;
        assert!(crate::strings::own::MOD_CAR_DESCRIPTION >= names_end);
        let lines =
            (crate::race::car_def::MOST_NEW_CARS * crate::race::car_def::DESCRIPTION_LINES) as u32;
        assert!(
            crate::strings::own::MOD_CAR_DESCRIPTION + lines - 1
                <= crate::strings::own::MOD_CAR_LAST
        );
    }
}
