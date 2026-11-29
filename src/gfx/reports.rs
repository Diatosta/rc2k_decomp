//! The 3D reports switch (`reports.on`): Direct3D's and DirectDraw's failures are fatal while it is
//! on; the film player, the mode trial and the texture allocation turn it off around calls that
//! may fail (`Reports::silenced`).

use std::cell::Cell;

pub struct Reports {
    /// Direct3D's errors are reported (fatal).
    on: Cell<bool>,
}

impl Reports {
    pub const fn new() -> Self {
        Reports {
            on: Cell::new(true),
        }
    }

    /// Whether a failure is fatal now.
    pub fn are_on(&self) -> bool {
        self.on.get()
    }

    /// Runs `work` with the reports off and puts the switch back as it was after it.
    pub fn silenced<T>(&self, work: impl FnOnce() -> T) -> T {
        let was = self.on.replace(false);
        let result = work();
        self.on.set(was);
        result
    }
}
