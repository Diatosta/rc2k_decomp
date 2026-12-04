//! `menu::flip_yes_no`: the "leave?" question's button turned to the other
//! answer.
//!
//! The answer (`pages.said_yes`) turned over. The left and right action of the question's button.

use crate::menu::pages_store::MenuPages;

pub(super) fn flip_yes_no(pages: &MenuPages) {
    let answer = !pages.read().said_yes;
    pages.write().said_yes = answer;
}
