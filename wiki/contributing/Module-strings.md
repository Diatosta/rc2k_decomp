# Module: strings

*Category: [Module reference](Modules)*

The game's texts. Every piece of text the game shows has a number; the language file gives the
words for each number in the chosen language. The language is loaded by the `language` module
(`src/language/`, in the platform layer: it reads the language's files); this module (in the crate `rc2k_base`, used as `crate::strings`) keeps the loaded
state, looks texts up, and builds the texts that are put together from pieces: times, speeds in the chosen units,
numbers, percentages. It also holds the keyboard tables that belong to a language.

## State

The owner is `Strings` (`rc2k_base/src/strings/owner.rs`): the language's texts, the lexicon (the
compiled table of texts), the computer drivers' names and the shared text buffer
(`rc2k_base/src/strings/text_buffer.rs`).

## Main entry points

| Item | File | What it does |
| --- | --- | --- |
| `load_language` | `src/language/load_language.rs` | Reads the chosen language's files. |
| `own_texts` | `src/language/own_texts.rs` | Picks the built-in own texts (`.rc2k.toml`) of the installed language. |
| `compile_lexicon` | `src/language/compile_lexicon.rs` | Builds the table of texts from the language file. |
| `table`, `lexicon_bytes` | `rc2k_base/src/strings/string_table.rs` | Where a text's bytes are found by its number. |
| `append_string_by_id` | `rc2k_base/src/strings/append_string_by_id.rs` | Appends a text, by number, to a text being built. |
| `text_from_ids` | `rc2k_base/src/strings/text_from_ids.rs` | Joins several texts into one. |
| `append_time` | `rc2k_base/src/strings/append_time.rs` | A time as `m:ss.hh`. |
| `append_speed`, `units.rs` | `rc2k_base/src/strings/append_speed.rs`, `rc2k_base/src/strings/units.rs` | A speed in miles or kilometres an hour, by the player's choice. |
| `format_u32`, `hex_append`, `append_percent` | files of the same names | Numbers as text. |
| `text_length.rs`, `same_text.rs`, `copy_printable.rs` | `rc2k_base/src/strings/` | Small helpers on texts: length, comparison, copying only printable characters. |

## How it is laid out

A small flat folder, one function per file. Texts are bytes in the game's own character set,
ending in a zero byte, not Rust strings. The rules without state are in
`rc2k_core/src/strings/`.

## Calls and callers

It reads no files itself (its crate cannot): [`language`](Module-small-modules) and `settings` read them and fill it. It is used wherever text is shown:
[`screens`](Module-screens), [`menu`](Module-menu), [`install`](Module-install),
[`net`](Module-net), [`race`](Module-race), [`text`](Module-text).

## Related pages

[Language files](Language-files), [The front end](The-front-end), [Glossary](Glossary).
