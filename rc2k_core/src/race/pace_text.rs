//! A stage's `pacenotes.toml` written again over the text it was read from, keeping what its writer
//! put around the values: comments, blank lines, the keys' order and spelling, a value written
//! another way that means the same (`at = 120.50`).
//!
//! The old text is read as a few parts: the lines before the first note (`forward = []` and
//! comments), then each note's table: the comment lines just above its `[[forward]]` line (no blank
//! line between), that line, and its keys with the comments and blank lines among and after them.
//! Each note of the new file says which note of the old one it is (`origin`), if any:
//!
//! - a note that was there keeps its part; a key whose value changed has the new value written in
//!   its place (the comment after it kept), a key it no longer has is taken out, a key it now has
//!   is put after its last key;
//! - a new note is written as `PaceFile::to_text` writes one;
//! - a note that is gone takes its part with it.
//!
//! The text made is read back: when it is not the new file exactly (a layout this does not follow,
//! such as dotted keys or values in triple quotes), the file
//! is written afresh, and `Written::kept` says so.
