//! The installer's flow: the pages it shows, the work it does between them, and where each
//! page's answer leads.

use crate::install::model::PathProblem;

/// A page the installer shows: a list the player answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The languages to choose from.
    Language,
    /// Install, play (or update), uninstall.
    Main,
    /// The drive to install on (only on systems with drive letters).
    Drive,
    /// The folder to install into.
    Folder,
    /// Not enough room in the folder: go on anyway, or back.
    NoRoom,
    /// What an uninstall removes: everything, or all but the saves and settings.
    Removal,
}

impl Page {
    /// The item highlighted the first time the page is shown: after the two items before the
    /// drives, and on the removal page's first answer.
    pub const fn first_highlight(self) -> usize {
        match self {
            Page::Drive | Page::Removal => 2,
            _ => 0,
        }
    }
}

/// A step of the installer: a page shown, or work done with no page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Language,
    Main,
    Drive,
    Folder,
    /// The files copied into the folder.
    CopyFiles,
    NoRoom,
    /// The removal page; `from_main`: come to from the main page (its "back" returns there),
    /// not as the installer's first page.
    Removal {
        from_main: bool,
    },
    /// The installation removed.
    Uninstall,
    /// The installed copy made the one that runs.
    OpenInstalled,
}

impl Step {
    /// The page the step shows, if it shows one.
    pub fn page(self) -> Option<Page> {
        match self {
            Step::Language => Some(Page::Language),
            Step::Main => Some(Page::Main),
            Step::Drive => Some(Page::Drive),
            Step::Folder => Some(Page::Folder),
            Step::NoRoom => Some(Page::NoRoom),
            Step::Removal { .. } => Some(Page::Removal),
            Step::CopyFiles | Step::Uninstall | Step::OpenInstalled => None,
        }
    }
}

/// What the flow's moves depend on besides the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ways {
    /// The system has drive letters: the drive page is part of the flow.
    pub drives: bool,
}

/// How the copying of the files ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copied {
    /// Everything is installed.
    Installed,
    /// The copy failed or was cancelled, and the player was told.
    Stopped,
    /// The folder cannot be used.
    BadFolder,
    /// Something is in the folder already (`install::destination`).
    NotEmpty,
    /// The folder has too little room.
    NoRoom,
}

/// An answer its page has no item for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSuchAnswer;

/// What a page is left with: the item chosen, or "back" (Escape gives it too).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Back to the page before, or out of the installer from the first page.
    Back,
    /// The language page: language `n` of the languages file (1 to 9).
    Language(u8),
    /// The main page: install the game.
    Install,
    /// The main page: play the installed game (or update it).
    OpenInstalled,
    /// The main page: uninstall.
    Uninstall,
    /// The drive, folder and no-room pages: go on.
    Next,
    /// The removal page: remove everything.
    RemoveAll,
    /// The removal page: remove all but the saves and settings.
    KeepSaves,
}

impl Answer {
    /// Whether a page answered so starts at its first item when it is shown again: after
    /// "back" and after the way on that a page's first item gives. Any other answer keeps the
    /// highlight where it was.
    pub fn resets_highlight(self) -> bool {
        match self {
            Answer::Back
            | Answer::Install
            | Answer::Next
            | Answer::RemoveAll
            | Answer::KeepSaves => true,
            Answer::Language(n) => n == 1,
            Answer::OpenInstalled | Answer::Uninstall => false,
        }
    }
}

/// Where the installer starts: the removal page for an uninstall, else the languages.
pub fn first_step(uninstalling: bool) -> Step {
    if uninstalling {
        Step::Removal { from_main: false }
    } else {
        Step::Language
    }
}

/// The step after `page` answered `answer`; None ends the installer. `step` must be one that
/// shows a page.
pub fn after_page(step: Step, answer: Answer, ways: Ways) -> Result<Option<Step>, NoSuchAnswer> {
    // The page before the folder page, and the page the no-room page goes back to.
    let before_folder = if ways.drives { Step::Drive } else { Step::Main };
    let choose_place = if ways.drives {
        Step::Drive
    } else {
        Step::Folder
    };
    Ok(match (step, answer) {
        (Step::Language, Answer::Back) => None,
        (Step::Language, Answer::Language(1..=9)) => Some(Step::Main),
        (Step::Main, Answer::Back) => None,
        (Step::Main, Answer::Install) => Some(choose_place),
        (Step::Main, Answer::OpenInstalled) => Some(Step::OpenInstalled),
        (Step::Main, Answer::Uninstall) => Some(Step::Removal { from_main: true }),
        (Step::Drive, Answer::Back) => Some(Step::Main),
        (Step::Drive, Answer::Next) => Some(Step::Folder),
        (Step::Folder, Answer::Back) => Some(before_folder),
        (Step::Folder, Answer::Next) => Some(Step::CopyFiles),
        (Step::NoRoom, Answer::Back) => Some(choose_place),
        (Step::NoRoom, Answer::Next) => Some(Step::CopyFiles),
        (Step::Removal { from_main }, Answer::Back) => from_main.then_some(Step::Main),
        (Step::Removal { .. }, Answer::RemoveAll | Answer::KeepSaves) => Some(Step::Uninstall),
        _ => return Err(NoSuchAnswer),
    })
}

/// The step after the files' copy; None ends the installer.
pub fn after_copy(copied: Copied) -> Option<Step> {
    match copied {
        Copied::Installed | Copied::Stopped => None,
        Copied::BadFolder | Copied::NotEmpty => Some(Step::Folder),
        Copied::NoRoom => Some(Step::NoRoom),
    }
}

/// What the folder page says is wrong after the copy ended as `copied`: None when the copy did
/// not end on the folder.
pub fn problem_after(copied: Copied) -> Option<PathProblem> {
    match copied {
        Copied::BadFolder => Some(PathProblem::BadFolder),
        Copied::NotEmpty => Some(PathProblem::NotEmpty),
        Copied::NoRoom => Some(PathProblem::NoRoom),
        Copied::Installed | Copied::Stopped => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WITH_DRIVES: Ways = Ways { drives: true };
    const NO_DRIVES: Ways = Ways { drives: false };
    const REMOVAL_FROM_MAIN: Step = Step::Removal { from_main: true };

    fn after(step: Step, answer: Answer, ways: Ways) -> Option<Step> {
        after_page(step, answer, ways).unwrap()
    }

    #[test]
    fn an_install_goes_from_the_languages_to_the_copy() {
        assert_eq!(first_step(false), Step::Language);
        for language in 1..=9 {
            assert_eq!(
                after(Step::Language, Answer::Language(language), WITH_DRIVES),
                Some(Step::Main)
            );
        }
        assert_eq!(
            after(Step::Main, Answer::Install, WITH_DRIVES),
            Some(Step::Drive)
        );
        assert_eq!(
            after(Step::Drive, Answer::Next, WITH_DRIVES),
            Some(Step::Folder)
        );
        assert_eq!(
            after(Step::Folder, Answer::Next, WITH_DRIVES),
            Some(Step::CopyFiles)
        );
        assert_eq!(after_copy(Copied::Installed), None);
        assert_eq!(after_copy(Copied::Stopped), None);
    }

    #[test]
    fn back_leads_to_the_page_before() {
        let back = |step| after(step, Answer::Back, WITH_DRIVES);
        assert_eq!(back(Step::Language), None);
        assert_eq!(back(Step::Main), None);
        assert_eq!(back(Step::Drive), Some(Step::Main));
        assert_eq!(back(Step::Folder), Some(Step::Drive));
        assert_eq!(back(Step::NoRoom), Some(Step::Drive));
    }

    #[test]
    fn a_folder_that_will_not_do_is_asked_for_again() {
        assert_eq!(after_copy(Copied::BadFolder), Some(Step::Folder));
        assert_eq!(after_copy(Copied::NotEmpty), Some(Step::Folder));
        assert_eq!(after_copy(Copied::NoRoom), Some(Step::NoRoom));
        assert_eq!(problem_after(Copied::NotEmpty), Some(PathProblem::NotEmpty));
        assert_eq!(
            problem_after(Copied::BadFolder),
            Some(PathProblem::BadFolder)
        );
        assert_eq!(problem_after(Copied::NoRoom), Some(PathProblem::NoRoom));
        assert_eq!(problem_after(Copied::Stopped), None);
        assert_eq!(
            after(Step::NoRoom, Answer::Next, WITH_DRIVES),
            Some(Step::CopyFiles)
        );
    }

    #[test]
    fn without_drive_letters_the_drive_page_is_no_part_of_the_flow() {
        assert_eq!(
            after(Step::Main, Answer::Install, NO_DRIVES),
            Some(Step::Folder)
        );
        assert_eq!(
            after(Step::Folder, Answer::Back, NO_DRIVES),
            Some(Step::Main)
        );
        assert_eq!(
            after(Step::Folder, Answer::Next, NO_DRIVES),
            Some(Step::CopyFiles)
        );
        assert_eq!(
            after(Step::NoRoom, Answer::Back, NO_DRIVES),
            Some(Step::Folder)
        );
        // No answer of any page leads to the drive page.
        let steps = [
            Step::Language,
            Step::Main,
            Step::Folder,
            Step::NoRoom,
            REMOVAL_FROM_MAIN,
            Step::Removal { from_main: false },
        ];
        let answers = [
            Answer::Back,
            Answer::Language(1),
            Answer::Install,
            Answer::OpenInstalled,
            Answer::Uninstall,
            Answer::Next,
            Answer::RemoveAll,
            Answer::KeepSaves,
        ];
        for step in steps {
            for answer in answers {
                assert_ne!(after_page(step, answer, NO_DRIVES), Ok(Some(Step::Drive)));
            }
        }
    }

    #[test]
    fn the_main_page_leads_to_each_of_its_items() {
        assert_eq!(
            after(Step::Main, Answer::OpenInstalled, WITH_DRIVES),
            Some(Step::OpenInstalled)
        );
        assert_eq!(
            after(Step::Main, Answer::Uninstall, WITH_DRIVES),
            Some(REMOVAL_FROM_MAIN)
        );
    }

    #[test]
    fn an_uninstall_asks_what_to_remove_first() {
        let at_start = first_step(true);
        assert_eq!(at_start, Step::Removal { from_main: false });
        assert_eq!(after(at_start, Answer::Back, WITH_DRIVES), None);
        for answer in [Answer::RemoveAll, Answer::KeepSaves] {
            assert_eq!(after(at_start, answer, WITH_DRIVES), Some(Step::Uninstall));
            assert_eq!(
                after(REMOVAL_FROM_MAIN, answer, WITH_DRIVES),
                Some(Step::Uninstall)
            );
        }
        assert_eq!(
            after(REMOVAL_FROM_MAIN, Answer::Back, WITH_DRIVES),
            Some(Step::Main)
        );
    }

    #[test]
    fn an_answer_a_page_has_no_item_for_is_refused() {
        let refused = |step, answer| after_page(step, answer, WITH_DRIVES);
        assert_eq!(
            refused(Step::Language, Answer::Language(10)),
            Err(NoSuchAnswer)
        );
        assert_eq!(
            refused(Step::Language, Answer::Language(0)),
            Err(NoSuchAnswer)
        );
        assert_eq!(refused(Step::Main, Answer::Next), Err(NoSuchAnswer));
        assert_eq!(refused(Step::Drive, Answer::Install), Err(NoSuchAnswer));
        assert_eq!(refused(Step::Folder, Answer::KeepSaves), Err(NoSuchAnswer));
        assert_eq!(refused(Step::NoRoom, Answer::Uninstall), Err(NoSuchAnswer));
        assert_eq!(refused(REMOVAL_FROM_MAIN, Answer::Next), Err(NoSuchAnswer));
        assert_eq!(refused(Step::CopyFiles, Answer::Next), Err(NoSuchAnswer));
    }

    #[test]
    fn only_work_steps_show_no_page() {
        assert_eq!(REMOVAL_FROM_MAIN.page(), Some(Page::Removal));
        assert_eq!(Step::NoRoom.page(), Some(Page::NoRoom));
        for step in [Step::CopyFiles, Step::Uninstall, Step::OpenInstalled] {
            assert_eq!(step.page(), None);
        }
    }

    #[test]
    fn a_page_shown_again_starts_at_its_first_item_after_back_and_its_way_on() {
        for answer in [
            Answer::Back,
            Answer::Language(1),
            Answer::Install,
            Answer::Next,
            Answer::RemoveAll,
            Answer::KeepSaves,
        ] {
            assert!(answer.resets_highlight(), "{answer:?}");
        }
        for answer in [
            Answer::Language(2),
            Answer::Language(9),
            Answer::OpenInstalled,
            Answer::Uninstall,
        ] {
            assert!(!answer.resets_highlight(), "{answer:?}");
        }
    }
}
