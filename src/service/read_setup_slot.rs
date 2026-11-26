//! Reads the head of a saved car setup, `savedata\carsetup\carsetNN`, into the set-ups' buffer
//! and copies its name into the slot name table.
//!
//! `slot` is 0 .. 99. It reads 0x48 bytes. The file is accepted if the read did not fail, the
//! first dword is "CRSU" and the dword at +8 is 0x50000; the 0x20 bytes at +0x10 then go to the
//! set-ups' names (`names[slot * 0x20]`). A file shorter than 0x48 bytes is not noticed as
//! such: what the buffer held before decides (kept). Refuses a slot past the table's 100
//! entries. Called for all 100 slots at start-up and by `load_setup_slot`.

use crate::errors::{BadInput, Refused};
use crate::files::numbered_path::numbered_path_bytes;
use crate::files::read_file::read_file_into;
use crate::memory::plain_buffer::PlainBuffer;
use crate::service::owner::Service;
use rc2k_core::saves::kept::{self, KeptRead, why};

pub(super) const SETUP_FILE_LEN: usize = 0x48;
pub const SLOT_COUNT: u32 = 100;
pub const NAME_LEN: usize = 0x20;

/// The car set-ups' buffers.
pub struct SetUps {
    /// The head of a set-up file as it is read or written.
    pub file: PlainBuffer<SETUP_FILE_LEN>,
    /// The set-ups' names, 100 of 0x20 bytes.
    pub names: PlainBuffer<{ SLOT_COUNT as usize * NAME_LEN }>,
    /// A value the options file keeps; nothing else reads it.
    pub kept: std::cell::Cell<u32>,
}

/// The set-ups' buffers, all zero at first.
impl SetUps {
    pub const fn new() -> Self {
        SetUps {
            file: PlainBuffer::new([0; SETUP_FILE_LEN]),
            names: PlainBuffer::new([0; SLOT_COUNT as usize * NAME_LEN]),
            kept: std::cell::Cell::new(0),
        }
    }
}

/// The set-up file's name, the number's two digits last.
pub const fn template() -> [u8; 27] {
    *b"savedata\\carsetup\\carset00\0"
}

pub fn slot_name(service: &'static Service, slot: u32) -> crate::memory::place::BytePlace {
    crate::memory::place::BytePlace::In(&service.set_ups.names, slot as usize * NAME_LEN)
}

/// What the slot's file came to: its name is in the list when it was taken. A file that is there
/// and cannot be used is only logged: the slot shows as empty, without a notice.
pub fn read_setup_slot(service: &Service, slot: u32) -> Result<KeptRead, Refused> {
    if slot >= SLOT_COUNT {
        return Err(BadInput("slot past the name table").into());
    }
    let template = service.template;
    let path = numbered_path_bytes(&template[..template.len() - 1], slot)?;
    let file = &service.set_ups.file;
    let mut bytes = file.read();
    let read = read_file_into(&path[..], &mut bytes[..SETUP_FILE_LEN], 0)?;
    file.write(&bytes);
    let name = kept::setup_name(&file.read());
    let (Some(name), true) = (name, read.ok) else {
        if read.bytes_read.is_none() {
            return Ok(KeptRead::Absent);
        }
        let why = if read.ok {
            why::WRONG_KIND
        } else {
            why::UNREADABLE
        };
        crate::program_log::log(&format!(
            "saves: the set-up in slot {} is damaged: {why}",
            slot + 1
        ));
        return Ok(KeptRead::Damaged);
    };
    for (k, &v) in name[..NAME_LEN].iter().enumerate() {
        service.set_ups.names.set(slot as usize * NAME_LEN + k, v);
    }
    Ok(KeptRead::Taken)
}
