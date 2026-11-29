//! The fatal error's own font loaded.

/// The jade font's room: its file must be smaller.
pub const JADE_ROOM: u32 = 0x1400;
/// The fatal errors: the file could not be read; it filled the room.
pub(crate) const JADE_UNREAD: u32 = 0x80F0_B0D1;
pub(crate) const JADE_TOO_BIG: u32 = 0x80F0_B0D2;
/// The jade fonts' colour (0x00RRGGBB), in the surface's format.
pub const JADE_COLOUR: u32 = 0xFF_FFFF;

/// The jade font file's read (whether it worked, the bytes it read) checked: the fatal error it
/// gives, if any.
pub fn jade_read(ok: bool, bytes: Option<u32>) -> Result<(), u32> {
    if !ok {
        Err(JADE_UNREAD)
    } else if bytes == Some(JADE_ROOM) {
        Err(JADE_TOO_BIG)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jade_reads() {
        assert_eq!(jade_read(false, None), Err(JADE_UNREAD));
        assert_eq!(jade_read(true, Some(0x1400)), Err(JADE_TOO_BIG));
        assert_eq!(jade_read(true, Some(0x13FF)), Ok(()));
    }
}
