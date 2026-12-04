//! What the platform's code asks of the program above it, without naming that code: the program
//! registers its handlers once at its start (`set_handlers`), and the threads', the system's and
//! the services' code calls them through here. They end the program, report a fault, and stand in
//! for the test driver's clock, display and sound. Before any registration (a unit test, a thread
//! started in a library's own use) the program ends plainly and the real clock and display
//! answer.

use rc2k_base::errors::Refused;
use std::sync::OnceLock;
use std::time::Duration;

/// What the program does where the platform cannot go on, and its answers where the test driver
/// can stand in for the system.
#[derive(Clone, Copy)]
pub struct Handlers {
    /// Ends the program with the reason and the exit code.
    pub finish: fn(&str, u32) -> !,
    /// Reports an access violation and ends the program: the faulting instruction's address, the
    /// address read or written, whether it was a write, and the stack pointer.
    pub report_fault: fn(usize, usize, bool, usize) -> !,
    /// Ends the program because the platform function (the name given) refused a call it has
    /// nowhere to hand on to.
    pub refuse: fn(&str, Refused) -> !,
    /// The display's refreshes a second as the program takes them, from what the display
    /// reported (`None`: not known).
    pub refresh_rate: fn(Option<f64>) -> Option<f64>,
    /// How many times faster than the wall clock the game's clock runs (1: the same speed).
    pub speed: fn() -> u32,
    /// A span of the wall clock in the game's milliseconds.
    pub scaled_millis: fn(Duration) -> u128,
    /// The samples about to go to the sound device.
    pub note_sound_peak: fn(&[i16]),
    /// The joysticks have started.
    pub stick_at_start: fn(),
}

static HANDLERS: OnceLock<Handlers> = OnceLock::new();

/// Registers the program's handlers, once, at its start.
pub fn set_handlers(handlers: Handlers) {
    let _ = HANDLERS.set(handlers);
}

/// Ends the program with `why` and the exit `code`.
pub fn finish(why: &str, code: u32) -> ! {
    match HANDLERS.get() {
        Some(handlers) => (handlers.finish)(why, code),
        None => {
            eprintln!("rc2k: ending: {why}");
            std::process::exit(code as i32)
        }
    }
}

/// Reports an access violation, from the system's fault handler, and ends the program.
pub fn report_fault(host: usize, data: usize, write: bool, sp: usize) -> ! {
    match HANDLERS.get() {
        Some(handlers) => (handlers.report_fault)(host, data, write, sp),
        None => std::process::abort(),
    }
}

/// Ends the program because the platform function `name` refused a call (`BadInput`, a fatal
/// error ...) it has nowhere to hand on to.
pub fn refuse(name: &str, reason: impl Into<Refused>) -> ! {
    let reason = reason.into();
    match HANDLERS.get() {
        Some(handlers) => (handlers.refuse)(name, reason),
        None => panic!("{name}: refused: {reason:?}"),
    }
}

/// The display's refreshes a second as the program takes them: what `real` says, unless a
/// scripted run stands in a rate.
pub fn refresh_rate(real: Option<f64>) -> Option<f64> {
    HANDLERS
        .get()
        .map_or(real, |handlers| (handlers.refresh_rate)(real))
}

/// How many times faster than the wall clock the game's clock runs.
pub fn speed() -> u32 {
    HANDLERS.get().map_or(1, |handlers| (handlers.speed)())
}

/// `elapsed` of the wall clock in the game's milliseconds.
pub fn scaled_millis(elapsed: Duration) -> u128 {
    HANDLERS.get().map_or_else(
        || elapsed.as_millis(),
        |handlers| (handlers.scaled_millis)(elapsed),
    )
}

/// Tells the program the samples about to go to the sound device.
pub fn note_sound_peak(pcm: &[i16]) {
    if let Some(handlers) = HANDLERS.get() {
        (handlers.note_sound_peak)(pcm);
    }
}

/// Tells the program the joysticks have started.
pub fn stick_at_start() {
    if let Some(handlers) = HANDLERS.get() {
        (handlers.stick_at_start)();
    }
}
