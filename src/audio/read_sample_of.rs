//! Reads a sample record's file: its `data_key` is the file's path; none fails.

use crate::audio::voices::SampleRecord;
use crate::errors::Refused;
use rc2k_core::audio::load::Read;

/// `read` reads a path (a name's key); a record with no file has nothing to read.
pub(super) fn read_sample_of(
    record: &SampleRecord,
    read: &mut dyn FnMut(u32) -> Result<Read, Refused>,
) -> Result<Read, Refused> {
    if record.data_key == 0 {
        return Ok(Read::Failed);
    }
    read(record.data_key)
}
