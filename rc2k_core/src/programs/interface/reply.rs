//! What an event's reply is once it is checked: one decoder for every event, chosen by what the
//! event may answer with (`Event::reply`). A reply of another shape is refused by the decoder of
//! this one, never skipped.

use super::action::decode_action;
use super::draw::{DrawContext, DrawList, decode_draw_list};
use super::entries::decode_entries;
use super::page::decode_page;
use super::reply_block;
use crate::programs::Refusal;
use rc2k_program::action::Action;
use rc2k_program::event::{Event, Reply};
use rc2k_program::menu::EntriesOut;
use rc2k_program::page::{Page, Widget};
use rc2k_program::registration::Param;
use rc2k_program::screen::GameScreen;

/// A checked reply.
#[derive(Clone, Debug, PartialEq)]
pub enum Decoded {
    Entries(EntriesOut),
    Action(Action),
    Page(Page),
    Draw(DrawList),
    Debug(rc2k_program::debug::DebugSection),
    /// An event with no reply: the block was empty.
    Nothing,
}

/// What the game knows when it checks a reply.
#[derive(Clone, Copy, Debug)]
pub struct ReplyContext {
    pub draw: DrawContext,
}

/// Puts every text of `reply` the player reads (page title, rows, labels and paragraphs, a menu
/// entry's label, a message's text) through `resolve`, which turns a `text:<key>` into the words
/// of the mod's texts in the player's language (`mods::texts::Texts::resolve`). A draw list's texts
/// are put through `HudWords` (kept), and a debug section's are the program's own words and are left as they
/// are. Refused (as a reply that has a text it cannot show): the first text `resolve` refuses (a key no language of the mod has).
pub fn resolve_texts(
    reply: &mut Decoded,
    resolve: &dyn Fn(&str) -> Result<String, String>,
) -> Result<(), Refusal> {
    let each = |text: &mut String| -> Result<(), Refusal> {
        *text = resolve(text)
            .map_err(|why| Refusal::new(format!("has a text that cannot be shown: {why}")))?;
        Ok(())
    };
    match reply {
        Decoded::Entries(entries) => {
            for entry in &mut entries.add {
                each(&mut entry.label)?;
                if let rc2k_program::menu::Visibility::Locked(reason) = &mut entry.visibility {
                    each(reason)?;
                }
                if let Some(saved) = &mut entry.saved {
                    each(&mut saved.title)?;
                }
            }
        }
        Decoded::Action(Action::ShowMessage { text, .. }) => each(text)?,
        Decoded::Action(Action::StartRace(spec)) => {
            if let rc2k_program::action::CourseRef::Series(series) = &mut spec.course {
                for rally in &mut series.rallies {
                    each(&mut rally.name)?;
                }
                if let Some(scores) = &mut series.best_scores {
                    each(&mut scores.title)?;
                }
            }
        }
        Decoded::Action(Action::PickCar(picker)) => {
            each(&mut picker.title)?;
            for offer in &mut picker.offers {
                each(&mut offer.note)?;
                each(&mut offer.reason)?;
            }
        }
        Decoded::Action(Action::ShowScreen(spec)) => match &mut spec.screen {
            GameScreen::Question(question) => {
                each(&mut question.title)?;
                each(&mut question.text)?;
            }
            GameScreen::Picture(picture) => each(&mut picture.title)?,
            GameScreen::Players(players) => each(&mut players.title)?,
            GameScreen::Ring(ring) => {
                each(&mut ring.title)?;
                for item in &mut ring.items {
                    each(&mut item.label)?;
                    if let Some(reason) = &mut item.locked {
                        each(reason)?;
                    }
                }
            }
            GameScreen::ChooseStage(choice) => each(&mut choice.title)?,
            GameScreen::StageDetails(page) => {
                each(&mut page.title)?;
                each(&mut page.heading)?;
                each(&mut page.weather)?;
                each(&mut page.note)?;
            }
            GameScreen::Itinerary(itinerary) => {
                each(&mut itinerary.title)?;
                each(&mut itinerary.heading)?;
                for row in &mut itinerary.rows {
                    match row {
                        rc2k_program::screen::ItineraryRow::Stage { name, .. }
                        | rc2k_program::screen::ItineraryRow::Service { name, .. } => each(name)?,
                    }
                }
            }
            GameScreen::Results(table) => {
                each(&mut table.title)?;
                each(&mut table.heading)?;
                each(&mut table.subheading)?;
                if let Some(head) = &mut table.points_heading {
                    each(head)?;
                }
                for row in &mut table.rows {
                    each(&mut row.name)?;
                }
            }
            GameScreen::PlayerResult(result) => {
                each(&mut result.title)?;
                each(&mut result.heading)?;
                each(&mut result.subheading)?;
                each(&mut result.name)?;
            }
            GameScreen::Banner(banner) => {
                each(&mut banner.title)?;
                each(&mut banner.text)?;
                each(&mut banner.second_line)?;
            }
            GameScreen::BestScores(table) => {
                each(&mut table.title)?;
                each(&mut table.heading)?;
                each(&mut table.subheading)?;
                for row in &mut table.rows {
                    each(&mut row.name)?;
                }
            }
            GameScreen::BestTimes(table) => {
                each(&mut table.title)?;
                each(&mut table.heading)?;
                each(&mut table.subheading)?;
                for row in &mut table.rows {
                    each(&mut row.name)?;
                }
            }
            GameScreen::Review(review) => {
                each(&mut review.title)?;
                each(&mut review.leave)?;
                if let Some(next) = &mut review.next {
                    each(next)?;
                }
            }
            GameScreen::PlayersResults(table) => {
                each(&mut table.title)?;
                each(&mut table.heading)?;
                each(&mut table.subheading)?;
                if let Some(head) = &mut table.points_heading {
                    each(head)?;
                }
                for row in &mut table.rows {
                    each(&mut row.name)?;
                }
            }
        },
        Decoded::Page(page) => {
            each(&mut page.title)?;
            for widget in &mut page.widgets {
                match widget {
                    Widget::Text(text) => each(text)?,
                    Widget::List(items) => {
                        for item in items {
                            each(&mut item.label)?;
                            each(&mut item.value)?;
                        }
                    }
                    Widget::Choice { label, options, .. } => {
                        each(label)?;
                        for option in options {
                            each(option)?;
                        }
                    }
                    Widget::Carousel { items, .. } => {
                        for item in items {
                            each(&mut item.caption)?;
                        }
                    }
                    Widget::Toggle { label, .. }
                    | Widget::Number { label, .. }
                    | Widget::Slider { label, .. }
                    | Widget::Button { label, .. } => each(label)?,
                    Widget::Fact { label, value } => {
                        each(label)?;
                        each(value)?;
                    }
                    Widget::Heading(text) => each(text)?,
                    Widget::Gauge { label, .. } => each(label)?,
                    Widget::State { help, tip, .. } => {
                        each(help)?;
                        each(tip)?;
                    }
                    Widget::Table { columns, rows } => {
                        for column in columns {
                            each(&mut column.head)?;
                        }
                        for row in rows {
                            for cell in &mut row.cells {
                                each(cell)?;
                            }
                        }
                    }
                    Widget::Divider
                    | Widget::Backdrop(_)
                    | Widget::Layout(_)
                    | Widget::Picture { .. } => {}
                    Widget::Ask {
                        label, question, ..
                    } => {
                        each(label)?;
                        each(question)?;
                    }
                    Widget::Entry { label, text, .. } => {
                        each(label)?;
                        each(text)?;
                    }
                }
            }
        }
        Decoded::Action(_) | Decoded::Draw(_) | Decoded::Debug(_) | Decoded::Nothing => {}
    }
    Ok(())
}

/// Checks `bytes`, the reply to `event` called with `param`.
pub fn decode_reply(
    event: Event,
    param: &Param,
    bytes: &[u8],
    context: &ReplyContext,
) -> Result<Decoded, Refusal> {
    match event.reply() {
        Reply::Entries => {
            let Param::Place(place) = param else {
                return Err(Refusal::new("is for a menu with no place".to_owned()));
            };
            decode_entries(bytes, *place).map(Decoded::Entries)
        }
        Reply::Action { .. } => decode_action(bytes, event).map(Decoded::Action),
        Reply::Page => decode_page(bytes).map(Decoded::Page),
        Reply::Draw => decode_draw_list(bytes, &context.draw).map(Decoded::Draw),
        Reply::Debug => super::debug::decode_debug_section(bytes).map(Decoded::Debug),
        Reply::Nothing => {
            let block = reply_block(bytes)?;
            if block.is_empty() {
                Ok(Decoded::Nothing)
            } else {
                Err(Refusal::new(format!(
                    "has {} records, but {} takes no reply",
                    block.len(),
                    event.name()
                )))
            }
        }
        Reply::Course => Err(Refusal::new(format!(
            "is for {}, which is not an event of an interface program",
            event.name()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::block::BlockWriter;
    use rc2k_program::menu::Place;

    fn context() -> ReplyContext {
        ReplyContext {
            draw: DrawContext {
                fonts: 1,
                inputs: rc2k_program::hud::HudInputs::ALL,
            },
        }
    }

    #[test]
    fn the_texts_of_a_page_a_message_and_an_entry_are_resolved() {
        use rc2k_program::page::ListItem;
        let resolve = |t: &str| match t.strip_prefix("text:") {
            Some("missing") => Err("no key".to_owned()),
            Some(key) => Ok(format!("<{key}>")),
            None => Ok(t.to_owned()),
        };
        let mut page = Decoded::Page(Page {
            title: "text:title".into(),
            widgets: vec![
                Widget::Text("plain".into()),
                Widget::List(vec![ListItem {
                    label: "text:total".into(),
                    value: "16".into(),
                    enabled: true,
                    token: 1,
                }]),
                Widget::Button {
                    token: 2,
                    label: "text:go".into(),
                },
            ],
        });
        resolve_texts(&mut page, &resolve).unwrap();
        let Decoded::Page(page) = page else { panic!() };
        assert_eq!(page.title, "<title>");
        assert_eq!(page.widgets[0], Widget::Text("plain".into()));
        let Widget::List(items) = &page.widgets[1] else {
            panic!()
        };
        assert_eq!(
            (items[0].label.as_str(), items[0].value.as_str()),
            ("<total>", "16")
        );
        let mut message = Decoded::Action(Action::ShowMessage {
            text: "text:missing".into(),
            kind: rc2k_program::action::MessageKind::Info,
        });
        assert!(resolve_texts(&mut message, &resolve).is_err());
    }

    #[test]
    fn the_reason_an_entry_is_locked_is_a_text_of_the_mod_as_its_label_is() {
        use rc2k_program::menu::{EntriesOut, Entry, Visibility};
        let resolve = |t: &str| match t.strip_prefix("text:") {
            Some("missing") => Err("no key".to_owned()),
            Some(key) => Ok(format!("<{key}>")),
            None => Ok(t.to_owned()),
        };
        let locked = |reason: &str| {
            let mut entry = Entry::new("cup", "text:cup");
            entry.visibility = Visibility::Locked(reason.into());
            let mut out = EntriesOut::new();
            out.add.push(entry);
            Decoded::Entries(out)
        };
        let mut entries = locked("text:win_wales");
        resolve_texts(&mut entries, &resolve).unwrap();
        let Decoded::Entries(entries) = entries else {
            panic!()
        };
        assert_eq!(entries.add[0].label, "<cup>");
        assert_eq!(
            entries.add[0].visibility,
            Visibility::Locked("<win_wales>".into())
        );
        // A reason in plain words stays; a key no language has refuses the answer.
        let mut plain = locked("Win Wales first");
        resolve_texts(&mut plain, &resolve).unwrap();
        assert!(matches!(&plain, Decoded::Entries(e)
            if e.add[0].visibility == Visibility::Locked("Win Wales first".into())));
        assert!(resolve_texts(&mut locked("text:missing"), &resolve).is_err());
    }

    #[test]
    fn an_empty_block_is_an_empty_entry_list_and_a_pick_without_a_verb_is_refused() {
        let empty = BlockWriter::new().finish();
        let entries = decode_reply(
            Event::MenuEntries,
            &Param::Place(Place::RallyModes),
            &empty,
            &context(),
        );
        assert_eq!(entries, Ok(Decoded::Entries(EntriesOut::default())));
        assert!(decode_reply(Event::MenuPick, &Param::None, &empty, &context()).is_err());
        assert_eq!(
            decode_reply(Event::RallyFinished, &Param::None, &empty, &context()),
            Ok(Decoded::Action(Action::Nothing))
        );
        assert!(matches!(
            decode_reply(
                Event::HudFrame,
                &Param::Piece("a".into()),
                &empty,
                &context()
            ),
            Ok(Decoded::Draw(_))
        ));
    }

    #[test]
    fn no_bytes_at_all_are_an_empty_block() {
        let place = Param::Place(Place::RallyModes);
        assert_eq!(
            decode_reply(Event::MenuEntries, &place, &[], &context()),
            Ok(Decoded::Entries(EntriesOut::default()))
        );
        assert_eq!(
            decode_reply(Event::RallyFinished, &Param::None, &[], &context()),
            Ok(Decoded::Action(Action::Nothing))
        );
        // A pick must still say what it does.
        assert!(decode_reply(Event::MenuPick, &Param::None, &[], &context()).is_err());
    }

    #[test]
    fn an_event_that_takes_no_reply_takes_an_empty_block_only_and_a_play_event_none() {
        let empty = BlockWriter::new().finish();
        assert_eq!(
            decode_reply(Event::RaceStarted, &Param::None, &empty, &context()),
            Ok(Decoded::Nothing)
        );
        assert_eq!(
            decode_reply(Event::RaceStarted, &Param::None, &[], &context()),
            Ok(Decoded::Nothing)
        );
        assert!(decode_reply(Event::RaceStarted, &Param::None, &[1], &context()).is_err());
        let mut one = BlockWriter::new();
        one.record(0x0300, &[1, 0]).unwrap();
        assert!(decode_reply(Event::RaceStarted, &Param::None, &one.finish(), &context()).is_err());
        assert!(decode_reply(Event::CourseBuild, &Param::None, &empty, &context()).is_err());
        // Entries need their place.
        assert!(decode_reply(Event::MenuEntries, &Param::None, &empty, &context()).is_err());
    }
}
