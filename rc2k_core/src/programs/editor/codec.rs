//! A document's codec: the entries `editor.doc_parse` returns.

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

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::editor::ops::entries_reply;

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
}
