//! The game-wide interface host: the one `InterfaceHost` of the session, the mods' programs put
//! into it when the mods in force change, the developer watch (`--mod-dev`), and the notices it
//! raises, shown over the race while they are fresh.

use super::interface::{CallResult, EventCall, InterfaceHost, OverlayResult, Spec, Status};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

static HOST: Mutex<Option<InterfaceHost>> = Mutex::new(None);
static WATCH: AtomicBool = AtomicBool::new(false);
/// How many times the mods' programs were put again (a new mod set, or the mods read again).
static RELOADS: AtomicU64 = AtomicU64::new(0);

/// How long a notice stays on the screen.
const SHOWN: Duration = Duration::from_secs(8);
/// The most characters of a line of a notice (the race's notice font is wide).
const LINE_CHARS: usize = 44;
/// The most lines a notice is drawn in; the rest is in the log.
const MOST_LINES: usize = 4;
/// Where the first line's letters' top lies (800 x 600 layout units), and the next lines' steps.
const TOP: i32 = 90;
const LINE_STEP: i32 = 30;

struct Shown {
    lines: Vec<Vec<u8>>,
    since: Option<Instant>,
}

static NOTICES: Mutex<VecDeque<Shown>> = Mutex::new(VecDeque::new());

fn host() -> MutexGuard<'static, Option<InterfaceHost>> {
    HOST.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `f` with the session's interface host, made on first use.
pub(crate) fn with<T>(f: impl FnOnce(&mut InterfaceHost) -> T) -> T {
    let mut guard = host();
    let host =
        guard.get_or_insert_with(|| InterfaceHost::new(crate::programs::runtime::standard()));
    f(host)
}

/// Calls the mod's handler of `call.event` (`InterfaceHost::call`), the game's content read for
/// the program when its instance is made.
pub(crate) fn call(
    o: crate::owners::Owners<'static>,
    mod_id: &str,
    call: &EventCall<'_>,
) -> CallResult {
    // The game's tables are copied before the program may ask for them (not for each frame's HUD
    // piece, which is no menu).
    if call.event != rc2k_program::event::Event::HudFrame {
        crate::programs::game_tables::refresh(o);
    }
    with(|host| {
        host.call(mod_id, call, &mut |id| {
            crate::programs::answers::take(o, id)
        })
    })
}

/// What the mod's HUD piece `piece` asked to be told of (`InterfaceHost::piece_inputs`), the
/// program made first if it was waiting.
pub(crate) fn piece_inputs(
    o: crate::owners::Owners<'static>,
    mod_id: &str,
    piece: &str,
) -> Option<rc2k_program::hud::HudInputs> {
    with(|host| {
        host.piece_inputs(mod_id, piece, &mut |id| {
            crate::programs::answers::take(o, id)
        })
    })
}

/// The pictures the mod's running program made; none when it is not running.
pub(crate) fn pictures(mod_id: &str) -> Option<rc2k_core::programs::pictures::SharedPictures> {
    host().as_ref().and_then(|h| h.pictures(mod_id))
}

/// Whether the mod's program's last HUD call is left out of the average of its HUD time: it ran
/// on its reserve of instructions, or it was abandoned.
pub(crate) fn hud_call_uncounted(mod_id: &str) -> bool {
    host()
        .as_ref()
        .is_some_and(|h| h.hud_call_uncounted(mod_id))
}

/// Starts the mod's interface program now, as its first call would (a check of the mod): how it
/// stands after, or none for a mod with no interface program in force.
pub(crate) fn start_now(o: crate::owners::Owners<'static>, mod_id: &str) -> Option<Status> {
    crate::programs::game_tables::refresh(o);
    with(|host| host.start_now(mod_id, &mut |id| crate::programs::answers::take(o, id)))
}

/// The editor modes of every mod that registered some, with the mod's id.
pub(crate) fn editor_modes(
    o: crate::owners::Owners<'static>,
) -> Vec<(String, rc2k_program::editor::mode::ModeSpec)> {
    with(|host| {
        let mut sources = |id: &str| crate::programs::answers::take(o, id);
        let mods = host.mods_with_modes(&mut sources);
        mods.into_iter()
            .flat_map(|id| {
                host.editor_modes(&id, &mut sources)
                    .into_iter()
                    .map(move |mode| (id.clone(), mode))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// The editor modes of the mod `mod_id`, its program started first if it was waiting; none when it
/// has no interface program or it is off.
pub(crate) fn mod_editor_modes(
    o: crate::owners::Owners<'static>,
    mod_id: &str,
) -> Vec<rc2k_program::editor::mode::ModeSpec> {
    with(|host| host.editor_modes(mod_id, &mut |id| crate::programs::answers::take(o, id)))
}

/// The editor modes of the mod `mod_id` when its program runs; `None` while it waits or is off.
pub(crate) fn running_mod_editor_modes(
    mod_id: &str,
) -> Option<Vec<rc2k_program::editor::mode::ModeSpec>> {
    with(|host| host.running_editor_modes(mod_id))
}

/// Calls the mod's editor handler for an overlay's drawing (`InterfaceHost::call_overlay`).
#[cfg_attr(
    not(debug_ui),
    allow(
        dead_code,
        reason = "only the editor, which builds with the debug UI, uses it"
    )
)]
pub(crate) fn call_overlay(
    o: crate::owners::Owners<'static>,
    mod_id: &str,
    handler: u32,
    input: &rc2k_program::editor::overlay3::OverlayIn,
    snapshot: std::sync::Arc<rc2k_core::programs::editor::queries::EditorSnapshot>,
) -> OverlayResult {
    with(|host| {
        host.call_overlay(mod_id, handler, input, snapshot, &mut |id| {
            crate::programs::answers::take(o, id)
        })
    })
}

/// Calls the mod's editor handler for any editor event (`InterfaceHost::call_editor`).
#[cfg_attr(
    not(debug_ui),
    allow(
        dead_code,
        reason = "only the editor, which builds with the debug UI, uses it"
    )
)]
pub(crate) fn call_editor<T>(
    o: crate::owners::Owners<'static>,
    mod_id: &str,
    handler: u32,
    event: rc2k_program::editor::event::EditorEvent,
    call: &rc2k_program::editor::calls::EditorCallIn,
    snapshot: std::sync::Arc<rc2k_core::programs::editor::queries::EditorSnapshot>,
    decode: impl FnOnce(&[u8]) -> Result<T, String>,
) -> crate::programs::interface::EditorCall<T> {
    with(|host| {
        host.call_editor(
            mod_id,
            handler,
            event,
            call,
            snapshot,
            &mut |id| crate::programs::answers::take(o, id),
            decode,
        )
    })
}

/// The name of the mod, for what the editor shows of its modes.
#[cfg_attr(
    not(debug_ui),
    allow(
        dead_code,
        reason = "only the editor, which builds with the debug UI, uses it"
    )
)]
pub(crate) fn mod_name(mod_id: &str) -> Option<String> {
    host().as_ref().and_then(|h| h.mod_name(mod_id))
}

/// Whether the mod has an interface program.
pub(crate) fn has_interface(mod_id: &str) -> bool {
    host().as_ref().is_some_and(|h| h.has_program(mod_id))
}

/// Whether the mod's HUD piece `piece` is gone: its program stopped or the piece was switched off.
/// A piece that is gone draws nothing, so it replaces nothing of the game's.
pub(crate) fn piece_is_gone(mod_id: &str, piece: &str) -> bool {
    host().as_ref().is_some_and(|h| {
        matches!(h.status(mod_id), Some(Status::Stopped(_))) || h.piece_is_off(mod_id, piece)
    })
}

/// Stops the mod's program for an answer the game cannot do (see `InterfaceHost::refuse`).
pub(crate) fn refuse(mod_id: &str, why: &str) {
    if let Some(host) = host().as_mut() {
        host.refuse(mod_id, why);
    }
}

/// The mods in force changed or were read again: `specs` are the programs now.
pub(crate) fn reload(specs: Vec<Spec>) {
    RELOADS.fetch_add(1, Ordering::Relaxed);
    // Nothing to make when there never was a program.
    if specs.is_empty() && host().is_none() {
        return;
    }
    with(|host| host.reload(specs));
}

/// Changes whenever the mods' programs were put again: what was made for the programs before (a
/// HUD piece's last list) is old.
pub(crate) fn generation() -> u64 {
    RELOADS.load(Ordering::Relaxed)
}

/// A notice for the player, shown over the race like the host's own, and in the log.
pub(crate) fn notice(text: &str) {
    crate::program_log::log(&format!("mods: notice: {text}"));
    NOTICES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push_back(Shown {
            lines: wrap(text),
            since: None,
        });
}

/// The player read the mods again: a program that was stopped is made again at its next call.
pub(crate) fn retry_stopped() {
    if let Some(host) = host().as_mut() {
        host.retry_stopped();
    }
}

/// Writes the programs' stores that are behind their files (the game ends).
pub fn flush_stores() {
    if let Some(host) = host().as_mut() {
        host.flush_stores();
    }
}

/// Whether the program files are watched (`--mod-dev`).
pub fn set_watching(on: bool) {
    WATCH.store(on, Ordering::Relaxed);
}

/// What the mods page says of the mod's program: none when it has no interface program.
pub(crate) fn status_text(mod_id: &str) -> Option<String> {
    let guard = host();
    let host = guard.as_ref()?;
    Some(match host.status(mod_id)? {
        Status::Waiting | Status::Running => {
            let off = host.pieces_off(mod_id);
            if off.is_empty() {
                "interface".to_owned()
            } else {
                format!("interface; {}", off.join("; "))
            }
        }
        Status::Stopped(why) => format!("interface, stopped: {why}"),
    })
}

/// Once a frame, anywhere the frame is shown: the watched files are looked at, and the notices the
/// host raised are put in line to be shown.
pub fn frame() {
    let now = Instant::now();
    let notices = {
        let mut guard = host();
        let Some(host) = guard.as_mut() else {
            return;
        };
        if WATCH.load(Ordering::Relaxed) {
            host.poll_files(now);
        }
        host.save_due();
        host.take_notices()
    };
    if notices.is_empty() {
        return;
    }
    let mut queue = NOTICES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for text in notices {
        queue.push_back(Shown {
            lines: wrap(&text),
            since: None,
        });
    }
}

/// `text` in lines of at most `LINE_CHARS` characters, broken at spaces, as the race's notice font
/// has it: capitals, ASCII (any other character is a `?`), at most `MOST_LINES` lines.
fn wrap(text: &str) -> Vec<Vec<u8>> {
    let plain: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c.to_ascii_uppercase()
            } else {
                '?'
            }
        })
        .collect();
    let mut lines: Vec<String> = Vec::new();
    for word in plain.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.len() + 1 + word.len() <= LINE_CHARS => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.chars().take(LINE_CHARS).collect()),
        }
    }
    lines.truncate(MOST_LINES);
    lines.into_iter().map(String::into_bytes).collect()
}

/// The first notice in line, drawn on the race's frame (the surface locked) until its time is up.
pub fn draw(o: crate::owners::Owners<'static>) {
    let now = Instant::now();
    let lines = {
        let mut queue = NOTICES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            let Some(first) = queue.front_mut() else {
                return;
            };
            let since = *first.since.get_or_insert(now);
            if now.duration_since(since) >= SHOWN {
                queue.pop_front();
                continue;
            }
            break first.lines.clone();
        }
    };
    for (n, line) in lines.iter().enumerate() {
        crate::gfx::notice_text::draw(o, line, TOP + LINE_STEP * n as i32, 255);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_is_wrapped_in_capitals_and_cut_to_its_lines() {
        let lines = wrap(
            "The mod Night's program stopped: its hud.frame took too long. It stays off until the mods are read again.",
        );
        assert!(lines.len() <= MOST_LINES);
        assert!(lines.iter().all(|l| l.len() <= LINE_CHARS && !l.is_empty()));
        assert_eq!(lines[0], b"THE MOD NIGHT'S PROGRAM STOPPED: ITS");
        assert_eq!(wrap("caf\u{e9}"), [b"CAF?".to_vec()]);
        assert_eq!(wrap(&"x".repeat(100)), [vec![b'X'; LINE_CHARS]]);
        assert!(wrap("  ").is_empty());
        assert!(wrap(&"word ".repeat(200)).len() == MOST_LINES);
    }
}
