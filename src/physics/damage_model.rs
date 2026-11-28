//! The car's damage and wear model under `physics::damage_step`: `physics::damage_factors`,
//! `physics::damage_wear` and `physics::damage_gauges`. Their figures are the work car's (the
//! damage gauges `brake_heat` .. `tyre_wear`, the handling factors `wheel_ride_height` ..) and
//! the model's own (`DamageModel.chance_scale` ..: shares, tables of four (x0, y0, x1, y1) for
//! `physics::flow::table_lerp`, rates). What each figure is was worked out from its uses (see
//! the docs in `physics/store.rs`). The three steps are long straight runs: x87 runs as blocks,
//! the clamps as `hold_low` / `hold_high`, the table lerps and compares as `if`.
//!
//! This file holds the regions and the shared test.

/// The value of a float cell as the model's arithmetic holds it: a float loaded and worked at
/// double precision.
pub fn value(cell: &f32) -> f64 {
    f64::from(*cell)
}

/// A result of that arithmetic stored into a float cell, rounded to a float.
pub fn store(cell: &mut f32, result: f64) {
    *cell = result as f32;
}

/// A gauge replaced by a function of its value (as the model's arithmetic holds it), rounded to
/// a float.
pub fn update(cell: &mut f32, f: impl FnOnce(f64) -> f64) {
    *cell = f(f64::from(*cell)) as f32;
}

/// The value of a model figure as the model's arithmetic holds it.
pub fn figure(x: f32) -> f64 {
    f64::from(x)
}

/// A word test on a model figure: true unless every bit is zero.
pub fn figure_is_set(x: f32) -> bool {
    x.to_bits() != 0
}

/// `v` raised to `lim` when below it (or unordered).
pub fn held_low(v: &mut f32, lim: f32) {
    if crate::physics::flow::c0(*v, lim) {
        *v = crate::math::x87::loaded(lim);
    }
}

/// `v` lowered to `lim` unless below it (or unordered).
pub fn held_high(v: &mut f32, lim: f32) {
    if !crate::physics::flow::c0(*v, lim) {
        *v = crate::math::x87::loaded(lim);
    }
}

/// The clamped table lerp of `x` through a table of four (x0, y0, x1, y1).
pub fn lerp_table(x: f32, table: &[f32; 4], zero: f32) -> f32 {
    crate::physics::flow::table_lerp(x, table.map(f32::to_bits), zero)
}

/// A word test on a float cell: true unless every bit is zero, so a -0.0 counts as set and a
/// NaN as set, as a compare of the float would not.
pub fn is_set(cell: &f32) -> bool {
    cell.to_bits() != 0
}

/// The same figure for a whole number held in a cell.
pub fn whole(cell: &impl crate::physics::flow::Bits) -> f64 {
    f64::from(cell.word_bits() as i32)
}

/// Proofs that the plain versions of the model's arithmetic give what the versions over `X`
/// gave: the same random state in, the same bytes out. Each proof's results are kept as a hash
/// (`test_support::frozen`, table `FROZEN` at the end).
#[cfg(test)]
pub(super) mod proof {
    use crate::physics::car_store::Car;
    use crate::physics::store::DamageModel;
    use crate::race::work_store::RaceWork;
    use crate::test_support::frozen::{Canon, Digest, check_one};
    use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

    /// A seeded generator (splitmix64).
    pub struct Rng(u64);

    impl Rng {
        pub fn new(seed: u64) -> Self {
            Rng(seed)
        }

        pub fn next(&mut self) -> u32 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) as u32
        }
    }

    /// The bits of a float cell: mostly ordinary figures, now and then zeros, ones, huge
    /// and tiny figures, infinities, no numbers and plain random bits.
    pub fn random_bits(rng: &mut Rng) -> u32 {
        let r = rng.next();
        match r % 16 {
            0 => 0,
            1 => 0x8000_0000,
            2 => 0x3F80_0000,
            3 => 0x42C8_0000,
            4 => 0x7F80_0000 | (rng.next() & 0x8000_0000),
            5 => 0x7FC0_0000 | (rng.next() & 0x803F_FFFF),
            6 => rng.next(),
            7 => rng.next() & 0x00FF_FFFF,
            8 => (rng.next() & 0x8000_0000) | 0x7000_0000 | (rng.next() & 0x07FF_FFFF),
            9 => rng.next() % 2000,
            _ => {
                // within a few hundred, either sign
                let mantissa = rng.next() & 0x007F_FFFF;
                let exponent = 118 + rng.next() % 16;
                (rng.next() & 0x8000_0000) | (exponent << 23) | mantissa
            }
        }
    }

    fn cells<T>(t: &T) -> &[AtomicU32] {
        assert_eq!(size_of::<T>() % 4, 0);
        // SAFETY: the records are made of dword cells only, 4-aligned.
        unsafe { core::slice::from_raw_parts(core::ptr::from_ref(t).cast(), size_of::<T>() / 4) }
    }

    pub fn fill<T>(t: &T, rng: &mut Rng) {
        for c in cells(t) {
            c.store(random_bits(rng), Relaxed);
        }
    }

    /// `fill` for the model, whose fields are plain.
    fn fill_model(model: &mut DamageModel, rng: &mut Rng) {
        for word in crate::physics::store::words_of_mut(model) {
            *word = random_bits(rng);
        }
    }

    fn words<T>(t: &T) -> Vec<u32> {
        cells(t).iter().map(|c| c.load(Relaxed)).collect()
    }

    /// The car's dwords in the order of its walk, a flag's word as 0 or 1 (the results are
    /// hashed as the flags' truth: a flag word that came in as a random number is no result).
    fn car_words(car: &Car) -> Vec<u32> {
        use crate::test_support::plain_paths::{flat_bytes, flat_offset};
        let bytes = flat_bytes(car);
        let mut words: Vec<u32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| u32::from_le_bytes(*word))
            .collect();
        for (name, count) in crate::physics::car_offsets_1999::FLAG_FIELDS {
            let at = flat_offset(car, &format!(".{name}")).expect("a flag field") / 4;
            for word in &mut words[at..at + count] {
                *word = u32::from(*word != 0);
            }
        }
        words
    }

    /// `fill` for the car, one draw for each dword of its walk.
    fn fill_car(car: &mut Car, rng: &mut Rng) {
        let count = car_words(car).len();
        let mut bytes: Vec<u8> = (0..count)
            .flat_map(|_| random_bits(rng).to_le_bytes())
            .collect();
        // The two states a car holds as words only ever hold the words the game writes: who
        // drives (0, 1, 2) and the last gear change (0, 1, -1).
        for (name, words) in [
            ("driver_kind", [0, 1, 2]),
            ("gear_changed", [0, 1, u32::MAX]),
        ] {
            let at = crate::test_support::plain_paths::flat_offset(car, &format!(".{name}"))
                .expect("a state field");
            let drawn = u32::from_le_bytes(bytes[at..at + 4].try_into().expect("a word"));
            bytes[at..at + 4].copy_from_slice(&words[drawn as usize % 3].to_le_bytes());
        }
        crate::test_support::plain_paths::set_flat_bytes(car, &bytes);
    }

    /// A car, the model and the race work, each with its own state.
    pub struct State {
        pub car: Box<Car>,
        pub damage: Box<DamageModel>,
        pub work: Box<RaceWork>,
    }

    impl State {
        fn new() -> Self {
            State {
                car: Box::new(Car::new()),
                damage: Box::new(DamageModel::new()),
                work: Box::new(RaceWork::new()),
            }
        }

        fn words(&self) -> [Vec<u32>; 3] {
            [
                car_words(&self.car),
                crate::physics::store::words_of(&self.damage).to_vec(),
                words(&*self.work),
            ]
        }
    }

    /// `same_result` with 20,000 runs and a seed made of the name, against the hash frozen
    /// for the name. The name picks the cases, so it stays when the function it proves is
    /// renamed (a new name would need a new hash, which only the original's arithmetic can
    /// give).
    pub fn prove(name: &str, new: impl Fn(&mut State) + Sync) {
        let seed = rc2k_core::checksum::fnv1a(name.as_bytes());
        let digest = same_result(seed, 20_000, new);
        check_one("damage_model", name, digest, FROZEN);
    }

    /// Runs `new` on `runs` copies of one random state each and hashes every dword of the
    /// car, the model and the work afterwards (a NaN as one NaN: which NaN an operation
    /// gives is not fixed in Rust, and the comparison counted any NaN as any other).
    ///
    /// The runs are split over threads, each with its own state (the tests are bound by the
    /// processor). The cases are the ones a single thread made: every run's
    /// state is drawn from where the last run's draws ended, so the generator is first run
    /// through all the runs' draws (as many `random_bits` as the three records have cells)
    /// to find where each part's first run begins. Each part runs at the caller's x87
    /// control word, the one thread-local state the arithmetic reads, and hashes its runs
    /// one by one; the runs' hashes are hashed in order.
    pub fn same_result(seed: u64, runs: u32, new: impl Fn(&mut State) + Sync) -> Digest {
        // `fill`'s draws: one a cell.
        let draws_a_run =
            car_words(&Car::new()).len() + size_of::<DamageModel>() / 4 + size_of::<RaceWork>() / 4;
        let parts = std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .min(8) as u32;
        let per_part = runs.div_ceil(parts).max(1);
        let mut starts = Vec::new();
        let mut rng = Rng::new(seed);
        for run in 0..runs {
            if run % per_part == 0 {
                starts.push((run, rng.0));
            }
            for _ in 0..draws_a_run {
                random_bits(&mut rng);
            }
        }
        let control = crate::math::x87::control_word();
        let new = &new;
        let outcomes: Vec<std::thread::Result<Vec<u64>>> = std::thread::scope(|scope| {
            let parts: Vec<_> = starts
                .into_iter()
                .map(|(first, at)| {
                    scope.spawn(move || {
                        crate::math::x87::set_control_word(control);
                        let end = (first + per_part).min(runs);
                        same_result_part(Rng(at), first..end, new)
                    })
                })
                .collect();
            parts
                .into_iter()
                .map(std::thread::ScopedJoinHandle::join)
                .collect()
        });
        let mut digest = Digest::default();
        for outcome in outcomes {
            match outcome {
                Ok(hashes) => hashes.iter().for_each(|h| digest.bytes(&h.to_le_bytes())),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        digest
    }

    /// The runs `runs` of `same_result`, the first drawn from `rng`: each run's hash.
    fn same_result_part(
        mut rng: Rng,
        runs: std::ops::Range<u32>,
        new: &impl Fn(&mut State),
    ) -> Vec<u64> {
        let mut b = State::new();
        runs.map(|_| {
            fill_car(&mut b.car, &mut rng);
            fill_model(&mut b.damage, &mut rng);
            fill(&*b.work, &mut rng);
            new(&mut b);
            let mut digest = Digest::default();
            for block in b.words() {
                for word in block {
                    word.feed(&mut digest);
                }
            }
            digest.value()
        })
        .collect()
    }

    /// The proofs' hashes, frozen (`RC2K_FREEZE_OUT` to make them again). They hash the car's
    /// flags as 0 or 1 (`car_words`) and its two states as the words the game writes (`fill_car`); they
    /// were made by the arithmetic that took the flags and states as numbers, run through this same
    /// harness, so they stand for the original's results.
    const FROZEN: &[(&str, u64)] = &[
        ("damage_model::add_hit_to_gear_gauge", 0xf37102035116c517),
        ("damage_model::add_product", 0x75dd920a42559f63),
        ("damage_model::add_rate_to_clutch", 0xdfd198149e8fbc83),
        ("damage_model::add_rate_to_gauge", 0x32b6ba36ec78e343),
        ("damage_model::add_scaled_triple", 0xa7dc2a12ffae7398),
        ("damage_model::add_triple_product", 0xa36d07c21177730d),
        ("damage_model::add_wear", 0xcf94b31095990c8a),
        (
            "damage_model::add_wear into another cell",
            0xce89921c847ec168,
        ),
        ("damage_model::blend_wear_figures", 0xc6d7a69fd72c358e),
        ("damage_model::blend_wheel_loads", 0xa90f12cb93a8cf0a),
        (
            "damage_model::blend_wheel_loads at rest",
            0x37412d8bdb349b8a,
        ),
        ("damage_model::brake_share_step", 0xf9135e549f6f1931),
        ("damage_model::brake_wear_step", 0x4c750afbb4fe1456),
        ("damage_model::drive_a_slip_step", 0x9ccc1dd70fd54088),
        ("damage_model::drive_extrapolation_step", 0xffbd250d736bdc07),
        (
            "damage_model::drive_extrapolation_step with a separate carried figure",
            0xd76af1b40995a858,
        ),
        ("damage_model::engine_damage_carry", 0x5a6601bef7521322),
        ("damage_model::engine_over_limit", 0x99625fcac160b692),
        ("damage_model::engine_speed_share_step", 0xd8153cc42c2673cd),
        ("damage_model::fail_wheel", 0x5aa3ceb8fde1089d),
        ("damage_model::finish_shares", 0x1d53658dd22d1805),
        ("damage_model::gauge_totals", 0xa4cbcea1c9f4d85b),
        ("damage_model::gear_wear_from_speed", 0xab977aa75eb5180e),
        ("damage_model::hit_figures", 0x32b1035565489a89),
        ("damage_model::hit_size_and_dive", 0xd449df46a3a5e4d5),
        ("damage_model::lerp_gap", 0x1f590f56027dffd3),
        ("damage_model::means_and_engine_speed", 0xae7e89da147640f7),
        ("damage_model::part_hit_figures", 0x6fe6c0ddd3fb74fb),
        ("damage_model::scale_car_figures", 0xdf5d855aa2d8e3e2),
        ("damage_model::scale_hit_size", 0x375447721cabc0c4),
        ("damage_model::scale_part_hit_figures", 0x2ce8bde996a5442f),
        ("damage_model::speed_share_step", 0x616667bf635d1479),
        ("damage_model::square_dive", 0x5b6a47d03c3d576b),
        ("damage_model::square_into", 0x3ab66fe9c0a3f8cf),
        ("damage_model::square_into another cell", 0xf29e0f9c3c8f9068),
        ("damage_model::subtract_rate", 0x6fd919b88b0919f2),
        ("damage_model::subtract_wear", 0x4baccd97efb57b1d),
        ("damage_model::the touch-down load", 0x2d349b6712c78111),
        (
            "damage_model::wheel_ride_height_from_share",
            0xe1f027484675fc1a,
        ),
        (
            "damage_model::wheel_stiffness_from_share",
            0x113ca2eb8348c703,
        ),
    ];
}
