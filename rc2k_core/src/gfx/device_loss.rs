//! The loss of the graphics device while the game runs (the driver was reset or updated, the
//! card went away): how it is told from any other failure, and how often the game makes its
//! renderer again before it ends.

/// What the Vulkan driver's error is called in SDL's texts for a device that is lost. Everything
/// made on such a device is dead; only a new device draws again.
const LOST: &str = "VK_ERROR_DEVICE_LOST";

/// Whether SDL's text for a failed call says that the device is lost.
pub fn is_loss(error: &str) -> bool {
    error.contains(LOST)
}

/// How long after a loss another one ends the game (ms): a card that fails again so soon has
/// not recovered, and making the renderer again would only go round.
pub const AGAIN_WITHIN_MS: u64 = 60_000;

/// What to do about a loss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The renderer is made again.
    Remake,
    /// The game ends with the reason.
    End,
}

/// The losses of a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Losses {
    last_ms: Option<u64>,
}

impl Losses {
    pub const fn new() -> Self {
        Self { last_ms: None }
    }

    /// A loss at `now_ms` (any clock that only goes forward).
    pub fn note(&mut self, now_ms: u64) -> Answer {
        let again = self
            .last_ms
            .is_some_and(|last| now_ms.saturating_sub(last) < AGAIN_WITHIN_MS);
        self.last_ms = Some(now_ms);
        if again { Answer::End } else { Answer::Remake }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_device_is_told_from_other_failures() {
        assert!(is_loss("vkQueueSubmit VK_ERROR_DEVICE_LOST"));
        assert!(!is_loss("vkCreateImage VK_ERROR_OUT_OF_DEVICE_MEMORY"));
        assert!(!is_loss("vkQueuePresentKHR VK_ERROR_SURFACE_LOST_KHR"));
        assert!(!is_loss(""));
    }

    #[test]
    fn the_renderer_is_made_again_once_in_a_short_time() {
        let mut losses = Losses::new();
        assert_eq!(losses.note(5), Answer::Remake);
        assert_eq!(losses.note(5 + AGAIN_WITHIN_MS - 1), Answer::End);
        let mut losses = Losses::new();
        assert_eq!(losses.note(0), Answer::Remake);
        assert_eq!(losses.note(AGAIN_WITHIN_MS), Answer::Remake);
        assert_eq!(losses.note(AGAIN_WITHIN_MS + 1), Answer::End);
    }
}
