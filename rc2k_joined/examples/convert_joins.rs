//! Converts a joins file (the connected rally's old `joins.toml`, which may hold the join editor's
//! entries between its two marker lines) into what the mod keeps: the joins text without the
//! editor's block (`<out>/joins.toml`) and one document of the editor's entries for each of the
//! rallies' targets (`<out>/joins/<target>.toml`, the game's document text).
//!
//! ```text
//! cargo run --release --example convert_joins -- var/rc2k_joins.toml mod/programs
//! ```

use rc2k_joined::doc_entries;
use rc2k_joined::join_doc::{BEGIN, Document, END};

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (Some(from), Some(out)) = (args.next(), args.next()) else {
        return Err("usage: convert_joins <joins file> <output folder>".into());
    };
    let text = std::fs::read_to_string(&from).map_err(|e| format!("{from}: {e}"))?;
    let document = Document::new(&text).map_err(|e| e.0)?;
    // The hand-written text: everything but the editor's block.
    let mut kept = String::new();
    let mut inside = false;
    for line in text.split_inclusive('\n') {
        match line.trim_end() {
            BEGIN => inside = true,
            END => inside = false,
            _ if !inside => kept.push_str(line),
            _ => {}
        }
    }
    std::fs::create_dir_all(format!("{out}/joins")).map_err(|e| e.to_string())?;
    std::fs::write(format!("{out}/joins.toml"), kept).map_err(|e| e.to_string())?;
    let mut count = 0;
    for target in doc_entries::legacy_targets() {
        let entries = doc_entries::from_joins(document.joins(), &target)?;
        count += entries.len();
        let path = format!("{out}/joins/{target}.toml");
        std::fs::write(&path, doc_entries::document_text(&entries)?)
            .map_err(|e| format!("{path}: {e}"))?;
        println!("{target}: {} entries", entries.len());
    }
    let total: usize = document.joins().iter().map(|j| j.entries.len()).sum();
    if count != total {
        return Err(format!(
            "{total} entries in the file, {count} in the documents: the others are of joins that are none of the game's rallies"
        ));
    }
    Ok(())
}
