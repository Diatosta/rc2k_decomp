//! A frame's commands written to a file, for replaying them outside the program.

use crate::render::{Command, CommandList, Target};

/// The texture number a dumped fan has when it has no texture.
pub(crate) const NO_TEXTURE_NUMBER: u32 = u32::MAX;

/// With `RC2K_DUMP=n` in the environment: the n-th flush of 1000 fans or more written to
/// `rc2k_frame_dump.bin`, for replaying it outside the program (the benchmark): "RC2KDUMP",
/// the screen's width, height, bits; the textures (each once: width, height, pitch, bytes,
/// four masks, its bytes' length and bytes); then each noted thing in order: 1 a fan (its
/// vertices' count and the vertices, 8 dwords each; the 0x40 states; its texture's number
/// or -1), 2 a depth clear (left, top, right, bottom). All little-endian dwords.
pub fn dump_if_asked(list: &CommandList, into: &Target) {
    let noted = &list.commands;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static SEEN: AtomicU32 = AtomicU32::new(0);
    let Some(wanted) = super::switches().dump_flush else {
        return;
    };
    let fans = noted
        .iter()
        .filter(|n| matches!(n, Command::Fan { .. }))
        .count();
    if fans < 1000 || SEEN.fetch_add(1, Relaxed) + 1 != wanted {
        return;
    }
    let mut out: Vec<u8> = b"RC2KDUMP".to_vec();
    let put = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    for v in [into.width as u32, into.height as u32, into.bits] {
        put(&mut out, v);
    }
    let mut textures: Vec<crate::render::TextureId> = Vec::new();
    for n in noted {
        if let Command::Fan {
            texture: Some(t), ..
        } = n
            && !textures.contains(&t.pixels)
        {
            textures.push(t.pixels);
        }
    }
    put(&mut out, textures.len() as u32);
    for &at in &textures {
        let t = noted
            .iter()
            .find_map(|n| match n {
                Command::Fan {
                    texture: Some(t), ..
                } if t.pixels == at => Some(t),
                _ => None,
            })
            .unwrap();
        for v in [t.width, t.height, t.pitch, t.bytes] {
            put(&mut out, v as u32);
        }
        for m in t.masks {
            put(&mut out, m);
        }
        put(&mut out, t.len as u32);
        out.extend(crate::render::noted_bytes(t));
    }
    put(&mut out, noted.len() as u32);
    for n in noted {
        match n {
            Command::Fan {
                vertices,
                state,
                texture,
                ..
            } => {
                put(&mut out, 1);
                put(&mut out, vertices.len() as u32);
                for v in list.fan_vertices(*vertices) {
                    for &d in v {
                        put(&mut out, d);
                    }
                }
                for &word in state.words() {
                    put(&mut out, word);
                }
                let number = texture
                    .as_ref()
                    .and_then(|t| textures.iter().position(|&p| p == t.pixels))
                    .map_or(NO_TEXTURE_NUMBER, |n| n as u32);
                put(&mut out, number);
            }
            Command::Clear(r) => {
                put(&mut out, 2);
                for &v in r {
                    put(&mut out, v as u32);
                }
            }
        }
    }
    let written = std::fs::write("rc2k_frame_dump.bin", &out);
    crate::program_log::log(&format!(
        "platform_3d: flush {wanted} of {fans} fans dumped to rc2k_frame_dump.bin ({} bytes, {} textures): {written:?}",
        out.len(),
        textures.len()
    ));
}

/// With `RC2K_FAN_HASH` in the environment: each race flush's commands hashed (every fan's
/// vertices, states and texture, every clear) and logged with the flush's number, so that two
/// runs of a replay can be compared flush by flush (the check of a change that should draw the
/// same).
pub fn hash_if_asked(list: &CommandList, in_race: bool) {
    use std::hash::{Hash, Hasher};
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static FLUSHES: AtomicU32 = AtomicU32::new(0);
    if !super::switches().fan_hash || !in_race {
        return;
    }
    let mut h = crate::math::check_hash::CheckHasher::default();
    // A texture by its pixels, not by where they are: that differs from run to run.
    let mut seen: Vec<(crate::render::TextureId, u64)> = Vec::new();
    let mut texture_hash = |t: &crate::render::TextureNote| {
        let at = t.pixels;
        if let Some(&(_, v)) = seen.iter().find(|s| s.0 == at) {
            return v;
        }
        let mut th = crate::math::check_hash::CheckHasher::default();
        // SAFETY: as `noted_bytes`': the dump is made inside the noted drawing, before any write
        // to or letting go of a level it reads (each flushes it first).
        unsafe { crate::draw_calls::texture_store::levels::level_bytes(t.pixels) }
            .map(|b| &b[..t.len.min(b.len())])
            .hash(&mut th);
        let v = th.finish();
        seen.push((at, v));
        v
    };
    for n in &list.commands {
        match n {
            Command::Fan {
                vertices,
                state,
                texture,
                ..
            } => {
                1u8.hash(&mut h);
                for v in list.fan_vertices(*vertices) {
                    v.hash(&mut h);
                }
                state.words().hash(&mut h);
                texture.as_ref().map(&mut texture_hash).hash(&mut h);
            }
            Command::Clear(rect) => {
                2u8.hash(&mut h);
                rect.hash(&mut h);
            }
        }
    }
    let n = FLUSHES.fetch_add(1, Relaxed);
    crate::program_log::log(&format!(
        "fan hash {n}: {} commands, {:016x}",
        list.len(),
        h.finish()
    ));
}

/// A flush read back from a dump file (`dump_if_asked`'s format), for the tests that batch
/// recorded frames. The files hold the game's textures, so they are not in the repository.
#[cfg(test)]
pub(crate) struct Recorded {
    pub width: u32,
    pub height: u32,
    pub list: CommandList,
    notes: Vec<crate::render::TextureNote>,
    opaque: Vec<bool>,
}

#[cfg(test)]
impl Recorded {
    pub fn read(path: &std::path::Path) -> Recorded {
        use crate::render::TextureNote;
        use rc2k_core::draw_calls::render_state::{RenderState, STATES};

        struct Reader<'a>(&'a [u8]);
        impl Reader<'_> {
            fn dword(&mut self) -> u32 {
                let (head, rest) = self.0.split_first_chunk::<4>().unwrap();
                self.0 = rest;
                u32::from_le_bytes(*head)
            }
        }
        let file = std::fs::read(path).unwrap();
        assert_eq!(&file[..8], b"RC2KDUMP");
        let mut r = Reader(&file[8..]);
        let (width, height, _bits) = (r.dword(), r.dword(), r.dword());
        let mut notes = Vec::new();
        for _ in 0..r.dword() {
            let [w, h, pitch, each] = [0; 4].map(|_: u8| r.dword() as usize);
            let masks = [0; 4].map(|_: u8| r.dword());
            let len = r.dword() as usize;
            let (data, rest) = r.0.split_at(len);
            r.0 = rest;
            notes.push(TextureNote {
                pixels: crate::draw_calls::texture_store::levels::test_level(data.to_vec()),
                len,
                width: w,
                height: h,
                pitch,
                bytes: each,
                masks,
            });
        }
        let opaque = notes
            .iter()
            .map(|n| crate::render::gl_batching::opaque_picture(&crate::render::texture_as_bgra(n)))
            .collect();
        let mut list = CommandList::new();
        let mut shared: Option<std::sync::Arc<RenderState>> = None;
        for _ in 0..r.dword() {
            if r.dword() == 1 {
                let corners = r.dword() as usize;
                let vertices: Vec<[u32; 8]> = (0..corners)
                    .map(|_| [0; 8].map(|_: u8| r.dword()))
                    .collect();
                let words = [0; STATES].map(|_: u8| r.dword());
                if shared.as_deref().map(RenderState::words) != Some(&words) {
                    shared = Some(std::sync::Arc::new(RenderState::new(words)));
                }
                let number = r.dword();
                let texture = (number != NO_TEXTURE_NUMBER).then(|| notes[number as usize]);
                list.push_fan(
                    &vertices,
                    shared.clone().unwrap(),
                    texture,
                    (f32::MIN, f32::MIN, f32::MAX, f32::MAX),
                );
            } else {
                list.push_clear([0; 4].map(|_: u8| r.dword() as usize));
            }
        }
        Recorded {
            width,
            height,
            list,
            notes,
            opaque,
        }
    }

    /// Whether every pixel of the texture has a full alpha (the batching's `opaque`).
    pub fn is_opaque(&self, note: &crate::render::TextureNote) -> bool {
        self.notes
            .iter()
            .position(|n| n.pixels == note.pixels)
            .is_some_and(|n| self.opaque[n])
    }
}
