//! The `query` import's arguments: which topic, which version of its records, which arguments.

use super::read_record;
use super::text::{check_id, check_text};
use crate::programs::Refusal;
use crate::programs::hud::text::first_unsupported;
use rc2k_program::event::Class;
use rc2k_program::limits::{
    MAX_DRAW_TEXT_CHARS, MAX_EDITOR_QUERY_ARG_BYTES, MAX_EDITOR_QUERY_ARGS, MAX_ID_BYTES,
    MAX_QUERY_ARG_BYTES, MAX_QUERY_ARGS,
};
use rc2k_program::query::{QueryArgs, Topic};
use std::fmt;

/// Why a query is not answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryRefusal {
    /// A topic number the game does not have.
    UnknownTopic(u32),
    /// Version 0 (there is none).
    NoVersion,
    /// The topic is not for this class of handler.
    WrongClass(Topic),
    /// Arguments that are not what a query takes.
    BadArguments(Refusal),
}

impl fmt::Display for QueryRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QueryRefusal::UnknownTopic(code) => write!(f, "asks for topic {code}, which is none"),
            QueryRefusal::NoVersion => f.write_str("asks for version 0 of a topic's records"),
            QueryRefusal::WrongClass(topic) => {
                write!(
                    f,
                    "asks for topic {topic:?}, which a handler of this class may not"
                )
            }
            QueryRefusal::BadArguments(why) => write!(f, "has arguments that {why}"),
        }
    }
}

/// A query that may be answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub topic: Topic,
    /// The version the answer's records have: the one asked for, or the game's newest when that
    /// is older.
    pub version: u16,
    pub args: QueryArgs,
}

/// Checks a query from a handler of `class`. `version` is the newest version the program knows.
pub fn check_query(
    topic: u32,
    version: u32,
    args: &[u8],
    class: Class,
) -> Result<Query, QueryRefusal> {
    let topic = Topic::from_code(topic).ok_or(QueryRefusal::UnknownTopic(topic))?;
    if version == 0 {
        return Err(QueryRefusal::NoVersion);
    }
    if !topic.allowed_in(class) {
        return Err(QueryRefusal::WrongClass(topic));
    }
    let args = if topic == Topic::TextWidth {
        decode_text_args(args)
    } else {
        decode_query_args(args)
    }
    .map_err(QueryRefusal::BadArguments)?;
    let version = u16::try_from(version)
        .unwrap_or(u16::MAX)
        .min(topic.latest_version());
    Ok(Query {
        topic,
        version,
        args,
    })
}

/// Checks a query's arguments: no more bytes or arguments than the limits, ids that are plain.
pub fn decode_query_args(bytes: &[u8]) -> Result<QueryArgs, Refusal> {
    decode_args(bytes, ORDINARY, |id| check_id("an id", id, MAX_ID_BYTES))
}

/// Checks the arguments of an editor query: as any query's, but a list query names thousands of
/// numbers (`MAX_EDITOR_QUERY_ARGS`), so the bounds of the numbers and of the bytes are the
/// editor's. What each topic takes of them is the topic's to check.
pub fn decode_editor_query_args(bytes: &[u8]) -> Result<QueryArgs, Refusal> {
    let bounds = ArgBounds {
        bytes: MAX_EDITOR_QUERY_ARG_BYTES,
        ids: MAX_QUERY_ARGS,
        numbers: MAX_EDITOR_QUERY_ARGS,
    };
    decode_args(bytes, bounds, |id| check_id("an id", id, MAX_ID_BYTES))
}

/// The most bytes, ids and numbers the arguments of a query are.
#[derive(Clone, Copy)]
struct ArgBounds {
    bytes: usize,
    ids: usize,
    numbers: usize,
}

/// The bounds of every query but the editor's.
const ORDINARY: ArgBounds = ArgBounds {
    bytes: MAX_QUERY_ARG_BYTES,
    ids: MAX_QUERY_ARGS,
    numbers: MAX_QUERY_ARGS,
};

/// Checks the arguments of a text query (`Topic::TextWidth`): the limits as for any query, but the
/// ids are texts as a draw list may draw them.
fn decode_text_args(bytes: &[u8]) -> Result<QueryArgs, Refusal> {
    decode_args(bytes, ORDINARY, |text| {
        check_text("a text", text, MAX_DRAW_TEXT_CHARS, false, false)?;
        match first_unsupported(text) {
            Some(c) => Err(Refusal::new(format!(
                "has a text with the character U+{:04X}, which the game's fonts have not",
                u32::from(c)
            ))),
            None => Ok(()),
        }
    })
}

fn decode_args(
    bytes: &[u8],
    bounds: ArgBounds,
    check_id: impl Fn(&str) -> Result<(), Refusal>,
) -> Result<QueryArgs, Refusal> {
    if bytes.len() > bounds.bytes {
        return Err(Refusal::new(format!(
            "are {} bytes, more than the {} allowed",
            bytes.len(),
            bounds.bytes
        )));
    }
    let args = read_record(0, bytes, 1, QueryArgs::read)?;
    if args.ids.len() > bounds.ids || args.ints.len() > bounds.numbers {
        return Err(Refusal::new(format!(
            "are more than the {} ids or {} numbers allowed",
            bounds.ids, bounds.numbers
        )));
    }
    for id in &args.ids {
        check_id(id)?;
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::wire::Out;

    fn args(ids: &[&str], ints: &[i64]) -> Vec<u8> {
        let mut out = Out::new(1);
        QueryArgs {
            ids: ids.iter().map(ToString::to_string).collect(),
            ints: ints.to_vec(),
        }
        .write(&mut out);
        out.finish().unwrap()
    }

    #[test]
    fn a_text_query_takes_texts_where_the_others_take_ids() {
        let a = args(&["BODY 100", "Eng 0"], &[1]);
        let q = check_query(Topic::TextWidth.code(), 1, &a, Class::Presentation).unwrap();
        assert_eq!(q.args.ids, ["BODY 100", "Eng 0"]);
        assert_eq!(q.args.ints, [1]);
        let accented = args(&["caf\u{e9} \u{fc}\u{f1}\u{e7}\u{e3}"], &[1]);
        assert!(check_query(Topic::TextWidth.code(), 1, &accented, Class::Presentation).is_ok());
        assert!(check_query(Topic::Cars.code(), 1, &a, Class::Presentation).is_err());
        for bad in [
            "",
            "\u{20ac}",
            "e\u{301}",
            "a\nb",
            &"x".repeat(MAX_DRAW_TEXT_CHARS + 1),
        ] {
            assert!(
                check_query(
                    Topic::TextWidth.code(),
                    1,
                    &args(&[bad], &[1]),
                    Class::Presentation
                )
                .is_err(),
                "{bad:?}"
            );
        }
        assert_eq!(
            check_query(Topic::TextWidth.code(), 1, &a, Class::Play),
            Err(QueryRefusal::WrongClass(Topic::TextWidth))
        );
    }

    #[test]
    fn a_query_is_checked_by_topic_version_class_and_arguments() {
        let a = args(&["game:3"], &[1, 2]);
        let q = check_query(Topic::Rallies.code(), 1, &a, Class::Play).unwrap();
        assert_eq!(q.topic, Topic::Rallies);
        assert_eq!(q.version, 1);
        assert_eq!(q.args.ints, [1, 2]);
        assert_eq!(
            check_query(Topic::Cars.code(), 7, &a, Class::Presentation)
                .unwrap()
                .version,
            1,
            "a newer version than the game has is answered with the game's newest"
        );
        assert_eq!(
            check_query(Topic::Cars.code(), u32::MAX, &a, Class::Presentation)
                .unwrap()
                .version,
            1
        );
        assert_eq!(
            check_query(99, 1, &a, Class::Play),
            Err(QueryRefusal::UnknownTopic(99))
        );
        assert_eq!(
            check_query(1, 0, &a, Class::Play),
            Err(QueryRefusal::NoVersion)
        );
        assert_eq!(
            check_query(Topic::Mods.code(), 1, &a, Class::Play),
            Err(QueryRefusal::WrongClass(Topic::Mods))
        );
        assert!(check_query(Topic::Mods.code(), 1, &a, Class::Presentation).is_ok());
        assert!(matches!(
            check_query(1, 1, &[1, 0, 9], Class::Play),
            Err(QueryRefusal::BadArguments(_))
        ));
    }

    #[test]
    fn arguments_are_held_to_their_limits() {
        assert!(decode_query_args(&args(&[], &[])).is_ok());
        assert!(decode_query_args(&args(&["Bad Id"], &[])).is_err());
        let many_ids: Vec<&str> = vec!["a"; MAX_QUERY_ARGS + 1];
        assert!(decode_query_args(&args(&many_ids, &[])).is_err());
        assert!(decode_query_args(&args(&[], &[0; MAX_QUERY_ARGS + 1])).is_err());
        assert!(decode_query_args(&args(&[], &[0; MAX_QUERY_ARGS])).is_ok());
        assert!(decode_query_args(&vec![1; MAX_QUERY_ARG_BYTES + 1]).is_err());
        // An editor query takes a list of numbers, and no more ids than any other.
        let list = vec![7; MAX_EDITOR_QUERY_ARGS];
        assert_eq!(
            decode_editor_query_args(&args(&[], &list)).unwrap().ints,
            list
        );
        assert!(decode_editor_query_args(&args(&[], &[0; MAX_EDITOR_QUERY_ARGS + 1])).is_err());
        assert!(decode_editor_query_args(&args(&many_ids, &[])).is_err());
        assert!(decode_editor_query_args(&vec![1; MAX_EDITOR_QUERY_ARG_BYTES + 1]).is_err());
        let mut trailing = args(&["a"], &[]);
        trailing.push(0);
        assert!(decode_query_args(&trailing).is_err());
        assert!(decode_query_args(&[]).is_err());
    }
}
