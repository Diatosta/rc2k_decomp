//! The advanced page's state and actions: the values the rows show (the live ones until a row is
//! stepped), a step of a row, and "apply", which makes the changed rows real: a switch of
//! `var\ral.cfg` is set in the game's variable when it takes effect at once or in the next race,
//! and written to the file as the game reads it; the drawing threads and the renderer go to
//! the options file (saved when the page is left, `ScreenId::changes_settings`). A changed renderer
//! is also swapped in at once on the desktop (`shell::screen::swap_renderer`); the handheld's is only
//! the one tried first at the next start.

use crate::errors::Refused;
use crate::owners::Owners;
use crate::platform::caps;
use rc2k_core::options::advanced::{
    FIRST_MODS_PART, Kind, ModsAction, ModsView, Part, ROW_SLOTS, ROWS, Renderer, Values, When,
    flag_number, flag_shown, mod_row, mods_action, mods_actions_part, mods_step_part, mods_view,
    next_part, part, rows_on_page, set_key,
};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The part of the page shown (`options::advanced::part`): 0 the first `PAGE_ROWS` rows, 1 the
/// rest, 2 on the mods.
static PAGE: AtomicUsize = AtomicUsize::new(0);

/// Whether the screen is the mods' page (opened from the options menu) and not the advanced
/// page: the two share the screen and tell apart by this.
static MODS_PAGE: AtomicBool = AtomicBool::new(false);

/// The place in the list of the mod whose settings the mods' page shows, or `NO_MOD` while it shows
/// the list.
static OPEN_MOD: AtomicUsize = AtomicUsize::new(NO_MOD);
const NO_MOD: usize = usize::MAX;

/// Whether the open mod's page shows its HUD pieces instead of its settings.
static HUD_OPEN: AtomicBool = AtomicBool::new(false);

/// Whether the open mod's page shows its HUD pieces.
pub fn hud_open() -> bool {
    HUD_OPEN.load(Ordering::Relaxed)
}

/// The text id of the screen's title (the label at the top right), which a program's page leaves
/// blank to draw its own.
fn set_title(o: Owners<'static>, string: u32) {
    let title = &o.menus.tables.menus.labels.advanced_labels;
    title.set(crate::menu::menus_store::LabelData {
        string,
        ..title.get()
    });
}

/// The menu entries the open mod's program adds to the mods' page (`Place::ModsPages`): asked when
/// the mod's page opens and again after each pick, shown on a page of their own.
struct ModMenu {
    rows: Vec<rc2k_core::menu::places::Row>,
    /// Whether their page shows.
    open: bool,
    page: usize,
}

static MOD_MENU: Mutex<ModMenu> = Mutex::new(ModMenu {
    rows: Vec::new(),
    open: false,
    page: 0,
});

/// How many entries a page of them shows (the mods' list part's ten, so the notes fit under).
pub const MENU_PER_PAGE: usize = rc2k_core::options::advanced::MODS_PER_PAGE;

fn mod_menu() -> std::sync::MutexGuard<'static, ModMenu> {
    MOD_MENU
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether the open mod's menu entries show.
pub fn menu_open() -> bool {
    mod_menu().open
}

/// The open mod's menu entries (none while it shows none) and the page of them shown.
pub fn menu_rows() -> (Vec<rc2k_core::menu::places::Row>, usize) {
    let menu = mod_menu();
    (menu.rows.clone(), menu.page)
}

/// The mods' page waits for the mod to remove: the next mod chosen (Enter) is removed, after the
/// question.
static REMOVING: AtomicBool = AtomicBool::new(false);

/// Whether the mods' page waits for the mod to remove.
pub fn removing() -> bool {
    REMOVING.load(Ordering::Relaxed)
}

/// The part of the page shown.
pub fn page() -> usize {
    PAGE.load(Ordering::Relaxed)
}

/// The place of the mod whose settings the mods' page shows, if it shows them.
pub fn open_mod() -> Option<usize> {
    Some(OPEN_MOD.load(Ordering::Relaxed)).filter(|&place| place != NO_MOD)
}

/// How many game flows a page started are running (a race and its screens). The page is
/// still open under them, but its keys are not theirs.
static HANDED_OVER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The page hands the player over to a game flow (a race and the screens after it) for the
/// lifetime of the value: while it lives the screens of the flow have the keys to themselves,
/// where Escape would otherwise close the page under them (and move the highlight of the screen
/// that has it, past its menu's end).
pub(crate) struct HandedOver(());

impl HandedOver {
    pub(crate) fn begin() -> Self {
        HANDED_OVER.fetch_add(1, Ordering::Relaxed);
        HandedOver(())
    }
}

impl Drop for HandedOver {
    fn drop(&mut self) {
        HANDED_OVER.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Whether the page's own screen has the keys (no flow it started is running).
fn keys_are_the_pages() -> bool {
    HANDED_OVER.load(Ordering::Relaxed) == 0
}

/// Escape: on a mod's settings page, back to the list (true: the key is used); anywhere else it
/// is the screen's own (false).
pub(super) fn escape_goes_back(o: Owners<'static>) -> Result<bool, Refused> {
    if !keys_are_the_pages() {
        return Ok(false);
    }
    if crate::menu::program_page::is_open() {
        return Ok(crate::menu::program_page::escape(o));
    }
    if REMOVING.swap(false, Ordering::Relaxed) {
        return Ok(true);
    }
    if close_hud(o) || close_menu(o) {
        return Ok(true);
    }
    if actions_shown() {
        toggle_mods_actions(o);
        return Ok(true);
    }
    if open_mod().is_none() {
        return Ok(false);
    }
    turn_page(o)?;
    Ok(true)
}

/// The screen has been left: no mod's page stays open for the next screen's Escape.
pub(super) fn close() {
    crate::menu::program_page::close();
    HUD_OPEN.store(false, Ordering::Relaxed);
    *mod_menu() = ModMenu {
        rows: Vec::new(),
        open: false,
        page: 0,
    };
    OPEN_MOD.store(NO_MOD, Ordering::Relaxed);
    REMOVING.store(false, Ordering::Relaxed);
}

/// The page shows its next part (the first after the last); on a mod's settings, the list again,
/// on the part the mod is on.
pub(super) fn turn_page(o: Owners<'static>) -> Result<(), Refused> {
    if crate::menu::program_page::is_open() {
        crate::menu::program_page::turn_screen(o);
        return Ok(());
    }
    // The removal in wait stays on across the list's parts: only the Escape key (above) ends it.
    if close_hud(o) {
        return Ok(());
    }
    if menu_open() {
        // A long list goes on to its next page; a short one, or the last, back to the mod's page.
        let mut menu = mod_menu();
        let pages = rc2k_core::menu::places::pages(menu.rows.len(), MENU_PER_PAGE);
        if pages > 1 {
            menu.page =
                rc2k_core::menu::places::next_page(menu.page, menu.rows.len(), MENU_PER_PAGE);
            drop(menu);
            highlight(o, FIRST_ROW_ITEM);
        } else {
            drop(menu);
            close_menu(o);
        }
        return Ok(());
    }
    if let Some(place) = open_mod() {
        let (page, slot) = mod_row(place);
        PAGE.store(page, Ordering::Relaxed);
        OPEN_MOD.store(NO_MOD, Ordering::Relaxed);
        highlight(o, FIRST_ROW_ITEM + slot as u32);
        return Ok(());
    }
    if MODS_PAGE.load(Ordering::Relaxed) {
        step_mods_part(o, true);
    } else {
        PAGE.store(next_part(page()), Ordering::Relaxed);
    }
    Ok(())
}

/// The mods' list turns one part on (`up`) or back, round its ends (the page selector's keys); the
/// highlight stays on the selector. Nothing off the list.
pub(super) fn step_mods_part(o: Owners<'static>, up: bool) {
    if !MODS_PAGE.load(Ordering::Relaxed)
        || open_mod().is_some()
        || !matches!(part(page()), Part::Mods(n) if matches!(mods_view(n, crate::mods::rows().len()), ModsView::List(_)))
    {
        return;
    }
    let to = mods_step_part(page(), crate::mods::rows().len(), up);
    if to != page() {
        PAGE.store(to, Ordering::Relaxed);
        crate::sound::play_menu_sound::play_menu_sound(
            o.sound,
            o.audio,
            o.menus,
            &o.system.session.picture_clock,
            1,
        );
    }
}

/// The mods' list part the actions were opened from, which the page goes back to.
static LIST_PART: AtomicUsize = AtomicUsize::new(0);

/// Whether the mods' page shows its actions.
fn actions_shown() -> bool {
    MODS_PAGE.load(Ordering::Relaxed)
        && open_mod().is_none()
        && matches!(part(page()), Part::Mods(n) if matches!(mods_view(n, crate::mods::rows().len()), ModsView::Actions))
}

/// The button under the mods' list's selector: the actions open, with the first highlighted; on the
/// actions it goes back to the list, the button highlighted.
fn toggle_mods_actions(o: Owners<'static>) {
    let mods = crate::mods::rows().len();
    if actions_shown() {
        let last = mods_actions_part(mods) - 1;
        PAGE.store(
            LIST_PART.load(Ordering::Relaxed).min(last),
            Ordering::Relaxed,
        );
        REMOVING.store(false, Ordering::Relaxed);
        highlight(o, FIRST_ROW_ITEM + ROW_SLOTS as u32);
    } else {
        LIST_PART.store(page(), Ordering::Relaxed);
        PAGE.store(mods_actions_part(mods), Ordering::Relaxed);
        highlight(o, FIRST_ROW_ITEM);
    }
}

/// The HUD page of the open mod, if it shows, goes back to the mod's page with the HUD row
/// highlighted (true: it was open).
fn close_hud(o: Owners<'static>) -> bool {
    if !HUD_OPEN.swap(false, Ordering::Relaxed) {
        return false;
    }
    let row = open_mod().map_or(0, |place| 1 + crate::mods::settings_of(place).len());
    highlight(o, FIRST_ROW_ITEM + row as u32);
    true
}

/// The open mod's menu entries' page, if it shows, goes back to the mod's page with their row
/// highlighted (true: it was open).
fn close_menu(o: Owners<'static>) -> bool {
    {
        let mut menu = mod_menu();
        if !menu.open {
            return false;
        }
        menu.open = false;
        menu.page = 0;
    }
    let row = open_mod().map_or(0, menu_row_of);
    highlight(o, FIRST_ROW_ITEM + row as u32);
    true
}

/// The row of the open mod's page that opens its menu entries: after its switch, its settings and
/// its HUD pieces' row.
pub fn menu_row_of(place: usize) -> usize {
    1 + crate::mods::settings_of(place).len()
        + usize::from(!crate::mods::hud_pieces_at(place).is_empty())
}

/// The open mod's menu entries asked for again (the mod's program is called).
fn refresh_menu(o: Owners<'static>) {
    let id = open_mod().and_then(|place| crate::mods::rows().get(place).map(|row| row.id.clone()));
    let rows = id.map_or_else(Vec::new, |id| {
        crate::programs::menus::entries_of(o, &id, rc2k_program::menu::Place::ModsPages)
    });
    let mut menu = mod_menu();
    menu.page = rc2k_core::menu::places::clamp_page(menu.page, rows.len(), MENU_PER_PAGE);
    menu.rows = rows;
}

/// The highlight put on item `item`. The screen's loop keeps the highlight in its saved item
/// around an item's action and puts it back after it, so an action that moves the highlight (a mod's
/// page opens on its first row) has to move the saved one too.
fn highlight(o: Owners<'static>, item: u32) {
    o.menus.screens.loop_flags.write().item = item;
    o.menus
        .screens
        .items
        .set_current(crate::menu::screen_items_store::slot::ADVANCED, item);
}

/// The highlight put on the row slot `slot` (from 0) of the screen.
pub(super) fn highlight_row(o: Owners<'static>, slot: usize) {
    highlight(o, FIRST_ROW_ITEM + slot as u32);
}

/// A program's page opened from the open mod's menu entries ends: the entries are shown again, asked
/// for again as the program may have changed them, with the title the Mods page has.
pub(super) fn back_to_mod_menu(o: Owners<'static>) {
    set_title(o, rc2k_core::strings::own::id::MODS_BUTTON);
    refresh_menu(o);
    highlight(o, FIRST_ROW_ITEM);
}

/// The "new mod" form is over without a mod: the Mods page shows its actions again, with the
/// highlight on the row that opened the form.
pub(super) fn back_to_mods_actions(o: Owners<'static>) {
    set_title(o, rc2k_core::strings::own::id::MODS_BUTTON);
    highlight(o, FIRST_ROW_ITEM);
}

/// The "new mod" form made its mod: the Mods page shows its list again (the page and the highlight
/// were put on the new mod).
pub(super) fn back_to_mods_list(o: Owners<'static>) {
    set_title(o, rc2k_core::strings::own::id::MODS_BUTTON);
}

/// The Mods page's "new mod" row: the game's own form opens on the screen, as a program's page
/// does.
fn open_new_mod_form(o: Owners<'static>) -> Result<(), Refused> {
    if crate::mods::changes_wait() {
        crate::notices::notice_with(rc2k_core::strings::own::id::MODS_BUSY, "");
        return Ok(());
    }
    crate::menu::new_mod_page::begin();
    set_title(o, rc2k_core::strings::own::id::BLANK);
    if !crate::menu::program_page::open(o, "", "", 0, crate::menu::program_page::Origin::NewMod) {
        crate::menu::new_mod_page::end();
        set_title(o, rc2k_core::strings::own::id::MODS_BUTTON);
    }
    reload_background(o)
}

/// The screen opened on the pages of the mod's program, from page `page` (the rally modes' entry
/// of the mod was picked). False: the program gave no page.
pub(super) fn open_page(o: Owners<'static>, mod_id: &str, mod_name: &str, page: u32) -> bool {
    open(o, false);
    set_title(o, rc2k_core::strings::own::id::BLANK);
    crate::menu::program_page::open(
        o,
        mod_id,
        mod_name,
        page,
        crate::menu::program_page::Origin::RallyModes,
    )
}

/// The pages of the mod's program opened as the service of its rally, from page `page`, over the
/// page the rally was started from (which is put back when they end). False: the program gave no
/// page.
pub(super) fn open_service_page(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    page: u32,
) -> bool {
    open(o, false);
    set_title(o, rc2k_core::strings::own::id::BLANK);
    crate::menu::program_page::open(
        o,
        mod_id,
        mod_name,
        page,
        crate::menu::program_page::Origin::Service,
    )
}

/// What `f` runs with the page's keys: the rally the page started is running, and the screens `f`
/// shows are the page's own again.
pub(super) fn with_own_keys<T>(f: impl FnOnce() -> T) -> T {
    let handed = HANDED_OVER.swap(0, Ordering::Relaxed);
    let result = f();
    HANDED_OVER.store(handed, Ordering::Relaxed);
    result
}

/// What the page shows and what the game and the files have been given so far.
struct State {
    shown: Values,
    applied: Values,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The numbers `var\ral.cfg`'s text gives its switches (none when it does not parse).
fn file_numbers(text: &[u8]) -> Vec<(rc2k_core::files::settings::Setting, u32)> {
    let mut with_nul = text.to_vec();
    with_nul.push(0);
    rc2k_core::files::settings::parse_settings(&with_nul, &crate::strings::same_text::case_table())
        .unwrap_or_default()
}

/// A switch's number among the parsed ones, if it is there (the first line of the key).
fn file_number(numbers: &[(rc2k_core::files::settings::Setting, u32)], key: &str) -> Option<u32> {
    numbers
        .iter()
        .find(|(setting, _)| setting.name() == key.as_bytes())
        .map(|(_, number)| *number)
}

fn cfg_path() -> std::path::PathBuf {
    crate::files::host_path(b"var\\ral.cfg")
}

/// The text of `var\ral.cfg` to change and write back: empty when there is no file yet. A file
/// that is there and cannot be read is the reason, so that it is never written over with only
/// the keys of this page.
fn cfg_text_to_change() -> Result<Vec<u8>, String> {
    cfg_text_of(std::fs::read(cfg_path()))
}

fn cfg_text_of(read: std::io::Result<Vec<u8>>) -> Result<Vec<u8>, String> {
    match read {
        Ok(text) => Ok(text),
        Err(e) if crate::files::is_no_such_file(&e) => Ok(Vec::new()),
        Err(e) => Err(format!(
            "var\\ral.cfg could not be read, so it is not written: {e}"
        )),
    }
}

/// The values as the game and its files have them now: the live variables, except for the rows
/// that take effect at the next start, which show what the file says.
fn current(o: Owners<'static>) -> Values {
    // The file is parsed once for all rows.
    let file = file_numbers(&std::fs::read(cfg_path()).unwrap_or_default());
    let mut flags = [false; ROWS.len()];
    for (n, row) in ROWS.iter().enumerate() {
        if let Kind::Flag { key, inverted } = row.kind {
            let live = crate::settings::read_settings::value_of(o, key).unwrap_or(0);
            let number = if row.when == When::NextStart {
                file_number(&file, key).unwrap_or(live)
            } else {
                live
            };
            flags[n] = flag_shown(inverted, number);
        }
    }
    Values {
        threads: crate::scene::workers::threads() as u32,
        renderer: Renderer::of(crate::render::choice::wanted().as_deref()),
        quit_pictures: crate::drive::quit_question::pictures_on(),
        smooth_frames: crate::race::blend::smooth_on(),
        auto_save_replays: crate::saves::auto_save::replays_on(),
        auto_save_progress: crate::saves::auto_save::progress_on(),
        opponents: crate::race::opponents::chosen(),
        flags,
    }
}

/// The renderer the page was opened with or the last Apply asked for.
pub fn applied_renderer(o: Owners<'static>) -> Renderer {
    shown(o);
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .map_or(Renderer::Gpu, |state| state.applied.renderer)
}

/// Drops what was stepped and not applied (the page is opened), and sets the screen to the
/// advanced page or, with `mods`, the mods' page: its first part and its title.
pub(super) fn open(o: Owners<'static>, mods: bool) {
    MODS_PAGE.store(mods, Ordering::Relaxed);
    PAGE.store(if mods { FIRST_MODS_PART } else { 0 }, Ordering::Relaxed);
    OPEN_MOD.store(NO_MOD, Ordering::Relaxed);
    HUD_OPEN.store(false, Ordering::Relaxed);
    REMOVING.store(false, Ordering::Relaxed);
    set_title(
        o,
        if mods {
            rc2k_core::strings::own::id::MODS_BUTTON
        } else {
            rc2k_core::strings::own::id::ADVANCED
        },
    );
    if let Ok(mut state) = STATE.lock() {
        *state = None;
    }
}

/// The values the page shows.
pub fn shown(o: Owners<'static>) -> Values {
    let mut state = STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state
        .get_or_insert_with(|| {
            let now = current(o);
            State {
                shown: now,
                applied: now,
            }
        })
        .shown
}

/// The item slot `row` of the part shown, stepped one: on the settings' parts the part's rows
/// start at its first; on the mods' part the mod moves one place earlier (left) or later
/// (right) in the order they are looked in, at once; on a mod's own page, a setting is stepped.
pub fn step(o: Owners<'static>, row: u8, up: bool) -> Result<(), Refused> {
    if crate::menu::program_page::is_open() {
        return crate::menu::program_page::step(o, row, up);
    }
    let first = match part(page()) {
        Part::Settings(n) => rows_on_page(n, caps::STAGE_EDITOR, caps::SHARE_SHEET).start,
        Part::Mods(_) if open_mod().is_some() => return step_open_mod(o, row, up),
        Part::Mods(n) => {
            return match mods_view(n, crate::mods::rows().len()) {
                ModsView::Actions => mods_action_row(o, row),
                ModsView::List(places) => move_mod(o, places.start + usize::from(row), up),
            };
        }
    };
    let row = first as u8 + row;
    if usize::from(row) >= ROWS.len() {
        return Ok(());
    }
    match ROWS[usize::from(row)].kind {
        Kind::StageEditor => {
            // Either key, as Enter, opens the list of stages.
            #[cfg(debug_ui)]
            crate::editor::ask();
            return Ok(());
        }
        Kind::Extra => {
            // An action: either key, or a tap, opens the share sheet.
            crate::platform::share_log();
            return Ok(());
        }
        _ => {}
    }
    shown(o);
    let mut guard = STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(state) = guard.as_mut() {
        let most = crate::scene::workers::most_threads() as u32;
        state
            .shown
            .step(usize::from(row), up, most, caps::OPENGL_CHOICE);
    }
    Ok(())
}

/// A key on the row slot `row` of the mods' page's actions: add a mod, or the start (or the end) of
/// the removal of one (which goes back to the list to choose it).
fn mods_action_row(o: Owners<'static>, row: u8) -> Result<(), Refused> {
    let action = mods_action(usize::from(row), crate::mods::pick::PICKERS);
    if action.is_some() && crate::mods::safe_mode() {
        // Nothing is added, looked for or removed while no mod is read.
        crate::mods::refuse_in_safe_mode();
        return Ok(());
    }
    if !matches!(action, Some(ModsAction::Remove)) {
        REMOVING.store(false, Ordering::Relaxed);
    }
    match action {
        Some(ModsAction::New) => open_new_mod_form(o),
        Some(ModsAction::Add) => crate::menu::mods_install::add(o, false),
        Some(ModsAction::AddFolder) => crate::menu::mods_install::add(o, true),
        Some(ModsAction::Rescan) => crate::menu::mods_install::look_again(o),
        Some(ModsAction::Remove) => {
            // The mod to remove is chosen in the list: the page goes back to it.
            if !REMOVING.fetch_xor(true, Ordering::Relaxed) {
                PAGE.store(FIRST_MODS_PART, Ordering::Relaxed);
                highlight(o, FIRST_ROW_ITEM);
            }
            Ok(())
        }
        None => Ok(()),
    }
}

/// The page and the highlight put on the mod at `place` (it was just added), and the page's
/// background loaded again after the scene's reading.
pub(super) fn show_mod(o: Owners<'static>, place: usize) -> Result<(), Refused> {
    let (page, slot) = mod_row(place);
    PAGE.store(page, Ordering::Relaxed);
    reload_background(o)?;
    highlight(o, FIRST_ROW_ITEM + slot as u32);
    Ok(())
}

/// The page's background loaded again after the scene was read again.
pub(super) fn background_again(o: Owners<'static>) -> Result<(), Refused> {
    reload_background(o)
}

/// The mod at `place` one place later (`later`) or earlier; the page and the highlight go with
/// it, so a key pressed again moves the same mod.
fn move_mod(o: Owners<'static>, place: usize, later: bool) -> Result<(), Refused> {
    if place >= crate::mods::rows().len() {
        return Ok(());
    }
    if crate::mods::safe_mode() {
        crate::mods::refuse_in_safe_mode();
        return Ok(());
    }
    let (page, slot) = mod_row(crate::mods::move_one(place, later));
    PAGE.store(page, Ordering::Relaxed);
    highlight(o, FIRST_ROW_ITEM + slot as u32);
    apply_mods(o)
}

/// A key on a row of the open mod's page: the first row switches the mod, the others step a setting.
fn step_open_mod(o: Owners<'static>, row: u8, up: bool) -> Result<(), Refused> {
    let Some(place) = open_mod() else {
        return Ok(());
    };
    if hud_open() {
        return step_hud(o, place, row, up);
    }
    if menu_open() {
        return pick_entry(o, row);
    }
    if row == 0 {
        if crate::mods::safe_mode() {
            crate::mods::refuse_in_safe_mode();
            return Ok(());
        }
        crate::mods::toggle(place);
        apply_mods(o)?;
        // The mod's program is in force or not now: what it adds is asked for again.
        refresh_menu(o);
        return Ok(());
    }
    if crate::mods::rows()
        .get(place)
        .is_some_and(|row| matches!(row.status, crate::mods::Status::Refused(_)))
    {
        // A refused mod has no settings, HUD pieces or entries in force: its rows are its stages.
        // They are opened, not stepped.
        if up {
            open_repair(place, usize::from(row) - 1);
        }
        return Ok(());
    }
    let settings = crate::mods::settings_of(place).len();
    let hud = !crate::mods::hud_pieces_at(place).is_empty();
    if usize::from(row) == 1 + settings && hud {
        // The row of the HUD pieces opens their page.
        HUD_OPEN.store(true, Ordering::Relaxed);
        highlight(o, FIRST_ROW_ITEM);
        return Ok(());
    }
    if usize::from(row) == 1 + settings + usize::from(hud) && !mod_menu().rows.is_empty() {
        // The row of the mod's menu entries opens their page, the entries asked for again.
        refresh_menu(o);
        let mut menu = mod_menu();
        menu.open = !menu.rows.is_empty();
        menu.page = 0;
        drop(menu);
        highlight(o, FIRST_ROW_ITEM);
        return Ok(());
    }
    if usize::from(row) > settings {
        return Ok(());
    }
    crate::mods::step_setting(place, usize::from(row) - 1, up);
    crate::mods::apply_values(o)?;
    reload_background(o)
}

/// A stage of a refused mod that its page offers to open in the stage editor.
pub struct Repair {
    /// The stage's folder name.
    #[cfg(debug_ui)]
    pub stage: String,
    /// The name it is shown by.
    pub shown: String,
}

/// The most stages a refused mod's page offers: the rows leave room for the whole reason under
/// them. The stage editor's own list has them all.
#[cfg(debug_ui)]
const REPAIRS_MOST: usize = 5;

/// The stages of the mod of `row` its page offers to put right (none for a mod that is not refused,
/// or in a build without the stage editor).
pub fn repairs(row: &crate::mods::Row) -> Vec<Repair> {
    #[cfg(debug_ui)]
    if matches!(row.status, crate::mods::Status::Refused(_)) {
        return crate::mods::repair::offered(&row.id)
            .into_iter()
            .take(REPAIRS_MOST)
            .map(|to| Repair {
                stage: to.stage,
                shown: to.shown,
            })
            .collect();
    }
    let _ = row;
    Vec::new()
}

/// The row of a refused mod's page under its switch, chosen: the stage `n` it offers is opened in
/// the stage editor.
fn open_repair(place: usize, n: usize) {
    #[cfg(debug_ui)]
    if let Some(row) = crate::mods::rows().get(place)
        && let Some(repair) = repairs(row).get(n)
    {
        crate::editor::ask_repair(&row.id, &repair.stage);
    }
    #[cfg(not(debug_ui))]
    let _ = (place, n);
}

/// Whether the mod at `place` has anything to set back to its defaults: a setting or a HUD piece.
/// Its page has the "defaults" button for it.
pub fn has_defaults(place: usize) -> bool {
    !crate::mods::settings_of(place).is_empty() || !crate::mods::hud_pieces_at(place).is_empty()
}

/// Sets every value of the mod at `place` (its settings and its HUD pieces' choices)
/// back to its defaults, after a question. Values that only the rules read are not read in again
/// (`mods::apply_values` reads files again for the settings that pick files alone).
fn reset_values(o: Owners<'static>, place: usize) -> Result<(), Refused> {
    use rc2k_core::strings::own::id;
    if !crate::error_dialog::ask_yes(id::MODS_DEFAULTS_TITLE, id::MODS_DEFAULTS_ASK, 0) {
        return Ok(());
    }
    crate::mods::reset_settings(place);
    crate::programs::hud::reset_choices(&crate::mods::hud_pieces_at(place));
    crate::mods::apply_values(o)?;
    reload_background(o)
}

/// A key on the row slot `row` of the page of the open mod's menu entries: the entry is picked, its
/// mod's program is asked what to do and what it answers is done (`programs::menus::pick`), and the
/// entries are asked for again, as the pick may have changed them.
fn pick_entry(o: Owners<'static>, row: u8) -> Result<(), Refused> {
    use crate::programs::menus::Picked;
    let (rows, page) = menu_rows();
    let first = rc2k_core::menu::places::page_rows(page, rows.len(), MENU_PER_PAGE).start;
    let Some(entry) = rows.get(first + usize::from(row)) else {
        return Ok(());
    };
    let picked =
        crate::programs::menus::pick(o, rc2k_program::menu::Place::ModsPages, entry, page as u32)?;
    match picked {
        Picked::OpenSettings => {
            close_menu(o);
        }
        Picked::OpenPage(first) => {
            if let rc2k_core::menu::places::Origin::Mod {
                mod_id, mod_name, ..
            } = &entry.origin
            {
                set_title(o, rc2k_core::strings::own::id::BLANK);
                if !crate::menu::program_page::open(
                    o,
                    mod_id,
                    mod_name,
                    first,
                    crate::menu::program_page::Origin::ModsPage,
                ) {
                    set_title(o, rc2k_core::strings::own::id::MODS_BUTTON);
                    refresh_menu(o);
                }
            }
        }
        // No page is open to close.
        Picked::Done | Picked::NotAnEntry | Picked::ClosePage => refresh_menu(o),
    }
    reload_background(o)
}

/// A key on a row of the HUD page of the mod at `place`: the rows each piece offers, in the order
/// of `Row::ALL`.
fn step_hud(o: Owners<'static>, place: usize, row: u8, up: bool) -> Result<(), Refused> {
    let pieces = crate::mods::hud_pieces_at(place);
    // Each piece lists the rows it offers, one after the other.
    let mut at = usize::from(row);
    for piece in &pieces {
        let offered = &piece.def.options;
        if at < offered.len() {
            crate::programs::hud::step_choice(piece, offered[at], up);
            break;
        }
        at -= offered.len();
    }
    reload_background(o)
}

/// The mods' list put in force. Reading the front end's scene again leaves the picture buffer
/// with the scene's own pictures, so the page's background is loaded again after it.
fn apply_mods(o: Owners<'static>) -> Result<(), Refused> {
    crate::mods::apply(o)?;
    reload_background(o)
}

/// The page's background loaded again.
pub(super) fn reload_background(o: Owners<'static>) -> Result<(), Refused> {
    crate::menu::load_background::load_background_laid_in(
        &o.menus.texts.visual_options_picture,
        &mut crate::text::draw_text::GameCanvas::new(o.gfx),
        o.menus,
        o.gfx,
        o.system,
        &mut |gfx| crate::menu::program_page::lay_pictures(gfx),
    )
}

/// The number of the menu item of the first row slot (the back button is the first item).
pub const FIRST_ROW_ITEM: u32 = 2;

/// Enter on the item slot `row` of the part shown: on the settings' parts, the deletion row asks
/// and deletes (the settings' other rows are stepped with the left and right keys, so nothing
/// here); on the mods' part, the mod is switched on or off at once.
pub(super) fn choose(o: Owners<'static>, row: u8) -> Result<(), Refused> {
    if crate::menu::program_page::is_open() {
        return crate::menu::program_page::choose(o, row);
    }
    match part(page()) {
        Part::Settings(n) => {
            let at =
                rows_on_page(n, caps::STAGE_EDITOR, caps::SHARE_SHEET).start + usize::from(row);
            match ROWS.get(at).map(|r| r.kind) {
                Some(Kind::DeleteData) => crate::saves::delete_all::choose(o),
                #[cfg(debug_ui)]
                #[cfg(debug_ui)]
                Some(Kind::StageEditor) => {
                    crate::editor::ask();
                    Ok(())
                }
                _ => Ok(()),
            }
        }
        Part::Mods(_) if open_mod().is_some() => step_open_mod(o, row, true),
        Part::Mods(n) => {
            let places = match mods_view(n, crate::mods::rows().len()) {
                ModsView::Actions => return mods_action_row(o, row),
                ModsView::List(places) => places,
            };
            let place = places.start + usize::from(row);
            if removing() && place < crate::mods::rows().len() {
                REMOVING.store(false, Ordering::Relaxed);
                return crate::menu::mods_install::remove(o, place);
            }
            let rows = crate::mods::rows();
            // What the mod's program adds to its page is asked for here, once.
            let entries = rows.get(place).map(|mod_row| {
                crate::programs::menus::entries_of(
                    o,
                    &mod_row.id,
                    rc2k_program::menu::Place::ModsPages,
                )
            });
            match rows.get(place) {
                // A mod with settings, HUD pieces or menu entries opens its page, where it is
                // switched with the first row; a refused one, where its reason is whole and what
                // can be put right is offered.
                Some(mod_row)
                    if matches!(mod_row.status, crate::mods::Status::Refused(_))
                        || mod_row.settings > 0
                        || mod_row.hud_pieces > 0
                        || entries.as_ref().is_some_and(|e| !e.is_empty()) =>
                {
                    OPEN_MOD.store(place, Ordering::Relaxed);
                    {
                        let mut menu = mod_menu();
                        menu.rows = entries.unwrap_or_default();
                        menu.page = 0;
                        menu.open = false;
                    }
                    highlight(o, FIRST_ROW_ITEM);
                }
                Some(_) if crate::mods::safe_mode() => crate::mods::refuse_in_safe_mode(),
                Some(_) => {
                    crate::mods::toggle(place);
                    apply_mods(o)?;
                }
                None => {}
            }
            Ok(())
        }
    }
}

/// The renderer swapped for `renderer` at once where the platform can (the desktop's); the
/// swap's failure is logged and the page keeps saying "next start" beside the renderer, as the
/// one that runs is not the one chosen.
fn swap_renderer(o: &Owners<'static>, renderer: Renderer) {
    #[cfg(not(handheld))]
    {
        use crate::render::choice::Wish;
        let wish = match renderer {
            Renderer::Gpu => Wish::GpuFirst,
            Renderer::Gl => Wish::Gl,
            Renderer::Software => Wish::Software,
        };
        if let Err(why) = crate::shell::screen::swap_renderer(o, wish) {
            crate::program_log::log(&format!(
                "advanced: the renderer {} was not swapped in: {why}",
                renderer.name()
            ));
        }
    }
    // The handheld's GL ES context is made once for the program's life (the panel's EGL
    // surface): its renderer is tried first at the next start.
    #[cfg(handheld)]
    let _ = (o, renderer);
}

/// The key of `var\ral.cfg` that turns rain and snow off.
const NO_PRECIPITATION: &str = "noprecipitation";

/// Whether rain and snow are on for the next race (shown by the graphics page).
pub fn rain_and_snow_on(o: Owners<'static>) -> bool {
    let number = crate::settings::read_settings::value_of(o, NO_PRECIPITATION).unwrap_or(0);
    flag_shown(true, number)
}

/// The graphics page's rain and snow switch turned over: the game's variable changes (the next
/// race loaded uses it) and the key in `var\ral.cfg` is written as the game reads it.
pub fn toggle_rain_and_snow(o: Owners<'static>) -> Result<(), Refused> {
    set_rain_and_snow(o, !rain_and_snow_on(o))
}

/// Rain and snow on or off for the next race loaded, kept as the graphics page keeps it.
pub fn set_rain_and_snow(o: Owners<'static>, on: bool) -> Result<(), Refused> {
    set_cfg_flag(o, NO_PRECIPITATION, flag_number(true, on));
    Ok(())
}

/// The `var\ral.cfg` key `key` set to `number`: the game's variable changes (the next thing that
/// reads it uses it) and the key is written as the game reads it.
pub fn set_cfg_flag(o: Owners<'static>, key: &str, number: u32) {
    crate::settings::read_settings::set_value(o, key, number);
    let file = match cfg_text_to_change() {
        Ok(text) => set_key(&text, key, number),
        Err(why) => return crate::program_log::log(&format!("settings: {why}")),
    };
    if let Err(e) = crate::files::write_file::write_whole_atomic(&cfg_path(), &file) {
        crate::program_log::log(&format!("settings: var\\ral.cfg could not be written: {e}"));
    }
}

/// Whether the `var\ral.cfg` switch `key` shows on (`inverted`: the key names what is off).
pub fn cfg_flag_shown(o: Owners<'static>, key: &str, inverted: bool) -> bool {
    flag_shown(
        inverted,
        crate::settings::read_settings::value_of(o, key).unwrap_or(0),
    )
}

/// Makes the changed rows real. On a mod's own page (its settings or its HUD pieces) the button
/// is "defaults": it asks and sets the mod's values back to the defaults.
pub fn apply(o: Owners<'static>) -> Result<(), Refused> {
    // On a program's page the item is the page selector: Enter turns its screens on.
    if crate::menu::program_page::is_open() {
        crate::menu::program_page::step_screen(true);
        return Ok(());
    }
    if let Some(place) = open_mod()
        && !menu_open()
    {
        return if has_defaults(place) {
            reset_values(o, place)
        } else {
            Ok(())
        };
    }
    if MODS_PAGE.load(Ordering::Relaxed) && open_mod().is_none() {
        toggle_mods_actions(o);
        return Ok(());
    }
    shown(o);
    let mut guard = STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(state) = guard.as_mut() else {
        return Ok(());
    };
    let (new, old) = (state.shown, state.applied);
    let mut text: Option<Result<Vec<u8>, String>> = None;
    for (n, row) in ROWS.iter().enumerate() {
        match row.kind {
            Kind::Threads if new.threads != old.threads => {
                let most = crate::scene::workers::most_threads() as u32;
                // The most is the default: nothing is kept for it.
                crate::scene::workers::set_threads((new.threads < most).then_some(new.threads));
            }
            Kind::Renderer if new.renderer != old.renderer => {
                // The setting is kept whatever the swap does: a renderer that did not start
                // now is tried first at the next start.
                crate::render::choice::set_wanted(Some(new.renderer.name().to_owned()));
                swap_renderer(&o, new.renderer);
            }
            Kind::QuitPictures if new.quit_pictures != old.quit_pictures => {
                crate::drive::quit_question::set_pictures_on(new.quit_pictures);
            }
            Kind::SmoothFrames if new.smooth_frames != old.smooth_frames => {
                crate::race::blend::set_smooth(new.smooth_frames);
            }
            Kind::AutoSaveReplays if new.auto_save_replays != old.auto_save_replays => {
                crate::saves::auto_save::set_replays_on(new.auto_save_replays);
            }
            Kind::AutoSaveProgress if new.auto_save_progress != old.auto_save_progress => {
                crate::saves::auto_save::set_progress_on(new.auto_save_progress);
            }
            // Both rows are one setting: the first of them sets it.
            Kind::OpponentKinds if new.opponents != old.opponents => {
                crate::race::opponents::set_chosen(new.opponents);
            }
            Kind::Flag { key, inverted } if new.flags[n] != old.flags[n] => {
                let number = flag_number(inverted, new.flags[n]);
                if row.when != When::NextStart {
                    crate::settings::read_settings::set_value(o, key, number);
                }
                let file = text.get_or_insert_with(cfg_text_to_change);
                if let Ok(file) = file {
                    *file = set_key(file, key, number);
                }
            }
            _ => {}
        }
    }
    match text {
        Some(Ok(file)) => {
            if let Err(e) = crate::files::write_file::write_whole_atomic(&cfg_path(), &file) {
                crate::program_log::log(&format!(
                    "advanced: var\\ral.cfg could not be written: {e}"
                ));
            }
        }
        Some(Err(why)) => crate::program_log::log(&format!("advanced: {why}")),
        None => {}
    }
    crate::program_log::log(&format!(
        "advanced: applied {new:?} (running renderer: {:?})",
        crate::render::running_wish()
    ));
    state.applied = new;
    Ok(())
}

#[cfg(test)]
mod hand_over_tests {
    use super::*;

    /// No options file yet is an empty one to add keys to; one that is there and cannot be read
    /// is a reason not to write, never an empty text that would replace every other setting.
    #[test]
    fn an_options_file_that_cannot_be_read_is_not_taken_for_an_empty_one() {
        use std::io::{Error, ErrorKind};
        assert_eq!(cfg_text_of(Ok(b"a = 1".to_vec())), Ok(b"a = 1".to_vec()));
        assert_eq!(
            cfg_text_of(Err(Error::from(ErrorKind::NotFound))),
            Ok(Vec::new())
        );
        let why = cfg_text_of(Err(Error::from(ErrorKind::PermissionDenied))).unwrap_err();
        assert!(why.contains("not written"), "{why}");
    }

    #[test]
    fn the_keys_are_the_flows_while_a_page_has_handed_over_to_one() {
        assert!(keys_are_the_pages());
        {
            let _outer = HandedOver::begin();
            assert!(!keys_are_the_pages());
            {
                let _inner = HandedOver::begin();
                assert!(!keys_are_the_pages());
            }
            assert!(!keys_are_the_pages(), "the outer flow still runs");
        }
        assert!(keys_are_the_pages());
    }
}
