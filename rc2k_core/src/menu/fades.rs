//! The inspection's fades: the see-through of the fade's quad by the time gone. The fade lasts
//! `LENGTH` ms, cut in a hundred steps; the see-through goes from 0 up to the full one in, or
//! from it down out, a hundredth of it a step.

use crate::screens::panels::FULL_SEE;

/// How long a fade lasts, in ms.
pub const LENGTH: u32 = 0x1F4;

/// The steps of a fade.
pub const STEPS: u32 = 100;

/// How long one step lasts, in ms.
const STEP_MS: u32 = LENGTH / STEPS;

/// A fade out with no time gone: the original divides by 0 (fatal error 0x80701010).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DivideByZero;

/// The see-through a fade starts at.
pub fn first_see(out: bool) -> u32 {
    if out { FULL_SEE } else { 0 }
}

/// The step at `gone` ms: the see-through to write, or none (on the way in with no time
/// gone, or while a hundredth of the full one is still 0).
pub fn step(gone: u32, out: bool) -> Result<Option<u32>, DivideByZero> {
    if gone == 0 {
        return if out { Err(DivideByZero) } else { Ok(None) };
    }
    // How many hundredths of the length have gone.
    let share = gone / STEP_MS;
    let scaled = share.wrapping_mul(FULL_SEE);
    if out {
        // The full one less the share of it; a share of 0 makes it 1.
        Ok(Some(if scaled == 0 {
            1
        } else {
            FULL_SEE.wrapping_sub(scaled / STEPS)
        }))
    } else {
        Ok((scaled != 0).then_some(scaled / STEPS))
    }
}

/// The fade is over once the time gone reaches the length (signed).
pub fn over(gone: u32) -> bool {
    gone as i32 >= LENGTH as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps() {
        assert_eq!(first_see(true), FULL_SEE);
        assert_eq!(first_see(false), 0);
        assert_eq!(step(0, false), Ok(None));
        assert_eq!(step(0, true), Err(DivideByZero));
        // in: 370 ms of 500: 74 hundredths of the full one.
        assert_eq!(step(370, false), Ok(Some(74 * FULL_SEE / 100)));
        // in, under a step: nothing written.
        assert_eq!(step(4, false), Ok(None));
        // out: the full one less the share; a share of 0 makes it 1.
        assert_eq!(step(370, true), Ok(Some(FULL_SEE - 74 * FULL_SEE / 100)));
        assert_eq!(step(4, true), Ok(Some(1)));
        assert!(over(LENGTH) && !over(LENGTH - 1) && !over(0x8000_0000));
    }
}
