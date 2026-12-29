//! The installer (`install::run_installer` and its tree): the variables its parts share, the calls
//! they make and the functions its page tables hold.
//!
//! The installer runs only with its script set up (`-u`:
//! `install::start_checks`). Its pages are `rc2k_core::install::model` pages
//! (`install::run_page`); `install::run_pages` goes from page to page by the answer.

use crate::errors::{FatalError, Refused};
use crate::install::install_error::InstallError;
use crate::memory::place::BytePlace;
use rc2k_core::files::io::{IoFailure, Step};
use std::cell::Cell;
use std::fs::File;
use std::sync::atomic::Ordering::Relaxed;

// The base and locale directories: `files::state::{base_directory, locale_directory}`.

/// The media mode of a full installation: every file is in the installed folder.
pub(super) const FULL_INSTALLATION: u32 = 3;

/// The installation is a full one (the only kind this installer makes): the game reads the
/// media mode (`files::state::MEDIA_MODE`) to know where its files are.
pub(super) fn set_full_installation() {
    crate::files::state::MEDIA_MODE.store(FULL_INSTALLATION, Relaxed);
}

// The installer's other variables (the run's flags and counters, the paths, the record's status
// and the language list) are in `install::vars`.

/// A read or write of the installer's code is refused: the program ends naming it (the
/// script and its pages have no way to carry the refusal back).
pub fn refuse(e: crate::errors::BadInput) -> ! {
    crate::fatal::raise::end("install", e)
}

pub fn fatal(code: u32) -> Refused {
    FatalError { code, message: "" }.into()
}

/// `bytes`, the whole text a builder made (its NULs too), written at `at`.
pub fn store_text(at: impl Into<BytePlace>, bytes: &[u8]) {
    at.into()
        .write(bytes, "an installer text")
        .unwrap_or_else(|e| refuse(e));
}

/// `strings::append_string_by_id`: string `id` appended to `out`.
pub(super) fn push_string_by_id(
    o: crate::strings::append_string_by_id::StringOwners<'static>,
    out: &mut Vec<u8>,
    id: u32,
) {
    let pushed = crate::strings::append_string_by_id::push_string(o, out, id);
    crate::menu::event_flow::refuse_here(pushed, "install::installer: a string");
}

/// Whether `a` and `b` name one file or folder that is there, whatever way each names it (`.`,
/// a link, another spelling).
pub fn same_place(a: &str, b: &str) -> bool {
    let real = |path: &str| std::fs::canonicalize(crate::files::host_path_text(path));
    matches!((real(a), real(b)), (Ok(a), Ok(b)) if a == b)
}

/// Copies the file `from` to `to` (paths in the system's one form), its last write time with
/// it; what stopped it, if something did. The copy is a new file: the source's permissions
/// (a CD's files are read-only) are not copied.
pub fn copy_file(from: &str, to: &str) -> Result<(), InstallError> {
    let failed = |step| move |reason: std::io::Error| IoFailure::new(step, reason.to_string());
    let copied = || {
        // Made anew, the target would be emptied before a byte of it was read.
        if same_place(from, to) {
            return Err(IoFailure::new(
                Step::OpenTarget,
                "it is the file it would be copied from".to_owned(),
            ));
        }
        let mut source =
            File::open(crate::files::host_path_text(from)).map_err(failed(Step::OpenSource))?;
        let mut target =
            File::create(crate::files::host_path_text(to)).map_err(failed(Step::OpenTarget))?;
        std::io::copy(&mut source, &mut target).map_err(failed(Step::Write))?;
        let time = source
            .metadata()
            .and_then(|m| m.modified())
            .map_err(failed(Step::ReadTime))?;
        target.set_modified(time).map_err(failed(Step::SetTime))
    };
    copied().map_err(|failure| InstallError::Copy {
        from: from.to_string(),
        to: to.to_string(),
        failure,
    })
}

/// A frame of the installer's for `screens::run_frame`; true when it failed.
pub type Frame<'a> = &'a dyn Fn() -> Result<bool, Refused>;

/// The window's messages, then (unless quitting) the frame; true when the frame failed.
pub fn run_frame(
    o: crate::owners::Owners<'static>,
    frame: Option<Frame<'_>>,
) -> Result<bool, Refused> {
    // The platform's run_frame with no frame of its own: the window's messages only.
    crate::shell::frame::run_frame_now(o, || ());
    match frame {
        Some(frame) if !o.system.session.flags.quitting.is_set() => frame(),
        _ => Ok(false),
    }
}

pub fn copy_picture(
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<(), Refused> {
    {
        crate::gfx::copy_picture_to_surface::copy_picture_to_surface(
            &mut crate::gfx::copy_picture_to_surface::GameSurface(gfx, system),
        )
    }?;
    Ok(())
}

/// String `id` in `font` at (x, y).
pub fn draw_string(
    so: crate::strings::append_string_by_id::StringOwners<'static>,
    id: u32,
    font: crate::gfx::typefaces::FontId,
    x: u32,
    y: u32,
    gfx: &'static crate::gfx::owner::Gfx,
) -> Result<(), Refused> {
    use crate::text::draw_text::GameCanvas;
    crate::text::draw_string_by_id::draw_string_by_id_at(
        so,
        id,
        font,
        x as i32,
        y as i32,
        &mut GameCanvas::new(gfx),
    )?;
    Ok(())
}

/// `text` in `font` at (x, y); the font object written back when the drawing changed it.
pub fn draw_text(
    font: crate::gfx::typefaces::FontId,
    text: &(impl rc2k_core::strings::bytes::Bytes + ?Sized),
    x: u32,
    y: u32,
    gfx: &'static crate::gfx::owner::Gfx,
) -> Result<(), Refused> {
    use crate::text::draw_text::GameCanvas;
    let at = font.object(&gfx.fonts.typefaces);
    let mut copy = at.get();
    crate::text::draw_text::draw_text(
        &mut copy,
        text,
        x as i32,
        y as i32,
        &mut GameCanvas::new(gfx),
    )?;
    if copy != at.get() {
        at.set(copy);
    }
    Ok(())
}

/// `text::measure_text`, at `x`: (the widest line, the last line's y).
pub fn measure_text(
    font: crate::gfx::typefaces::FontId,
    text: &(impl rc2k_core::strings::bytes::Bytes + ?Sized),
    x: u32,
    gfx: &'static crate::gfx::owner::Gfx,
) -> Result<(u32, u32), Refused> {
    use crate::text::draw_text::GameCanvas;
    let m = {
        crate::text::measure_text::measure_text_at(font, text, x as i32, &mut GameCanvas::new(gfx))
    }?;
    Ok((m.width, m.outcome.y as u32))
}

/// `text::measure_string_by_id`, at `x`: (the widest line, the last line's y).
pub fn measure_string(
    so: crate::strings::append_string_by_id::StringOwners<'static>,
    id: u32,
    font: crate::gfx::typefaces::FontId,
    x: u32,
    gfx: &'static crate::gfx::owner::Gfx,
) -> Result<(u32, u32), Refused> {
    use crate::text::draw_text::GameCanvas;
    let m = {
        crate::text::measure_string_by_id::measure_string_by_id_at(
            so,
            id,
            font,
            x as i32,
            &mut GameCanvas::new(gfx),
        )
    }?;
    Ok((m.width, m.outcome.y as u32))
}

/// 0x100 colours of `from` made pixels of the surface's format into `to`.
pub(super) fn components_to_pixels(
    from: &[Cell<u32>; 256],
    to: &[Cell<u32>; 256],
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) {
    let format = crate::gfx::pixel_format::surface_format(system);
    for (from, to) in from.iter().zip(to) {
        to.set(crate::gfx::components_to_pixel::components_to_pixel(
            &format,
            from.get(),
            gfx,
        ));
    }
}

pub fn load_language(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    crate::language::load_language::load_language(o, &mut || {
        crate::language::compile_lexicon::compile_lexicon(o.strings, &o.system.work().files)
    })
}

/// How the install or uninstall ended, logged.
pub fn logged<T>(what: &str, done: Result<T, Refused>) -> Result<T, Refused> {
    crate::program_log::log(&format!(
        "install: the {what} ended: {:?}",
        done.as_ref().map(|_| ())
    ));
    done
}

#[cfg(all(test, unix))]
mod same_place_tests {
    use super::*;

    /// A file copied onto itself by another spelling is refused and keeps its bytes.
    #[test]
    fn a_file_is_not_copied_onto_itself() {
        let dir = std::env::temp_dir().join(format!("rc2k_same_place_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let file = dir.join("game.dat");
        std::fs::write(&file, b"the game's bytes").unwrap();
        let plain = file.to_str().unwrap().to_owned();
        let roundabout = format!("{}/sub/../game.dat", dir.to_str().unwrap());
        assert!(same_place(&plain, &roundabout));
        assert!(!same_place(&plain, &format!("{plain}.copy")));
        assert!(copy_file(&plain, &roundabout).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"the game's bytes");
        copy_file(&plain, &format!("{plain}.copy")).unwrap();
        assert_eq!(
            std::fs::read(format!("{plain}.copy")).unwrap(),
            b"the game's bytes"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
