//! The answer to `page.build`: a title and widgets, with their limits and what each widget needs
//! to make sense (a choice has its selection among its options, a number its value in its range).

use super::text::check_text;
use super::{block_problem, malformed, open_block, open_record, read_record, too_many};
use crate::content::registry::MOD_STAGE_FIRST;
use crate::programs::Refusal;
use rc2k_program::limits::{
    MAX_CHOICE_OPTIONS, MAX_INTERFACE_OUTPUT_BYTES, MAX_LABEL_CHARS, MAX_LIST_ITEMS,
    MAX_PAGE_TEXT_CHARS, MAX_PAGE_WIDGETS, MAX_TIP_CHARS,
};
use rc2k_program::page::{
    Column, ColumnKind, FIGURE_CHARS, MAX_CAR_NUMBER, MAX_CAROUSEL_ITEMS, MAX_COLUMN_WEIGHT,
    MAX_ENTRY_CHARS, MAX_FIGURES, MAX_FLAG, MAX_NUMBER_DECIMALS, MAX_PICTURE_ROWS, MAX_PICTURES,
    MAX_SLIDE_CAR, MAX_SLIDE_NUMBER, MAX_TABLE_COLUMNS, MIN_PICTURE_ROWS, Page, PageLayout,
    PictureSource, TableRow, Widget, split_figures,
};
use rc2k_program::tags::interface as tag;
use std::collections::HashSet;

/// Counts the text a page holds against `MAX_PAGE_TEXT_CHARS`.
struct TextBudget(usize);

impl TextBudget {
    fn spend(&mut self, text: &str) -> Result<(), Refusal> {
        self.0 = self.0.checked_sub(text.chars().count()).ok_or_else(|| {
            Refusal::new(format!(
                "has more than {MAX_PAGE_TEXT_CHARS} characters of text"
            ))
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
    let mut budget = TextBudget(MAX_PAGE_TEXT_CHARS);
    budget.label("page title", &title, false)?;
    let mut widgets = Vec::new();
    let mut tokens = HashSet::new();
    let mut items = 0;
    let mut once = Once::default();
    for record in block.records().filter(|r| r.tag != tag::OUT_PAGE_TITLE) {
        if widgets.len() == MAX_PAGE_WIDGETS {
            return Err(too_many("widgets", MAX_PAGE_WIDGETS));
        }
        let mut rec = open_record(record.tag, record.data)?;
        let widget =
            Widget::read(record.tag, &mut rec.fields).ok_or_else(|| malformed(record.tag))?;
        if !rec.ends(Widget::RECORD_VERSION) {
            return Err(malformed(record.tag));
        }
        check_widget(&widget, &mut budget, &mut tokens, &mut items, &mut once)?;
        widgets.push(widget);
    }
    check_states(&widgets)?;
    check_layout(&widgets)?;
    let pictures = widgets
        .iter()
        .filter(|w| matches!(w, Widget::Picture { .. } | Widget::Carousel { .. }))
        .count();
    if pictures > MAX_PICTURES {
        return Err(Refusal::new(format!(
            "has {pictures} pictures, more than the {MAX_PICTURES} allowed"
        )));
    }
    Ok(Page { title, widgets })
}

/// Every `State` names a token some widget, list item or table row has, and each token has one.
fn check_states(widgets: &[Widget]) -> Result<(), Refusal> {
    let mut known = HashSet::new();
    for widget in widgets {
        match widget {
            Widget::Choice { token, .. }
            | Widget::Toggle { token, .. }
            | Widget::Number { token, .. }
            | Widget::Slider { token, .. }
            | Widget::Entry { token, .. }
            | Widget::Ask { token, .. }
            | Widget::Carousel { token, .. }
            | Widget::Button { token, .. } => {
                known.insert(*token);
            }
            Widget::List(items) => known.extend(items.iter().map(|i| i.token)),
            Widget::Table { rows, .. } => known.extend(rows.iter().map(|r| r.token)),
            _ => {}
        }
    }
    let mut stated = HashSet::new();
    for widget in widgets {
        if let Widget::State { token, .. } = widget {
            if *token == 0 || !known.contains(token) {
                return Err(Refusal::new(format!(
                    "has a state for the token {token}, which no row has"
                )));
            }
            if !stated.insert(*token) {
                return Err(Refusal::new(format!(
                    "has two states for the token {token}"
                )));
            }
        }
    }
    Ok(())
}

/// A picture is laid over the list screen's rows: a page with another layout has none.
fn check_layout(widgets: &[Widget]) -> Result<(), Refusal> {
    let layout = widgets.iter().find_map(|w| match w {
        Widget::Layout(layout) => Some(*layout),
        _ => None,
    });
    let has_picture = widgets
        .iter()
        .any(|w| matches!(w, Widget::Picture { .. } | Widget::Carousel { .. }));
    match layout {
        Some(layout) if layout != PageLayout::List && has_picture => Err(Refusal::new(
            "has a picture on a page whose layout is not the list's".to_owned(),
        )),
        _ => Ok(()),
    }
}

/// How many of the widgets a page may have only one of it holds so far.
#[derive(Default)]
struct Once {
    dividers: usize,
    backdrops: usize,
    layouts: usize,
}

fn check_widget(
    widget: &Widget,
    budget: &mut TextBudget,
    tokens: &mut HashSet<u32>,
    items: &mut usize,
    once: &mut Once,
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
            check_text("paragraph", text, MAX_PAGE_TEXT_CHARS, true, false)?;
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
        Widget::Entry {
            token: t,
            label,
            text,
            max,
        } => {
            token(*t)?;
            budget.label("entry label", label, false)?;
            budget.label("entry text", text, true)?;
            if *max == 0 || *max > MAX_ENTRY_CHARS || text.chars().count() > usize::from(*max) {
                return Err(Refusal::new(format!(
                    "has an entry of at most {max} characters (1 to {MAX_ENTRY_CHARS}) holding more or fewer than it may"
                )));
            }
        }
        Widget::Ask {
            token: t,
            label,
            question,
        } => {
            token(*t)?;
            budget.label("ask label", label, false)?;
            budget.label("question", question, false)?;
        }
        Widget::Picture { source, rows } => {
            if !(MIN_PICTURE_ROWS..=MAX_PICTURE_ROWS).contains(rows) {
                return Err(Refusal::new(format!(
                    "has a picture over {rows} rows ({MIN_PICTURE_ROWS} to {MAX_PICTURE_ROWS})"
                )));
            }
            if matches!(source, PictureSource::Car(_)) {
                return Err(Refusal::new(
                    "has a car as a picture (a car is an item of a carousel)".to_owned(),
                ));
            }
            check_picture(source)?;
        }
        Widget::Carousel {
            token: t,
            items,
            selected,
            rows,
        } => {
            token(*t)?;
            if items.is_empty() || items.len() > MAX_CAROUSEL_ITEMS {
                return Err(Refusal::new(format!(
                    "has a carousel of {} items, not 1 to {MAX_CAROUSEL_ITEMS}",
                    items.len()
                )));
            }
            if (*selected as usize) >= items.len() {
                return Err(Refusal::new(format!(
                    "has a carousel with item {selected} chosen of {}",
                    items.len()
                )));
            }
            if !(MIN_PICTURE_ROWS..=MAX_PICTURE_ROWS).contains(rows) {
                return Err(Refusal::new(format!(
                    "has a carousel over {rows} rows ({MIN_PICTURE_ROWS} to {MAX_PICTURE_ROWS})"
                )));
            }
            for item in items {
                budget.label("carousel caption", &item.caption, false)?;
                check_picture(&item.source)?;
            }
        }
        Widget::Backdrop(_) => {
            if once.backdrops > 0 {
                return Err(Refusal::new("has two backdrops".to_owned()));
            }
            once.backdrops += 1;
        }
        Widget::Layout(_) => {
            if once.layouts > 0 {
                return Err(Refusal::new("has two layouts".to_owned()));
            }
            once.layouts += 1;
        }
        Widget::Divider => {
            if once.dividers > 0 {
                return Err(Refusal::new("has two dividers".to_owned()));
            }
            once.dividers += 1;
        }
        Widget::Button { token: t, label } => {
            token(*t)?;
            budget.label("button label", label, false)?;
        }
        Widget::Fact { label, value } => {
            budget.label("fact label", label, false)?;
            budget.label("fact value", value, true)?;
        }
        Widget::Heading(text) => budget.label("heading", text, false)?,
        Widget::Gauge { label, value, max } => {
            budget.label("gauge label", label, false)?;
            if *max <= 0 || !(0..=*max).contains(value) {
                return Err(Refusal::new(format!(
                    "has a gauge at {value} outside 0 to its maximum {max}"
                )));
            }
        }
        Widget::Table { columns, rows } => check_table(columns, rows, budget, items)?,
        Widget::State { help, tip, .. } => {
            budget.label("help", help, true)?;
            // A tooltip is not page text: it shows only while the pointer rests on a control.
            check_text("tooltip", tip, MAX_TIP_CHARS, false, true)?;
        }
    }
    Ok(())
}

/// The most mod stages a page may name a picture of.
const MOST_MOD_STAGES: u32 = rc2k_program::limits::MOD_STAGE_PLACES;

/// Checks the path of a picture of the mod's own: a `.png` file of its `programs/` folder.
pub(super) fn check_own_picture(file: &str) -> Result<(), Refusal> {
    let lower = file.to_ascii_lowercase();
    if !lower.starts_with("programs/")
        || !lower.ends_with(".png")
        || crate::mods::overlay::key(file.as_bytes()).is_none()
    {
        return Err(Refusal::new(format!(
            "has a picture \"{file}\", which is not a .png file of its programs/ folder"
        )));
    }
    Ok(())
}

/// A picture's source: a PNG of the mod's own `programs/` folder under a path the overlay takes,
/// or a car and a picture number the slideshow has.
pub(super) fn check_picture(source: &PictureSource) -> Result<(), Refusal> {
    match source {
        // Any car number is one; the game finds the car in force when the page is built.
        PictureSource::Car(_) => {}
        PictureSource::Own(file) => check_own_picture(file)?,
        PictureSource::Stage { place, .. } => {
            let mods = MOD_STAGE_FIRST..MOD_STAGE_FIRST + MOST_MOD_STAGES;
            if crate::mods::rally::track_of_course(*place).is_none() && !mods.contains(place) {
                return Err(Refusal::new(format!(
                    "has a picture of stage {place}, which is no stage of the game and no mod's stage (the game's by course number, a mod's from {MOD_STAGE_FIRST})"
                )));
            }
        }
        PictureSource::Slide { car, number } => {
            if *car > MAX_SLIDE_CAR || !(1..=MAX_SLIDE_NUMBER).contains(number) {
                return Err(Refusal::new(format!(
                    "has a slideshow picture of car {car}, number {number} (cars 0 to {MAX_SLIDE_CAR}, numbers 1 to {MAX_SLIDE_NUMBER})"
                )));
            }
        }
    }
    Ok(())
}

/// A table: 1 to `MAX_TABLE_COLUMNS` columns with sane weights, every row with as many cells as
/// there are columns, row tokens (0 for none) not repeated; its rows count as list items.
fn check_table(
    columns: &[Column],
    rows: &[TableRow],
    budget: &mut TextBudget,
    items: &mut usize,
) -> Result<(), Refusal> {
    if columns.is_empty() || columns.len() > MAX_TABLE_COLUMNS {
        return Err(Refusal::new(format!(
            "has a table of {} columns (1 to {MAX_TABLE_COLUMNS})",
            columns.len()
        )));
    }
    for column in columns {
        budget.label("table head", &column.head, true)?;
        if column.weight == 0 || column.weight > MAX_COLUMN_WEIGHT {
            return Err(Refusal::new(format!(
                "has a table column of weight {} (1 to {MAX_COLUMN_WEIGHT})",
                column.weight
            )));
        }
    }
    let mut picked = HashSet::new();
    for row in rows {
        *items += 1;
        if *items > MAX_LIST_ITEMS {
            return Err(too_many("list items", MAX_LIST_ITEMS));
        }
        if row.cells.len() != columns.len() {
            return Err(Refusal::new(format!(
                "has a table row of {} cells under {} columns",
                row.cells.len(),
                columns.len()
            )));
        }
        for (cell, column) in row.cells.iter().zip(columns) {
            budget.label("table cell", cell, true)?;
            let last = match column.kind {
                ColumnKind::Text => continue,
                ColumnKind::Figures => {
                    let (figures, _) = split_figures(cell);
                    let fine = (1..=MAX_FIGURES).contains(&figures.chars().count())
                        && figures.chars().all(|c| FIGURE_CHARS.contains(c));
                    if !fine {
                        return Err(Refusal::new(format!(
                            "has the table cell {cell:?} where figures of up to {MAX_FIGURES} \
                             digits and \"{FIGURE_CHARS}\" signs are needed"
                        )));
                    }
                    continue;
                }
                ColumnKind::Flag => MAX_FLAG,
                ColumnKind::Car => MAX_CAR_NUMBER,
            };
            if !cell.parse::<u32>().is_ok_and(|n| n <= last) {
                return Err(Refusal::new(format!(
                    "has the table cell {cell:?} where a number 0 to {last} is needed"
                )));
            }
        }
        if row.token != 0 && !picked.insert(row.token) {
            return Err(Refusal::new(format!(
                "gives two table rows the token {}",
                row.token
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page's text is counted in characters, not bytes.
    #[test]
    fn the_pages_text_is_counted_in_characters() {
        let mut budget = TextBudget(MAX_PAGE_TEXT_CHARS);
        assert!(budget.spend(&"\u{e3}".repeat(MAX_PAGE_TEXT_CHARS)).is_ok());
        let why = budget.spend("a").unwrap_err();
        assert!(format!("{why:?}").contains("characters of text"));
    }
    use rc2k_program::block::BlockWriter;
    use rc2k_program::page::ListItem;

    fn bytes(page: &Page) -> Vec<u8> {
        let mut block = BlockWriter::new();
        page.write(&mut block).unwrap();
        block.finish()
    }

    fn page(widgets: Vec<Widget>) -> Page {
        Page {
            title: "Page".into(),
            widgets,
        }
    }

    fn button(token: u32) -> Widget {
        Widget::Button {
            token,
            label: "Go".into(),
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
    fn a_picture_is_refused_on_a_page_that_is_not_laid_as_a_list() {
        let picture = Widget::Picture {
            source: PictureSource::Own("programs/a.png".into()),
            rows: 4,
        };
        let on = |layout| page(vec![Widget::Layout(layout), picture.clone()]);
        assert!(decode_page(&bytes(&on(PageLayout::Columns))).is_err());
        assert!(decode_page(&bytes(&on(PageLayout::List))).is_ok());
    }

    #[test]
    fn a_carousel_has_items_one_chosen_and_picture_rows() {
        use rc2k_program::page::CarouselItem;
        let item = |file: &str| CarouselItem {
            caption: "Item".into(),
            source: PictureSource::Own(format!("programs/{file}.png")),
        };
        let carousel = |items: Vec<CarouselItem>, selected, rows| Widget::Carousel {
            token: 1,
            items,
            selected,
            rows,
        };
        let ok = |w: Widget| decode_page(&bytes(&page(vec![w]))).is_ok();
        assert!(ok(carousel(vec![item("a"), item("b")], 1, 4)));
        assert!(!ok(carousel(vec![], 0, 4)));
        assert!(!ok(carousel(vec![item("a")], 1, 4)));
        assert!(!ok(carousel(vec![item("a")], 0, 1)));
        assert!(!ok(carousel(
            (0..13).map(|n| item(&n.to_string())).collect(),
            0,
            4
        )));
        // A picture outside programs/ is refused as a picture's is.
        let outside = CarouselItem {
            caption: "x".into(),
            source: PictureSource::Own("other/a.png".into()),
        };
        assert!(!ok(carousel(vec![outside], 0, 4)));
        // It counts as a picture: a layout other than the list's refuses it.
        let columns = page(vec![
            Widget::Layout(PageLayout::Columns),
            carousel(vec![item("a")], 0, 4),
        ]);
        assert!(decode_page(&bytes(&columns)).is_err());
    }

    #[test]
    fn a_car_is_an_item_of_a_carousel_and_no_picture() {
        use rc2k_program::page::CarouselItem;
        let car = |n| CarouselItem {
            caption: "Car".into(),
            source: PictureSource::Car(n),
        };
        let mixed = page(vec![Widget::Carousel {
            token: 1,
            items: vec![
                car(0),
                car(255),
                CarouselItem {
                    caption: "File".into(),
                    source: PictureSource::Own("programs/a.png".into()),
                },
            ],
            selected: 1,
            rows: 4,
        }]);
        assert_eq!(decode_page(&bytes(&mixed)).unwrap(), mixed);
        let alone = page(vec![Widget::Picture {
            source: PictureSource::Car(3),
            rows: 4,
        }]);
        assert!(decode_page(&bytes(&alone)).is_err());
    }

    #[test]
    fn one_layout_passes_and_a_second_is_refused() {
        let one = page(vec![Widget::Layout(PageLayout::Results)]);
        assert_eq!(decode_page(&bytes(&one)).unwrap(), one);
        let two = page(vec![
            Widget::Layout(PageLayout::Results),
            Widget::Layout(PageLayout::Columns),
        ]);
        assert!(decode_page(&bytes(&two)).is_err());
    }

    #[test]
    fn one_backdrop_passes_and_a_second_is_refused() {
        use rc2k_program::page::Backdrop;
        let one = page(vec![Widget::Backdrop(Backdrop::Panel)]);
        assert_eq!(decode_page(&bytes(&one)).unwrap(), one);
        let two = page(vec![
            Widget::Backdrop(Backdrop::Panel),
            Widget::Backdrop(Backdrop::Frame),
        ]);
        assert!(decode_page(&bytes(&two)).is_err());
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

    fn table(rows: Vec<TableRow>) -> Widget {
        Widget::Table {
            columns: vec![
                Column {
                    kind: ColumnKind::Text,
                    head: "Name".into(),
                    weight: 3,
                    right: false,
                    colour: Default::default(),
                },
                Column {
                    kind: ColumnKind::Text,
                    head: "Time".into(),
                    weight: 1,
                    right: true,
                    colour: Default::default(),
                },
            ],
            rows,
        }
    }

    fn row(token: u32) -> TableRow {
        TableRow {
            cells: vec!["Mika".into(), "1:02.3".into()],
            highlight: token == 7,
            token,
        }
    }

    #[test]
    fn heading_gauge_and_table_round_trip() {
        let page = page(vec![
            Widget::Heading("Standings".into()),
            Widget::Gauge {
                label: "Damage".into(),
                value: 30,
                max: 120,
            },
            table(vec![row(0), row(7)]),
        ]);
        assert_eq!(decode_page(&bytes(&page)).unwrap(), page);
    }

    #[test]
    fn bad_gauges_and_tables_are_refused() {
        let gauge = |value, max| {
            page(vec![Widget::Gauge {
                label: "g".into(),
                value,
                max,
            }])
        };
        assert!(decode_page(&bytes(&gauge(5, 0))).is_err());
        assert!(decode_page(&bytes(&gauge(-1, 10))).is_err());
        assert!(decode_page(&bytes(&gauge(11, 10))).is_err());
        assert!(decode_page(&bytes(&page(vec![table(vec![row(3), row(3)])]))).is_err());
        let mut short = row(0);
        short.cells.pop();
        assert!(decode_page(&bytes(&page(vec![table(vec![short])]))).is_err());
        let Widget::Table { mut columns, rows } = table(vec![]) else {
            unreachable!()
        };
        columns[0].weight = 0;
        assert!(decode_page(&bytes(&page(vec![Widget::Table { columns, rows }]))).is_err());
        let none = Widget::Table {
            columns: vec![],
            rows: vec![],
        };
        assert!(decode_page(&bytes(&page(vec![none]))).is_err());
    }

    #[test]
    fn table_rows_count_as_list_items() {
        let many: Vec<TableRow> = (0..=MAX_LIST_ITEMS as u32).map(|n| row(n + 1000)).collect();
        assert!(decode_page(&bytes(&page(vec![table(many)]))).is_err());
    }

    #[test]
    fn a_picture_is_a_file_of_the_mods_programs_folder_or_a_slide_over_a_few_rows() {
        let picture = |source, rows| Widget::Picture { source, rows };
        let own = |file: &str| PictureSource::Own(file.into());
        let ok = |w| decode_page(&bytes(&page(vec![w]))).is_ok();
        assert!(ok(picture(own("programs/car.png"), 5)));
        assert!(ok(picture(PictureSource::Slide { car: 23, number: 1 }, 2)));
        assert!(!ok(picture(own("programs/car.png"), 1)));
        assert!(!ok(picture(own("programs/car.png"), 9)));
        for bad in [
            "car.png",
            "programs/car.jpg",
            "../programs/car.png",
            "programs/../x.png",
            "/programs/a.png",
            "files/g/slides/a.png",
        ] {
            assert!(!ok(picture(own(bad), 4)), "{bad}");
        }
        assert!(!ok(picture(PictureSource::Slide { car: 24, number: 1 }, 4)));
        assert!(!ok(picture(PictureSource::Slide { car: 0, number: 0 }, 4)));
        let stage = |place| PictureSource::Stage {
            place,
            country: false,
        };
        assert!(ok(picture(stage(41), 4)));
        assert!(ok(picture(stage(1000), 4)));
        assert!(!ok(picture(stage(40), 4)));
        assert!(!ok(picture(stage(999), 4)));
        // Three pictures are one too many.
        let three = vec![picture(own("programs/a.png"), 3); 3];
        assert!(decode_page(&bytes(&page(three))).is_err());
        let two = vec![picture(own("programs/a.png"), 3); 2];
        assert!(decode_page(&bytes(&page(two))).is_ok());
    }

    #[test]
    fn an_ask_has_a_question_and_a_token_of_its_own() {
        let ask = |question: &str, token| Widget::Ask {
            token,
            label: "Reset".into(),
            question: question.into(),
        };
        assert!(decode_page(&bytes(&page(vec![ask("Sure?", 1)]))).is_ok());
        assert!(decode_page(&bytes(&page(vec![ask("", 1)]))).is_err());
        assert!(decode_page(&bytes(&page(vec![ask("Sure?", 1), ask("Again?", 1)]))).is_err());
    }

    #[test]
    fn an_entry_holds_no_more_than_it_may_and_has_a_token_of_its_own() {
        let entry = |text: &str, max| Widget::Entry {
            token: 1,
            label: "Name".into(),
            text: text.into(),
            max,
        };
        assert!(decode_page(&bytes(&page(vec![entry("Ana", 3)]))).is_ok());
        assert!(decode_page(&bytes(&page(vec![entry("Anas", 3)]))).is_err());
        assert!(decode_page(&bytes(&page(vec![entry("", 0)]))).is_err());
        assert!(decode_page(&bytes(&page(vec![entry("", MAX_ENTRY_CHARS + 1)]))).is_err());
        let two = vec![entry("a", 3), entry("b", 3)];
        assert!(decode_page(&bytes(&page(two))).is_err());
    }

    #[test]
    fn picture_columns_hold_numbers_in_their_ranges() {
        let table = |kind, cell: &str| Widget::Table {
            columns: vec![Column {
                kind,
                head: String::new(),
                weight: 1,
                right: false,
                colour: Default::default(),
            }],
            rows: vec![TableRow {
                cells: vec![cell.into()],
                highlight: false,
                token: 0,
            }],
        };
        let ok = |kind, cell: &str| decode_page(&bytes(&page(vec![table(kind, cell)]))).is_ok();
        assert!(ok(ColumnKind::Flag, "39"));
        assert!(!ok(ColumnKind::Flag, "40"));
        assert!(ok(ColumnKind::Car, "33"));
        // A car the mods in force added: the host checks it is in force.
        assert!(ok(ColumnKind::Car, "255"));
        assert!(!ok(ColumnKind::Car, "256"));
        assert!(!ok(ColumnKind::Car, "Ford"));
        assert!(!ok(ColumnKind::Flag, "-1"));
        assert!(ok(ColumnKind::Text, "Ford"));
        // Figures: digits and the time's signs, then a unit.
        assert!(ok(ColumnKind::Figures, "1:02.31"));
        assert!(ok(ColumnKind::Figures, "143 km/h"));
        assert!(!ok(ColumnKind::Figures, ""));
        assert!(!ok(ColumnKind::Figures, "fast"));
        assert!(!ok(ColumnKind::Figures, "1234567890123"));
        assert!(!ok(ColumnKind::Figures, " km/h"));
    }

    #[test]
    fn states_name_rows_that_exist_once() {
        let state = |token| Widget::State {
            token,
            enabled: false,
            highlight: true,
            tick: false,
            help: "h".into(),
            tip: "t".into(),
        };
        let button = Widget::Button {
            token: 4,
            label: "b".into(),
        };
        let ok = |widgets| decode_page(&bytes(&page(widgets))).is_ok();
        assert!(ok(vec![button.clone(), state(4)]));
        assert!(ok(vec![state(7), table(vec![row(7)])]));
        assert!(!ok(vec![button.clone(), state(5)]));
        assert!(!ok(vec![button.clone(), state(4), state(4)]));
        assert!(!ok(vec![table(vec![row(0)]), state(0)]));
    }

    #[test]
    fn a_tooltip_is_one_paragraph_of_at_most_the_limit() {
        let button = Widget::Button {
            token: 4,
            label: "b".into(),
        };
        let with = |tip: String| {
            let state = Widget::State {
                token: 4,
                enabled: true,
                highlight: false,
                tick: false,
                help: String::new(),
                tip,
            };
            decode_page(&bytes(&page(vec![button.clone(), state])))
        };
        assert!(with(String::new()).is_ok());
        assert!(with("x".repeat(MAX_TIP_CHARS)).is_ok());
        assert!(with("x".repeat(MAX_TIP_CHARS + 1)).is_err());
        assert!(with("two\nlines".into()).is_err());
        assert!(with("a\u{202E}b".into()).is_err());
    }
}
