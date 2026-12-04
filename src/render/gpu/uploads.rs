//! What goes to the GPU between draws: the transfer buffer, the white texture, the room for a
//! frame's vertices, and the pipeline changes noted.

use super::*;

impl Gpu {
    /// `bytes` into the transfer buffer `transfer` from `at` (cycled when `at` is 0: the last
    /// frame's may be in use).
    pub(super) fn fill_transfer(
        &self,
        transfer: Transfer,
        at: usize,
        bytes: &[u8],
    ) -> Result<(), String> {
        self.device.fill_transfer(transfer, at, bytes, at == 0)
    }

    pub(super) fn upload_white(&self) -> Result<(), String> {
        let transfer = self.make_transfer(TransferUsage::Upload, 4)?;
        self.fill_transfer(transfer, 0, &[0xFF; 4])?;
        // The command buffer is submitted at once.
        let commands = self.device.acquire_command_buffer()?;
        let copy = commands.begin_copy_pass();
        copy.upload_texture(transfer, 0, self.white, 1, 1);
        copy.end();
        let _ = commands.submit();
        self.device.release_transfer(transfer);
        Ok(())
    }

    /// Room for the frame's vertices and textures.
    pub(super) fn ensure_room(
        &mut self,
        vertex_bytes: u32,
        transfer_bytes: u32,
    ) -> Result<(), String> {
        if vertex_bytes > self.vertices_room {
            let room = vertex_bytes.next_power_of_two().max(1 << 20);
            if !self.vertices.is_none() {
                self.device.release_buffer(self.vertices);
            }
            self.vertices = Buffer::NONE;
            self.vertices = self.device.create_vertex_buffer(room)?;
            self.vertices_room = room;
        }
        if transfer_bytes > self.transfer_room {
            let room = transfer_bytes.next_power_of_two().max(1 << 22);
            if !self.transfer.is_none() {
                self.device.release_transfer(self.transfer);
            }
            self.transfer = self.make_transfer(TransferUsage::Upload, room)?;
            self.transfer_room = room;
        }
        Ok(())
    }

    /// Logs a change of the live cuts.
    pub(super) fn note_cuts(&mut self, cuts: Cuts) {
        if cuts != self.cuts {
            log(&format!("render: GPU cuts now on: {}", cuts.names()));
            self.cuts = cuts;
        }
    }

    /// The textures the game has let go of, released.
    pub(super) fn release_gone(
        &mut self,
        gone: Vec<(crate::render::TextureId, Held<CachedTexture>)>,
    ) {
        for (pixels, held) in gone {
            self.fallen.remove(&pixels);
            held.gpu.release(self.device);
        }
    }

    /// What the game has changed of its textures since the last flush taken in: written ones
    /// are held stale, and those whose memory is gone are released.
    pub(super) fn take_changes(&mut self) {
        let gone = self.flusher.textures.take_changes();
        self.release_gone(gone);
    }
}
