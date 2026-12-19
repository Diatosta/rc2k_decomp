//! The game's leaving switches and yes/no question as `rc2k_core::menu::leaving`'s
//! `Leaving` and `Question`: read, changed, written back whole.
use crate::menu::captions_store::CaptionTables;
use crate::menu::flow_store::ScreenFlow;
use crate::menu::owner::Menus;
use crate::menu::pages_store::MenuPages;
use rc2k_core::menu::leaving::{Leaving, Question};

pub fn leaving(menus: &Menus) -> Leaving {
    let screens = &menus.screens;
    let flags = screens.loop_flags.read();
    Leaving {
        event_left: flags.event_left,
        leave_screen: flags.leave_screen,
        left_with_carry: flags.left_with_carry,
        ask_leave: flags.ask_leave,
        result: screens.draw_work.read().leave_result,
    }
}

fn put_leaving(menus: &Menus, l: &Leaving) {
    let screens = &menus.screens;
    let mut flags = screens.loop_flags.write();
    flags.event_left = l.event_left;
    flags.leave_screen = l.leave_screen;
    flags.left_with_carry = l.left_with_carry;
    flags.ask_leave = l.ask_leave;
    drop(flags);
    screens.draw_work.write().leave_result = l.result;
}

pub fn question(flow: &ScreenFlow, pages: &MenuPages, captions: &CaptionTables) -> Question {
    Question {
        asking: flow.read().asking,
        yes: pages.read().said_yes,
        answered: captions.read().left_by_key,
    }
}

fn put_question(flow: &ScreenFlow, pages: &MenuPages, captions: &CaptionTables, q: &Question) {
    flow.write().asking = q.asking;
    pages.write().said_yes = q.yes;
    captions.write().left_by_key = q.answered;
}

/// The switches changed by `f`.
pub(super) fn with_leaving<R>(menus: &Menus, f: impl FnOnce(&mut Leaving) -> R) -> R {
    let mut l = leaving(menus);
    let r = f(&mut l);
    put_leaving(menus, &l);
    r
}

/// The question and the switches changed by `f`.
pub(super) fn with_question<R>(
    menus: &Menus,
    f: impl FnOnce(&mut Question, &mut Leaving) -> R,
) -> R {
    let tables = &menus.tables;
    let (mut q, mut l) = (
        question(&menus.screens.flow, &tables.pages, &tables.captions),
        leaving(menus),
    );
    let r = f(&mut q, &mut l);
    put_question(&menus.screens.flow, &tables.pages, &tables.captions, &q);
    put_leaving(menus, &l);
    r
}

/// The question, the leaving switches and the Escape flag as they are, kept to be put back: a
/// screen run from inside another (a mod's program's screen) leaves the one under it as it was.
pub(crate) struct Kept {
    question: Question,
    leaving: Leaving,
    escape_pressed: bool,
}

impl Kept {
    pub(crate) fn take(menus: &Menus) -> Kept {
        let tables = &menus.tables;
        Kept {
            question: question(&menus.screens.flow, &tables.pages, &tables.captions),
            leaving: leaving(menus),
            escape_pressed: menus.screens.draw_work.read().escape_pressed,
        }
    }

    pub(crate) fn put_back(self, menus: &Menus) {
        let tables = &menus.tables;
        put_question(
            &menus.screens.flow,
            &tables.pages,
            &tables.captions,
            &self.question,
        );
        put_leaving(menus, &self.leaving);
        menus.screens.draw_work.write().escape_pressed = self.escape_pressed;
    }
}

/// A question about to be put by a screen of its own: no answer yet, and not left by a key.
pub(crate) fn begin_question(menus: &Menus) {
    with_question(menus, |q, _| {
        q.begin();
        q.answered = false;
    });
}
