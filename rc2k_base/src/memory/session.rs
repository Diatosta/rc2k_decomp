//! The session core: the variables many modules and the game's threads share. The screen's size
//! and format, the window's state, what the processor is and has, the window handles, and the
//! clocks the key thread and the menus keep.
//!
//! Each dword is an atomic (`Dword`, plain loads and stores: the audio, key and network threads
//! read them without a lock).

#![allow(unsafe_code)]

use std::cell::{Cell, UnsafeCell};
use std::sync::atomic::{AtomicU8, AtomicU16, AtomicU32, Ordering::Relaxed};

/// One of the game's dwords: an atomic cell the game's threads read and write.
#[repr(transparent)]
pub struct Dword(AtomicU32);

impl Dword {
    pub const fn new(value: u32) -> Self {
        Self(AtomicU32::new(value))
    }

    /// A row of cells holding `values`, in order (a store's starting table).
    pub const fn array<const N: usize>(values: [u32; N]) -> [Self; N] {
        let mut cells: [Self; N] = [const { Self::new(0) }; N];
        let mut i = 0;
        while i < N {
            cells[i] = Self::new(values[i]);
            i += 1;
        }
        cells
    }

    pub fn get(&self) -> u32 {
        self.0.load(Relaxed)
    }

    pub fn set(&self, value: u32) {
        self.0.store(value, Relaxed);
    }

    /// Whether the cell, used as a flag, is not 0.
    pub fn is_set(&self) -> bool {
        self.get() != 0
    }

    /// The atomic itself, for code that wants more than a load and a store.
    pub fn atomic(&self) -> &AtomicU32 {
        &self.0
    }

    /// The cell's 32 bits (as `Float::bits`).
    pub fn bits(&self) -> u32 {
        self.get()
    }

    /// Stores the 32 bits (as `Float::set_bits`).
    pub fn set_bits(&self, bits: u32) {
        self.set(bits);
    }
}

/// The values of a run of dwords (a list or table of the game's, `[Dword; N]`).
pub fn read_all<C: Cell32, const N: usize>(cells: &[C; N]) -> [u32; N] {
    std::array::from_fn(|k| cells[k].bits())
}

/// Stores a run of dwords.
pub fn write_all<C: Cell32, const N: usize>(cells: &[C; N], values: [u32; N]) {
    for (cell, value) in cells.iter().zip(values) {
        cell.set_bits(value);
    }
}

/// The bits of a run of dwords or floats (`Cell32`), as the bytes read whole.
pub fn read_bits<C: Cell32, const N: usize>(cells: &[C; N]) -> [u32; N] {
    std::array::from_fn(|k| cells[k].bits())
}

/// The floats of a run of cells (`Cell32`).
pub fn read_floats<C: Cell32, const N: usize>(cells: &[C; N]) -> [f32; N] {
    std::array::from_fn(|k| f32::from_bits(cells[k].bits()))
}

/// One of the game's floats: an atomic cell holding its bits.
#[repr(transparent)]
pub struct Float(AtomicU32);

impl Float {
    /// A cell holding `value`.
    pub const fn new(value: f32) -> Self {
        Self(AtomicU32::new(value.to_bits()))
    }

    /// From the float's bits (the starting values are given as bits).
    pub const fn from_bits(bits: u32) -> Self {
        Self(AtomicU32::new(bits))
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }

    pub fn set(&self, value: f32) {
        self.0.store(value.to_bits(), Relaxed);
    }

    /// The atomic holding its bits (the cells' copies, `cells::CellRef`).
    pub fn atomic(&self) -> &AtomicU32 {
        &self.0
    }

    /// The cell's 32 bits (read by `x87_float::ld`).
    pub fn bits(&self) -> u32 {
        self.0.load(Relaxed)
    }

    /// Stores the 32 bits (written by `x87_float::st`).
    pub fn set_bits(&self, bits: u32) {
        self.0.store(bits, Relaxed);
    }
}

/// A signed 32-bit value other threads reach: the same four bytes as a `Dword`, read and written
/// as `i32` (an atomic cell).
#[repr(transparent)]
pub struct Int(AtomicU32);

impl Int {
    pub const fn new(value: i32) -> Self {
        Self(AtomicU32::new(value as u32))
    }

    pub fn get(&self) -> i32 {
        self.0.load(Relaxed) as i32
    }

    pub fn set(&self, value: i32) {
        self.0.store(value as u32, Relaxed);
    }

    /// The atomic holding the bits (the cells' copies, `cells::CellRef`).
    pub fn atomic(&self) -> &AtomicU32 {
        &self.0
    }
}

/// A run of 32-bit values in a record: one cell, an array of runs, or the dwords of a buffer of
/// bytes (a gap).
pub trait Run {
    fn count(&self) -> usize;
    fn bits(&self, i: usize) -> u32;
    fn set_bits(&self, i: usize, v: u32);
}

impl<T: Cell32> Run for T {
    fn count(&self) -> usize {
        1
    }
    fn bits(&self, _: usize) -> u32 {
        Cell32::bits(self)
    }
    fn set_bits(&self, _: usize, v: u32) {
        Cell32::set_bits(self, v);
    }
}

/// An array of runs of one type, each the same size.
impl<R: Run, const N: usize> Run for [R; N] {
    fn count(&self) -> usize {
        self.first().map_or(0, |each| N * each.count())
    }
    fn bits(&self, i: usize) -> u32 {
        let each = self[0].count();
        self[i / each].bits(i % each)
    }
    fn set_bits(&self, i: usize, v: u32) {
        let each = self[0].count();
        self[i / each].set_bits(i % each, v);
    }
}

/// The whole dwords of an atomic buffer (a record's filler).
impl<const N: usize> Run for Bytes<N> {
    fn count(&self) -> usize {
        N / 4
    }
    fn bits(&self, i: usize) -> u32 {
        self.get_u32(4 * i)
    }
    fn set_bits(&self, i: usize, v: u32) {
        self.set_u32(4 * i, v);
    }
}

/// Where dword `n` of `runs` laid end to end is: a table and the fields after it in the record,
/// named in the record's order. A table read by an index past its end gives the next field's
/// dword. Past the last run is refused, and logged.
fn locate<'a>(
    runs: &[&'a dyn Run],
    n: usize,
    what: &str,
) -> Result<(&'a dyn Run, usize), crate::errors::BadInput> {
    let mut rest = n;
    for run in runs {
        if rest < run.count() {
            return Ok((*run, rest));
        }
        rest -= run.count();
    }
    crate::memory::host_hooks::log(&format!(
        "pointers: {what}: dword {n}, past the {} dwords listed",
        n - rest
    ));
    Err(crate::errors::BadInput(
        "a dword past the fields of its record",
    ))
}

/// Dword `n` of `runs` (see `locate`).
pub fn read_runs(runs: &[&dyn Run], n: usize, what: &str) -> Result<u32, crate::errors::BadInput> {
    let (run, i) = locate(runs, n, what)?;
    Ok(run.bits(i))
}

/// `read_runs`' write.
pub fn write_runs(
    runs: &[&dyn Run],
    n: usize,
    v: u32,
    what: &str,
) -> Result<(), crate::errors::BadInput> {
    let (run, i) = locate(runs, n, what)?;
    run.set_bits(i, v);
    Ok(())
}

/// A 32-bit cell read and written by its bits (the float code's loads and stores): a `Dword` or a
/// `Float` (a parameter that may be either, the damage model's).
pub trait Cell32 {
    fn bits(&self) -> u32;
    fn set_bits(&self, bits: u32);
}

/// A cell by reference.
impl<T: Cell32 + ?Sized> Cell32 for &T {
    fn bits(&self) -> u32 {
        (**self).bits()
    }
    fn set_bits(&self, bits: u32) {
        (**self).set_bits(bits);
    }
}

impl Cell32 for Dword {
    fn bits(&self) -> u32 {
        self.get()
    }
    fn set_bits(&self, bits: u32) {
        self.set(bits);
    }
}

impl Cell32 for Float {
    fn bits(&self) -> u32 {
        self.bits()
    }
    fn set_bits(&self, bits: u32) {
        self.set_bits(bits);
    }
}

/// One of the game's 0 / 1 dwords (a loop's "done" flag, "in the race"): the same four bytes as
/// a `Dword`, read as a truth value. Only 0 and 1 are ever stored.
#[repr(transparent)]
pub struct Flag(AtomicU32);

impl Flag {
    pub const fn new(value: bool) -> Self {
        Self(AtomicU32::new(value as u32))
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Relaxed) != 0
    }

    pub fn set(&self, value: bool) {
        self.0.store(value as u32, Relaxed);
    }

    /// The atomic itself, for code that wants more than a load and a store.
    pub fn atomic(&self) -> &AtomicU32 {
        &self.0
    }
}

/// One of the game's words (16 bits): an atomic cell.
#[repr(transparent)]
pub struct Word(AtomicU16);

impl Word {
    pub const fn new(value: u16) -> Self {
        Self(AtomicU16::new(value))
    }

    pub fn get(&self) -> u16 {
        self.0.load(Relaxed)
    }

    pub fn set(&self, value: u16) {
        self.0.store(value, Relaxed);
    }

    /// The atomic itself (the cells' copies, `cells::CellRef`).
    pub fn atomic(&self) -> &AtomicU16 {
        &self.0
    }
}

/// One of the game's bytes: an atomic cell.
#[repr(transparent)]
pub struct Byte(AtomicU8);

impl Byte {
    pub const fn new(value: u8) -> Self {
        Self(AtomicU8::new(value))
    }

    pub fn get(&self) -> u8 {
        self.0.load(Relaxed)
    }

    pub fn set(&self, value: u8) {
        self.0.store(value, Relaxed);
    }

    /// The atomic itself, for code that wants more than a load and a store (a once-only guard).
    pub fn atomic(&self) -> &AtomicU8 {
        &self.0
    }
}

/// A buffer of the game's bytes (a table, a record handed on by address), shared between the game's
/// threads as plain bytes are: each byte an atomic of its own, reached at that width only
/// (`memory::shared_memory` copies byte by byte too), so no access mixes sizes.
#[repr(transparent)]
pub struct Bytes<const N: usize>([AtomicU8; N]);

impl<const N: usize> Bytes<N> {
    pub const fn new(value: [u8; N]) -> Self {
        Self(atomic_bytes(value))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn as_ptr(&self) -> *mut u8 {
        self.0.as_ptr().cast::<u8>().cast_mut()
    }

    /// Its atomics (the cells' copies, `cells::CellRef`).
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "only the old cell machinery reads it (`memory::cells`)"
        )
    )]
    pub fn atomics(&self) -> &[AtomicU8] {
        &self.0
    }

    pub fn get(&self, index: usize) -> u8 {
        self.0[index].load(Relaxed)
    }

    pub fn set(&self, index: usize, value: u8) {
        self.0[index].store(value, Relaxed);
    }

    /// The byte at `index` as an atomic.
    pub fn atomic(&self, index: usize) -> &AtomicU8 {
        &self.0[index]
    }

    /// The little-endian dword at byte `offset` (any alignment, as the game's records are
    /// read): four byte reads, so another thread's write of it may be seen half done.
    pub fn get_u32(&self, offset: usize) -> u32 {
        u32::from_le_bytes(std::array::from_fn(|i| self.get(offset + i)))
    }

    pub fn set_u32(&self, offset: usize, value: u32) {
        for (i, b) in value.to_le_bytes().into_iter().enumerate() {
            self.set(offset + i, b);
        }
    }

    /// All of it.
    pub fn read(&self) -> [u8; N] {
        std::array::from_fn(|i| self.get(i))
    }

    /// The bytes up to the first NUL (or all of them): a text kept in the buffer.
    pub fn text(&self) -> Vec<u8> {
        let all = self.read();
        let n = all.iter().position(|&c| c == 0).unwrap_or(N);
        all[..n].to_vec()
    }

    pub fn write(&self, value: &[u8; N]) {
        for (i, &b) in value.iter().enumerate() {
            self.set(i, b);
        }
    }

    /// `len` bytes from `offset` (`what` names them in a refusal past the end).
    pub fn read_at(
        &self,
        offset: usize,
        len: usize,
        what: &str,
    ) -> Result<Vec<u8>, crate::errors::BadInput> {
        self.range(offset, len, what)?;
        Ok((offset..offset + len).map(|i| self.get(i)).collect())
    }

    /// The byte at `offset`, as `read_at(offset, 1, what)` gives it, without the allocation.
    pub fn byte_at(&self, offset: usize, what: &str) -> Result<u8, crate::errors::BadInput> {
        self.range(offset, 1, what)?;
        Ok(self.get(offset))
    }

    /// `data` written from `offset`.
    pub fn write_at(
        &self,
        offset: usize,
        data: &[u8],
        what: &str,
    ) -> Result<(), crate::errors::BadInput> {
        self.range(offset, data.len(), what)?;
        for (i, &b) in data.iter().enumerate() {
            self.set(offset + i, b);
        }
        Ok(())
    }

    fn range(&self, offset: usize, len: usize, what: &str) -> Result<(), crate::errors::BadInput> {
        match offset.checked_add(len) {
            Some(end) if end <= N => Ok(()),
            _ => {
                crate::memory::host_hooks::log(&format!(
                    "session: {what}: {len} bytes at {offset:#x} of a {N:#x}-byte buffer"
                ));
                Err(crate::errors::BadInput("past the end of a buffer"))
            }
        }
    }
}

/// A dword at an address that is not a multiple of 4 (the audio block's has-3D flag): four
/// byte atomics, as `Bytes`.
#[repr(transparent)]
pub(super) struct Loose([AtomicU8; 4]);

impl Loose {
    pub const fn new(value: u32) -> Self {
        Self(atomic_bytes(value.to_le_bytes()))
    }

    /// Its atomics (the cells' copies, `cells::CellRef`).
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "only the old cell machinery reads it (`memory::cells`)"
        )
    )]
    pub fn atomics(&self) -> &[AtomicU8] {
        &self.0
    }
}

/// `value`'s bytes as atomics (a `const` initialiser of `Bytes` and `Loose`), in one move: a
/// loop over a table of the game's data is too slow for the compiler's evaluator.
const fn atomic_bytes<const N: usize>(value: [u8; N]) -> [AtomicU8; N] {
    use std::mem::ManuallyDrop;
    union Both<const N: usize> {
        plain: ManuallyDrop<[u8; N]>,
        atomic: ManuallyDrop<[AtomicU8; N]>,
    }
    // SAFETY: `AtomicU8` has `u8`'s size, alignment and bit validity, so the arrays are the
    // same bytes; the value is moved, not shared.
    ManuallyDrop::into_inner(unsafe {
        Both {
            plain: ManuallyDrop::new(value),
        }
        .atomic
    })
}

/// One value only the game's thread reaches: a non-atomic cell (`!Sync`, so that a second
/// thread's access does not compile). A store of these sits in a `GameThread`.
#[repr(transparent)]
pub struct Plain<T: Copy>(Cell<T>);

impl<T: Copy> Plain<T> {
    pub const fn new(value: T) -> Self {
        Self(Cell::new(value))
    }

    pub fn get(&self) -> T {
        self.0.get()
    }

    pub fn set(&self, value: T) {
        self.0.set(value);
    }

    /// The value changed by `change`.
    pub fn update(&self, change: impl FnOnce(T) -> T) {
        self.0.set(change(self.0.get()));
    }
}

/// A float constant: its bits, fixed when the program is built and never written (a plain value,
/// so a store of constants is `Copy` and needs no lending to the drawing parts). Read the way a
/// float cell is: `get`, `bits`, `ld`, and as an operand of the float helpers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct ConstFloat(u32);

impl ConstFloat {
    pub const fn new(value: f32) -> Self {
        Self(value.to_bits())
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0)
    }

    pub fn bits(&self) -> u32 {
        self.0
    }

    /// Loaded as the x87 loads a dword float.
    pub fn ld(&self) -> crate::math::x87_float::X {
        crate::math::x87_float::ld(self.0)
    }
}

/// A `Float` only the game's thread reaches, holding its bits.
#[repr(transparent)]
pub struct PlainFloat(Cell<u32>);

impl PlainFloat {
    /// A cell holding `value`.
    pub const fn new(value: f32) -> Self {
        Self(Cell::new(value.to_bits()))
    }

    /// A row of cells holding `values`, in order (a store's starting table).
    pub const fn array<const N: usize>(values: [f32; N]) -> [Self; N] {
        let mut cells: [Self; N] = [const { Self::new(0.0) }; N];
        let mut i = 0;
        while i < N {
            cells[i] = Self::new(values[i]);
            i += 1;
        }
        cells
    }

    /// A row of cells holding the floats whose bits are `values`, in order.
    pub const fn bits_array<const N: usize>(values: [u32; N]) -> [Self; N] {
        let mut cells: [Self; N] = [const { Self::new(0.0) }; N];
        let mut i = 0;
        while i < N {
            cells[i] = Self::from_bits(values[i]);
            i += 1;
        }
        cells
    }

    /// From the float's bits (the starting values are given as bits).
    pub const fn from_bits(bits: u32) -> Self {
        Self(Cell::new(bits))
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.get())
    }

    pub fn set(&self, value: f32) {
        self.0.set(value.to_bits());
    }

    /// The cell's 32 bits (read by `x87_float::ld`).
    pub fn bits(&self) -> u32 {
        self.0.get()
    }

    /// Stores the 32 bits (written by `x87_float::st`).
    pub fn set_bits(&self, bits: u32) {
        self.0.set(bits);
    }

    /// The cell itself (the cells' copies of a run).
    pub fn cell(&self) -> &Cell<u32> {
        &self.0
    }
}

/// A plain dword cell as a game variable's cell (what the Rust codes' `Cells` take).
impl Cell32 for Cell<u32> {
    fn bits(&self) -> u32 {
        self.get()
    }
    fn set_bits(&self, bits: u32) {
        self.set(bits);
    }
}

impl Cell32 for Int {
    fn bits(&self) -> u32 {
        self.0.load(Relaxed)
    }
    fn set_bits(&self, bits: u32) {
        self.0.store(bits, Relaxed);
    }
}

impl Cell32 for PlainFloat {
    fn bits(&self) -> u32 {
        self.0.get()
    }
    fn set_bits(&self, bits: u32) {
        self.0.set(bits);
    }
}

/// A dword cell read and written as a number, whether shared (`Dword`) or the game thread's
/// (`Cell<u32>`): what the menus' and the screens' tables name when their cells come from
/// both kinds of store.
pub trait DwordLike {
    fn get(&self) -> u32;
    fn set(&self, value: u32);
}

/// A flag as a settings file's number: nonzero is set.
impl DwordLike for Flag {
    fn get(&self) -> u32 {
        u32::from(self.is_set())
    }
    fn set(&self, value: u32) {
        Flag::set(self, value != 0);
    }
}

impl DwordLike for Dword {
    fn get(&self) -> u32 {
        Dword::get(self)
    }
    fn set(&self, value: u32) {
        Dword::set(self, value);
    }
}

impl DwordLike for Cell<u32> {
    fn get(&self) -> u32 {
        Cell::get(self)
    }
    fn set(&self, value: u32) {
        Cell::set(self, value);
    }
}

/// A word as its bits: a cell, or a plain `u32`, `i32` or `f32` of a record.
pub trait Bits {
    fn word_bits(&self) -> u32;
}

impl<C: Cell32 + ?Sized> Bits for C {
    fn word_bits(&self) -> u32 {
        self.bits()
    }
}

impl Bits for u32 {
    fn word_bits(&self) -> u32 {
        *self
    }
}

impl Bits for i32 {
    fn word_bits(&self) -> u32 {
        *self as u32
    }
}

impl Bits for f32 {
    fn word_bits(&self) -> u32 {
        self.to_bits()
    }
}

/// A row of words: cells by reference, or the plain words of a record.
pub trait DwordRow<const N: usize> {
    fn row(&self) -> [u32; N];
}

impl<C: DwordLike, const N: usize> DwordRow<N> for [C; N] {
    fn row(&self) -> [u32; N] {
        std::array::from_fn(|k| self[k].get())
    }
}

impl<const N: usize> DwordRow<N> for [u32; N] {
    fn row(&self) -> [u32; N] {
        *self
    }
}

static GAME_THREAD: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

/// Names the calling thread as the game's thread: from now on a debug build checks that a
/// `GameThread` is reached from it only. Called once, first thing on the main thread; the
/// tests never call it (each test runs on a thread of its own).
pub fn set_game_thread() {
    let _ = GAME_THREAD.set(std::thread::current().id());
}

/// Debug builds: panics when the game's thread is named and this is another one.
#[inline]
pub fn assert_game_thread() {
    if cfg!(debug_assertions)
        && let Some(game) = GAME_THREAD.get()
    {
        assert_eq!(
            *game,
            std::thread::current().id(),
            "a state of the game's thread was reached from another thread"
        );
    }
}

/// A static owner of state only the game's thread reaches (cells of `Plain` kinds, which are
/// `!Sync`).
///
/// The one `unsafe impl Sync` for them. The safety argument is the thread census (an audit of which
/// thread reaches which store): the stores held here (service, records, saves, install, ..) are
/// read and written by the game's main thread alone; the audio, key, network and drawing threads
/// reach none of them. `get` checks it in debug builds (`set_game_thread`). Anything a second
/// thread must see stays in atomic cells, outside. The stores the drawing parts read are held
/// in a `GameThread` too (`DrawPlain`, `DrawArc`) and reach the parts as copies, never by
/// reference.
#[repr(transparent)]
pub struct GameThread<T>(T);

// SAFETY: reached only from the game's thread (above); `get` asserts it in debug builds.
unsafe impl<T> Sync for GameThread<T> {}

/// A record of the game's thread held among records of shared cells reads through the
/// wrapper as through `get` (`state.results.finished`).
impl<T> core::ops::Deref for GameThread<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.get()
    }
}

impl<T> GameThread<T> {
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// The state, from the game's thread.
    pub fn get(&self) -> &T {
        assert_game_thread();
        &self.0
    }
}

// ---- the drawing phase's stores ----

/// A drawing store that is a plain record (no cells): held by the game's thread in a `RefCell`,
/// read and written there outside a drawing scope, and lent to the drawing parts as a copy
/// (`PlainRead`).
pub struct DrawPlain<T>(GameThread<std::cell::RefCell<T>>);

impl<T> DrawPlain<T> {
    pub const fn new(value: T) -> Self {
        Self(GameThread::new(std::cell::RefCell::new(value)))
    }

    /// The record, read, on the game's thread outside a drawing scope.
    pub fn borrow(&self) -> std::cell::Ref<'_, T> {
        debug_assert!(
            !crate::memory::draw_order::in_scope(),
            "a drawing store reached by its owner while the parts read it (take the part's reads)"
        );
        self.0.get().borrow()
    }

    /// The record's `RefCell`, for the tests' registry of stores (`test_support::registry`).
    #[cfg(any(test, feature = "test-support"))]
    pub fn cell(&self) -> &std::cell::RefCell<T> {
        self.0.get()
    }

    /// A copy of the record, on the game's thread outside a drawing scope: no borrow is held
    /// past the call, so the caller may write the store while using the copy.
    pub fn copied(&self) -> T
    where
        T: Copy,
    {
        *self.borrow()
    }

    /// The record, to write, on the game's thread outside a drawing scope: no other borrow may
    /// be held.
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, T> {
        debug_assert!(
            !crate::memory::draw_order::in_scope(),
            "a drawing store written while the parts read it"
        );
        self.0.get().borrow_mut()
    }
}

/// A `DrawPlain` store lent to the parts of one drawing scope: a copy of the record as it stood
/// when the scope opened. The parts read the copy (a plain `&T`, `Sync` because `T` is), so no
/// thread can meet the game's thread's `RefCell`, and nothing is lent by address: a write to the
/// store during the scope is stopped by `DrawPlain::borrow_mut` in debug builds and would not
/// reach the parts in release builds. It is made only where the scope is opened
/// (`scene::workers::Lent`), on the game's thread.
pub struct PlainRead<T>(Box<T>);

impl<T: Clone> PlainRead<T> {
    /// A copy of `store`'s record for the scope's parts.
    pub fn lend(store: &DrawPlain<T>, scope: &crate::memory::draw_order::DrawScope) -> Self {
        let _ = scope;
        // Not `borrow`: the scope is open (the record is copied here, not written).
        Self(Box::new(store.0.get().borrow().clone()))
    }
}

impl<T> std::ops::Deref for PlainRead<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

/// A drawing store that is a large plain record the game's thread rarely writes: held like
/// `DrawPlain`, but as an `Arc`, so lending it to a drawing scope (`ArcRead`) clones the pointer,
/// not the record. A write (`borrow_mut`) copies the record only if a lent `Arc` is still alive
/// (`Arc::make_mut`), so a lent copy never changes.
///
/// The `Arc` is made on first use from `make` (an `Arc` cannot be made in a `static`'s initialiser).
pub struct DrawArc<T> {
    make: fn() -> T,
    arc: GameThread<std::cell::RefCell<Option<std::sync::Arc<T>>>>,
}

impl<T> DrawArc<T> {
    pub const fn new(make: fn() -> T) -> Self {
        Self {
            make,
            arc: GameThread::new(std::cell::RefCell::new(None)),
        }
    }

    /// The `Arc`, made if it is not yet.
    fn shared(&self) -> std::cell::RefMut<'_, std::sync::Arc<T>> {
        std::cell::RefMut::map(self.arc.get().borrow_mut(), |held| {
            held.get_or_insert_with(|| self.make_arc())
        })
    }

    /// The record made (first use only). Out of line: a record of hundreds of KB made inline
    /// would grow the stack frame of every `borrow` and `shared`, and the frame's stack probe
    /// (one write per 4 KB page) would run on every call, not only the first.
    #[cold]
    #[inline(never)]
    fn make_arc(&self) -> std::sync::Arc<T> {
        std::sync::Arc::new((self.make)())
    }

    /// The record, read, on the game's thread outside a drawing scope.
    pub fn borrow(&self) -> std::cell::Ref<'_, T> {
        debug_assert!(
            !crate::memory::draw_order::in_scope(),
            "a drawing store reached by its owner while the parts read it (take the part's reads)"
        );
        // Made first only when it is not yet, so that reads may nest.
        if self.arc.get().borrow().is_none() {
            drop(self.shared());
        }
        std::cell::Ref::map(self.arc.get().borrow(), |held| {
            &**held.as_ref().expect("made above")
        })
    }
}

impl<T: Clone> DrawArc<T> {
    /// The record, to write, on the game's thread outside a drawing scope: no other borrow may
    /// be held.
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, T> {
        debug_assert!(
            !crate::memory::draw_order::in_scope(),
            "a drawing store written while the parts read it"
        );
        std::cell::RefMut::map(self.shared(), std::sync::Arc::make_mut)
    }
}

/// A `DrawArc` store lent to the parts of one drawing scope: the record as it stood when the
/// scope opened (a later write copies it first).
pub struct ArcRead<T>(std::sync::Arc<T>);

impl<T> ArcRead<T> {
    /// The scope's share of `store`'s record.
    pub fn lend(store: &DrawArc<T>, scope: &crate::memory::draw_order::DrawScope) -> Self {
        let _ = scope;
        // Not `borrow`: the scope is open (the pointer is cloned here, nothing is written).
        Self(std::sync::Arc::clone(&store.shared()))
    }
}

impl<T> std::ops::Deref for ArcRead<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

#[cfg(test)]
mod arc_tests {
    use super::*;

    #[test]
    fn a_write_after_a_lend_leaves_the_lent_copy_as_it_was() {
        let store = DrawArc::new(|| [1u32, 2, 3]);
        let lent = ArcRead(std::sync::Arc::clone(&store.shared()));
        store.borrow_mut()[0] = 9;
        assert_eq!(*lent, [1, 2, 3]);
        assert_eq!(*store.borrow(), [9, 2, 3]);
        // With no lent copy alive a write goes in place.
        drop(lent);
        let before = std::ptr::from_ref(&*store.borrow());
        store.borrow_mut()[1] = 8;
        assert_eq!(before, std::ptr::from_ref(&*store.borrow()));
    }
}

/// A record the game keeps as a plain struct (a voice, a mixer channel, a stream player, a list of
/// memory blocks, a caps record): copied out and in whole, or borrowed for the code that works on
/// it as the core's struct. The audio thread's turn and the game thread's share it by raw access.
#[repr(transparent)]
pub struct Shared<T>(UnsafeCell<T>);

// SAFETY: the record's bytes are reached only by `get`, `set` and `cell_run` (`as_ptr` is the
// tests'), each through relaxed atomics at the one width `WORDS` picks for each byte
// (`memory::shared_memory::load_words` / `store_words`, or byte by byte), so threads sharing it meet in
// atomic accesses only, never a data race or a mixed-size one; `T: Plain` (their bound), so a
// record read half written by another thread is still a valid `T`.
unsafe impl<T> Sync for Shared<T> {}

impl<T: crate::memory::cells::Plain> Shared<T> {
    pub const fn new(value: T) -> Self {
        Self(UnsafeCell::new(value))
    }

    /// Whether the record is reached by dwords (4-aligned: each whole dword one atomic) or
    /// byte by byte (a packed record).
    pub const WORDS: bool = align_of::<T>() >= 4;

    /// A copy of the record (a record's fields may be read half changed; a 4-aligned record's
    /// dwords are each read whole).
    pub fn get(&self) -> T {
        let mut value = std::mem::MaybeUninit::<T>::uninit();
        // SAFETY: the record's own `size_of::<T>()` bytes, 4-aligned when `WORDS` (its
        // alignment), reached only at the widths `WORDS` picks (here, in `set` and in its cells,
        // `cell_run`); `to` is `value`'s private bytes. Every byte of `value` is written before
        // it is taken, and any bytes make a `T` (`Plain`), torn or not.
        unsafe {
            let to =
                std::slice::from_raw_parts_mut(value.as_mut_ptr().cast::<u8>(), size_of::<T>());
            let base = self.0.get().cast::<u8>();
            if Self::WORDS {
                crate::memory::shared_memory::load_words(base, size_of::<T>(), 0, to);
            } else {
                crate::memory::shared_memory::load(base, to.as_mut_ptr(), to.len());
            }
            value.assume_init()
        }
    }

    /// The run of cells holding byte `offset`, at the width `WORDS` picks, and the byte it
    /// starts at: a 4-aligned record's whole dwords, or the bytes past them; a packed
    /// record's bytes.
    pub fn cell_run(&self, offset: usize) -> (usize, crate::memory::cells::CellRun<'_>) {
        use crate::memory::cells::CellRun;
        let size = size_of::<T>();
        let words = if Self::WORDS { size & !3 } else { 0 };
        let base = self.0.get().cast::<u8>();
        assert!(offset < size, "Shared: byte {offset} outside the record");
        if offset < words {
            // SAFETY: the record's whole dwords, 4-aligned (`WORDS`), reached only as these
            // `AtomicU32`s (`get`, `set` and the cells take the same width); they live as
            // long as `self`.
            (
                0,
                CellRun::Words(unsafe { std::slice::from_raw_parts(base.cast(), words / 4) }),
            )
        } else {
            // SAFETY: the bytes past them (a packed record: all of it), reached only as these
            // `AtomicU8`s, `u8`'s layout.
            let tail = unsafe { std::slice::from_raw_parts(base.add(words).cast(), size - words) };
            (words, CellRun::Bytes(tail))
        }
    }

    pub fn set(&self, value: T) {
        // SAFETY: as `get`'s; `value`'s bytes are only read.
        unsafe {
            let from = std::slice::from_raw_parts((&raw const value).cast::<u8>(), size_of::<T>());
            let base = self.0.get().cast::<u8>();
            if Self::WORDS {
                crate::memory::shared_memory::store_words(base, size_of::<T>(), 0, from);
            } else {
                crate::memory::shared_memory::store(base, from.as_ptr(), from.len());
            }
        }
    }

    /// The record changed by `change` (read, changed, written back).
    pub fn update(&self, change: impl FnOnce(&mut T)) {
        let mut record = self.get();
        change(&mut record);
        self.set(record);
    }
}

/// A record's place by address, for the tests.
#[cfg(any(test, feature = "test-support"))]
impl<T> Shared<T> {
    pub fn as_ptr(&self) -> *mut T {
        self.0.get()
    }
}

/// The screen's size and pixel format: a plain record in a `DrawPlain` (`Session::screen`), read
/// by copy (`DrawPlain::copied`), written only by the mode set-up, outside a drawing scope.
#[derive(Clone, Copy, rc2k_derive::PlainRecord)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub bits: u32,
    pub bytes: u32,
    pub row_bytes: u32,
    pub row_dwords: u32,
    pub depth_bits: u32,
    pub kind: u32,
    /// A pixel format record, 24 bytes.
    pub format: [u32; 6],
}

impl Default for Screen {
    fn default() -> Self {
        Self::new()
    }
}

impl Screen {
    pub const fn new() -> Self {
        Screen {
            width: 0,
            height: 0,
            bits: 0,
            bytes: 0,
            row_bytes: 0,
            row_dwords: 0,
            depth_bits: 0,
            kind: 0,
            format: [0; 6],
        }
    }
}

/// The window's flags the other threads read or write: `quitting` (the audio thread, the key
/// thread, the network's receiving thread, the file loads), `window_focused` (the key thread,
/// the SDL audio callback) and `window_active` (the audio thread's restore). Atomic cells;
/// the rest of the main loop's state is `WindowLoopState`, the game's thread alone.
#[derive(rc2k_derive::Cells)]
pub struct WindowShared {
    pub window_active: Dword,
    pub window_focused: Dword,
    pub quitting: Flag,
}

impl Default for WindowShared {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowShared {
    pub const fn new() -> Self {
        WindowShared {
            window_active: Dword::new(0),
            window_focused: Dword::new(0),
            quitting: Flag::new(false),
        }
    }
}

/// The window's state and the main loop's that only the game's thread reaches, less the three
/// flags of `WindowShared`.
#[derive(rc2k_derive::Cells)]
pub struct WindowLoopState {
    pub f370: Cell<u32>,
    pub lost: Cell<u32>,
    pub no_task_switch: Cell<u32>, // `notaskswitch`, a `var\ral.cfg` setting
    /// Only the main loop's, which needs neither.
    pub _gap_51838c: [Cell<u32>; 2],
    pub f394: Cell<u32>, // 1 at start
    pub paused: Cell<u32>,
}

impl Default for WindowLoopState {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowLoopState {
    pub const fn new() -> Self {
        WindowLoopState {
            f370: Cell::new(0),
            lost: Cell::new(0),
            no_task_switch: Cell::new(0),
            _gap_51838c: [Cell::new(0), Cell::new(0)],
            f394: Cell::new(1),
            paused: Cell::new(0),
        }
    }
}

/// The two machine facts the audio thread reads: the window handle (`hWnd`, the sound device's
/// cooperative level) and the FPU flag (the listener's set-up). Atomic cells; the rest is
/// `Machine`, the game's thread alone.
#[derive(rc2k_derive::Cells)]
pub struct HostShared {
    pub has_fpu: Dword,
    pub window: Dword,
}

impl Default for HostShared {
    fn default() -> Self {
        Self::new()
    }
}

impl HostShared {
    pub const fn new() -> Self {
        HostShared {
            has_fpu: Dword::new(0),
            window: Dword::new(0),
        }
    }
}

/// What the machine is and has, and the window handles that only the game's thread reaches:
/// less `HostShared`'s two.
#[derive(rc2k_derive::Cells)]
pub struct Machine {
    pub work: Cell<u32>,
    pub work_float: Cell<u32>,
    pub gap_c8: Cell<u32>,
    pub scratch: Cell<u32>, // a scratch dword
    pub cpu_family: Cell<u32>,
    pub cpu_signature: Cell<u32>,
    pub cpu_vendor: [Cell<u32>; 3], // the vendor's text
    pub gap_e4: Cell<u32>,
    pub cpu_mhz: Cell<u32>,
    pub has_tsc: Cell<u32>,
    pub has_cmov: Cell<u32>,
    pub found_mmx: Cell<u32>,
    pub found_sse: Cell<u32>,
    pub found_3dnow: Cell<u32>,
    pub keyboard_type: Cell<u32>, // 1 at start
    pub version: [Cell<u32>; 37], // OSVERSIONINFOA, 148 bytes
    pub exception_resume: Cell<u32>,
    pub instance: Cell<u32>,
    /// The setting `nofmv`: 1 = no films.
    pub no_fmv: Cell<u32>,
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    pub const fn new() -> Self {
        Machine {
            work: Cell::new(0),
            work_float: Cell::new(0),
            gap_c8: Cell::new(0),
            scratch: Cell::new(0),
            cpu_family: Cell::new(0),
            cpu_signature: Cell::new(0),
            cpu_vendor: [const { Cell::new(0) }; 3],
            gap_e4: Cell::new(0),
            cpu_mhz: Cell::new(0),
            has_tsc: Cell::new(0),
            has_cmov: Cell::new(0),
            found_mmx: Cell::new(0),
            found_sse: Cell::new(0),
            found_3dnow: Cell::new(0),
            keyboard_type: Cell::new(1),
            version: [const { Cell::new(0) }; 37],
            exception_resume: Cell::new(0),
            instance: Cell::new(0),
            no_fmv: Cell::new(0),
        }
    }
}

/// The key thread's count of turns (`Clocks.key_ticks`), which the game's thread reads for
/// its waits and the lists' clocks. One atomic cell; the menus' clocks are `Clocks`.
#[derive(rc2k_derive::Cells)]
pub struct KeyClock {
    pub ticks: Dword,
}

impl Default for KeyClock {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyClock {
    pub const fn new() -> Self {
        KeyClock {
            ticks: Dword::new(0),
        }
    }
}

/// The clocks the menus keep (the game's thread alone), less the key thread's count (`KeyClock`).
#[derive(rc2k_derive::Cells)]
pub struct Clocks {
    pub frame: Cell<u32>, // the menus' clock (`update_frame_clock`)
    pub setup_time: Cell<u32>,
}

impl Default for Clocks {
    fn default() -> Self {
        Self::new()
    }
}

impl Clocks {
    pub const fn new() -> Self {
        Clocks {
            frame: Cell::new(0),
            setup_time: Cell::new(0),
        }
    }
}

/// `N` bytes holding `runs` ((offset, bytes)) and zeros elsewhere.
pub const fn with_runs<const N: usize>(runs: &[(usize, &[u8])]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut r = 0;
    while r < runs.len() {
        let (at, bytes) = runs[r];
        let mut i = 0;
        while i < bytes.len() {
            out[at + i] = bytes[i];
            i += 1;
        }
        r += 1;
    }
    out
}

/// A text the game keeps in place and may write into (a path whose ending the picture
/// loader swaps): a typed buffer (`Bytes<N>`) or a place in one.
pub trait TextPlace {
    /// The bytes up to the NUL; refused when none comes before the place's end.
    fn text(&self, what: &str) -> Result<Vec<u8>, crate::errors::BadInput>;
    /// `bytes` written `at` bytes in.
    fn write_text_at(
        &self,
        at: usize,
        bytes: &[u8],
        what: &str,
    ) -> Result<(), crate::errors::BadInput>;
}

impl<const N: usize> TextPlace for Bytes<N> {
    fn text(&self, _what: &str) -> Result<Vec<u8>, crate::errors::BadInput> {
        let all = self.read();
        match all.iter().position(|&c| c == 0) {
            Some(n) => Ok(all[..n].to_vec()),
            None => Err(crate::errors::BadInput("a text with no end in its buffer")),
        }
    }

    fn write_text_at(
        &self,
        at: usize,
        bytes: &[u8],
        what: &str,
    ) -> Result<(), crate::errors::BadInput> {
        self.write_at(at, bytes, what)
    }
}

/// A text of the program's own (a literal with its NUL): read only. Writes into it (a missing
/// `.png`'s ending swapped) are refused.
impl<const N: usize> TextPlace for [u8; N] {
    fn text(&self, _what: &str) -> Result<Vec<u8>, crate::errors::BadInput> {
        match self.iter().position(|&c| c == 0) {
            Some(n) => Ok(self[..n].to_vec()),
            None => Err(crate::errors::BadInput("a text with no end in its buffer")),
        }
    }

    fn write_text_at(&self, _: usize, _: &[u8], _: &str) -> Result<(), crate::errors::BadInput> {
        Err(crate::errors::BadInput(
            "a write into one of the program's own texts",
        ))
    }
}

/// What the menus and saves do to a list of car handles whatever its room: read and write an entry.
pub trait CarEntries {
    /// How many entries it has room for.
    fn room(&self) -> usize;
    fn entry(&self, n: usize) -> u32;
    fn set_entry(&self, n: usize, value: u32);
}

/// What the saves do to a player's record whatever holds it: read it whole and write it whole.
pub trait PlayerSlot {
    fn get(&self) -> rc2k_core::menu::player::Player;
    fn set(&self, value: rc2k_core::menu::player::Player);
}

impl dyn PlayerSlot + '_ {
    /// The record changed by `change` (worked on a copy, then written back).
    pub fn update(&self, change: impl FnOnce(&mut rc2k_core::menu::player::Player)) {
        let mut record = self.get();
        change(&mut record);
        self.set(record);
    }
}

/// What a buffer of the game's bytes offers whether it is shared (`Bytes`) or the game
/// thread's (`PlainBytes`): the code that reads or writes a typed buffer without caring which.
pub trait ByteBuffer {
    fn read_vec(&self) -> Vec<u8>;
    fn get_u32_at(&self, offset: usize) -> u32;
    fn get_byte(&self, index: usize) -> u8;
    fn read_bytes_at(
        &self,
        offset: usize,
        len: usize,
        what: &str,
    ) -> Result<Vec<u8>, crate::errors::BadInput>;
    fn write_bytes_at(
        &self,
        offset: usize,
        data: &[u8],
        what: &str,
    ) -> Result<(), crate::errors::BadInput>;
}

impl<const N: usize> ByteBuffer for Bytes<N> {
    fn read_vec(&self) -> Vec<u8> {
        self.read().to_vec()
    }
    fn get_byte(&self, index: usize) -> u8 {
        self.get(index)
    }
    fn get_u32_at(&self, offset: usize) -> u32 {
        self.get_u32(offset)
    }
    fn read_bytes_at(
        &self,
        offset: usize,
        len: usize,
        what: &str,
    ) -> Result<Vec<u8>, crate::errors::BadInput> {
        self.read_at(offset, len, what)
    }
    fn write_bytes_at(
        &self,
        offset: usize,
        data: &[u8],
        what: &str,
    ) -> Result<(), crate::errors::BadInput> {
        self.write_at(offset, data, what)
    }
}

/// A text in a buffer of bytes that begins `from` bytes in (a path among several in one
/// buffer): read up to its NUL inside the buffer, written to inside it.
pub struct TextFrom<'a, B: ByteBuffer> {
    buffer: &'a B,
    from: usize,
}

impl<'a, B: ByteBuffer> TextFrom<'a, B> {
    pub fn new(buffer: &'a B, from: usize) -> Self {
        TextFrom { buffer, from }
    }
}

impl<B: ByteBuffer> TextPlace for TextFrom<'_, B> {
    fn text(&self, _what: &str) -> Result<Vec<u8>, crate::errors::BadInput> {
        let all = self.buffer.read_vec();
        let rest = all
            .get(self.from..)
            .ok_or(crate::errors::BadInput("a text past its buffer"))?;
        match rest.iter().position(|&c| c == 0) {
            Some(n) => Ok(rest[..n].to_vec()),
            None => Err(crate::errors::BadInput("a text with no end in its buffer")),
        }
    }

    fn write_text_at(
        &self,
        at: usize,
        bytes: &[u8],
        what: &str,
    ) -> Result<(), crate::errors::BadInput> {
        self.buffer
            .write_bytes_at(self.from.saturating_add(at), bytes, what)
    }
}

// The scope check exists only in debug builds.
#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::memory::draw_order::{DrawScope, ScopeClaims};

    struct NoClaims;

    impl ScopeClaims for NoClaims {
        fn end_claims(&self, _ending: &DrawScope<'_>) {}
    }

    /// A debug build stops at a write to a store the drawing parts read while a scope is open,
    /// and at a read by the owner too; the store is writable again once the scope ends, and the
    /// copy lent to the parts keeps the value it had.
    #[test]
    fn a_write_while_the_parts_read_stops_a_debug_build() {
        let _g = crate::test_support::test_lock();
        let store = DrawPlain::new([1u32, 2]);
        let scope = DrawScope::open(&NoClaims);
        let lent = PlainRead::lend(&store, &scope);
        let written = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            store.borrow_mut()[0] = 9;
        }));
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| store.copied()));
        assert!(written.is_err());
        assert!(read.is_err());
        assert_eq!(*lent, [1, 2]);
        drop(scope);
        store.borrow_mut()[0] = 9;
        assert_eq!(store.copied(), [9, 2]);
        assert_eq!(*lent, [1, 2]);
    }
}
