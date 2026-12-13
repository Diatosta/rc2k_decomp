//! The answer to `page.build`: a title and widgets, with their limits and what each widget needs
//! to make sense (a choice has its selection among its options, a number its value in its range).

use super::text::check_text;
use super::{block_problem, malformed, open_block, open_record, read_record, too_many};
use crate::programs::Refusal;
use rc2k_program::limits::{
    MAX_CHOICE_OPTIONS, MAX_INTERFACE_OUTPUT_BYTES, MAX_LABEL_CHARS, MAX_LIST_ITEMS,
    MAX_PAGE_TEXT_BYTES, MAX_PAGE_WIDGETS,
};
use rc2k_program::page::{MAX_NUMBER_DECIMALS, Page, Widget};
use rc2k_program::tags::interface as tag;
use std::collections::HashSet;

/// Counts the text a page holds against `MAX_PAGE_TEXT_BYTES`.
struct TextBudget(usize);

impl TextBudget {
    fn spend(&mut self, text: &str) -> Result<(), Refusal> {
        self.0 = self.0.checked_sub(text.len()).ok_or_else(|| {
            Refusal::new(format!("has more than {MAX_PAGE_TEXT_BYTES} bytes of text"))
        })?;
        Ok(())
    }

    /// A label, value or option: short, one line.
    fn label(&mut self, what: &str, text: &str, may_be_empty: bool) -> Result<(), Refusal> {
        check_text(what, text, MAX_LABEL_CHARS, false, may_be_empty)?;
        self.spend(text)
    }
}

/// Checks a program's page. Refused: no title or two, more widgets, list items or text than the
/// limits, a token used by two widgets, a choice or a number that does not make sense.
pub fn decode_page(bytes: &[u8]) -> Result<Page, Refusal> {
    let block = open_block(bytes, MAX_INTERFACE_OUTPUT_BYTES, tag::PAGE_TAGS)?;
    let title_data = block.required(tag::OUT_PAGE_TITLE).map_err(block_problem)?;
    let title = read_record(tag::OUT_PAGE_TITLE, title_data, 1, |f| {
        f.text().map(String::from)
    })?;
    let mut budget = TextBudget(MAX_PAGE_TEXT_BYTES);
    budget.label("page title", &title, false)?;
    let mut widgets = Vec::new();
    let mut tokens = HashSet::new();
    let mut items = 0;
    let mut dividers = 0;
    for record in block.records().filter(|r| r.tag != tag::OUT_PAGE_TITLE) {
        if widgets.len() == MAX_PAGE_WIDGETS {
            return Err(too_many("widgets", MAX_PAGE_WIDGETS));
        }
        let mut rec = open_record(record.tag, record.data)?;
        let widget = Widget::read(record.tag, rec.version, &mut rec.fields)
            .ok_or_else(|| malformed(record.tag))?;
        if !rec.ends(Widget::version_of(record.tag)) {
            return Err(malformed(record.tag));
        }
        check_widget(&widget, &mut budget, &mut tokens, &mut items, &mut dividers)?;
        widgets.push(widget);
    }
    Ok(Page { title, widgets })
}

fn check_widget(
    widget: &Widget,
    budget: &mut TextBudget,
    tokens: &mut HashSet<u32>,
    items: &mut usize,
    dividers: &mut usize,
) -> Result<(), Refusal> {
    let mut token = |token: u32| -> Result<(), Refusal> {
        if tokens.insert(token) {
            Ok(())
        } else {
            Err(Refusal::new(format!("gives two widgets the token {token}")))
        }
    };
    match widget {
        Widget::Text(text) => {
            check_text("paragraph", text, MAX_PAGE_TEXT_BYTES, true, false)?;
            budget.spend(text)?;
        }
        Widget::List(list) => {
            let mut rows = HashSet::new();
            for item in list {
                *items += 1;
                if *items > MAX_LIST_ITEMS {
                    return Err(too_many("list items", MAX_LIST_ITEMS));
                }
                budget.label("list label", &item.label, false)?;
                budget.label("list value", &item.value, true)?;
                if !rows.insert(item.token) {
                    return Err(Refusal::new(format!(
                        "gives two list rows the token {}",
                        item.token
                    )));
                }
            }
        }
        Widget::Choice {
            token: t,
            options,
            selected,
            ..
        } => {
            token(*t)?;
            if options.is_empty() || options.len() > MAX_CHOICE_OPTIONS {
                return Err(Refusal::new(format!(
                    "has a choice of {} options, not 1 to {MAX_CHOICE_OPTIONS}",
                    options.len()
                )));
            }
            if (*selected as usize) >= options.len() {
                return Err(Refusal::new(format!(
                    "has a choice with option {selected} selected of {}",
                    options.len()
                )));
            }
            for option in options {
                budget.label("choice option", option, false)?;
            }
        }
        Widget::Toggle {
            token: t, label, ..
        } => {
            token(*t)?;
            budget.label("toggle label", label, false)?;
        }
        Widget::Number {
            token: t,
            label,
            min,
            max,
            step,
            value,
            decimals,
        } => {
            token(*t)?;
            budget.label("number label", label, false)?;
            if *decimals > MAX_NUMBER_DECIMALS {
                return Err(Refusal::new(format!(
                    "has a number with {decimals} decimals, more than the {MAX_NUMBER_DECIMALS} allowed"
                )));
            }
            if min > max || *step <= 0 || !(*min..=*max).contains(value) {
                return Err(Refusal::new(format!(
                    "has a number {value} outside its range {min} to {max} or with the step {step}"
                )));
            }
        }
        Widget::Slider {
            token: t,
            label,
            min,
            max,
            step,
            value,
        } => {
            token(*t)?;
            budget.label("slider label", label, false)?;
            if min >= max || *step <= 0 || !(*min..=*max).contains(value) {
                return Err(Refusal::new(format!(
                    "has a slider {value} outside its range {min} to {max} or with the step {step}"
                )));
            }
        }
        Widget::Divider => {
            if *dividers > 0 {
                return Err(Refusal::new("has two dividers".to_owned()));
            }
            *dividers += 1;
        }
        Widget::Button { token: t, label } => {
            token(*t)?;
            budget.label("button label", label, false)?;
        }
        Widget::Fact { label, value } => {
            budget.label("fact label", label, false)?;
            budget.label("fact value", value, true)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::block::BlockWriter;
    use rc2k_program::page::ListItem;

    fn bytes(page: &Page) -> Vec<u8> {
        let mut block = BlockWriter::new();
        page.write(&mut block).unwrap();
        block.finish()
    }

    fn page(widgets: Vec<Widget>) -> Page {
        Page {
            title: "Garage".into(),
            widgets,
        }
    }

    fn button(token: u32) -> Widget {
        Widget::Button {
            token,
            label: "Buy".into(),
        }
    }

    fn item(token: u32) -> ListItem {
        ListItem {
            label: "Car".into(),
            value: "1".into(),
            enabled: true,
            token,
        }
    }

    #[test]
    fn a_page_of_every_widget_passes_in_order() {
        let p = page(vec![
            Widget::Text("Hello\nthere".into()),
            Widget::List(vec![item(1), item(2)]),
            Widget::Choice {
                token: 3,
                label: String::new(),
                options: vec!["a".into(), "b".into()],
                selected: 1,
            },
            Widget::Toggle {
                token: 4,
                label: "On".into(),
                on: false,
            },
            Widget::Number {
                token: 5,
                label: "Laps".into(),
                min: 1,
                max: 9,
                step: 1,
                value: 9,
                decimals: 0,
            },
            button(6),
        ]);
        assert_eq!(decode_page(&bytes(&p)), Ok(p));
        assert_eq!(decode_page(&bytes(&page(vec![]))), Ok(page(vec![])));
    }

    #[test]
    fn facts_and_numbers_with_decimals_pass_and_too_many_decimals_do_not() {
        let number = |decimals| Widget::Number {
            token: 1,
            label: "Height".into(),
            min: 0,
            max: 50_000,
            step: 25,
            value: 1250,
            decimals,
        };
        let p = page(vec![
            Widget::Fact {
                label: "Origin".into(),
                value: "stage 41".into(),
            },
            Widget::Fact {
                label: "Empty".into(),
                value: String::new(),
            },
            number(2),
        ]);
        assert_eq!(decode_page(&bytes(&p)), Ok(p));
        assert!(decode_page(&bytes(&page(vec![number(MAX_NUMBER_DECIMALS + 1)]))).is_err());
        let blank = page(vec![Widget::Fact {
            label: String::new(),
            value: "x".into(),
        }]);
        assert!(decode_page(&bytes(&blank)).is_err());
    }

    #[test]
    fn titles_are_needed_once() {
        assert!(decode_page(&BlockWriter::new().finish()).is_err());
        let mut block = BlockWriter::new();
        page(vec![]).write(&mut block).unwrap();
        page(vec![]).write(&mut block).unwrap();
        assert!(decode_page(&block.finish()).is_err());
    }

    #[test]
    fn the_limits_hold() {
        let many = page((0..=MAX_PAGE_WIDGETS as u32).map(button).collect());
        assert!(decode_page(&bytes(&many)).is_err());
        let lists = page(vec![
            Widget::List((0..300).map(item).collect()),
            Widget::List((300..600).map(item).collect()),
        ]);
        assert!(decode_page(&bytes(&lists)).is_err());
        let long = page(vec![
            Widget::Text("x".repeat(3000)),
            Widget::Text("y".repeat(1200)),
        ]);
        assert!(decode_page(&bytes(&long)).is_err());
        let options = Widget::Choice {
            token: 1,
            label: String::new(),
            options: (0..=MAX_CHOICE_OPTIONS).map(|n| n.to_string()).collect(),
            selected: 0,
        };
        assert!(decode_page(&bytes(&page(vec![options]))).is_err());
    }

    #[test]
    fn a_slider_and_one_divider_pass_and_others_are_refused() {
        let slider = |value| Widget::Slider {
            token: 1,
            label: "Height".into(),
            min: 0,
            max: 100,
            step: 1,
            value,
        };
        let good = page(vec![Widget::Divider, slider(50)]);
        assert_eq!(decode_page(&bytes(&good)).unwrap(), good);
        assert!(decode_page(&bytes(&page(vec![slider(101)]))).is_err());
        assert!(decode_page(&bytes(&page(vec![Widget::Divider, Widget::Divider]))).is_err());
    }

    #[test]
    fn widgets_that_make_no_sense_are_refused() {
        for widgets in [
            vec![button(1), button(1)],
            vec![Widget::List(vec![item(1), item(1)])],
            vec![Widget::Choice {
                token: 1,
                label: String::new(),
                options: vec!["a".into()],
                selected: 1,
            }],
            vec![Widget::Choice {
                token: 1,
                label: String::new(),
                options: vec![],
                selected: 0,
            }],
            vec![Widget::Number {
                token: 1,
                label: "n".into(),
                min: 5,
                max: 1,
                step: 1,
                value: 3,
                decimals: 0,
            }],
            vec![Widget::Number {
                token: 1,
                label: "n".into(),
                min: 0,
                max: 9,
                step: 0,
                value: 3,
                decimals: 0,
            }],
            vec![Widget::Number {
                token: 1,
                label: "n".into(),
                min: 0,
                max: 9,
                step: 1,
                value: 10,
                decimals: 0,
            }],
            vec![Widget::Button {
                token: 1,
                label: "a\u{202E}".into(),
            }],
            vec![Widget::Text(String::new())],
        ] {
            assert!(
                decode_page(&bytes(&page(widgets.clone()))).is_err(),
                "{widgets:?}"
            );
        }
    }

    #[test]
    fn foreign_tags_are_refused() {
        let mut block = BlockWriter::new();
        page(vec![]).write(&mut block).unwrap();
        block.record(tag::OUT_ACTION, &[1, 0, 0]).unwrap();
        assert!(decode_page(&block.finish()).is_err());
    }
}
