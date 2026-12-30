//! Building and choosing the programs: shader compilation, the scene program per pass kind,
//! and the texture filters in force.

use super::*;

impl Gpu {
    pub(super) fn program(&self, vertex: &CStr, fragment: &CStr) -> Result<u32, String> {
        let vertex_shader = self.gl.compile_shader(0x8B31, vertex)?;
        let fragment_shader = match self.gl.compile_shader(0x8B30, fragment) {
            Ok(shader) => shader,
            Err(why) => {
                self.gl.delete_shader(vertex_shader);
                return Err(why);
            }
        };
        self.gl
            .link_program(vertex_shader, fragment_shader)
            .map_err(|why| format!("the program does not link: {why}"))
    }

    pub(super) fn uniform(&self, program: u32, name: &str) -> i32 {
        self.gl.uniform_location(program, name)
    }

    pub(super) fn quad(&self, vertex: &CStr, fragment: &CStr) -> Result<Quad, String> {
        let program = self.program(vertex, fragment)?;
        Ok(Quad {
            program,
            flip: self.uniform(program, "flip"),
            fit: self.uniform(program, "fit"),
            bars: self.uniform(program, "bars"),
            wash: self.uniform(program, "wash"),
            has_wash: self.uniform(program, "has_wash"),
        })
    }

    /// The quad program of `fragment` (with the full-screen vertex program), a program that does
    /// not build ends the program.
    pub(super) fn quad_or_end(&self, fragment: &CStr) -> Quad {
        self.quad(QUAD_VS, fragment).unwrap_or_else(|why| {
            crate::fatal::raise::end(
                "render::gles",
                crate::errors::BadInput(Box::leak(why.into_boxed_str())),
            )
        })
    }

    /// The scene's program for `kind` with the shader cuts of `cuts` defined, and where its
    /// values go; its picture units are set.
    pub(super) fn scene_program(
        &self,
        cuts: Cuts,
        kind: ShaderKind,
    ) -> Result<SceneProgram, String> {
        let defines = kind.defines() + self.depth_form.defines();
        let text = |source: &CStr| {
            let source = crate::render::batches::with_defines(&source.to_string_lossy(), &defines);
            std::ffi::CString::new(cuts.shader(&source))
                .map_err(|_| "the scene's shader holds a NUL".to_string())
        };
        let program = self.program(&text(SCENE_VS)?, &text(SCENE_FS)?)?;
        let values = |suffix: &str| ValueLocations {
            fog_colour: self.uniform(program, &format!("fog_colour{suffix}")),
            alpha_reference: self.uniform(program, &format!("alpha_reference{suffix}")),
            window: self.uniform(program, &format!("window{suffix}")),
        };
        let locations = Locations {
            size: self.uniform(program, "size"),
            paint: self.uniform(program, "paint"),
            first: values(""),
            second: values("2"),
        };
        self.gl.use_program(program);
        for (unit, name) in ["picture_a", "picture_b", "picture2_a", "picture2_b"]
            .into_iter()
            .enumerate()
        {
            self.gl.uniform_1i(self.uniform(program, name), unit as i32);
        }
        for (unit, name) in PAINT_UNITS.into_iter().zip(["paint_colour", "paint_cover"]) {
            self.gl.uniform_1i(self.uniform(program, name), unit as i32);
        }
        self.gl.uniform_1i(locations.paint, 0);
        Ok(SceneProgram {
            name: program,
            locations,
            size: None,
            first: None,
            second: None,
            paint: 0,
        })
    }

    /// Which of `programs` draws `kind` under the shader cuts of `cuts`: made on first use (a
    /// program that does not build is an error). Making one leaves it the program in use.
    pub(super) fn program_number(&mut self, cuts: Cuts, kind: ShaderKind) -> Result<usize, String> {
        let shader_cuts = cuts.shader_part();
        let key = (shader_cuts.bits(), kind);
        if let Some(&number) = self.program_numbers.get(&key) {
            return Ok(number);
        }
        let started = std::time::Instant::now();
        let program = self.scene_program(shader_cuts, kind).map_err(|why| {
            format!(
                "the scene's shader for {kind:?} with cuts {} failed: {why}",
                cuts.names()
            )
        })?;
        self.programs.push(program);
        // A kind missing from `KINDS_AT_START` holds a frame up once: the log names it, so that
        // it can be added there.
        if self.set_up_done && cuts == Cuts::default() {
            log(&format!(
                "render: a scene program made while drawing, in {:.1} ms, for {kind:?}",
                started.elapsed().as_secs_f64() * 1000.0
            ));
        }
        let number = self.programs.len() - 1;
        self.program_numbers.insert(key, number);
        Ok(number)
    }

    /// Takes the live cuts for the flush about to be drawn (the scene's programs are chosen by
    /// the shader cuts batch by batch; the batches have the state cuts applied).
    pub(super) fn take_cuts(&mut self) {
        let cuts = crate::render::dev::gpu_cut::live();
        if cuts == self.cuts {
            return;
        }
        log(&format!("render: GPU cuts now on: {}", cuts.names()));
        self.cuts = cuts;
    }
}
