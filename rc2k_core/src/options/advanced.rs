//! The advanced page's rows: the `ral.cfg` switches shown and toggled in the game, the number of
//! parts of a frame drawn at once and the renderer tried first at start. Each row says when a
//! change takes effect (`When`); `ral.cfg` is written back as the game reads it, the other two
//! go to `rc2k.toml` (`options::model::Display`). The last row is an action, not a setting:
//! it deletes the player's saved data after a question.

/// When a changed row takes effect.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    /// At once, at Apply.
    Now,
    /// The next start of the program.
    NextStart,
}

/// What a row holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// How many parts of a frame may draw at once.
    Threads,
    /// The renderer: swapped in at once where the platform can, else tried first at the next
    /// start.
    Renderer,
    /// The race's quit question with the controller's pictures in its text (`rc2k.toml`); off,
    /// the question is the game's own line.
    QuitPictures,
    /// Frames between the simulation's ticks drawn blended (`rc2k.toml`); off, a frame shows the
    /// last tick and the frames are at most a hundred a second.
    SmoothFrames,
    /// Each finished stage's replay saved on its own into the auto replays (`rc2k.toml`).
    AutoSaveReplays,
    /// The championship saved on its own after each stage into the auto saved games
    /// (`rc2k.toml`).
    AutoSaveProgress,
    /// How many different cars the computer drivers of the arcade and of a network race drive
    /// (`rc2k.toml`): the original's three, up to five.
    OpponentKinds,
    /// Which cars those are (`rc2k.toml`): as the original chooses them, or any car.
    Opponents,
    /// A `ral.cfg` switch: the key; `inverted` when the key names what is off (`nofmv`), so the
    /// page shows the feature, not its absence.
    Flag { key: &'static str, inverted: bool },
    /// Not a setting: choosing the row asks, then deletes everything the player has saved
    /// (`saves::wipe`). It shows no value and has nothing to step.
    DeleteData,
    /// Not a setting: the page's last row, which only phones have (`rows_on_page`): it opens the
    /// share sheet with the program's log.
    Extra,
    /// Not a setting: the first part's last row, which only the builds with the debug UI have
    /// (`rows_on_page`): it opens the stage editor's list of stages.
    StageEditor,
}

/// One row.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub kind: Kind,
    pub when: When,
}

const fn flag(key: &'static str, inverted: bool, when: When) -> Row {
    Row {
        kind: Kind::Flag { key, inverted },
        when,
    }
}

/// The rows in the order the page shows them: the first part the drawing and the screen, the
/// second driving, sound and controls.
pub const ROWS: [Row; 18] = [
    Row {
        kind: Kind::Threads,
        when: When::Now,
    },
    // At Apply on the desktop; the handheld's context is made once, so there it is the next
    // start (the page says so beside the value).
    Row {
        kind: Kind::Renderer,
        when: When::Now,
    },
    flag("framecounter", false, When::Now),
    Row {
        kind: Kind::SmoothFrames,
        when: When::Now,
    },
    flag("nofmv", true, When::Now),
    flag("screensnapshot", false, When::Now),
    // Ends the first part where the build has it (`rows_on_page`).
    Row {
        kind: Kind::StageEditor,
        when: When::Now,
    },
    flag("nonlinearsteering", false, When::Now),
    flag("noautoneutral", true, When::Now),
    // Read after each stage's results: on, every stage's review screen offers saving, not only
    // the one before a service.
    flag("sensiblesaving", false, When::Now),
    Row {
        kind: Kind::QuitPictures,
        when: When::Now,
    },
    // Read when a saved game is loaded, so a change counts from the next load.
    flag("usesavegamekeys", false, When::Now),
    Row {
        kind: Kind::AutoSaveReplays,
        when: When::Now,
    },
    Row {
        kind: Kind::AutoSaveProgress,
        when: When::Now,
    },
    // Read when a race is set up, so a change counts from the next race.
    Row {
        kind: Kind::OpponentKinds,
        when: When::Now,
    },
    Row {
        kind: Kind::Opponents,
        when: When::Now,
    },
    // The last row, below the settings of the second part.
    Row {
        kind: Kind::DeleteData,
        when: When::Now,
    },
    // After the deletion row, whose slot is fixed by the menu; only some builds have it.
    Row {
        kind: Kind::Extra,
        when: When::Now,
    },
];

/// The page's row items: the menu has this many, each part fills them from the top and hides
/// the rest.
pub const ROW_SLOTS: usize = 12;

/// How many settings the first part of the page shows (the stage editor's row comes after them
/// where the build has it); the second shows the rest, with the deletion row at its end. Kept
/// short so the page does not run down the screen.
pub const PAGE_ROWS: usize = 6;

/// The rows of a part of the page (0 or 1) as a range of `ROWS`. The stage editor's row ends the
/// first part where the build has one (`editor`) and the last row ends the second where the
/// build has one (`extra`); each is left out elsewhere, and the rest keep their places.
pub fn rows_on_page(page: usize, editor: bool, extra: bool) -> std::ops::Range<usize> {
    if page == 0 {
        0..PAGE_ROWS + usize::from(editor)
    } else {
        PAGE_ROWS + 1..ROWS.len() - usize::from(!extra)
    }
}

/// The parts of the page: the two of settings, then the mods, `MODS_PER_PAGE` to a part, then
/// the part of the mods' actions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// The settings' first (0) or second (1) part.
    Settings(usize),
    /// The mods' part `n` (0 ..): the mods from place `n * MODS_PER_PAGE`, or the actions' (see
    /// `mods_view`).
    Mods(usize),
}

/// How many mods a part of the page lists: ten of the row items, with the lines under them left
/// for the reasons and the help.
pub const MODS_PER_PAGE: usize = 10;

/// What the mods' part `n` shows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ModsView {
    /// The mods at these places.
    List(std::ops::Range<usize>),
    /// The actions (`mods_actions`), after the last part of the list.
    Actions,
}

/// What the mods' part `n` shows, with `mods` mods listed.
pub fn mods_view(n: usize, mods: usize) -> ModsView {
    if n < mods_list_parts(mods) {
        ModsView::List(mods_on_page(n, mods))
    } else {
        ModsView::Actions
    }
}

/// How many parts of settings the page has before the mods'.
const SETTINGS_PARTS: usize = 2;

/// The part page number `page` (counted from 0) shows.
pub fn part(page: usize) -> Part {
    if page < SETTINGS_PARTS {
        Part::Settings(page)
    } else {
        Part::Mods(page - SETTINGS_PARTS)
    }
}

/// How many parts of the list the mods' page has with `mods` mods listed (one is there to say so
/// even when there is none).
pub fn mods_list_parts(mods: usize) -> usize {
    mods.div_ceil(MODS_PER_PAGE).max(1)
}

/// The part the button after part `page` shows on the advanced page: the next of the two parts
/// of settings, and after the last the first.
pub fn next_part(page: usize) -> usize {
    (page + 1) % SETTINGS_PARTS
}

/// The part of the mods' list the page selector turns to from part `page`, one on (`up`) or back,
/// round the ends of the `mods` listed; the actions' part (or any part past the list) turns to
/// the first (on) or last part of the list.
pub fn mods_step_part(page: usize, mods: usize, up: bool) -> usize {
    let parts = mods_list_parts(mods);
    let at = page.saturating_sub(SETTINGS_PARTS);
    let next = if at >= parts {
        if up { 0 } else { parts - 1 }
    } else if up {
        (at + 1) % parts
    } else {
        (at + parts - 1) % parts
    };
    SETTINGS_PARTS + next
}

/// The part of the actions of the mods' page, after the parts of the list of `mods`.
pub fn mods_actions_part(mods: usize) -> usize {
    SETTINGS_PARTS + mods_list_parts(mods)
}

/// What the page selector says of the list's part `n`: the first and last place shown (counted
/// from 1) and how many mods there are. `None` while the list fits one part, which needs no
/// selector.
pub fn mods_range(n: usize, mods: usize) -> Option<(usize, usize, usize)> {
    if mods_list_parts(mods) < 2 {
        return None;
    }
    let shown = mods_on_page(n, mods);
    Some((shown.start + 1, shown.end, mods))
}

/// The number of the first part of the mods' page.
pub const FIRST_MODS_PART: usize = SETTINGS_PARTS;

/// The places of the mods listed in the mods' part `n`, of `mods` in all.
pub fn mods_on_page(n: usize, mods: usize) -> std::ops::Range<usize> {
    let first = (n * MODS_PER_PAGE).min(mods);
    first..(first + MODS_PER_PAGE).min(mods)
}

/// The actions of the mods' page, in the row slots of its last part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModsAction {
    /// Make a new mod: a form asks for its id and name.
    New,
    /// Add a mod from a zip file.
    Add,
    /// Add a mod from a folder (where the system has a dialog for one).
    AddFolder,
    /// Read the `mods` folder again (mods copied there by hand).
    Rescan,
    /// Remove a mod: the next mod chosen is the one removed.
    Remove,
}

/// What the system can pick with a dialog: a zip file, a folder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pickers {
    pub file: bool,
    pub folder: bool,
}

/// The actions the page has, in the order of their rows: those that add by a dialog only where the
/// system has one.
pub fn mods_actions(pick: Pickers) -> Vec<ModsAction> {
    let mut actions = vec![ModsAction::New];
    if pick.file {
        actions.push(ModsAction::Add);
    }
    if pick.folder {
        actions.push(ModsAction::AddFolder);
    }
    actions.push(ModsAction::Rescan);
    actions.push(ModsAction::Remove);
    actions
}

/// The action of the row slot `slot` of the actions' part, if it is one.
pub fn mods_action(slot: usize, pick: Pickers) -> Option<ModsAction> {
    mods_actions(pick).get(slot).copied()
}

/// The page number and row slot that show the mod at `place`.
pub fn mod_row(place: usize) -> (usize, usize) {
    (
        SETTINGS_PARTS + place / MODS_PER_PAGE,
        place % MODS_PER_PAGE,
    )
}

/// `text` cut to `most` characters, with `..` at the end of a cut one: a name that has to fit a
/// line of the page.
pub fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let kept: String = text.chars().take(most.saturating_sub(2)).collect();
    format!("{kept}..")
}

/// `text` cut to fit `most` pixels as `width` measures them, with `..` at the end of a cut one:
/// the longest start of the text whose cut form still fits (the whole text when it does).
pub fn shorten_to_width(text: &str, most: i32, mut width: impl FnMut(&str) -> i32) -> String {
    if width(text) <= most {
        return text.to_owned();
    }
    let count = text.chars().count();
    (0..count)
        .rev()
        .map(|kept| format!("{}..", text.chars().take(kept).collect::<String>()))
        .find(|cut| width(cut) <= most)
        .unwrap_or_else(|| "..".to_owned())
}

/// `text` cut to fit `most` pixels as `width` measures them, at the end of a word: the longest
/// whole words that fit with `..` after them, no dash, comma or colon left dangling. A text with
/// no word that fits is cut as `shorten_to_width` does.
pub fn shorten_words_to_width(text: &str, most: i32, mut width: impl FnMut(&str) -> i32) -> String {
    if width(text) <= most {
        return text.to_owned();
    }
    let ends = text.match_indices(' ').map(|(at, _)| at).rev();
    for end in ends {
        let kept = text[..end].trim_end_matches([' ', '-', ',', ':', ';']);
        if kept.is_empty() {
            continue;
        }
        let cut = format!("{kept}..");
        if width(&cut) <= most {
            return cut;
        }
    }
    shorten_to_width(text, most, width)
}

/// `text` as it fits `most` pixels: whole when it does, else without its first label ("Joins: "
/// of "Joins: Wales, forwards", when the rest still fits), else cut between words as
/// `shorten_words_to_width` does.
pub fn fit_label(text: &str, most: i32, mut width: impl FnMut(&str) -> i32) -> String {
    if width(text) <= most {
        return text.to_owned();
    }
    let rest = text.split_once(": ").map_or(text, |(_, rest)| rest);
    shorten_words_to_width(rest, most, width)
}

/// The mod menu page's rows. A row's text starts at `settings_pages::SPLIT_LEFT_X`; the caret of
/// the highlighted row sits at the right end of the row, `MENU_CARET_X` (the page's right margin
/// less the caret's width), and the text keeps `MENU_CARET_GAP` pixels clear of it.
pub const MENU_CARET_X: u32 = 0x2EC;
pub const MENU_CARET_GAP: i32 = 12;
/// The pixels the right text of a row (why it cannot be picked) starts at.
pub const MENU_RIGHT_X: i32 = 0x1D1;

/// The pixels a row's left text may take (`has_right`: the row has a right text, which keeps its
/// column) and the right text may take.
pub fn menu_text_room(has_right: bool) -> (i32, i32) {
    let end = MENU_CARET_X as i32 - MENU_CARET_GAP;
    let left_end = if has_right {
        MENU_RIGHT_X - MENU_CARET_GAP
    } else {
        end
    };
    (
        left_end - crate::screens::settings_pages::SPLIT_LEFT_X,
        end - MENU_RIGHT_X,
    )
}

/// `text` in lines of at most `width` characters (broken at spaces, a word wider than a line cut),
/// at most `most` of them: when the text does not fit, the last line ends in `..`.
pub fn wrap_note(text: &str, width: usize, most: usize) -> Vec<String> {
    let mut lines =
        crate::fatal::wrap_lines(text, width as i32, &|line| line.chars().count() as i32);
    lines.retain(|line| !line.is_empty());
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            let kept: String = last.chars().take(width.saturating_sub(2)).collect();
            *last = format!("{}..", kept.trim_end());
        }
    }
    lines
}

/// The characters the right half of a mods' row has room for (the page is 800 pixels wide): the
/// version and the state (or a setting's value).
pub const MOD_LINE_CHARS: usize = 27;

/// The renderers the page offers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Renderer {
    Gpu,
    /// OpenGL alone (the desktop's; on the handheld the GPU renderer is already GL ES).
    Gl,
    Software,
}

impl Renderer {
    /// The name `rc2k.toml` and `--renderer` use.
    pub fn name(self) -> &'static str {
        match self {
            Renderer::Gpu => "gpu",
            Renderer::Gl => "gl",
            Renderer::Software => "software",
        }
    }

    /// The renderer a stored name asks for (`gles` is the handheld's GPU renderer); none for a
    /// name this does not offer, which the page shows as the normal order, the GPU first.
    pub fn of(name: Option<&str>) -> Renderer {
        match name.map(|n| n.trim().to_ascii_lowercase()).as_deref() {
            Some("software") => Renderer::Software,
            Some("gl" | "opengl") => Renderer::Gl,
            _ => Renderer::Gpu,
        }
    }

    /// The next renderer offered, either way round; OpenGL only where `gl` says it is offered.
    pub fn other(self, up: bool, gl: bool) -> Renderer {
        let offered: &[Renderer] = if gl {
            &[Renderer::Gpu, Renderer::Gl, Renderer::Software]
        } else {
            &[Renderer::Gpu, Renderer::Software]
        };
        let at = offered.iter().position(|&r| r == self).unwrap_or(0);
        let n = offered.len();
        offered[if up { (at + 1) % n } else { (at + n - 1) % n }]
    }
}

/// The page's values: what Apply would make real.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Values {
    /// Parts of a frame drawn at once, 1 ..= the most the machine has.
    pub threads: u32,
    pub renderer: Renderer,
    /// The quit question's pictures on.
    pub quit_pictures: bool,
    /// Frames drawn between the ticks.
    pub smooth_frames: bool,
    /// Replays saved on their own.
    pub auto_save_replays: bool,
    /// Championships saved on their own.
    pub auto_save_progress: bool,
    /// The opponents: how many different cars they drive, and which.
    pub opponents: crate::race::opponents::Rules,
    /// Each `Flag` row's switch as the page shows it (on = the feature on), in `ROWS` order
    /// (the other rows' entries are unused).
    pub flags: [bool; ROWS.len()],
}

impl Values {
    /// The row `row` stepped: a number up or down within `1 ..= most`, a choice or a switch
    /// flipped either way.
    pub fn step(&mut self, row: usize, up: bool, most: u32, gl: bool) {
        match ROWS[row].kind {
            Kind::Threads => {
                self.threads = if up {
                    (self.threads + 1).min(most)
                } else {
                    self.threads.saturating_sub(1).max(1)
                };
            }
            Kind::Renderer => self.renderer = self.renderer.other(up, gl),
            Kind::QuitPictures => self.quit_pictures = !self.quit_pictures,
            Kind::SmoothFrames => self.smooth_frames = !self.smooth_frames,
            Kind::AutoSaveReplays => self.auto_save_replays = !self.auto_save_replays,
            Kind::AutoSaveProgress => self.auto_save_progress = !self.auto_save_progress,
            Kind::OpponentKinds => self.opponents.kinds = self.opponents.kinds_stepped(up),
            Kind::Opponents => self.opponents.which = self.opponents.which.stepped(up),
            Kind::Flag { .. } => self.flags[row] = !self.flags[row],
            Kind::DeleteData | Kind::Extra | Kind::StageEditor => {}
        }
    }
}

/// The `ral.cfg` number of a switch shown as `on`.
pub fn flag_number(inverted: bool, on: bool) -> u32 {
    u32::from(on != inverted)
}

/// Whether a switch with `ral.cfg` number `number` shows as on.
pub fn flag_shown(inverted: bool, number: u32) -> bool {
    (number != 0) != inverted
}

/// `text` (the lines of a `ral.cfg`) with key `key` set to `number`: the key's line, wherever it
/// is, becomes `key=number` (the first one; later lines of the key stay as they are, which the
/// game's reader does not look at), or the line is added at the end. The other lines are kept
/// byte for byte, the line ends too (CR LF as the game's files have them).
pub fn set_key(text: &[u8], key: &str, number: u32) -> Vec<u8> {
    let new = format!("{key}={number}");
    let mut out = Vec::with_capacity(text.len() + new.len() + 2);
    let mut done = false;
    for line in text.split_inclusive(|&b| b == b'\n') {
        let body_len = line
            .iter()
            .rposition(|&b| b != b'\n' && b != b'\r')
            .map_or(0, |at| at + 1);
        if !done && line_key(&line[..body_len]).is_some_and(|k| k.eq_ignore_ascii_case(key)) {
            out.extend_from_slice(new.as_bytes());
            out.extend_from_slice(&line[body_len..]);
            done = true;
        } else {
            out.extend_from_slice(line);
        }
    }
    if !done {
        if !out.is_empty() && !out.ends_with(b"\n") {
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(new.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out
}

/// The key a `ral.cfg` line sets: its first word, up to a space or `=`; none for an empty
/// line.
fn line_key(line: &[u8]) -> Option<&str> {
    let start = line.iter().position(|&b| b > b' ')?;
    let rest = &line[start..];
    let end = rest
        .iter()
        .position(|&b| b <= b' ' || b == b'=')
        .unwrap_or(rest.len());
    std::str::from_utf8(&rest[..end]).ok()
}

#[cfg(test)]
mod mods_part_tests {
    use super::*;

    #[test]
    fn a_long_name_is_cut_with_two_dots() {
        assert_eq!(shorten("short", 16), "short");
        assert_eq!(shorten("exactly sixteen!!", 17), "exactly sixteen!!");
        assert_eq!(shorten("abcdefghij", 6), "abcd..");
        assert_eq!(
            shorten("\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}", 4),
            "\u{e9}\u{e9}.."
        );
        assert_eq!(shorten("abc", 0), "..");
    }

    #[test]
    fn a_note_wraps_and_ends_in_dots_when_cut() {
        assert_eq!(wrap_note("one two three", 7, 3), vec!["one two", "three"]);
        assert_eq!(
            wrap_note("one two three four", 7, 2),
            vec!["one two", "three.."]
        );
        assert!(wrap_note("", 7, 2).is_empty());
    }

    #[test]
    fn the_settings_come_first_then_the_mods() {
        assert_eq!(part(0), Part::Settings(0));
        assert_eq!(part(1), Part::Settings(1));
        assert_eq!(part(2), Part::Mods(0));
        assert_eq!(part(4), Part::Mods(2));
    }

    #[test]
    fn the_mods_part_is_there_even_with_no_mod() {
        assert_eq!(mods_list_parts(0), 1);
        assert_eq!(mods_list_parts(1), 1);
        assert_eq!(mods_list_parts(MODS_PER_PAGE), 1);
        assert_eq!(mods_list_parts(MODS_PER_PAGE + 1), 2);
        assert_eq!(mods_view(0, 3), ModsView::List(0..3));
        assert_eq!(mods_view(1, 3), ModsView::Actions);
        assert_eq!(
            mods_view(1, MODS_PER_PAGE + 1),
            ModsView::List(MODS_PER_PAGE..11)
        );
        assert_eq!(mods_view(2, MODS_PER_PAGE + 1), ModsView::Actions);
    }

    #[test]
    fn the_button_turns_the_settings_parts_round() {
        assert_eq!(next_part(0), 1);
        assert_eq!(next_part(1), 0);
    }

    #[test]
    fn the_selector_goes_round_the_parts_of_the_list_only() {
        let first = FIRST_MODS_PART;
        // One part: the selector stays on it.
        assert_eq!(mods_step_part(first, 0, true), first);
        assert_eq!(mods_step_part(first, 5, false), first);
        // Three parts (21 mods): on and back round the ends.
        assert_eq!(mods_step_part(first, 21, true), first + 1);
        assert_eq!(mods_step_part(first + 2, 21, true), first);
        assert_eq!(mods_step_part(first, 21, false), first + 2);
        assert_eq!(mods_step_part(first + 1, 21, false), first);
        // From the actions' part it turns to an end of the list.
        let actions = mods_actions_part(21);
        assert_eq!(actions, first + 3);
        assert_eq!(mods_step_part(actions, 21, true), first);
        assert_eq!(mods_step_part(actions, 21, false), first + 2);
        assert_eq!(mods_view(3, 21), ModsView::Actions);
    }

    #[test]
    fn the_selector_says_the_places_shown_and_the_count() {
        assert_eq!(mods_range(0, 0), None);
        assert_eq!(mods_range(0, MODS_PER_PAGE), None);
        assert_eq!(mods_range(0, 23), Some((1, 10, 23)));
        assert_eq!(mods_range(1, 23), Some((11, 20, 23)));
        assert_eq!(mods_range(2, 23), Some((21, 23, 23)));
    }

    #[test]
    fn the_actions_have_their_own_part() {
        let all = Pickers {
            file: true,
            folder: true,
        };
        assert_eq!(mods_action(0, all), Some(ModsAction::New));
        assert_eq!(mods_action(1, all), Some(ModsAction::Add));
        assert_eq!(mods_action(2, all), Some(ModsAction::AddFolder));
        assert_eq!(mods_action(3, all), Some(ModsAction::Rescan));
        assert_eq!(mods_action(4, all), Some(ModsAction::Remove));
        assert_eq!(mods_action(5, all), None);
        let file = Pickers {
            file: true,
            folder: false,
        };
        assert_eq!(mods_action(2, file), Some(ModsAction::Rescan));
        // No dialog at all (iOS, the handheld): a mod is made, the folder is looked in again, or a
        // mod is removed.
        let none = Pickers {
            file: false,
            folder: false,
        };
        assert_eq!(
            mods_actions(none),
            [ModsAction::New, ModsAction::Rescan, ModsAction::Remove]
        );
        assert_eq!(mods_action(1, none), Some(ModsAction::Rescan));
        const { assert!(MODS_PER_PAGE <= ROW_SLOTS) };
        const { assert!(5 <= ROW_SLOTS) };
    }

    #[test]
    fn a_part_lists_its_mods() {
        assert_eq!(mods_on_page(0, 0), 0..0);
        assert_eq!(mods_on_page(0, 4), 0..4);
        assert_eq!(mods_on_page(0, 14), 0..MODS_PER_PAGE);
        assert_eq!(mods_on_page(1, 14), MODS_PER_PAGE..14);
        // A part past the mods is empty, not a range backwards.
        assert_eq!(mods_on_page(5, 8), 8..8);
    }

    #[test]
    fn a_mod_is_shown_where_its_place_says() {
        assert_eq!(mod_row(0), (2, 0));
        assert_eq!(mod_row(MODS_PER_PAGE - 1), (2, MODS_PER_PAGE - 1));
        assert_eq!(mod_row(MODS_PER_PAGE), (3, 0));
        for place in 0..20 {
            let (page, slot) = mod_row(place);
            let Part::Mods(n) = part(page) else {
                panic!("not a mods part");
            };
            assert_eq!(n * MODS_PER_PAGE + slot, place);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_only_when_it_misses_the_width() {
        // Ten pixels a character.
        let wide = |text: &str| 10 * text.chars().count() as i32;
        assert_eq!(shorten_to_width("abcdef", 60, wide), "abcdef");
        assert_eq!(shorten_to_width("abcdefg", 60, wide), "abcd..");
        assert_eq!(shorten_to_width("abcdefg", 10, wide), "..");
        assert_eq!(shorten_to_width("abc", 0, wide), "..");
        // Letters of different widths: the cut form is what is measured.
        let uneven = |text: &str| text.chars().map(|c| if c == 'w' { 20 } else { 10 }).sum();
        assert_eq!(shorten_to_width("wwwwww", 70, uneven), "ww..");
    }

    #[test]
    fn a_text_is_cut_between_words_with_nothing_dangling() {
        let wide = |text: &str| 10 * text.chars().count() as i32;
        assert_eq!(
            shorten_words_to_width("Scotland, forwards - Connected", 200, wide),
            "Scotland, forwards.."
        );
        assert_eq!(
            shorten_words_to_width("Isle of Man, backwards", 190, wide),
            "Isle of Man.."
        );
        assert_eq!(shorten_words_to_width("Short one", 90, wide), "Short one");
        // One long word is cut inside it, as the plain rule does.
        assert_eq!(shorten_words_to_width("abcdefghij", 60, wide), "abcd..");
    }

    #[test]
    fn a_label_drops_its_first_word_before_it_is_cut() {
        let wide = |text: &str| 10 * text.chars().count() as i32;
        assert_eq!(
            fit_label("Joins: Wales, forwards", 220, wide),
            "Joins: Wales, forwards"
        );
        assert_eq!(
            fit_label("Joins: Wales, forwards", 160, wide),
            "Wales, forwards"
        );
        assert_eq!(
            fit_label("Joins: Isle of Man, backwards", 150, wide),
            "Isle of Man.."
        );
        assert_eq!(fit_label("No label here", 130, wide), "No label here");
    }

    #[test]
    fn the_menu_rows_use_the_room_up_to_the_caret() {
        let (alone, _) = menu_text_room(false);
        let (beside, right) = menu_text_room(true);
        assert!(alone > beside && right > 0);
        // The text and the caret never meet.
        let text_end = crate::screens::settings_pages::SPLIT_LEFT_X + alone;
        assert!(text_end + MENU_CARET_GAP <= MENU_CARET_X as i32);
        assert!(MENU_RIGHT_X + right + MENU_CARET_GAP <= MENU_CARET_X as i32);
    }

    #[test]
    fn switches_show_the_feature_not_its_absence() {
        assert!(flag_shown(true, 0));
        assert!(!flag_shown(true, 1));
        assert!(flag_shown(false, 1));
        assert_eq!(flag_number(true, true), 0);
        assert_eq!(flag_number(true, false), 1);
        assert_eq!(flag_number(false, true), 1);
        assert_eq!(flag_number(false, false), 0);
    }

    #[test]
    fn every_row_has_its_place() {
        assert!(matches!(ROWS[0].kind, Kind::Threads));
        assert!(matches!(ROWS[1].kind, Kind::Renderer));
        assert!(matches!(ROWS[3].kind, Kind::SmoothFrames));
        assert!(matches!(ROWS[PAGE_ROWS].kind, Kind::StageEditor));
        assert!(matches!(ROWS[ROWS.len() - 8].kind, Kind::QuitPictures));
        assert!(matches!(ROWS[ROWS.len() - 6].kind, Kind::AutoSaveReplays));
        assert!(matches!(ROWS[ROWS.len() - 5].kind, Kind::AutoSaveProgress));
        assert!(matches!(ROWS[ROWS.len() - 4].kind, Kind::OpponentKinds));
        assert!(matches!(ROWS[ROWS.len() - 3].kind, Kind::Opponents));
        assert!(matches!(ROWS[ROWS.len() - 2].kind, Kind::DeleteData));
        assert!(matches!(ROWS[ROWS.len() - 1].kind, Kind::Extra));
        // Every part fits the menu's row items.
        for (editor, extra) in [(false, false), (false, true), (true, false), (true, true)] {
            assert!(rows_on_page(0, editor, extra).len() <= ROW_SLOTS);
            assert!(rows_on_page(1, editor, extra).len() <= ROW_SLOTS);
        }
        // The stage editor's row is some builds' alone, at the end of the first part, and no
        // other row moves for it.
        assert_eq!(rows_on_page(0, true, false), 0..PAGE_ROWS + 1);
        assert_eq!(rows_on_page(0, false, false), 0..PAGE_ROWS);
        assert_eq!(rows_on_page(1, true, false).start, PAGE_ROWS + 1);
        assert_eq!(rows_on_page(1, false, false).start, PAGE_ROWS + 1);
        // The last row is some builds' alone and the deletion row keeps its slot.
        assert_eq!(rows_on_page(1, false, true).end, ROWS.len());
        assert_eq!(rows_on_page(1, false, false).end, ROWS.len() - 1);
        // Each flag key once.
        for (n, a) in ROWS.iter().enumerate() {
            for b in &ROWS[n + 1..] {
                if let (Kind::Flag { key: x, .. }, Kind::Flag { key: y, .. }) = (a.kind, b.kind) {
                    assert_ne!(x, y);
                }
            }
        }
    }

    #[test]
    fn the_saved_game_controls_switch_is_a_shown_row() {
        let at = ROWS
            .iter()
            .position(|r| {
                matches!(
                    r.kind,
                    Kind::Flag {
                        key: "usesavegamekeys",
                        ..
                    }
                )
            })
            .unwrap();
        // The last of the settings but the auto-saves and the opponents, on the second part of the page, above
        // the deletion row.
        assert_eq!(at, ROWS.len() - 7);
        assert!(rows_on_page(1, false, false).contains(&at));
        // Not inverted: on means the saved game's own controls come back.
        assert!(matches!(
            ROWS[at].kind,
            Kind::Flag {
                inverted: false,
                ..
            }
        ));
        assert_eq!(ROWS[at].when, When::Now);
        assert_eq!(
            set_key(
                b"usesavegamekeys=0\r\n",
                "usesavegamekeys",
                flag_number(false, true)
            ),
            b"usesavegamekeys=1\r\n"
        );
    }

    #[test]
    fn steps_stay_in_range() {
        let mut v = Values {
            threads: 1,
            renderer: Renderer::Gpu,
            quit_pictures: true,
            smooth_frames: true,
            auto_save_replays: false,
            auto_save_progress: false,
            opponents: crate::race::opponents::Rules::default(),
            flags: [false; ROWS.len()],
        };
        v.step(0, false, 4, false);
        assert_eq!(v.threads, 1);
        for _ in 0..6 {
            v.step(0, true, 4, false);
        }
        assert_eq!(v.threads, 4);
        v.step(1, true, 4, false);
        assert_eq!(v.renderer, Renderer::Software);
        v.step(2, false, 4, false);
        assert!(v.flags[2]);
        v.step(ROWS.len() - 8, true, 4, false);
        assert!(!v.quit_pictures);
        // The deletion row and the share row step to nothing.
        let before = v;
        v.step(ROWS.len() - 2, true, 4, false);
        v.step(ROWS.len() - 1, true, 4, false);
        assert_eq!(v, before);
        v.step(3, true, 4, false);
        assert!(!v.smooth_frames);
        v.step(ROWS.len() - 6, true, 4, false);
        v.step(ROWS.len() - 5, true, 4, false);
        assert!(v.auto_save_replays && v.auto_save_progress);
        // The opponents: three to five different cars, and which, round again.
        use crate::race::opponents::Which;
        v.step(ROWS.len() - 4, false, 4, false);
        assert_eq!(v.opponents.kinds, 3);
        for _ in 0..4 {
            v.step(ROWS.len() - 4, true, 4, false);
        }
        assert_eq!(v.opponents.kinds, 5);
        v.step(ROWS.len() - 3, true, 4, false);
        assert_eq!(v.opponents.which, Which::Any);
        v.step(ROWS.len() - 3, true, 4, false);
        assert_eq!(v.opponents.which, Which::Original);
    }

    #[test]
    fn a_key_is_replaced_in_place_or_added() {
        let text = b"; ral.cfg\r\nlogfile=10\r\n  NoFMV = 0\r\nframecounter 1\r\n";
        assert_eq!(
            set_key(text, "nofmv", 1),
            b"; ral.cfg\r\nlogfile=10\r\nnofmv=1\r\nframecounter 1\r\n"
        );
        assert_eq!(
            set_key(text, "framecounter", 0),
            b"; ral.cfg\r\nlogfile=10\r\n  NoFMV = 0\r\nframecounter=0\r\n"
        );
        assert_eq!(
            set_key(text, "nojoy", 1),
            b"; ral.cfg\r\nlogfile=10\r\n  NoFMV = 0\r\nframecounter 1\r\nnojoy=1\r\n"
        );
        assert_eq!(set_key(b"", "nojoy", 1), b"nojoy=1\r\n");
        assert_eq!(set_key(b"a=1", "b", 2), b"a=1\r\nb=2\r\n");
        // A key that only begins like another is not it.
        assert_eq!(
            set_key(b"nofmvx=3\r\n", "nofmv", 1),
            b"nofmvx=3\r\nnofmv=1\r\n"
        );
    }

    #[test]
    fn the_written_file_reads_back() {
        let case = crate::strings::case::CaseTable::ascii();
        let text = set_key(b"logfile=10\r\n", "nojoy", 1);
        let mut with_nul = text;
        with_nul.push(0);
        let parsed = crate::files::settings::parse_settings(&with_nul, &case).unwrap();
        assert!(parsed.iter().any(|(s, n)| s.name() == b"nojoy" && *n == 1));
    }

    #[test]
    fn renderer_names() {
        assert_eq!(Renderer::of(None), Renderer::Gpu);
        assert_eq!(Renderer::of(Some("Software")), Renderer::Software);
        assert_eq!(Renderer::of(Some("gles")), Renderer::Gpu);
        assert_eq!(Renderer::of(Some("OpenGL")), Renderer::Gl);
        assert_eq!(Renderer::Gpu.other(true, true), Renderer::Gl);
        assert_eq!(Renderer::Gpu.other(false, true), Renderer::Software);
        assert_eq!(Renderer::Gpu.other(true, false), Renderer::Software);
        assert_eq!(Renderer::Software.name(), "software");
    }
}
