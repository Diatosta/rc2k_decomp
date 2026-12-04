//! What the processor is and has, and its clock.
//!
//! The family is 3 when the flags' AC bit cannot be changed, 4 when the ID bit cannot (or
//! `cpuid` has no leaf 1), else `cpuid`'s; leaf 1 says which of the FPU, time-stamp counter,
//! CMOV, MMX and SSE are there, and an AMD's leaf 0x80000001 3DNow!. Without `cpuid` the FPU
//! is looked for by its words after `fninit`. Each found feature is set to 1; nothing is
//! cleared. (The original also timed the clock in MHz for 250 ms at every start; nothing needs
//! it: the frame rate is measured with a clock of its own.)

/// The flags' alignment check bit and ID bit.
pub(crate) const AC_FLAG: u32 = 0x4_0000;
pub(crate) const ID_FLAG: u32 = 0x20_0000;
/// The vendors' texts as `cpuid` 0's second, fourth and third result words.
pub(crate) const AMD: [u32; 3] = [0x6874_7541, 0x6974_6E65, 0x444D_4163];
pub(crate) const CYRIX: [u32; 3] = [0x6972_7943, 0x736E_4978, 0x6461_6574];
/// The first extended `cpuid` leaf (which also answers the highest extended leaf) and the one
/// after it, whose fourth result word holds the extended features.
const EXTENDED_FIRST: u32 = 0x8000_0000;
const EXTENDED_FEATURES: u32 = 0x8000_0001;
/// The bits of leaf 1's features (the fourth result word); `FEATURE_3DNOW` is the extended leaf's.
const FEATURE_FPU: u32 = 1 << 0;
const FEATURE_TSC: u32 = 1 << 4;
const FEATURE_CMOV: u32 = 1 << 15;
const FEATURE_MMX: u32 = 1 << 23;
const FEATURE_SSE: u32 = 1 << 25;
const FEATURE_3DNOW: u32 = 1 << 31;
/// Where the family sits in leaf 1's signature, and its width mask.
const FAMILY_SHIFT: u32 = 8;
const FAMILY_MASK: u32 = 0xF;
/// An FPU after reset has the control word's reserved bits clear and the exception masks and
/// precision set: these bits, and what they read.
const FPU_CONTROL_MASK: u16 = 0x103F;
const FPU_CONTROL_RESET: u16 = 0x3F;

/// What the processor answers (the platform's, or a test's).
pub trait Processor {
    /// Whether toggling `bit` in the flags changes them.
    fn flag_toggles(&self, bit: u32) -> bool;
    /// The four result words of `cpuid` leaf `leaf`.
    fn cpuid(&self, leaf: u32) -> (u32, u32, u32, u32);
    /// The status word after `fninit` (0x5A5A there before) and the control word.
    fn fpu_words(&self) -> (u16, u16);
}

/// The game's variables the test writes and reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Var {
    Family,
    /// Leaf 1's first result word.
    Signature,
    /// The vendor's text, dword 0 .. 2.
    Vendor(usize),
    HasFpu,
    HasTsc,
    HasCmov,
    HasMmx,
    HasSse,
    Has3dNow,
    /// Where the exception filter goes on (0 after each instruction tried).
    Resume,
    /// A scratch word the FPU's words go through (a word, not a dword).
    FpuWord,
}

/// The test: `put` writes a variable, `get` reads one back.
pub fn detect(p: &dyn Processor, put: &mut dyn FnMut(Var, u32), get: &dyn Fn(Var) -> u32) {
    if !detect_cpuid(p, put, get) {
        detect_fpu(p, put);
    }
}

/// The FPU test (no `cpuid`).
fn detect_fpu(p: &dyn Processor, put: &mut dyn FnMut(Var, u32)) {
    let (status, control) = p.fpu_words();
    put(Var::FpuWord, status as u32);
    if status as u8 != 0 {
        return;
    }
    put(Var::FpuWord, control as u32);
    if control & FPU_CONTROL_MASK == FPU_CONTROL_RESET {
        put(Var::HasFpu, 1);
    }
}

/// `cpuid` and what follows from it; false where the FPU test is needed instead.
fn detect_cpuid(
    p: &dyn Processor,
    put: &mut dyn FnMut(Var, u32),
    get: &dyn Fn(Var) -> u32,
) -> bool {
    put(Var::Family, 3);
    if !p.flag_toggles(AC_FLAG) {
        return false;
    }
    put(Var::Family, 4);
    if !p.flag_toggles(ID_FLAG) {
        return false;
    }
    let (highest, b, c, d) = p.cpuid(0);
    if highest < 1 {
        return false;
    }
    put(Var::Vendor(0), b);
    put(Var::Vendor(1), d);
    put(Var::Vendor(2), c);
    let (signature, _, _, features) = p.cpuid(1);
    put(Var::Signature, signature);
    put(Var::Family, (signature >> FAMILY_SHIFT) & FAMILY_MASK);
    // Each feature, with whether its instruction is tried (the filter's place 0 after it).
    for (bit, var, tried) in [
        (FEATURE_FPU, Var::HasFpu, false),
        (FEATURE_TSC, Var::HasTsc, true),
        (FEATURE_CMOV, Var::HasCmov, false),
        (FEATURE_MMX, Var::HasMmx, true),
        (FEATURE_SSE, Var::HasSse, true),
    ] {
        if features & bit != 0 {
            if tried {
                put(Var::Resume, 0);
            }
            put(var, 1);
        }
    }
    let vendor = [0, 1, 2].map(|n| get(Var::Vendor(n)));
    if vendor == AMD
        && p.cpuid(EXTENDED_FIRST).0 != 0
        && p.cpuid(EXTENDED_FEATURES).3 & FEATURE_3DNOW != 0
    {
        put(Var::Has3dNow, 1);
    }
    // "CyrixInstead": asked, nothing kept.
    if vendor == CYRIX && p.cpuid(EXTENDED_FIRST).0 > EXTENDED_FIRST {
        let _ = p.cpuid(EXTENDED_FEATURES);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Fake {
        toggles: [bool; 2],
        leaves: HashMap<u32, (u32, u32, u32, u32)>,
        fpu: (u16, u16),
    }

    impl Processor for Fake {
        fn flag_toggles(&self, bit: u32) -> bool {
            self.toggles[(bit == ID_FLAG) as usize]
        }
        fn cpuid(&self, leaf: u32) -> (u32, u32, u32, u32) {
            self.leaves.get(&leaf).copied().unwrap_or_default()
        }
        fn fpu_words(&self) -> (u16, u16) {
            self.fpu
        }
    }

    fn run(f: &Fake) -> Vec<(Var, u32)> {
        let vars = std::cell::RefCell::new(Vec::new());
        detect(f, &mut |v, x| vars.borrow_mut().push((v, x)), &|v| {
            vars.borrow()
                .iter()
                .rev()
                .find(|w| w.0 == v)
                .map_or(0, |w| w.1)
        });
        vars.into_inner()
    }

    #[test]
    fn amd_with_everything() {
        let mut leaves = HashMap::new();
        leaves.insert(0, (1, AMD[0], AMD[2], AMD[1]));
        let everything = FEATURE_FPU | FEATURE_TSC | FEATURE_CMOV | FEATURE_MMX | FEATURE_SSE;
        leaves.insert(1, (0x0000_0612, 0, 0, everything));
        leaves.insert(EXTENDED_FIRST, (EXTENDED_FEATURES, 0, 0, 0));
        leaves.insert(EXTENDED_FEATURES, (0, 0, 0, FEATURE_3DNOW));
        let f = Fake {
            toggles: [true, true],
            leaves,
            fpu: (0, 0),
        };
        let vars = run(&f);
        assert!(vars.contains(&(Var::Family, 6)));
        assert!(vars.contains(&(Var::Has3dNow, 1)));
        assert!(vars.contains(&(Var::HasSse, 1)));
    }

    #[test]
    fn no_cpuid() {
        let f = Fake {
            toggles: [false, false],
            leaves: HashMap::new(),
            fpu: (0, 0x37F),
        };
        let vars = run(&f);
        assert_eq!(
            vars,
            [
                (Var::Family, 3),
                (Var::FpuWord, 0),
                (Var::FpuWord, 0x37F),
                (Var::HasFpu, 1)
            ]
        );
        let f = Fake {
            fpu: (0x5A5A, 0),
            toggles: [true, false],
            ..f
        };
        assert_eq!(
            run(&f),
            [(Var::Family, 3), (Var::Family, 4), (Var::FpuWord, 0x5A5A)]
        );
    }
}
