//! The host of the interface kind of program (menus, pages, the HUD): one persistent instance per
//! mod, made when it is first needed and dropped with the mod set, and the calls made on it.
//!
//! An interface program never runs in a race's own step: the game calls it for an event it
//! registered, each call with its own allowance of instructions, clock and output
//! (`rc2k_core::programs::interface::calls`). What it answers is checked whole before the game
//! looks at it (`interface::reply`). A program whose menu, page or race call fails in any way,
//! that registers something wrong or does not start is *stopped*: its mod's programs are off until
//! the mods are read again, and a notice names the mod. Nothing takes its place. A call of a piece
//! (a HUD piece, a handler of an editor mode) that fails counts against that piece alone, which is
//! *switched off* when it fails too often or traps (`rc2k_core::programs::pieces`); the rest of
//! the program goes on.
//!
//! A developer can have the program files watched (`Watch`): a changed file drops the instance
//! (its memory is lost, its store is not), and the next call makes it again from the new file, so
//! a build that fails shows its own notice.

use super::runtime::{Limits, ProgramError, ProgramInstance, ProgramRuntime};
use super::store_file::StoreFile;
use rc2k_core::content::registry::CONTENT_VERSION;
use rc2k_core::programs::answers::{QueryService, Sources};
use rc2k_core::programs::control::Control;
use rc2k_core::programs::editor::overlay3::{Overlay3, decode_overlay};
use rc2k_core::programs::editor::queries::{EditorQueries, EditorQueryHandle, EditorSnapshot};
use rc2k_core::programs::editor::registration::decode_modes;
use rc2k_core::programs::host::{Files, Host, LogLine};
use rc2k_core::programs::interface::calls::{INIT_LIMITS, MEMORY_BYTES, Outcome, limits_of};
use rc2k_core::programs::interface::hud_words::HudWords;
use rc2k_core::programs::interface::registration::{
    Registered, decode_changed_registrations, decode_registrations,
};
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext, decode_reply, resolve_texts};
use rc2k_core::programs::key::{Digest, ModuleHash};
use rc2k_core::programs::limits::{MAX_LOG_LINE_BYTES, MAX_LOG_LINES};
use rc2k_core::programs::pictures::SharedPictures;
use rc2k_core::programs::pieces::{FailureWindow, HudPiece, PieceVerdict, Ran};
use rc2k_core::programs::save_pace::SavePace;
use rc2k_core::programs::store::{Claim, SharedStore};
use rc2k_program::api::{API_VERSION, log_level};
use rc2k_program::editor::calls::EditorCallIn;
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::editor::mode::ModeSpec;
use rc2k_program::editor::overlay3::OverlayIn;
use rc2k_program::event::Event;
use rc2k_program::hud::HudInputs;
use rc2k_program::kind::Kind;
use rc2k_program::limits::HUD_FUEL_PER_CALL;
use rc2k_program::registration::{InitIn, Param};
use rc2k_program::wire::Out;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// The long HUD calls of one run of a program the log is told of (a program whose every call is
/// long would fill it).
const MOST_LONG_CALLS_SAID: u8 = 8;
/// How often the watched files are looked at.
const WATCH_EVERY: Duration = Duration::from_secs(1);
/// The most notices waiting to be shown; older ones are dropped (they are in the log).
const MOST_NOTICES: usize = 8;
/// The log lines of one mod's program the game keeps for the whole session (the rest are counted).
const SESSION_LOG_LINES: u32 = MAX_LOG_LINES;

/// How the reason begins when a program's list of handlers is refused, at its start or later.
const NOT_TAKEN: &str = "it registered what the game does not take";

/// Reads a program's module.
pub(crate) type Loader = Box<dyn Fn() -> Result<Vec<u8>, String> + Send>;

/// Takes what a mod's program's queries are answered from (the game's tables, read when its
/// instance is made, by whoever calls it: they are the game thread's).
pub(crate) type SourcesMaker<'a> = &'a mut dyn FnMut(&str) -> Result<Arc<Sources>, String>;

/// What the game knows of one mod's interface program before it runs.
pub(crate) struct Spec {
    pub mod_id: String,
    /// The mod's name, for the notices.
    pub mod_name: String,
    /// The module's file in the mod, for the log.
    pub file: String,
    /// The API version the manifest says the module was built for.
    pub api: u32,
    /// The hash the module was accepted with: what the file read must be.
    pub hash: ModuleHash,
    pub load: Loader,
    /// Which mods and values were in force when this was made: an instance is kept through a new
    /// reading of the mods only when the module and this are the same (its queries were answered
    /// from that world).
    pub world: u64,
    /// Where its reads come from.
    pub files: Box<dyn Fn() -> Box<dyn Files> + Send>,
    /// The file to watch for changes (a developer's reload), if it is a plain file.
    pub watch: Option<PathBuf>,
    /// The HUD pieces the mod's manifest lists: the program registers a `hud.frame` handler for
    /// each of these and for no other.
    pub pieces: Vec<String>,
    /// Where the program's own store is kept (none: the program has no store).
    pub store: Option<StoreFile>,
    /// The mod's texts per language, and the game's language they are read in: what a
    /// `text:<key>` of a reply stands for.
    pub texts: Arc<rc2k_core::mods::texts::Texts>,
    pub language: String,
}

/// A program that runs.
struct Live {
    instance: Box<dyn ProgramInstance>,
    /// The program's own store (what its `store_*` calls reach).
    store: Option<SharedStore>,
    registered: Registered,
    /// How each HUD piece has done lately, by its id.
    hud_pieces: Vec<(String, HudPiece)>,
    /// The pieces switched off, until the mods are read again.
    off: Vec<OffPiece>,
    /// The editor modes the program registered.
    modes: Vec<ModeSpec>,
    /// What the editor's queries are answered from during an editor call.
    #[cfg_attr(
        not(debug_ui),
        allow(
            dead_code,
            reason = "only the editor, which builds with the debug UI, uses it"
        )
    )]
    editor: EditorQueryHandle,
    /// How each editor handler has done lately, and the ones switched off.
    #[cfg_attr(
        not(debug_ui),
        allow(
            dead_code,
            reason = "only the editor, which builds with the debug UI, uses it"
        )
    )]
    editor_health: Vec<(u32, FailureWindow)>,
    /// Log lines kept so far, for the session's cap.
    log_lines: u32,
    calls: u64,
    /// The words of the keys a HUD draw list has named, kept.
    words: HudWords,
    /// The pictures the program made (`picture_put`), shared with its host and with the drawing.
    pictures: SharedPictures,
    /// How many of the program's long HUD calls the log has been told of.
    long_calls_said: u8,
    /// The instructions the last editor call that finished ran (for the tests that bound them).
    #[cfg(test)]
    last_editor_fuel: u64,
    /// The bytes of the module's memory at the end of the last editor call that finished.
    #[cfg(test)]
    last_editor_memory: u64,
    /// The instructions the last HUD call that finished ran (for the tests that bound them).
    #[cfg(test)]
    last_hud_fuel: u64,
}

enum State {
    /// Not made: made by the first call that needs it.
    Waiting,
    Running(Box<Live>),
    /// Off, until the mods are read again; the reason is what the player was told.
    Stopped(String),
}

/// What the mods page says of a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Waiting,
    Running,
    Stopped(String),
}

struct Program {
    spec: Spec,
    state: State,
    stamp: Option<(SystemTime, u64)>,
    /// What the program's thrown-away instance had counted, given to the fresh one made after
    /// an abandoned call: a program that keeps running over its allowance must still reach the
    /// policy's limits.
    carry: Option<Carry>,
    /// When its store may be written next.
    save_pace: SavePace,
    /// Whether the program's last HUD call is left out of the average of the mod's HUD time: a
    /// call that ran on into its piece's reserve (a larger job done once in a while), or one that
    /// was abandoned (its instance thrown away already: that is its consequence, and counting its
    /// whole allowance of time as well would slow the mod's HUD for good).
    hud_call_uncounted: bool,
}

/// A piece of a program the game calls on its own, which it switches off by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PieceId {
    /// A HUD piece, by its id.
    Hud(String),
    /// A handler of an editor mode, by its number.
    #[cfg_attr(
        not(debug_ui),
        allow(
            dead_code,
            reason = "only the editor, which builds with the debug UI, uses it"
        )
    )]
    Editor(u32),
}

/// A piece switched off.
struct OffPiece {
    piece: PieceId,
    /// What the piece is, in words: "HUD piece `map`", "editor.overlay handler".
    what: String,
    why: String,
}

/// The bookkeeping that outlives an instance thrown away after an abandoned call.
struct Carry {
    hud_pieces: Vec<(String, HudPiece)>,
    off: Vec<OffPiece>,
    editor_health: Vec<(u32, FailureWindow)>,
    log_lines: u32,
    calls: u64,
}

/// One call of an event.
pub(crate) struct EventCall<'a> {
    pub event: Event,
    /// The registration's parameter the call is for (`Param::None` for most events).
    pub param: Param,
    /// The input block the game made for the event.
    pub input: &'a [u8],
    pub context: ReplyContext,
}

/// What a call of an editor overlay came to.
#[derive(Debug, PartialEq)]
#[cfg_attr(
    not(debug_ui),
    allow(
        dead_code,
        reason = "only the editor, which builds with the debug UI, uses it"
    )
)]
pub(crate) enum OverlayResult {
    /// The program's checked drawing.
    Drawing(Overlay3),
    /// The call failed or the drawing was refused (the reason); nothing is drawn.
    Refused(String),
    /// The call ran out of time (the reason): nothing is drawn this frame, and the handler is not
    /// held to account for it.
    Skipped(String),
    /// The program is not running, or the handler was switched off.
    Off,
}

/// What a call of an editor handler came to.
#[derive(Debug, PartialEq)]
#[cfg_attr(
    not(debug_ui),
    allow(
        dead_code,
        reason = "only the editor, which builds with the debug UI, uses it"
    )
)]
pub(crate) enum EditorCall<T> {
    /// The program's checked reply.
    Done(T),
    /// The call failed or the reply was refused (the reason); nothing was done.
    Refused(String),
    /// The call ran out of time (the reason): nothing is done this time, and the handler is not
    /// held to account for it (only an overlay's call is skipped so).
    Skipped(String),
    /// The program is not running, or the handler was switched off.
    Off,
}

/// What a call came to.
#[derive(Debug, PartialEq)]
pub(crate) enum CallResult {
    /// The program's checked reply.
    Reply(Decoded),
    /// The frame was refused (over its allowance or drawn wrongly): nothing is drawn.
    Skipped,
    /// The program registered no handler for this.
    NoHandler,
    /// The program is not running (it was stopped, or there is none).
    Off,
}

pub(crate) struct InterfaceHost {
    runtime: Arc<dyn ProgramRuntime + Send + Sync>,
    programs: Vec<Program>,
    notices: VecDeque<String>,
    last_watch: Option<Instant>,
    /// The start the stores' save pace counts its times from.
    epoch: Instant,
    /// The programs (mod id and file) whose restart the player was told of in this run.
    restart_told: HashSet<(String, String)>,
    /// Tests only: the shortest time an editor or HUD call may have, so a loaded machine does not
    /// run a quick call out of its few milliseconds (the instruction allowance still applies).
    #[cfg(test)]
    editor_time_floor: Duration,
    /// Tests only: the warnings for the mods' authors the log was given.
    #[cfg(test)]
    warnings: Vec<String>,
}

impl InterfaceHost {
    pub(crate) fn new(runtime: Arc<dyn ProgramRuntime + Send + Sync>) -> Self {
        Self {
            runtime,
            programs: Vec::new(),
            notices: VecDeque::new(),
            last_watch: None,
            epoch: Instant::now(),
            restart_told: HashSet::new(),
            #[cfg(test)]
            editor_time_floor: Duration::ZERO,
            #[cfg(test)]
            warnings: Vec::new(),
        }
    }

    /// Tests only: the warnings for the mods' authors so far.
    #[cfg(test)]
    pub(crate) fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Tests only: editor and HUD calls get at least `floor` of time.
    #[cfg(test)]
    pub(crate) fn set_editor_time_floor(&mut self, floor: Duration) {
        self.editor_time_floor = floor;
    }

    /// The mod set changed or the mods were read again: `specs` are the programs now. A program
    /// whose module is the one already running keeps its instance; a changed module is made
    /// again at its next call; a program that was stopped gets another try (that is what reading
    /// again is for); the others are dropped.
    pub(crate) fn reload(&mut self, specs: Vec<Spec>) {
        // An instance dropped below takes its store with it.
        self.flush_stores();
        let mut old = std::mem::take(&mut self.programs);
        for spec in specs {
            let kept = old
                .iter()
                .position(|p| p.spec.mod_id == spec.mod_id && p.spec.file == spec.file)
                .map(|n| old.swap_remove(n));
            let (state, stamp, carry, save_pace) = match kept {
                Some(Program {
                    state: State::Running(live),
                    stamp,
                    spec: before,
                    carry,
                    save_pace,
                    hud_call_uncounted: _,
                }) if before.hash == spec.hash && before.world == spec.world => {
                    (State::Running(live), stamp, carry, save_pace)
                }
                _ => (State::Waiting, None, None, SavePace::new()),
            };
            let stamp = stamp.or_else(|| stamp_of(spec.watch.as_deref()));
            self.programs.push(Program {
                spec,
                state,
                stamp,
                carry,
                save_pace,
                hud_call_uncounted: false,
            });
        }
        for gone in old {
            log(&format!(
                "{}: its interface program {} is gone with the mod set",
                gone.spec.mod_id, gone.spec.file
            ));
        }
    }

    /// Every program that was stopped is made again at its next call.
    pub(crate) fn retry_stopped(&mut self) {
        for program in &mut self.programs {
            if matches!(program.state, State::Stopped(_)) {
                program.state = State::Waiting;
            }
        }
    }

    /// Where each program stands, by mod.
    pub(crate) fn status(&self, mod_id: &str) -> Option<Status> {
        let program = self.programs.iter().find(|p| p.spec.mod_id == mod_id)?;
        Some(match &program.state {
            State::Waiting => Status::Waiting,
            State::Running(_) => Status::Running,
            State::Stopped(why) => Status::Stopped(why.clone()),
        })
    }

    /// The instructions the mod's last finished editor call ran.
    #[cfg(test)]
    pub(crate) fn last_editor_fuel(&self, mod_id: &str) -> Option<u64> {
        self.programs
            .iter()
            .find(|p| p.spec.mod_id == mod_id)
            .and_then(|p| match &p.state {
                State::Running(live) => Some(live.last_editor_fuel),
                _ => None,
            })
    }

    /// The bytes of the mod's module's memory at the end of its last finished editor call.
    #[cfg(test)]
    pub(crate) fn last_editor_memory(&self, mod_id: &str) -> Option<u64> {
        self.programs
            .iter()
            .find(|p| p.spec.mod_id == mod_id)
            .and_then(|p| match &p.state {
                State::Running(live) => Some(live.last_editor_memory),
                _ => None,
            })
    }

    /// The instructions the mod's last finished HUD call ran.
    #[cfg(test)]
    pub(crate) fn last_hud_fuel(&self, mod_id: &str) -> Option<u64> {
        self.programs
            .iter()
            .find(|p| p.spec.mod_id == mod_id)
            .and_then(|p| match &p.state {
                State::Running(live) => Some(live.last_hud_fuel),
                _ => None,
            })
    }

    /// The mod's name, as its manifest has it.
    #[cfg_attr(
        not(debug_ui),
        allow(
            dead_code,
            reason = "only the editor, which builds with the debug UI, uses it"
        )
    )]
    pub(crate) fn mod_name(&self, mod_id: &str) -> Option<String> {
        self.programs
            .iter()
            .find(|p| p.spec.mod_id == mod_id)
            .map(|p| p.spec.mod_name.clone())
    }

    /// Whether the mod has an interface program (running or not).
    pub(crate) fn has_program(&self, mod_id: &str) -> bool {
        self.programs.iter().any(|p| p.spec.mod_id == mod_id)
    }

    /// Stops the mod's program for an answer that was fine to read but that the game cannot do
    /// (an action naming something the mod does not have): the same as for a reply the checks
    /// refuse, so a program is never left on after it asked for what it may not.
    pub(crate) fn refuse(&mut self, mod_id: &str, why: &str) {
        if let Some(n) = self.programs.iter().position(|p| p.spec.mod_id == mod_id) {
            self.stop(n, why);
        }
    }

    /// The notices not yet shown, oldest first.
    pub(crate) fn take_notices(&mut self) -> Vec<String> {
        self.notices.drain(..).collect()
    }

    fn notify(&mut self, text: String) {
        log(&format!("notice: {text}"));
        if self.notices.len() == MOST_NOTICES {
            self.notices.pop_front();
        }
        self.notices.push_back(text);
    }

    /// Stops the program `n`: its mod's programs are off, the player is told.
    fn stop(&mut self, n: usize, why: &str) {
        self.save_store(n, true);
        let program = &mut self.programs[n];
        let (counts, id) = match &program.state {
            State::Running(live) => (
                format!(
                    " after {} calls, {} pieces switched off",
                    live.calls,
                    live.off.len()
                ),
                program.spec.mod_id.clone(),
            ),
            _ => (String::new(), program.spec.mod_id.clone()),
        };
        let text = format!(
            "The mod {}'s program stopped: {why}. It stays off until the mods are read again.",
            program.spec.mod_name
        );
        program.state = State::Stopped(why.to_owned());
        log(&format!("{id}: interface program stopped{counts}: {why}"));
        self.notify(text);
    }

    /// A call of the program `n` ended: its writes to its store stay (and are saved, when the
    /// store's pace allows) when `keep`, else they are undone.
    fn settle_store(&mut self, n: usize, keep: bool) {
        let State::Running(live) = &self.programs[n].state else {
            return;
        };
        let Some(store) = &live.store else {
            return;
        };
        if keep {
            store.lock().commit();
            self.save_store(n, false);
        } else {
            store.lock().rollback();
        }
    }

    /// Writes the store of the program `n` when the file is behind it and `force` or the pace
    /// allows. A failure is told once for a run of them (and logged), and tried again later.
    fn save_store(&mut self, n: usize, force: bool) {
        let now = self.epoch.elapsed();
        let program = &mut self.programs[n];
        let State::Running(live) = &program.state else {
            return;
        };
        let (Some(store), Some(file)) = (&live.store, &program.spec.store) else {
            return;
        };
        if !store.lock().is_unsaved() || !(force || program.save_pace.due(now)) {
            return;
        }
        let told = match file.save(store) {
            Ok(()) => {
                program.save_pace.saved(now);
                return;
            }
            Err(why) => program.save_pace.failed(now).then_some(why),
        };
        let Some(why) = told else {
            return;
        };
        let text = format!(
            "The mod {}'s data could not be saved: {why}",
            program.spec.mod_name
        );
        log(&format!("{}: {text}", program.spec.mod_id));
        self.notify(text);
    }

    /// Writes every store the file is behind (the mods are read again, the game ends).
    pub(crate) fn flush_stores(&mut self) {
        for n in 0..self.programs.len() {
            self.save_store(n, true);
        }
    }

    /// Writes the stores whose pace allows it again: the writes that were held back are not left
    /// waiting for another call.
    pub(crate) fn save_due(&mut self) {
        for n in 0..self.programs.len() {
            self.save_store(n, false);
        }
    }

    /// Throws away the instance of the program `n` after a call was abandoned in the middle of a
    /// function (its allowance of instructions or time ran out): what the program held in memory
    /// is half-changed and cannot be trusted, so the next call makes a fresh instance. Also after a
    /// piece trapped. The player is told once per program per run when `tell` (a piece switched off
    /// has its own notice); the log every time.
    fn restart_after_abandoned(&mut self, n: usize, what: &str, why: &str, tell: bool) {
        // The next instance reads the store from its file.
        self.save_store(n, true);
        let program = &mut self.programs[n];
        let State::Running(live) = std::mem::replace(&mut program.state, State::Waiting) else {
            return;
        };
        let live = *live;
        program.carry = Some(Carry {
            hud_pieces: live.hud_pieces,
            off: live.off,
            editor_health: live.editor_health,
            log_lines: live.log_lines,
            calls: live.calls,
        });
        let key = (program.spec.mod_id.clone(), program.spec.file.clone());
        let name = program.spec.mod_name.clone();
        let notice = restart_notice(&name, &key.1, what);
        log(&format!(
            "{}: its {what} call was abandoned ({why}); the program is made again at its next call",
            key.0
        ));
        if tell && self.restart_told.insert(key) {
            self.notify(notice);
        }
    }

    /// Switches off the piece `piece` of the program `n` (`what` names it in words), until the
    /// mods are read again: it is not called any more, and the rest of the program goes on. The
    /// player is told.
    fn switch_off(&mut self, n: usize, piece: PieceId, what: String, why: &str) {
        let program = &mut self.programs[n];
        let State::Running(live) = &mut program.state else {
            return;
        };
        log(&format!(
            "{}: its {what} was switched off after {} calls of the program: {why}",
            program.spec.mod_id, live.calls
        ));
        let text = format!(
            "The mod {}'s {what} was switched off: {why}. It stays off until the mods are read again; the rest of the mod goes on.",
            program.spec.mod_name
        );
        live.off.push(OffPiece {
            piece,
            what,
            why: why.to_owned(),
        });
        self.notify(text);
    }

    /// Makes the instance of the program `n` if it is waiting: the module read and checked, the
    /// set-up run, its registrations checked. A failure stops the program.
    fn ensure(&mut self, n: usize, sources: SourcesMaker<'_>) {
        if !matches!(self.programs[n].state, State::Waiting) {
            return;
        }
        match self.make(n, sources) {
            Ok(mut live) => {
                if let Some(carry) = self.programs[n].carry.take() {
                    live.hud_pieces = carry.hud_pieces;
                    // The fresh instance lost what it held: its pieces do their once-only work
                    // again.
                    for (_, piece) in &mut live.hud_pieces {
                        piece.restarted();
                    }
                    live.off = carry.off;
                    live.editor_health = carry.editor_health;
                    live.log_lines = carry.log_lines;
                    live.calls = carry.calls;
                }
                self.programs[n].state = State::Running(Box::new(live));
            }
            Err(why) => self.stop(n, &why),
        }
    }

    fn make(&self, n: usize, sources: SourcesMaker<'_>) -> Result<Live, String> {
        let spec = &self.programs[n].spec;
        let bytes = (spec.load)().map_err(|e| format!("its module cannot be read: {e}"))?;
        if Digest::of(&bytes) != spec.hash {
            return Err(
                "its module is not the one the mod was accepted with (read the mods again)"
                    .to_owned(),
            );
        }
        let sources =
            sources(&spec.mod_id).map_err(|e| format!("the game's content cannot be read: {e}"))?;
        let mut host = Host::new((spec.files)(), Arc::new(Control::new()));
        let store = match &spec.store {
            Some(file) => {
                let (store, claim) = file
                    .open(&spec.mod_name)
                    .map_err(|why| format!("the mod's data is refused: {why}"))?;
                if let Claim::Foreign(previous) = claim {
                    super::session::notice(&format!(
                        "The mod {} (id {}) found saved data written by a mod called {previous} with the same id, and uses it. If they are two mods, give one of them another id.",
                        spec.mod_name, spec.mod_id
                    ));
                }
                Some(store)
            }
            None => None,
        };
        if let Some(store) = &store {
            host.set_store(store.clone());
        }
        let pictures = SharedPictures::default();
        host.set_pictures(pictures.clone());
        let editor = EditorQueryHandle::default();
        host.set_queries(Box::new(EditorQueries::new(
            Box::new(QueryService::new(sources.clone()).with_texts(Box::new({
                let (texts, language) = (spec.texts.clone(), spec.language.clone());
                move |text: &str| texts.resolve(&language, text)
            }))),
            editor.clone(),
        )));
        let limits = Limits {
            fuel: INIT_LIMITS.fuel,
            time: INIT_LIMITS.time,
            memory: MEMORY_BYTES,
            output: INIT_LIMITS.output,
        };
        let mut instance = self
            .runtime
            .instantiate(&bytes, spec.api, host, limits)
            .map_err(|e| format!("it {e}"))?;
        let mut told = Out::new(1);
        InitIn {
            api_version: API_VERSION,
            content_version: CONTENT_VERSION,
        }
        .write(&mut told);
        let told = told
            .finish()
            .map_err(|_| "the game's start-up record did not fit".to_owned())?;
        let run = instance.init_raw(&told);
        let lines = instance.host().take_log();
        let output = match run {
            Ok(output) => output,
            Err(e) => {
                if let Some(store) = &store {
                    store.lock().rollback();
                }
                write_log(&spec.mod_id, &mut 0, &lines);
                return Err(format!("it did not start: it {e}"));
            }
        };
        let mut kept = 0;
        write_log(&spec.mod_id, &mut kept, &lines);
        if let (Some(store), Some(file)) = (&store, &spec.store) {
            store.lock().commit();
            file.save(store)
                .map_err(|why| format!("the mod's data cannot be saved: {why}"))?;
        }
        let registered = decode_registrations(&output.bytes, Kind::Interface)
            .map_err(|why| format!("{NOT_TAKEN}: it {why}"))?;
        check_pieces(&spec.pieces, &registered)?;
        let modes = decode_modes(&output.bytes, &spec.mod_id).map_err(|why| {
            format!("it registered an editor mode the game does not take: it {why}")
        })?;
        log(&format!(
            "{}: interface program {} {} registered {} handlers ({} instructions, {} KB)",
            spec.mod_id,
            spec.file,
            spec.hash.prefix(8),
            registered.registrations.len(),
            output.stats.fuel,
            output.stats.memory >> 10,
        ));
        Ok(Live {
            instance,
            store,
            registered,
            hud_pieces: Vec::new(),
            off: Vec::new(),
            modes,
            editor,
            editor_health: Vec::new(),
            log_lines: kept,
            calls: 0,
            words: HudWords::default(),
            pictures,
            long_calls_said: 0,
            #[cfg(test)]
            last_editor_fuel: 0,
            #[cfg(test)]
            last_editor_memory: 0,
            #[cfg(test)]
            last_hud_fuel: 0,
        })
    }

    /// The mod's program made now if it was waiting for its first call (a check of the mod), and
    /// how it stands; none for a mod with no interface program.
    pub(crate) fn start_now(&mut self, mod_id: &str, sources: SourcesMaker<'_>) -> Option<Status> {
        let n = self.programs.iter().position(|p| p.spec.mod_id == mod_id)?;
        self.ensure(n, sources);
        self.status(mod_id)
    }

    /// The editor modes the mod's program registered, made first if the program was waiting; none
    /// while it is off.
    pub(crate) fn editor_modes(
        &mut self,
        mod_id: &str,
        sources: SourcesMaker<'_>,
    ) -> Vec<ModeSpec> {
        let Some(n) = self.programs.iter().position(|p| p.spec.mod_id == mod_id) else {
            return Vec::new();
        };
        self.ensure(n, sources);
        match &self.programs[n].state {
            State::Running(live) => live.modes.clone(),
            _ => Vec::new(),
        }
    }

    /// The editor modes of the mod's program when it runs; `None` while it waits or is off (it is
    /// not started here).
    pub(crate) fn running_editor_modes(&self, mod_id: &str) -> Option<Vec<ModeSpec>> {
        let program = self.programs.iter().find(|p| p.spec.mod_id == mod_id)?;
        match &program.state {
            State::Running(live) => Some(live.modes.clone()),
            _ => None,
        }
    }

    /// The mods whose programs registered editor modes (those that run), by mod id.
    pub(crate) fn mods_with_modes(&mut self, sources: SourcesMaker<'_>) -> Vec<String> {
        let ids: Vec<String> = self
            .programs
            .iter()
            .map(|p| p.spec.mod_id.clone())
            .collect();
        ids.into_iter()
            .filter(|id| !self.editor_modes(id, sources).is_empty())
            .collect()
    }

    /// Calls the editor handler `handler` of the mod for the overlay `overlay`, its queries
    /// answered from `snapshot`. A drawing that is refused, or a call over its allowance, counts
    /// against the handler (three in twenty switch it off); a trap switches the handler off at
    /// once and has the program made again at its next call.
    #[cfg_attr(
        not(debug_ui),
        allow(
            dead_code,
            reason = "only the editor, which builds with the debug UI, uses it"
        )
    )]
    pub(crate) fn call_overlay(
        &mut self,
        mod_id: &str,
        handler: u32,
        input: &OverlayIn,
        snapshot: Arc<EditorSnapshot>,
        sources: SourcesMaker<'_>,
    ) -> OverlayResult {
        let call = EditorCallIn::Overlay(input.clone());
        match self.call_editor(
            mod_id,
            handler,
            EditorEvent::Overlay,
            &call,
            snapshot,
            sources,
            |bytes| decode_overlay(bytes).map_err(|why| format!("returned a drawing that {why}")),
        ) {
            EditorCall::Done(drawing) => OverlayResult::Drawing(drawing),
            EditorCall::Refused(why) => OverlayResult::Refused(why),
            EditorCall::Skipped(why) => OverlayResult::Skipped(why),
            EditorCall::Off => OverlayResult::Off,
        }
    }

    /// Calls the editor handler `handler` of the mod with `call` (an event of `event`'s kind), its
    /// queries answered from `snapshot`, and checks the reply with `decode`. A reply that is
    /// refused, a call over its allowance or a query refused counts against the handler (three in
    /// twenty switch it off for the session, and the player is told); a trap switches the
    /// handler off at once and has the program made again at its next call.
    #[allow(
        clippy::too_many_arguments,
        reason = "one call carries the mod, the handler, the event, its input, the editor's state, the sources and the reply's check"
    )]
    #[cfg_attr(
        not(debug_ui),
        allow(
            dead_code,
            reason = "only the editor, which builds with the debug UI, uses it"
        )
    )]
    pub(crate) fn call_editor<T>(
        &mut self,
        mod_id: &str,
        handler: u32,
        event: EditorEvent,
        call: &EditorCallIn,
        snapshot: Arc<EditorSnapshot>,
        sources: SourcesMaker<'_>,
        decode: impl FnOnce(&[u8]) -> Result<T, String>,
    ) -> EditorCall<T> {
        let Some(n) = self.programs.iter().position(|p| p.spec.mod_id == mod_id) else {
            return EditorCall::Off;
        };
        self.ensure(n, sources);
        let State::Running(live) = &mut self.programs[n].state else {
            return EditorCall::Off;
        };
        if is_off(live, &PieceId::Editor(handler)) {
            return EditorCall::Off;
        }
        let Ok(block) = call.block() else {
            return EditorCall::Refused(
                "an id or a text is too long to tell the program".to_owned(),
            );
        };
        let allowance = event.limits();
        let time = Duration::from_millis(u64::from(allowance.millis));
        #[cfg(test)]
        let time = time.max(self.editor_time_floor);
        live.instance.set_limits(Limits {
            fuel: allowance.fuel,
            time,
            memory: MEMORY_BYTES,
            output: allowance.output_bytes,
        });
        live.editor.begin_call(snapshot);
        live.calls += 1;
        let run = live.instance.call_raw(Kind::Interface, handler, &block);
        live.editor.end_call();
        let State::Running(live) = &mut self.programs[n].state else {
            return EditorCall::Off;
        };
        let mut late = None;
        let mut abandoned = None;
        let (reply, lines) = match run {
            Ok(output) => {
                #[cfg(test)]
                {
                    live.last_editor_fuel = output.stats.fuel;
                    live.last_editor_memory = output.stats.memory;
                }
                // What the player did is told in the log with what it took (a command over a
                // whole selection is the program's heaviest call); a tool's events, the panels
                // and the drawings, which come with the mouse or every frame, are not.
                if matches!(
                    event,
                    EditorEvent::Open
                        | EditorEvent::Command
                        | EditorEvent::MenuPick
                        | EditorEvent::Translate
                        | EditorEvent::PanelEvent
                ) {
                    crate::program_log::log(&format!(
                        "program of {mod_id} ran {}: {} instructions, {} ms of processor time ({} ms by the clock)",
                        event.name(),
                        output.stats.fuel,
                        output.stats.cpu_millis,
                        output.stats.millis
                    ));
                }
                (decode(&output.bytes), output.log)
            }
            Err(e) => {
                abandoned = abandons_instance(&e).then(|| e.to_string());
                if skips_late_call(event, &e) {
                    late = Some(format!("{e}"));
                }
                let lines = live.instance.host().take_log();
                if is_fatal(&e) && !gives_up_on_one_call(&e) {
                    // A trap or a fault: the handler is switched off at once, and the instance,
                    // whose memory cannot be trusted now, is made again for the next call.
                    self.settle_store(n, false);
                    let id = self.programs[n].spec.mod_id.clone();
                    if let State::Running(live) = &mut self.programs[n].state {
                        write_log(&id, &mut live.log_lines, &lines);
                    }
                    self.switch_off(
                        n,
                        PieceId::Editor(handler),
                        format!("{} handler", event.name()),
                        &format!("it {e}"),
                    );
                    self.restart_after_abandoned(n, event.name(), &e.to_string(), false);
                    return EditorCall::Off;
                }
                (Err(e.to_string()), lines)
            }
        };
        // The writes stay for a reply that is taken, as for any other call.
        self.settle_store(n, reply.is_ok());
        let id = self.programs[n].spec.mod_id.clone();
        let State::Running(live) = &mut self.programs[n].state else {
            return EditorCall::Off;
        };
        write_log(&id, &mut live.log_lines, &lines);
        // A program whose instance was thrown away starts again with the handlers of its start.
        if abandoned.is_none() && !self.take_changed_handlers(n) {
            return EditorCall::Off;
        }
        let State::Running(live) = &mut self.programs[n].state else {
            return EditorCall::Off;
        };
        let window = match live.editor_health.iter().position(|(h, _)| *h == handler) {
            Some(k) => &mut live.editor_health[k].1,
            None => {
                live.editor_health.push((handler, FailureWindow::editor()));
                &mut live.editor_health.last_mut().expect("just pushed").1
            }
        };
        if let Some(why) = late {
            // Not counted against the handler: only the call is skipped.
            if let Some(e) = abandoned {
                self.restart_after_abandoned(n, event.name(), &e, true);
            }
            return EditorCall::Skipped(why);
        }
        let off = window.record(reply.is_err());
        match reply {
            Ok(reply) => EditorCall::Done(reply),
            Err(why) => {
                if off {
                    self.switch_off(
                        n,
                        PieceId::Editor(handler),
                        format!("{} handler", event.name()),
                        &format!("it failed too often ({why})"),
                    );
                }
                if let Some(e) = abandoned {
                    self.restart_after_abandoned(n, event.name(), &e, !off);
                }
                EditorCall::Refused(why)
            }
        }
    }

    /// Puts in force the list of handlers the program `n` gave during the call that just returned
    /// (`set_handlers`), if it gave one: the list is checked as the one of its start was, and the
    /// program is called only for what it holds from then on. A list the game does not take stops
    /// the program with the words a refused start has. Gives whether the program still runs.
    fn take_changed_handlers(&mut self, n: usize) -> bool {
        let State::Running(live) = &mut self.programs[n].state else {
            return false;
        };
        let Some(bytes) = live.instance.host().take_handlers() else {
            return true;
        };
        let checked = decode_changed_registrations(&bytes)
            .map_err(|why| format!("{NOT_TAKEN}: it {why}"))
            .and_then(|registered| {
                check_pieces(&self.programs[n].spec.pieces, &registered)?;
                Ok(registered)
            });
        match checked {
            Ok(registered) => {
                log(&format!(
                    "{}: its program changed its handlers: {} registered now",
                    self.programs[n].spec.mod_id,
                    registered.registrations.len()
                ));
                if let State::Running(live) = &mut self.programs[n].state {
                    live.registered = registered;
                }
                true
            }
            Err(why) => {
                self.stop(n, &why);
                false
            }
        }
    }

    /// Calls the mod's handler of `call.event` for `call.param`.
    pub(crate) fn call(
        &mut self,
        mod_id: &str,
        call: &EventCall<'_>,
        sources: SourcesMaker<'_>,
    ) -> CallResult {
        let Some(n) = self.programs.iter().position(|p| p.spec.mod_id == mod_id) else {
            return CallResult::Off;
        };
        self.programs[n].hud_call_uncounted = false;
        self.ensure(n, sources);
        let (texts, language) = (
            self.programs[n].spec.texts.clone(),
            self.programs[n].spec.language.clone(),
        );
        // Where the mod's own files are read from, for the pictures and fonts a drawing names.
        let mut files = (self.programs[n].spec.files)();
        let State::Running(live) = &mut self.programs[n].state else {
            return CallResult::Off;
        };
        let Some(handler) = live
            .registered
            .registrations
            .iter()
            .find(|r| r.event == call.event && r.param == call.param)
            .map(|r| r.handler)
        else {
            return CallResult::NoHandler;
        };
        // A HUD piece's call is held to the piece's own reserve and record.
        let piece = match (&call.event, &call.param) {
            (Event::HudFrame, Param::Piece(id)) => Some(id.clone()),
            _ => None,
        };
        if let Some(id) = &piece
            && is_off(live, &PieceId::Hud(id.clone()))
        {
            return CallResult::Off;
        }
        let allowance = limits_of(call.event);
        let fuel = match &piece {
            Some(id) => hud_piece(live, id).allowance(),
            None => allowance.fuel,
        };
        #[cfg(test)]
        let allowance = rc2k_core::programs::interface::calls::CallLimits {
            time: if piece.is_some() {
                allowance.time.max(self.editor_time_floor)
            } else {
                allowance.time
            },
            ..allowance
        };
        live.instance.set_limits(Limits {
            fuel,
            time: allowance.time,
            memory: MEMORY_BYTES,
            output: allowance.output,
        });
        live.calls += 1;
        let run = live.instance.call_raw(Kind::Interface, handler, call.input);
        let mut abandoned = None;
        let context = call.context;
        let (outcome, reply, lines, ran) = match run {
            Ok(output) => {
                #[cfg(test)]
                if piece.is_some() {
                    live.last_hud_fuel = output.stats.fuel;
                }
                let reply = decode_reply(call.event, &call.param, &output.bytes, &context)
                    .and_then(|mut reply| {
                        let resolve = |text: &str| texts.resolve(&language, text);
                        resolve_texts(&mut reply, &resolve)?;
                        if let Decoded::Draw(list) = &mut reply {
                            live.words.resolve_list(list, &resolve)?;
                            super::pictures::check_list(mod_id, &mut *files, &live.pictures, list)
                                .map_err(rc2k_core::programs::Refusal)?;
                        }
                        Ok(reply)
                    });
                let ran = Ran::Finished(output.stats.fuel);
                match reply {
                    Ok(reply) => (Outcome::Fine, Some(reply), output.log, ran),
                    Err(why) => (
                        Outcome::Bad(format!("returned a reply that {why}")),
                        None,
                        output.log,
                        ran,
                    ),
                }
            }
            Err(e) => {
                let outcome = outcome_of(call.event, &e);
                // A piece's trap or fault leaves the instance's memory as untrusted as a call cut
                // off does: the piece is switched off and the program made again.
                let piece_fault = piece.is_some() && matches!(outcome, Outcome::Fatal(_));
                abandoned = (abandons_instance(&e) || piece_fault).then(|| e.to_string());
                let ran = if matches!(e, ProgramError::OutOfFuel) {
                    Ran::OutOfFuel
                } else {
                    Ran::Unmeasured
                };
                (outcome, None, live.instance.host().take_log(), ran)
            }
        };
        let id = self.programs[n].spec.mod_id.clone();
        let State::Running(live) = &mut self.programs[n].state else {
            return CallResult::Off;
        };
        let mut long = false;
        write_log(&id, &mut live.log_lines, &lines);
        let fine = matches!(outcome, Outcome::Fine) && reply.is_some();
        let verdict = match &piece {
            Some(piece) => {
                let recorded = hud_piece(live, piece).record(ran, outcome);
                long = recorded.long;
                if let Some(warning) = &recorded.warning {
                    let line = format!("{id}: its HUD piece `{piece}` {warning}");
                    log(&line);
                    #[cfg(test)]
                    self.warnings.push(line);
                }
                if let (true, Ran::Finished(used)) = (recorded.long, ran)
                    && live.long_calls_said < MOST_LONG_CALLS_SAID
                {
                    live.long_calls_said += 1;
                    log(&format!(
                        "{id}: a hud.frame call of the piece `{piece}` ran {used} instructions, past a call's own {HUD_FUEL_PER_CALL}: the rest came from the piece's reserve, which now holds {}",
                        hud_piece(live, piece).reserve_left()
                    ));
                }
                match recorded.verdict {
                    PieceVerdict::Keep => Verdict::Keep,
                    PieceVerdict::Skip => Verdict::Skip,
                    PieceVerdict::Off(why) => Verdict::PieceOff(why),
                }
            }
            None => match outcome {
                Outcome::Fine => Verdict::Keep,
                Outcome::Bad(why) | Outcome::Fatal(why) => Verdict::Stop(why),
            },
        };
        self.programs[n].hud_call_uncounted = piece.is_some() && (long || abandoned.is_some());
        self.settle_store(n, fine && matches!(verdict, Verdict::Keep));
        // The list holds whatever the call came to, a skipped frame too (the program has changed
        // it on its side); a program whose instance was thrown away starts again with the
        // handlers of its start.
        if abandoned.is_none()
            && !matches!(verdict, Verdict::Stop(_))
            && !self.take_changed_handlers(n)
        {
            return CallResult::Off;
        }
        match (verdict, reply) {
            (Verdict::Keep, Some(reply)) => CallResult::Reply(reply),
            (Verdict::Stop(why), _) => {
                self.stop(n, &format!("its {} {why}", call.event.name()));
                CallResult::Off
            }
            (Verdict::PieceOff(why), _) => {
                let piece = piece.unwrap_or_default();
                let what = format!("HUD piece `{piece}`");
                self.switch_off(n, PieceId::Hud(piece), what, &why);
                if let Some(e) = abandoned {
                    self.restart_after_abandoned(n, call.event.name(), &e, false);
                }
                CallResult::Off
            }
            _ => {
                if let Some(e) = abandoned {
                    self.restart_after_abandoned(n, call.event.name(), &e, true);
                }
                CallResult::Skipped
            }
        }
    }

    /// What the handler of the mod's HUD piece `piece` asked to be told of, the program made first
    /// if it was waiting; none when the program is not running, draws no such piece or the piece
    /// is switched off.
    pub(crate) fn piece_inputs(
        &mut self,
        mod_id: &str,
        piece: &str,
        sources: SourcesMaker<'_>,
    ) -> Option<HudInputs> {
        let n = self.programs.iter().position(|p| p.spec.mod_id == mod_id)?;
        self.ensure(n, sources);
        let State::Running(live) = &self.programs[n].state else {
            return None;
        };
        if is_off(live, &PieceId::Hud(piece.to_owned())) {
            return None;
        }
        live.registered
            .registrations
            .iter()
            .find(|r| {
                r.event == Event::HudFrame && matches!(&r.param, Param::Piece(id) if id == piece)
            })
            .map(|r| r.inputs)
    }

    /// The mod's pieces switched off: those of its running instance, or those the next one is
    /// made with. None for a stopped program (it says its own reason).
    fn off_list(&self, mod_id: &str) -> &[OffPiece] {
        let Some(program) = self.programs.iter().find(|p| p.spec.mod_id == mod_id) else {
            return &[];
        };
        match (&program.state, &program.carry) {
            (State::Running(live), _) => &live.off,
            (State::Waiting, Some(carry)) => &carry.off,
            _ => &[],
        }
    }

    /// Whether the mod's HUD piece `piece` is switched off.
    pub(crate) fn piece_is_off(&self, mod_id: &str, piece: &str) -> bool {
        let piece = PieceId::Hud(piece.to_owned());
        self.off_list(mod_id).iter().any(|off| off.piece == piece)
    }

    /// The mod's pieces switched off, each in words with its reason.
    pub(crate) fn pieces_off(&self, mod_id: &str) -> Vec<String> {
        self.off_list(mod_id)
            .iter()
            .map(|off| format!("{} off: {}", off.what, off.why))
            .collect()
    }

    /// Whether the mod's program's last HUD call is left out of the average of its HUD time (see
    /// [`Program::hud_call_uncounted`]).
    pub(crate) fn hud_call_uncounted(&self, mod_id: &str) -> bool {
        self.programs
            .iter()
            .find(|p| p.spec.mod_id == mod_id)
            .is_some_and(|p| p.hud_call_uncounted)
    }

    /// The pictures the mod's running program made; none when it is not running.
    pub(crate) fn pictures(&self, mod_id: &str) -> Option<SharedPictures> {
        let program = self.programs.iter().find(|p| p.spec.mod_id == mod_id)?;
        match &program.state {
            State::Running(live) => Some(live.pictures.clone()),
            _ => None,
        }
    }

    /// Looks at the watched files (at most once a second): a changed module is dropped, so the
    /// next call makes it again from the new file. Gives the mods whose program changed.
    pub(crate) fn poll_files(&mut self, now: Instant) -> Vec<String> {
        if self
            .last_watch
            .is_some_and(|last| now.duration_since(last) < WATCH_EVERY)
        {
            return Vec::new();
        }
        self.last_watch = Some(now);
        let mut changed = Vec::new();
        for n in 0..self.programs.len() {
            let program = &self.programs[n];
            let Some(path) = program.spec.watch.clone() else {
                continue;
            };
            let stamp = stamp_of(Some(&path));
            if stamp == program.stamp {
                continue;
            }
            self.programs[n].stamp = stamp;
            match std::fs::read(&path) {
                Ok(bytes) => {
                    let hash = Digest::of(&bytes);
                    let id = self.programs[n].spec.mod_id.clone();
                    if hash == self.programs[n].spec.hash {
                        continue;
                    }
                    log(&format!(
                        "{id}: its program {} changed ({}), made again at its next call",
                        self.programs[n].spec.file,
                        hash.prefix(8)
                    ));
                    self.save_store(n, true);
                    let program = &mut self.programs[n];
                    program.spec.hash = hash;
                    program.spec.load = Box::new(move || Ok(bytes.clone()));
                    program.state = State::Waiting;
                    changed.push(id);
                }
                Err(e) => {
                    let why = format!("its module cannot be read: {e}");
                    self.stop(n, &why);
                    changed.push(self.programs[n].spec.mod_id.clone());
                }
            }
        }
        changed
    }
}

/// The program's `hud.frame` handlers are the manifest's pieces: a piece with no handler or a
/// handler for a piece the manifest does not list is a refusal at the start.
fn check_pieces(pieces: &[String], registered: &Registered) -> Result<(), String> {
    let handled: Vec<&str> = registered
        .registrations
        .iter()
        .filter(|r| r.event == Event::HudFrame)
        .filter_map(|r| match &r.param {
            Param::Piece(id) => Some(id.as_str()),
            _ => None,
        })
        .collect();
    if let Some(piece) = handled.iter().find(|id| !pieces.iter().any(|p| p == **id)) {
        return Err(format!(
            "it registered a HUD handler for the piece `{piece}`, which the mod's manifest does not list"
        ));
    }
    if let Some(piece) = pieces.iter().find(|p| !handled.contains(&p.as_str())) {
        return Err(format!(
            "the mod's manifest lists the HUD piece `{piece}`, which the program has no handler for"
        ));
    }
    Ok(())
}

/// The size and time of the file, to tell whether it changed.
fn stamp_of(path: Option<&std::path::Path>) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(path?).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// How a failed call counts in the policy: running over the allowance or giving too much is a
/// bad call (a frame is skipped), the rest is the program's fault for good.
fn outcome_of(event: Event, e: &ProgramError) -> Outcome {
    // A piece's handler that gives up on a frame (it returned its failure) is a frame not drawn,
    // as a frame over its allowance or drawn wrongly is: forgiven a few times, then the stop.
    let gave_up_on_a_frame = event == Event::HudFrame && matches!(e, ProgramError::Failed { .. });
    if is_fatal(e) && !gave_up_on_a_frame {
        Outcome::Fatal(e.to_string())
    } else {
        Outcome::Bad(e.to_string())
    }
}

/// What the game does after a call.
enum Verdict {
    Keep,
    /// A piece's call that drew nothing; the piece goes on.
    Skip,
    /// The piece is switched off, for this reason.
    PieceOff(String),
    /// The program is stopped, for this reason.
    Stop(String),
}

/// Whether the piece is switched off.
fn is_off(live: &Live, piece: &PieceId) -> bool {
    live.off.iter().any(|off| off.piece == *piece)
}

/// The record of the HUD piece `id`, made when it is first called.
fn hud_piece<'a>(live: &'a mut Live, id: &str) -> &'a mut HudPiece {
    let k = match live.hud_pieces.iter().position(|(p, _)| p == id) {
        Some(k) => k,
        None => {
            live.hud_pieces.push((id.to_owned(), HudPiece::new()));
            live.hud_pieces.len() - 1
        }
    };
    &mut live.hud_pieces[k].1
}

/// Whether a failed call of an editor event is only skipped: an overlay that ran out of time (a
/// slow machine, and the next frame asks again) is not held against its handler. Running
/// out of instructions or any misbehaviour still is.
pub(super) fn skips_late_call(event: EditorEvent, e: &ProgramError) -> bool {
    event == EditorEvent::Overlay && matches!(e, ProgramError::TookTooLong(_))
}

/// Whether a failed call of an editor event is the program refusing that one call (it ended with
/// a status and a reason, as an older program does for an event kind it does not know): it is
/// counted against its handler like a refused answer, and the program is not stopped for it.
/// Traps, memory and host faults still stop it.
fn gives_up_on_one_call(e: &ProgramError) -> bool {
    matches!(e, ProgramError::Failed { .. })
}

/// Whether a failed call is the program's fault for good (a trap, memory that ran out, a host
/// fault), not only a call over its allowance or a refused answer.
fn is_fatal(e: &ProgramError) -> bool {
    !matches!(
        e,
        ProgramError::OutOfFuel | ProgramError::TookTooLong(_) | ProgramError::Misbehaved(_)
    )
}

/// Whether a failed call was cut off in the middle of a function (out of instructions or time),
/// which leaves the program's memory half-changed: its instance is not used again.
pub(super) fn abandons_instance(e: &ProgramError) -> bool {
    matches!(e, ProgramError::OutOfFuel | ProgramError::TookTooLong(_))
}

/// What the player is told when a program's instance is thrown away.
fn restart_notice(mod_name: &str, file: &str, what: &str) -> String {
    format!(
        "The mod {mod_name}'s program {file} took too long in its {what} call and was stopped. It was restarted and lost what it held in memory."
    )
}

fn log(text: &str) {
    crate::program_log::log(&format!("mods: {text}"));
}

/// The program's lines in the log, until the session's cap of them is used.
fn write_log(id: &str, kept: &mut u32, lines: &[LogLine]) {
    for line in lines {
        if *kept >= SESSION_LOG_LINES {
            if *kept == SESSION_LOG_LINES {
                *kept += 1;
                log(&format!(
                    "{id}: the program's log is full; its later lines are dropped"
                ));
            }
            return;
        }
        *kept += 1;
        let level = match line.level {
            log_level::ERROR => "error",
            log_level::WARN => "warn",
            log_level::INFO => "info",
            _ => "debug",
        };
        let text: String = line.text.chars().take(MAX_LOG_LINE_BYTES).collect();
        crate::program_log::log(&format!("program of {id} [{level}]: {text}"));
    }
}
