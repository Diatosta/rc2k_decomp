//! One folder path added to the folders-to-make table: resolved and appended. More than 0x10000
//! bytes of names is fatal error 0x80AF2205. The script's opcode 1.

use crate::errors::Refused;
use crate::install::installer::{fatal, resolve_path};
use rc2k_core::install::script;

/// The folder `path` added to the folders' table.
pub fn list_folder(install: &crate::install::owner::Install, path: &[u8]) -> Result<(), Refused> {
    let path = resolve_path(path)?;
    let used = install.folders.with(|t| t.push(path))?;
    script::room_left(used, script::FOLDERS_ROOM, script::FOLDERS_FULL).map_err(fatal)?;
    Ok(())
}
