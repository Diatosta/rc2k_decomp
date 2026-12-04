//! A document's codec: the entries `editor.doc_parse` returns and the text `editor.doc_write`
//! returns.

use super::super::interface::{open_block, read_record, too_many};
use crate::programs::Refusal;
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::editor::ops::ParsedEntry;
use rc2k_program::limits::*;
use rc2k_program::tags::interface as tag;

/// Checks the reply of `editor.doc_parse`: at most `MAX_DOCUMENT_ENTRIES` entries, each payload
/// at most `MAX_ENTRY_PAYLOAD_BYTES`. What the entries are (their kinds, their fields) is checked
/// when they are put in the document.
pub fn decode_entries(bytes: &[u8]) -> Result<Vec<ParsedEntry>, Refusal> {
    let limit = EditorEvent::DocParse.limits().output_bytes;
    let block = open_block(bytes, limit, tag::EDITOR_PARSE_TAGS)?;
    let mut entries = Vec::new();
    for data in block.all(tag::OUT_EDITOR_ENTRY) {
        if entries.len() == MAX_DOCUMENT_ENTRIES {
            return Err(too_many("entries", MAX_DOCUMENT_ENTRIES));
        }
        let entry = read_record(tag::OUT_EDITOR_ENTRY, data, 1, ParsedEntry::read)?;
        if entry.payload.len() > MAX_ENTRY_PAYLOAD_BYTES {
            return Err(Refusal::new(format!(
                "has an entry of {} bytes, more than the {MAX_ENTRY_PAYLOAD_BYTES} allowed",
                entry.payload.len()
            )));
        }
        entries.push(entry);
    }
    Ok(entries)
}

/// Checks the reply of `editor.doc_write`: one text of at most `max_bytes` (the document's own
/// limit), UTF-8, with no NUL.
pub fn decode_text(bytes: &[u8], max_bytes: u32) -> Result<String, Refusal> {
    let limit = EditorEvent::DocWrite.limits().output_bytes;
    let block = open_block(bytes, limit, tag::EDITOR_WRITE_TAGS)?;
    let data = block
        .required(tag::OUT_EDITOR_TEXT)
        .map_err(super::super::interface::block_problem)?;
    let text = read_record(tag::OUT_EDITOR_TEXT, data, 1, |f| {
        f.blob().map(<[u8]>::to_vec)
    })?;
    if text.len() > usize::try_from(max_bytes).unwrap_or(usize::MAX) {
        return Err(Refusal::new(format!(
            "has a document of {} bytes, more than the {max_bytes} allowed",
            text.len()
        )));
    }
    let text =
        String::from_utf8(text).map_err(|_| Refusal::new("has a document that is not UTF-8"))?;
    if text.contains('\0') {
        return Err(Refusal::new("has a document with a NUL in it"));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::editor::ops::{entries_reply, text_reply};

    #[test]
    fn entries_round_trip_and_the_limits_hold() {
        let entries: Vec<ParsedEntry> = (0..3)
            .map(|n| ParsedEntry {
                kind: n,
                payload: vec![n as u8; 3],
            })
            .collect();
        assert_eq!(
            decode_entries(&entries_reply(&entries).unwrap()).unwrap(),
            entries
        );
        let big = vec![ParsedEntry {
            kind: 1,
            payload: vec![0; MAX_ENTRY_PAYLOAD_BYTES + 1],
        }];
        assert!(decode_entries(&entries_reply(&big).unwrap()).is_err());
        let ok = vec![
            ParsedEntry {
                kind: 1,
                payload: vec![]
            };
            MAX_DOCUMENT_ENTRIES
        ];
        assert_eq!(
            decode_entries(&entries_reply(&ok).unwrap()).unwrap().len(),
            MAX_DOCUMENT_ENTRIES
        );
        let many = vec![
            ParsedEntry {
                kind: 1,
                payload: vec![]
            };
            MAX_DOCUMENT_ENTRIES + 1
        ];
        assert!(decode_entries(&entries_reply(&many).unwrap()).is_err());
    }

    #[test]
    fn a_text_is_utf8_without_nul_inside_its_limit() {
        let ok = |text: &str, max| decode_text(&text_reply(text).unwrap(), max);
        assert_eq!(ok("a = 1\n", 10).unwrap(), "a = 1\n");
        assert_eq!(ok("", 10).unwrap(), "");
        assert!(ok("a = 1\n", 5).is_err());
        assert!(ok("a\0b", 10).is_err());
        assert!(
            decode_text(&entries_reply(&[]).unwrap(), 10).is_err(),
            "no text record"
        );
        // Bytes that are not UTF-8.
        let mut w = rc2k_program::block::BlockWriter::new();
        w.record(tag::OUT_EDITOR_TEXT, &[1, 0, 2, 0, 0, 0, 0xFF, 0xFE])
            .unwrap();
        assert!(decode_text(&w.finish(), 10).is_err());
    }
}
