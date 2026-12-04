//! Creates a file (replacing one that exists), writes a buffer to it, closes it. It fails if the
//! open fails, if the write fails or writes less than asked, or if the close fails. It does not
//! create missing folders.

use crate::errors::BadInput;

use crate::files::handle::GameFiles;
pub use rc2k_core::files::io::WriteResult;

/// Whether a file was written whole (a write that fails is not a refusal: the caller goes on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    Whole,
    Failed,
}

impl From<WriteResult> for Written {
    fn from(result: WriteResult) -> Self {
        if result.ok {
            Written::Whole
        } else {
            Written::Failed
        }
    }
}

/// The file written from `data`. Refuses what `resolve_path` refuses.
pub fn write_file_from(path: &[u8], data: &[u8]) -> Result<WriteResult, BadInput> {
    Ok(rc2k_core::files::io::write_file(
        &mut GameFiles::new(),
        path,
        data,
    )?)
}

/// `write_file` from the first `count` bytes of a buffer.
pub fn write_file_from_buffer<const N: usize>(
    path: &[u8],
    from: &crate::memory::plain_buffer::PlainBuffer<N>,
    count: u32,
) -> Result<WriteResult, BadInput> {
    let data = from.read_at(0, count as usize, "a file's buffer")?;
    write_file_from(path, &data)
}

/// A host file written whole or not at all: the bytes go to a name beside it, which then takes
/// the file's place, so a reader never sees half of them.
pub fn write_whole_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = std::path::PathBuf::from(temporary);
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, path)
}
