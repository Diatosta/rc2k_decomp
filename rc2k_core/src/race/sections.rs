//! A course made of sections: the course is cut at checkpoints into stretches, each with its own
//! look (light, fog, weather, sky), an optional change of look from one place to another, and its
//! own timing.
//!
//! A stage the game has is one section: nothing here runs for it. A course that carries a table of
//! sections (a mod stage's `sections.toml`, or the result of a course program) has the race
//! follow each car's place:
//!
//! - the look in force at a checkpoint (`Sections::look_at`) is a section's own, or between two
//!   sections' looks over the stretch the later one's `blend` names (`look::overlay` mixes the
//!   preferences, `Sections::skies_at` the two skies, drawn one over the other);
//! - a car's time at the end of each section (`Ledger`), crossed at the next section's first
//!   checkpoint and, for the last section, at the finish.
//!
//! Everything is a function of the car's checkpoint, so it is the same on every machine and in a
//! replay; it changes how the race looks and sounds (the rain or snow's drops and sound), never
//! how a car drives.

use super::look::{Fall, Skies, Sky, mix_skies};

/// The most sections a course may have.
pub const MOST_SECTIONS: usize = 0x40;
/// The object slot of the sky in a stage's own table, and in a section that names none.
pub const OWN_SKY_SLOT: u32 = 1;
/// The first and last object slot a section's sky may name.
pub const SKY_SLOTS: std::ops::RangeInclusive<u32> = 1..=0x3F;
/// The cars a race has: the ledger keeps a row for each.
pub const CARS: usize = 8;

/// A look: a stage's preferences, of which the light, fog, sun, lamps and weather are used, and the
/// object slot the sky is drawn from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub prefs: Vec<u8>,
    pub sky_slot: u32,
}

impl Look {
    /// The look's sky.
    pub fn sky(&self) -> Sky {
        Sky::of(&self.prefs, self.sky_slot)
    }

    /// The rain or snow the look holds.
    pub fn fall(&self) -> Fall {
        Fall::of(&self.prefs)
    }
}

/// Where a section's look changes from the one before: from checkpoint `from` the look moves
/// towards this section's and reaches it at `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blend {
    pub from: u32,
    pub to: u32,
}

/// One section of a course.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// The section's name, when the course names it (`Sections::name` for the shown one).
    pub name: Option<String>,
    /// The checkpoint the section begins at: the first section's is 0. The section ends where the
    /// next begins; the last one at the finish.
    pub start: u32,
    /// How the look changes into this section's; none: all at once at `start`. Never the first
    /// section's.
    pub blend: Option<Blend>,
    pub look: Look,
}

/// The one section of a course that has no table of its own: from the start to the finish, in the
/// stage's own look `own` (its preferences) and sky. A race given a look of its own is run on it.
pub fn whole_course(own: Vec<u8>) -> Section {
    Section {
        name: None,
        start: 0,
        blend: None,
        look: Look {
            prefs: own,
            sky_slot: OWN_SKY_SLOT,
        },
    }
}

/// The look in force at a place: section `from`'s own (`to == from`, `t == 0`), or between
/// section `from`'s and section `to`'s, `t` of the way (0 < `t` < 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    pub from: usize,
    pub to: usize,
    pub t: f64,
}

impl Mix {
    fn of(section: usize) -> Self {
        Self {
            from: section,
            to: section,
            t: 0.0,
        }
    }
}

/// The table of sections of a course, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sections {
    sections: Vec<Section>,
    /// The checkpoint the course finishes at.
    finish: u32,
    /// Where each section's look begins to come in, and where it is in full.
    comes_in: Vec<(u32, u32)>,
}

/// The first reason the places of sections are not a table: each section's start and blend, in
/// order. `None` when they are right. Checked when a course's file is read, before its looks are,
/// and again by `Sections::new`.
pub fn places_problem(places: &[(u32, Option<Blend>)]) -> Option<String> {
    let Some(&(first, _)) = places.first() else {
        return Some("a course with sections has at least one".into());
    };
    if places.len() > MOST_SECTIONS {
        return Some(format!(
            "{} sections: a course has at most {MOST_SECTIONS}",
            places.len()
        ));
    }
    if first != 0 {
        return Some("the first section starts at checkpoint 0".into());
    }
    if places[0].1.is_some() {
        return Some("the first section has nothing to change from: no blend".into());
    }
    // `held`: the checkpoint the look before is in full from (the last one's own start or the end of
    // its blend).
    let mut held = 0;
    for (n, window) in places.windows(2).enumerate() {
        let (before, (start, blend)) = (window[0], window[1]);
        let which = n + 2;
        if start <= before.0 {
            return Some(format!(
                "section {which} starts at checkpoint {start}, not after section {} ({})",
                which - 1,
                before.0
            ));
        }
        if let Some(Blend { from, to }) = blend {
            if from > to {
                return Some(format!(
                    "section {which}: the look changes from checkpoint {from} to {to}, backwards"
                ));
            }
            if from < before.0 {
                return Some(format!(
                    "section {which}: the look changes from checkpoint {from}, before section {} begins ({})",
                    which - 1,
                    before.0
                ));
            }
            if from < held {
                return Some(format!(
                    "section {which}: the look changes from checkpoint {from}, while the change into section {} lasts to {held}",
                    which - 1
                ));
            }
            if to > start {
                return Some(format!(
                    "section {which}: the look reaches its own at checkpoint {to}, after the section has begun ({start})"
                ));
            }
        }
        held = blend.map_or(start, |b| b.to);
    }
    None
}

impl Sections {
    /// The table of `sections` for a course that finishes at checkpoint `finish`. Refused: the
    /// reason in words.
    pub fn new(sections: Vec<Section>, finish: u32) -> Result<Sections, String> {
        let places: Vec<(u32, Option<Blend>)> =
            sections.iter().map(|s| (s.start, s.blend)).collect();
        if let Some(why) = places_problem(&places) {
            return Err(why);
        }
        if let Some(last) = sections.last()
            && last.start >= finish
        {
            return Err(format!(
                "the last section starts at checkpoint {}, not before the finish ({finish})",
                last.start
            ));
        }
        let size = sections[0].look.prefs.len();
        if sections.iter().any(|s| s.look.prefs.len() != size) {
            return Err("the sections' looks are not all the same size".into());
        }
        let comes_in = sections
            .iter()
            .map(|s| s.blend.map_or((s.start, s.start), |b| (b.from, b.to)))
            .collect();
        Ok(Sections {
            sections,
            finish,
            comes_in,
        })
    }

    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    pub fn len(&self) -> usize {
        self.sections.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    /// The checkpoint the course finishes at.
    pub fn finish(&self) -> u32 {
        self.finish
    }

    /// The name shown for section `n` (counted from 0): the course's, or `Section 1`.
    pub fn name(&self, n: usize) -> String {
        match self.sections.get(n).and_then(|s| s.name.as_deref()) {
            Some(name) => name.to_owned(),
            None => format!("Section {}", n + 1),
        }
    }

    /// The section a checkpoint is in: the last that has begun.
    pub fn section_at(&self, checkpoint: u32) -> usize {
        self.sections
            .partition_point(|s| s.start <= checkpoint)
            .saturating_sub(1)
    }

    /// The checkpoint at which section `n` ends and its time is taken: the next section's start,
    /// the finish for the last.
    pub fn end_of(&self, n: usize) -> u32 {
        self.sections.get(n + 1).map_or(self.finish, |s| s.start)
    }

    /// The look in force at a checkpoint.
    pub fn look_at(&self, checkpoint: u32) -> Mix {
        // The last section whose look has begun to come in.
        let n = self
            .comes_in
            .partition_point(|&(from, _)| from <= checkpoint)
            .saturating_sub(1);
        let (from, to) = self.comes_in[n];
        if n == 0 || checkpoint >= to {
            return Mix::of(n);
        }
        if checkpoint <= from {
            return Mix::of(n - 1);
        }
        Mix {
            from: n - 1,
            to: n,
            t: f64::from(checkpoint - from) / f64::from(to - from),
        }
    }

    /// The two looks a checkpoint is between and how far from the first to the second it is
    /// (0 < t < 1), where the look changes; `None` where a look holds whole.
    pub fn looks_between(&self, checkpoint: u32) -> Option<(&Look, &Look, f64)> {
        let mix = self.look_at(checkpoint);
        (mix.from != mix.to).then(|| {
            (
                &self.sections[mix.from].look,
                &self.sections[mix.to].look,
                mix.t,
            )
        })
    }

    /// The skies to draw at a checkpoint.
    pub fn skies_at(&self, checkpoint: u32) -> Skies {
        let mix = self.look_at(checkpoint);
        mix_skies(
            self.sections[mix.from].look.sky(),
            self.sections[mix.to].look.sky(),
            mix.t,
        )
    }

    /// The table with each section's look given `look` (a stage's preferences, laid over the
    /// section's as a section's look file is: `look::laid_over`), then the rain or snow `fall` in
    /// place of the one the look holds. The places, blends and skies stay, so the course is timed
    /// as before. What a race given a look or a fall of its own runs in. Refused: a look that is
    /// not the size of a stage's preferences.
    pub fn given(self, look: Option<&[u8]>, fall: Option<Fall>) -> Result<Sections, String> {
        let mut sections = self.sections;
        for section in &mut sections {
            if let Some(look) = look {
                section.look.prefs = super::look::laid_over(&section.look.prefs, look)?;
            }
            if let Some(fall) = fall {
                fall.put(&mut section.look.prefs);
            }
        }
        Sections::new(sections, self.finish)
    }

    /// Writes the look in force at a checkpoint into `into`, a race's own preferences.
    pub fn write_look(&self, into: &mut [u8], checkpoint: u32) -> Mix {
        let mix = self.look_at(checkpoint);
        super::look::overlay(
            into,
            &self.sections[mix.from].look.prefs,
            &self.sections[mix.to].look.prefs,
            mix.t,
        );
        mix
    }
}

/// What a car crossed a section's end with: its stage time, and its place in the field there
/// as a figure (higher is better: the cars not ahead of it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crossing {
    pub time: u32,
    pub figure: u32,
}

/// The sections each car has been through: its time at the end of each, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    cars: [Vec<Crossing>; CARS],
}

impl Ledger {
    /// Nothing crossed.
    pub const fn new() -> Self {
        Self {
            cars: [const { Vec::new() }; CARS],
        }
    }

    /// What car `car` has crossed so far, in order (nothing for a car there is not).
    pub fn crossings(&self, car: usize) -> &[Crossing] {
        self.cars.get(car).map_or(&[], Vec::as_slice)
    }

    /// Car `car` is at `checkpoint` at `time` (its stage time): every section end it has now
    /// reached and not crossed before is crossed, the car's place in the field at each being the
    /// number of cars that crossed it before it. A car that goes back is not undone; one that
    /// comes again to the same end keeps its first time. Returns how many ends were crossed.
    pub fn observe(
        &mut self,
        sections: &Sections,
        car: usize,
        checkpoint: u32,
        time: u32,
    ) -> usize {
        let mut crossed = 0;
        loop {
            let Some(done) = self.cars.get(car).map(Vec::len) else {
                return crossed;
            };
            if done >= sections.len() || checkpoint < sections.end_of(done) {
                return crossed;
            }
            let ahead = self.cars.iter().filter(|c| c.len() > done).count();
            let behind = CARS - ahead;
            self.cars[car].push(Crossing {
                time,
                figure: behind as u32,
            });
            crossed += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::stage_files::PREFS_SIZE;

    fn look(level: u32, sky_slot: u32) -> Look {
        let mut prefs = vec![0u8; PREFS_SIZE];
        prefs[0x630..0x634].copy_from_slice(&level.to_le_bytes());
        Look { prefs, sky_slot }
    }

    fn section(start: u32, blend: Option<(u32, u32)>, level: u32) -> Section {
        Section {
            name: None,
            start,
            blend: blend.map(|(from, to)| Blend { from, to }),
            look: look(level, 1),
        }
    }

    /// Three sections: 0 .. 400, 400 .. 800 (its look in from 300 to 400), 800 .. 1000 (all at
    /// once).
    fn three() -> Sections {
        Sections::new(
            vec![
                section(0, None, 100),
                section(400, Some((300, 400)), 200),
                section(800, None, 400),
            ],
            1000,
        )
        .unwrap()
    }

    #[test]
    fn the_look_is_a_sections_own_and_blends_over_the_stretch_named() {
        let s = three();
        assert_eq!(s.look_at(0), Mix::of(0));
        assert_eq!(s.look_at(300), Mix::of(0));
        let mid = s.look_at(350);
        assert_eq!((mid.from, mid.to), (0, 1));
        assert!((mid.t - 0.5).abs() < 1e-12);
        assert_eq!(s.look_at(400), Mix::of(1));
        assert_eq!(s.look_at(799), Mix::of(1));
        // No blend: all at once at the start.
        assert_eq!(s.look_at(800), Mix::of(2));
        assert_eq!(s.look_at(100_000), Mix::of(2));
    }

    #[test]
    fn a_blend_never_goes_back_or_past_one() {
        let s = three();
        let mut last = (0, 0.0);
        for cp in 0..1200 {
            let m = s.look_at(cp);
            assert!((0.0..1.0).contains(&m.t), "{cp}");
            let progress = (m.to, m.t);
            assert!(progress >= last || m.from == m.to, "{cp}");
            last = (m.to, if m.from == m.to { 0.0 } else { m.t });
        }
    }

    #[test]
    fn the_look_written_is_the_blend_of_the_two_and_the_ends_are_exact() {
        let s = three();
        let mut live = vec![0u8; PREFS_SIZE];
        s.write_look(&mut live, 350);
        assert_eq!(
            u32::from_le_bytes(live[0x630..0x634].try_into().unwrap()),
            150
        );
        s.write_look(&mut live, 5);
        assert_eq!(live[0x630..0x634], s.sections()[0].look.prefs[0x630..0x634]);
        s.write_look(&mut live, 900);
        assert_eq!(
            u32::from_le_bytes(live[0x630..0x634].try_into().unwrap()),
            400
        );
    }

    #[test]
    fn the_looks_between_are_named_only_while_the_look_changes() {
        let sections = three();
        let looks = |at| {
            sections
                .looks_between(at)
                .map(|(a, b, t)| (a.prefs[0x630], b.prefs[0x630], t))
        };
        assert_eq!(looks(10), None);
        assert_eq!(looks(300), None);
        assert_eq!(looks(350), Some((100, 200, 0.5)));
        assert_eq!(looks(400), None);
    }

    #[test]
    fn two_skies_are_drawn_over_a_blend_and_one_elsewhere() {
        let mut sections = three();
        sections.sections[1].look.sky_slot = 5;
        let blend = sections.skies_at(350);
        assert_eq!(blend.under.slot, 1);
        assert_eq!(
            blend.over.map(|(sky, amount)| (sky.slot, amount)),
            Some((5, 128))
        );
        assert_eq!(sections.skies_at(10).over, None);
        assert_eq!(sections.skies_at(500).under.slot, 5);
    }

    #[test]
    fn the_section_is_the_last_that_has_begun_and_ends_where_the_next_begins() {
        let s = three();
        assert_eq!(s.section_at(0), 0);
        assert_eq!(s.section_at(399), 0);
        assert_eq!(s.section_at(400), 1);
        assert_eq!(s.section_at(5000), 2);
        assert_eq!([s.end_of(0), s.end_of(1), s.end_of(2)], [400, 800, 1000]);
        assert_eq!(s.name(1), "Section 2");
        let mut named = three();
        named.sections[1].name = Some("Pass".into());
        assert_eq!(named.name(1), "Pass");
    }

    #[test]
    fn places_that_do_not_make_a_course_are_refused() {
        let blend = |from, to| Some(Blend { from, to });
        assert!(places_problem(&[]).is_some());
        assert!(
            places_problem(&[(5, None)])
                .unwrap()
                .contains("checkpoint 0")
        );
        assert!(places_problem(&[(0, None), (0, None)]).is_some());
        assert!(places_problem(&[(0, None), (10, None), (10, None)]).is_some());
        // Backwards, before the section before, overlapping the change before, past its own start.
        assert!(places_problem(&[(0, None), (10, blend(8, 5))]).is_some());
        assert!(places_problem(&[(0, None), (10, None), (20, blend(5, 20))]).is_some());
        assert!(places_problem(&[(0, None), (10, blend(5, 10)), (20, blend(8, 20))]).is_some());
        assert!(places_problem(&[(0, None), (10, blend(5, 15))]).is_some());
        assert!(places_problem(&[(0, blend(0, 0))]).is_some());
        // A change that ends before the section begins, or at it, is right.
        assert_eq!(places_problem(&[(0, None), (10, blend(2, 6))]), None);
        assert_eq!(
            places_problem(&[(0, None), (10, blend(2, 10)), (20, blend(10, 20))]),
            None
        );
        let many: Vec<_> = (0..=MOST_SECTIONS as u32).map(|n| (n * 10, None)).collect();
        assert!(places_problem(&many).is_some());
        // The last section must begin before the finish; the looks must match in size.
        assert!(Sections::new(vec![section(0, None, 1), section(50, None, 2)], 50).is_err());
        let mut odd = section(10, None, 2);
        odd.look.prefs.pop();
        assert!(Sections::new(vec![section(0, None, 1), odd], 100).is_err());
    }

    #[test]
    fn a_car_crosses_each_end_once_and_the_field_orders_the_figures() {
        let s = three();
        let mut ledger = Ledger::new();
        assert_eq!(ledger.observe(&s, 0, 399, 1000), 0);
        assert_eq!(ledger.observe(&s, 0, 400, 1010), 1);
        // Another car crosses the first end later: one car is ahead of it.
        assert_eq!(ledger.observe(&s, 3, 450, 1100), 1);
        assert_eq!(
            ledger.crossings(0)[0],
            Crossing {
                time: 1010,
                figure: CARS as u32
            }
        );
        assert_eq!(
            ledger.crossings(3)[0],
            Crossing {
                time: 1100,
                figure: CARS as u32 - 1
            }
        );
        // A car back behind the end keeps its time; a jump over two ends takes both at once.
        assert_eq!(ledger.observe(&s, 0, 100, 1200), 0);
        assert_eq!(ledger.observe(&s, 0, 400, 1300), 0);
        assert_eq!(ledger.observe(&s, 0, 1000, 2000), 2);
        assert_eq!(ledger.crossings(0).len(), 3);
        assert_eq!(ledger.crossings(0)[2].time, 2000);
        // Nothing more past the finish; no car, no crossing.
        assert_eq!(ledger.observe(&s, 0, 5000, 3000), 0);
        assert_eq!(ledger.observe(&s, CARS, 5000, 3000), 0);
        assert!(ledger.crossings(CARS).is_empty());
    }

    #[test]
    fn a_given_look_and_fall_replace_every_sections_and_keep_the_places_and_skies() {
        let mut given = look(900, 1).prefs;
        // The given look holds snow; the fall given after it is rain of 40.
        Fall {
            range: [10, 300],
            snow: true,
        }
        .put(&mut given);
        // Its fields that are not the look's are not taken.
        given[0x100] = 0xAB;
        let mut s = three();
        let skies: Vec<u32> = s.sections().iter().map(|x| x.look.sky_slot).collect();
        s = s.given(Some(&given), Some(Fall::even(40, false))).unwrap();
        for (n, section) in s.sections().iter().enumerate() {
            assert_eq!(crate::race::look::dword(&section.look.prefs, 0x630), 900);
            assert_eq!(section.look.prefs[0x100], 0);
            assert_eq!(section.look.fall(), Fall::even(40, false));
            assert_eq!(section.look.sky_slot, skies[n]);
        }
        assert_eq!(s.end_of(0), 400);
        assert_eq!(s.look_at(350).from, 0);
        // A look alone keeps the look's own fall; a fall alone keeps each section's look.
        let s = three().given(Some(&given), None).unwrap();
        assert!(s.sections().iter().all(|x| x.look.fall().snow));
        let s = three().given(None, Some(Fall::even(255, true))).unwrap();
        let levels: Vec<u32> = s
            .sections()
            .iter()
            .map(|x| crate::race::look::dword(&x.look.prefs, 0x630))
            .collect();
        assert_eq!(levels, [100, 200, 400]);
        assert!(three().given(Some(&[0; 4]), None).is_err());
    }

    #[test]
    fn a_course_with_no_table_is_one_section_of_its_own_look() {
        let own = look(300, 1).prefs;
        let s = Sections::new(vec![whole_course(own.clone())], 500).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s.look_at(0), Mix::of(0));
        assert_eq!(s.look_at(499), Mix::of(0));
        assert_eq!(s.end_of(0), 500);
        let mut into = vec![0u8; own.len()];
        s.write_look(&mut into, 10);
        assert_eq!(crate::race::look::dword(&into, 0x630), 300);
        assert_eq!(s.skies_at(0).under.slot, OWN_SKY_SLOT);
    }
}
