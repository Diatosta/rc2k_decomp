//! What an event's reply is once it is checked: one decoder for every event, chosen by what the
//! event may answer with (`Event::reply`). A reply of another shape is refused by the decoder of
//! this one, never skipped.

use super::action::decode_action;
use super::block_problem;
use super::draw::{DrawContext, DrawList, decode_draw_list};
use super::entries::decode_entries;
use super::page::decode_page;
use crate::programs::Refusal;
use rc2k_program::action::Action;
use rc2k_program::block::Block;
use rc2k_program::event::{Event, Reply};
use rc2k_program::menu::EntriesOut;
use rc2k_program::page::Page;
use rc2k_program::registration::Param;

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
            let block = Block::parse(bytes).map_err(block_problem)?;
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
                pictures: 0,
                fonts: 1,
            },
        }
    }

    #[test]
    fn an_empty_block_is_an_empty_entry_list_and_a_pick_without_a_verb_is_refused() {
        let empty = BlockWriter::new().finish();
        let entries = decode_reply(
            Event::MenuEntries,
            &Param::Place(Place::SingleRallies),
            &empty,
            &context(),
        );
        assert_eq!(entries, Ok(Decoded::Entries(EntriesOut::default())));
        assert!(decode_reply(Event::MenuPick, &Param::None, &empty, &context()).is_err());
        assert_eq!(
            decode_reply(Event::ProfileLoaded, &Param::None, &empty, &context()),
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
    fn an_event_that_takes_no_reply_takes_an_empty_block_only_and_a_play_event_none() {
        let empty = BlockWriter::new().finish();
        assert_eq!(
            decode_reply(Event::RaceStarted, &Param::None, &empty, &context()),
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
