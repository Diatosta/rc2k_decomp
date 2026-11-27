//! The installed folder. The installation's recorded source (`InstallerNames::source`) is
//! normalised into the installed folder's path (`set_installed_from_source`); `open_installed`
//! makes it the current directory and sets the installing flag; `check_installed_version` tells
//! whether the already-installed program is this same build (`same_version`): the installed copy
//! is read in chunks and scanned for the version text and the copyright line.

use crate::errors::Refused;
use crate::install::folders::{normalise, set_cd};
use rc2k_core::install::state::InstallState;
use rc2k_core::install::version::{self, Scan};

const READ_TARGET: usize = 0x100; // into the scratch
const TAIL: usize = 0xFF00;
const SCAN_LEN: u32 = version::CHUNK;
/// The scratch buffer's size: the scan zeroes and reads all of it.
const BUFFER_LEN: usize = 0x10000;

/// The installed folder's path made from the recorded source (normalised); false, and nothing
/// set, if the source is not a folder that is taken.
pub(super) fn set_installed_from_source(
    install: &crate::install::owner::Install,
) -> Result<bool, Refused> {
    let Some(installed) = normalise(&install.names.source.text())? else {
        return Ok(false);
    };
    install.paths.installed.set(&installed)?;
    Ok(true)
}

/// The installed folder made the current directory and the installing flag set; if the
/// normalise or the change fails, nothing is set.
pub(super) fn open_installed(
    install: &'static crate::install::owner::Install,
) -> Result<(), Refused> {
    if set_installed_from_source(install)? && set_cd(&install.paths.installed.text()) {
        install.flags.installing.set(true);
    }
    Ok(())
}

pub fn check_installed_version(
    install: &'static crate::install::owner::Install,
    system: &crate::system::owner::System,
) -> Result<(), Refused> {
    install.run.same_version.set(false);
    if install.names.status.get() != InstallState::Installed || install.names.source.is_empty() {
        return Ok(());
    }
    // Go to the installed folder.
    if !set_installed_from_source(install)? || !set_cd(&install.paths.installed.text()) {
        return Ok(());
    }
    system.work().files.buffer.write(&[0; BUFFER_LEN]);
    // The program checks itself (the same version text is in its built-in
    // image).
    let program = crate::install::run_after_exit::RC2K;
    if let Some(file) = crate::files::handle::open_by_mode(program, 0)? {
        let buffer = &system.work().files.buffer;
        loop {
            // the previous tail carried to the front (`rep movsd`, 0x40 dwords)
            for n in 0..0x100 {
                buffer.set(n, buffer.get(TAIL + n));
            }
            let mut bytes = vec![0u8; SCAN_LEN as usize];
            let (read, ok) = crate::files::handle::read_slice(file, &mut bytes);
            buffer.write_at(READ_TARGET, &bytes[..read as usize], "the program's bytes")?;
            if !ok || read == 0 {
                break;
            }
            // The copyright is compared up to its NUL, inside its 91 bytes.
            let scanned = buffer.read_at(0, BUFFER_LEN, "the scan buffer")?;
            let copyright = system.start().texts.copyright.read();
            if let Scan::Stopped { same, .. } = version::scan(&scanned[..], &copyright[..])? {
                if same {
                    install.run.same_version.set(true);
                }
                break;
            }
        }
        crate::files::handle::close(file);
    }
    set_cd(&install.paths.game_dir.text());
    Ok(())
}
