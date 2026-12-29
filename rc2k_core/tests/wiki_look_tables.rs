//! The wiki's tables of a look's words and settings (Course-sections) say what the game reads:
//! the names, the units, the ranges and the figures each word stands for.

use rc2k_core::race::look_settings::{SETTINGS, WORDS};
use std::fmt::Write as _;

const PAGE: &str = include_str!("../../wiki/modding/Course-sections.md");

fn words() -> String {
    let mut table = String::from("| Word | The settings it stands for |\n| --- | --- |\n");
    for word in &WORDS {
        for choice in word.choices {
            let figures: Vec<String> = choice
                .figures
                .iter()
                .map(|(key, value)| format!("`{key} = {value}`"))
                .collect();
            let (key, name, figures) = (word.key, choice.name, figures.join(", "));
            writeln!(table, "| `{key} = \"{name}\"` | {figures} |").unwrap();
        }
    }
    table
}

fn settings() -> String {
    let mut table =
        String::from("| Setting | What it does | Unit | Range |\n| --- | --- | --- | --- |\n");
    for s in &SETTINGS {
        let (key, what, unit, range) = (s.key, s.what, s.unit, s.range());
        writeln!(table, "| `{key}` | {what} | {unit} | {range} |").unwrap();
    }
    table
}

#[test]
fn the_page_has_the_words_table() {
    let table = words();
    assert!(PAGE.contains(&table), "Course-sections wants:\n{table}");
}

#[test]
fn the_page_has_the_settings_table() {
    let table = settings();
    assert!(PAGE.contains(&table), "Course-sections wants:\n{table}");
}
