//! The renderers' running totals, read by the periodic timing line (`shell::timing_report`) and
//! the debug figures: one record, every field a counter that only grows.

use std::sync::atomic::AtomicU64;

/// What the renderers have done so far; each field is added to from whichever thread does the
/// work (relaxed: they are figures for the log, not synchronisation).
pub struct Counters {
    /// Triangle fans drawn (the timing line, `platform::show`).
    pub fans: AtomicU64,
    /// The microseconds spent drawing them, at the flushes.
    pub raster_micros: AtomicU64,
    /// The software drawing's wall time in microseconds: with `tile_micros`, how well the tiles keep the threads busy.
    pub parallel_micros: AtomicU64,
    /// The threads' time inside the tiles, summed, in microseconds.
    pub tile_micros: AtomicU64,
    /// The flushes that drew something.
    pub flushes: AtomicU64,
    /// The pixels the software drawing wrote.
    pub pixels: AtomicU64,
    /// The GPU's frames read back into the canvas.
    pub read_backs: AtomicU64,
    /// The time the game's thread spent in those read-backs, in microseconds.
    pub read_back_micros: AtomicU64,
    /// The textures sent up to the GPU.
    pub uploads: AtomicU64,
    /// The bytes of those textures.
    pub upload_bytes: AtomicU64,
    /// The bytes of the canvas sent up to the PC's GPU backend.
    pub canvas_upload_bytes: AtomicU64,
    /// The PC's GPU backend's flushes.
    pub gpu_flushes: AtomicU64,
    /// Of them, those that sent canvas rows up.
    pub canvas_uploads: AtomicU64,
    /// The bytes of the retained background sent up to the PC's GPU backend.
    pub background_upload_bytes: AtomicU64,
    /// The GPU's draw calls (a run of triangles drawn alike each): what the handheld's driver spends its time on.
    pub gpu_draws: AtomicU64,
    /// Of them, the draws by a scene program with no alpha test.
    pub gpu_free_draws: AtomicU64,
    /// The times the GL thread went from one of its scene programs to another within a flush.
    pub gpu_program_switches: AtomicU64,
    /// The GL thread's time at its jobs, in microseconds.
    pub gl_busy_micros: AtomicU64,
    /// The game's waiting to hand the GL thread a job (its queue full), in microseconds: which of the two the frame waits for.
    pub gl_wait_micros: AtomicU64,
    /// Making the batches from the commands (the batching thread's time beside the GL's), in microseconds.
    pub gl_batching_micros: AtomicU64,
    /// The GL thread's time showing the target (its swap), in microseconds.
    pub gl_show_micros: AtomicU64,
}

impl Counters {
    const fn new() -> Counters {
        Counters {
            fans: AtomicU64::new(0),
            raster_micros: AtomicU64::new(0),
            parallel_micros: AtomicU64::new(0),
            tile_micros: AtomicU64::new(0),
            flushes: AtomicU64::new(0),
            pixels: AtomicU64::new(0),
            read_backs: AtomicU64::new(0),
            read_back_micros: AtomicU64::new(0),
            uploads: AtomicU64::new(0),
            upload_bytes: AtomicU64::new(0),
            canvas_upload_bytes: AtomicU64::new(0),
            gpu_flushes: AtomicU64::new(0),
            canvas_uploads: AtomicU64::new(0),
            background_upload_bytes: AtomicU64::new(0),
            gpu_draws: AtomicU64::new(0),
            gpu_free_draws: AtomicU64::new(0),
            gpu_program_switches: AtomicU64::new(0),
            gl_busy_micros: AtomicU64::new(0),
            gl_wait_micros: AtomicU64::new(0),
            gl_batching_micros: AtomicU64::new(0),
            gl_show_micros: AtomicU64::new(0),
        }
    }
}

/// The totals of the running program.
pub static COUNTERS: Counters = Counters::new();
