//! The render targets (the small frame, the high-resolution one), the scaled frame's passes, the
//! merge, and the canvas textures.

use super::*;

impl Gpu {
    /// The frame buffer object at the screen's size.
    pub(super) fn set_size(&mut self, width: i32, height: i32) -> Result<(), String> {
        if (width, height) == (self.width, self.height) {
            return Ok(());
        }
        let gl = &self.gl;
        // No pixels given.
        gl.bind_texture(TEXTURE_2D, self.colour);
        gl.tex_image_2d(0x8058, width, height, None);
        gl.tex_parameter(TEXTURE_2D, 0x2801, 0x2600);
        gl.tex_parameter(TEXTURE_2D, 0x2800, 0x2600);
        gl.bind_renderbuffer(0x8D41, self.depth);
        gl.renderbuffer_storage(0x8D41, 0x81A6, width, height);
        gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
        gl.framebuffer_texture_2d(FRAMEBUFFER, 0x8CE0, self.colour);
        gl.framebuffer_renderbuffer(FRAMEBUFFER, 0x8D00, self.depth);
        if gl.framebuffer_status(FRAMEBUFFER) != FRAMEBUFFER_COMPLETE {
            return Err("the frame buffer object is not complete".into());
        }
        (self.width, self.height) = (width, height);
        self.depth_is_new = true;
        Ok(())
    }

    /// The small target at the frame's target size, made or made again.
    pub(super) fn ensure_small(&mut self, frame: SmallFrame) -> Result<(), String> {
        let (width, height) = pixels(frame.target);
        if self
            .small
            .as_ref()
            .is_some_and(|s| s.size == (width, height))
        {
            return Ok(());
        }
        let gl = &self.gl;
        let (framebuffer, colour, depth) = match self.small.take() {
            Some(old) => (old.framebuffer, old.colour, old.depth),
            None => (
                gl.gen_framebuffer(),
                gl.gen_texture(),
                gl.gen_renderbuffer(),
            ),
        };
        gl.bind_texture(TEXTURE_2D, colour);
        gl.tex_image_2d(0x8058, width, height, None);
        gl.tex_parameter(TEXTURE_2D, 0x2801, 0x2600);
        gl.tex_parameter(TEXTURE_2D, 0x2800, 0x2600);
        gl.bind_renderbuffer(0x8D41, depth);
        gl.renderbuffer_storage(0x8D41, 0x81A6, width, height);
        gl.bind_framebuffer(FRAMEBUFFER, framebuffer);
        gl.framebuffer_texture_2d(FRAMEBUFFER, 0x8CE0, colour);
        gl.framebuffer_renderbuffer(FRAMEBUFFER, 0x8D00, depth);
        let complete = gl.framebuffer_status(FRAMEBUFFER) == FRAMEBUFFER_COMPLETE;
        gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
        if !complete {
            return Err("the small frame buffer object is not complete".into());
        }
        self.small = Some(SmallTarget {
            framebuffer,
            colour,
            depth,
            size: (width, height),
            depth_is_new: true,
        });
        Ok(())
    }

    /// The larger targets of a menu's 3D, made or made again; the kept picture is the screen's
    /// size.
    pub(super) fn ensure_high(
        &mut self,
        large: HighFrame,
        screen: FrameSize,
    ) -> Result<(), String> {
        let (size, frame) = (pixels(large.size), pixels(screen));
        if self
            .high
            .as_ref()
            .is_some_and(|h| h.size == size && h.kept_size == frame)
        {
            return Ok(());
        }
        let gl = &self.gl;
        let mut made = match self.high.take() {
            Some(old) => old,
            None => HighTarget {
                framebuffer: [gl.gen_framebuffer(), gl.gen_framebuffer()],
                colour: [gl.gen_texture(), gl.gen_texture()],
                depth: gl.gen_renderbuffer(),
                kept_framebuffer: gl.gen_framebuffer(),
                kept: gl.gen_texture(),
                size,
                kept_size: frame,
                depth_is_new: true,
            },
        };
        gl.bind_renderbuffer(0x8D41, made.depth);
        gl.renderbuffer_storage(0x8D41, 0x81A6, size.0, size.1);
        let mut complete = true;
        for n in 0..2 {
            gl.bind_texture(TEXTURE_2D, made.colour[n]);
            gl.tex_image_2d(0x8058, size.0, size.1, None);
            // Linear: it is shown at the window's size.
            gl.tex_parameter(TEXTURE_2D, 0x2801, 0x2601);
            gl.tex_parameter(TEXTURE_2D, 0x2800, 0x2601);
            gl.tex_parameter(TEXTURE_2D, 0x2802, 0x812F);
            gl.tex_parameter(TEXTURE_2D, 0x2803, 0x812F);
            gl.bind_framebuffer(FRAMEBUFFER, made.framebuffer[n]);
            gl.framebuffer_texture_2d(FRAMEBUFFER, 0x8CE0, made.colour[n]);
            gl.framebuffer_renderbuffer(FRAMEBUFFER, 0x8D00, made.depth);
            complete &= gl.framebuffer_status(FRAMEBUFFER) == FRAMEBUFFER_COMPLETE;
        }
        gl.bind_texture(TEXTURE_2D, made.kept);
        gl.tex_image_2d(0x8058, frame.0, frame.1, None);
        gl.tex_parameter(TEXTURE_2D, 0x2801, 0x2600);
        gl.tex_parameter(TEXTURE_2D, 0x2800, 0x2600);
        gl.bind_framebuffer(FRAMEBUFFER, made.kept_framebuffer);
        gl.framebuffer_texture_2d(FRAMEBUFFER, 0x8CE0, made.kept);
        complete &= gl.framebuffer_status(FRAMEBUFFER) == FRAMEBUFFER_COMPLETE;
        gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
        made.size = size;
        made.kept_size = frame;
        made.depth_is_new = true;
        self.frame_high = None;
        self.high = Some(made);
        if complete {
            Ok(())
        } else {
            Err("the menu's larger frame buffer object is not complete".into())
        }
    }

    /// The part's 3D through the scaled frame's passes, in the order its plan gives (see
    /// `scaled_frame`): a race's at a share of the screen's size, or a menu's larger than the
    /// frame, the larger picture merged with the frame's after an earlier part of the frame drew
    /// 3D (`MERGE_FS`).
    pub(super) fn draw_scaled(
        &mut self,
        batches: &Batches,
        screen: FrameSize,
        frame: ScaledFrame,
    ) -> Result<(), String> {
        let (width, height) = pixels(screen);
        let drawn = |surface| pixels(frame.drawn(surface, screen));
        self.gl.disable(SCISSOR_TEST);
        for step in frame.steps(self.frame_high) {
            match step {
                Step::ScreenInto { into, filter } => {
                    let gl = &self.gl;
                    gl.bind_framebuffer(READ_FRAMEBUFFER, self.framebuffer);
                    gl.bind_framebuffer(DRAW_FRAMEBUFFER, self.framebuffer_of(into));
                    gl.blit_colour((width, height), drawn(into), filter == Filter::Linear);
                }
                Step::Merge { held, into } => {
                    let size = drawn(Surface::High(into));
                    let gl = &self.gl;
                    let high = self.high.as_ref().expect("made before");
                    gl.bind_framebuffer(FRAMEBUFFER, high.framebuffer[into]);
                    gl.viewport(0, 0, size.0, size.1);
                    self.bind_merge_inputs(held);
                    self.draw_quad(
                        &self.merge_quad,
                        true,
                        Some(Placement {
                            fit: [0.0, 0.0, 1.0, 1.0],
                            bars: true,
                            sharp: true,
                        }),
                    );
                }
                Step::Draw { target, percent } => {
                    self.draw_into(batches, screen, frame, target, percent)?;
                }
                Step::ScreenFrom { from, filter } => {
                    self.plain_state();
                    if filter == Filter::Sharp {
                        self.enlarge_sharp(from, drawn(from), (width, height));
                    } else {
                        let gl = &self.gl;
                        gl.bind_framebuffer(READ_FRAMEBUFFER, self.framebuffer_of(from));
                        gl.bind_framebuffer(DRAW_FRAMEBUFFER, self.framebuffer);
                        gl.blit_colour(drawn(from), (width, height), filter == Filter::Linear);
                    }
                    let gl = &self.gl;
                    gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
                    gl.viewport(0, 0, width, height);
                }
                Step::Keep { into } => {
                    self.plain_state();
                    let gl = &self.gl;
                    let kept = self.high.as_ref().expect("made before").kept_framebuffer;
                    gl.bind_framebuffer(READ_FRAMEBUFFER, self.framebuffer);
                    gl.bind_framebuffer(DRAW_FRAMEBUFFER, kept);
                    gl.blit_colour((width, height), (width, height), false);
                    gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
                    self.frame_high = Some(into);
                }
            }
        }
        Ok(())
    }

    /// The `drawn` part of `surface`'s picture enlarged over the whole screen (`full`) with sharp
    /// scaling, in the state `plain_state` leaves.
    fn enlarge_sharp(&mut self, surface: Surface, drawn: (i32, i32), full: (i32, i32)) {
        if self.sharp.is_none() {
            self.sharp = Some(self.quad_or_end(SHARP_FS));
        }
        let quad = self.sharp.clone().expect("made above");
        let picture = match surface {
            Surface::Screen => self.colour,
            Surface::Small => self.small.as_ref().expect("made before").colour,
            Surface::High(n) => self.high.as_ref().expect("made before").colour[n],
        };
        let sizes = [full.0, full.1, drawn.0, drawn.1].map(|n| n as f32);
        let gl = &self.gl;
        gl.bind_framebuffer(FRAMEBUFFER, self.framebuffer);
        gl.viewport(0, 0, full.0, full.1);
        gl.use_program(quad.program);
        gl.uniform_1i(self.uniform(quad.program, "small_picture"), 0);
        gl.uniform_4fv(self.uniform(quad.program, "sizes"), &sizes);
        gl.active_texture(TEXTURE0);
        gl.bind_texture(TEXTURE_2D, picture);
        gl.bind_sampler(0, 0);
        gl.draw_arrays(TRIANGLES, 0, 3);
    }

    /// The frame buffer object of `surface`.
    fn framebuffer_of(&self, surface: Surface) -> u32 {
        match surface {
            Surface::Screen => self.framebuffer,
            Surface::Small => self.small.as_ref().expect("made before").framebuffer,
            Surface::High(n) => self.high.as_ref().expect("made before").framebuffer[n],
        }
    }

    /// The batches drawn into `target` at `percent` of the screen's size: it is bound, its
    /// viewport set to the part the 3D takes, and its depth cleared the frame's first time.
    fn draw_into(
        &mut self,
        batches: &Batches,
        screen: FrameSize,
        frame: ScaledFrame,
        target: Surface,
        percent: u32,
    ) -> Result<(), String> {
        let viewport = pixels(frame.drawn(target, screen));
        let (framebuffer, colour, size, clear) = match target {
            Surface::Screen => (self.framebuffer, self.colour, viewport, false),
            Surface::Small => {
                let small = self.small.as_mut().expect("made before");
                let clear = std::mem::replace(&mut small.depth_is_new, false);
                (small.framebuffer, small.colour, small.size, clear)
            }
            Surface::High(n) => {
                let high = self.high.as_mut().expect("made before");
                let clear = std::mem::replace(&mut high.depth_is_new, false);
                (high.framebuffer[n], high.colour[n], viewport, clear)
            }
        };
        let gl = &self.gl;
        gl.bind_framebuffer(FRAMEBUFFER, framebuffer);
        gl.viewport(0, 0, viewport.0, viewport.1);
        if clear {
            gl.depth_mask(true);
            gl.clear_depth(1.0);
            gl.clear(DEPTH_BIT);
        }
        let through = Through {
            slot: target.slot(),
            framebuffer,
            colour,
            size,
            viewport,
            percent,
        };
        self.draw_batches_through(batches, pixels(screen), &through)
    }

    /// The merge's textures bound: the frame's picture on unit 0, the kept one on 2 and the larger
    /// 3D `held` on 3, the wash on 1.
    pub(super) fn bind_merge_inputs(&self, held: usize) {
        let gl = &self.gl;
        let high = self.high.as_ref().expect("made before");
        self.plain_state();
        for (unit, texture) in [(0, self.colour), (2, high.kept), (3, high.colour[held])] {
            gl.active_texture(TEXTURE0 + unit);
            gl.bind_texture(TEXTURE_2D, texture);
            gl.bind_sampler(unit, 0);
        }
        gl.active_texture(TEXTURE0);
        self.bind_wash();
    }

    /// The next of the canvas's textures becomes the one uploads go into and draws read, bound
    /// and made at `width` x `height` (with no pixels) if it is not of that size yet. Once for
    /// each flush that uploads: every flush draws only what it uploaded, so nothing is carried
    /// from one texture to the next.
    pub(super) fn next_canvas(&mut self, width: i32, height: i32) {
        self.canvas_now = (self.canvas_now + 1) % CANVAS_TEXTURES;
        let canvas = &mut self.canvases[self.canvas_now];
        let gl = &self.gl;
        gl.bind_texture(TEXTURE_2D, canvas.texture);
        gl.bind_sampler(0, 0);
        if canvas.size != (width, height) {
            gl.tex_image_2d(0x8058, width, height, None);
            gl.tex_parameter(TEXTURE_2D, 0x2801, 0x2600);
            gl.tex_parameter(TEXTURE_2D, 0x2800, 0x2600);
            canvas.size = (width, height);
        }
    }

    /// The canvas's bytes into the next of its textures.
    pub(super) fn upload_canvas(&mut self, canvas: &[u8], width: i32, height: i32) {
        self.next_canvas(width, height);
        self.gl.tex_sub_image_2d((0, 0), (width, height), canvas);
    }

    /// Rows `first ..= last` of the canvas (`rows`, those alone) into the texture `next_canvas`
    /// chose and left bound. What the texture holds outside the rows is cut off by the overlay's
    /// scissor.
    pub(super) fn upload_canvas_rows(&self, rows: &[u8], width: i32, first: usize, last: usize) {
        self.gl
            .tex_sub_image_2d((0, first as i32), (width, (last - first + 1) as i32), rows);
    }
}

/// A frame size as the GL's call arguments take it.
fn pixels(size: FrameSize) -> (i32, i32) {
    (size.width as i32, size.height as i32)
}
