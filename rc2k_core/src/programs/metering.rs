//! An instruction count written into a module: the module counts what it runs itself, so the count
//! is the same whatever engine runs it (one engine's own fuel counts its own internal
//! instructions, another's the module's operators).
//!
//! The module gets one more global, a mutable 64-bit count of the instructions it has left,
//! exported as [`FUEL_EXPORT`] for the game to fill before a call and read after it. Each function's
//! code is cut where control may arrive or leave other than by running on (the start of a
//! function, the heads of loops, `if`, `else`, `end`, the branches, `return`, `unreachable`); each
//! piece takes its whole cost from the count as it starts, so a call that ends has been charged
//! exactly what it ran. At the start of every function and every loop's head the count is looked
//! at: below zero, the module traps (`unreachable`), and the game reads the count to tell that
//! trap from the module's own. Every piece of a function is straight-line code between those
//! places, so no loop and no recursion runs on unseen.
//!
//! An instruction costs what the compiled engine's own fuel charges for it
//! ([`instruction_cost`]), and so does each run of a function ([`FUNCTION_COST`]) and each byte
//! (page, table element) a bulk instruction touches ([`charges_its_units`]): the two counts of a
//! call that ends are the same number, which the tests check.

use super::module_check::Shape;
use wasm_encoder::reencode::{self, Reencode, utils};
use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, ExportKind, ExportSection, GlobalSection, GlobalType,
    Instruction, Module, SectionId, ValType,
};
use wasmparser::{FunctionBody, Operator, Validator, WasmFeatures};

/// The export of the count of instructions a call has left.
pub const FUEL_EXPORT: &str = "rc2k_fuel_left";

/// The WebAssembly the game runs: version 2.0 of the specification without SIMD (the core
/// language with mutable globals, sign extension, saturating float-to-int conversion, multi-value,
/// bulk memory and reference types), the set the interpreter takes. A module using anything else
/// is refused when it is read.
pub fn features() -> WasmFeatures {
    WasmFeatures::WASM2.difference(WasmFeatures::SIMD)
}

/// What one instruction costs: nothing for those that make no work of their own (`nop`, `drop`,
/// the markers of blocks and loops, `else`, `end`, `return`, `unreachable`), one for every other.
pub fn instruction_cost(op: &Operator<'_>) -> i64 {
    match op {
        Operator::Nop
        | Operator::Drop
        | Operator::Block { .. }
        | Operator::Loop { .. }
        | Operator::Unreachable
        | Operator::Return
        | Operator::Else
        | Operator::End => 0,
        _ => 1,
    }
}

/// What each run of a function costs beside its instructions: the compiled engine's own fuel
/// charges one for it (measured: one more for every function that runs, called by the game or by
/// the module), so the count written into a module charges it too.
pub const FUNCTION_COST: i64 = 1;

/// Whether `op` also costs one for each unit its last operand counts: the bytes `memory.copy`,
/// `memory.fill` and `memory.init` touch, the pages `memory.grow` asks for, the elements of the
/// table instructions. Charged once the instruction has run (as the compiled engine does: one that
/// traps for a place outside the memory is a trap, not a count run out); a loop of large copies
/// is stopped at its head as a loop of plain instructions is.
pub fn charges_its_units(op: &Operator<'_>) -> bool {
    matches!(
        op,
        Operator::MemoryCopy { .. }
            | Operator::MemoryFill { .. }
            | Operator::MemoryInit { .. }
            | Operator::MemoryGrow { .. }
            | Operator::TableCopy { .. }
            | Operator::TableFill { .. }
            | Operator::TableInit { .. }
            | Operator::TableGrow { .. }
    )
}

/// Whether control may arrive right after `op` other than from `op` (a branch's target, the
/// other arm of an `if`) or leave at `op`: a piece of straight-line code ends with it.
fn ends_a_piece(op: &Operator<'_>) -> bool {
    matches!(
        op,
        Operator::Loop { .. }
            | Operator::If { .. }
            | Operator::Else
            | Operator::End
            | Operator::Br { .. }
            | Operator::BrIf { .. }
            | Operator::BrTable { .. }
            | Operator::Return
            | Operator::Unreachable
    )
}

/// `module` (taken by [`check`](super::module_check::check), which gave `shape`) with the count
/// written in. Refused with the reason if it is not valid WebAssembly of the game's
/// [`features`], or already exports [`FUEL_EXPORT`].
pub fn instrument(module: &[u8], shape: &Shape) -> Result<Vec<u8>, String> {
    Validator::new_with_features(features())
        .validate_all(module)
        .map_err(|e| e.to_string())?;
    let mut writer = Writer {
        count: shape.imported_globals + shape.globals,
        global_written: false,
        export_written: false,
        params: shape.params.clone(),
        function: 0,
    };
    let mut out = Module::new();
    writer
        .parse_core_module(&mut out, wasmparser::Parser::new(0), module)
        .map_err(|e| match e {
            reencode::Error::UserError(why) => why,
            other => other.to_string(),
        })?;
    Ok(out.finish())
}

/// The re-encoder that writes the count in.
struct Writer {
    /// The count's global index (after every global of the module's own).
    count: u32,
    global_written: bool,
    export_written: bool,
    /// The parameters of each function the module defines.
    params: Vec<u32>,
    /// The function whose body is written next (of the module's own).
    function: usize,
}

/// Whether section `id` comes after the globals' and the exports' places in a module.
fn after_globals(id: SectionId) -> bool {
    matches!(
        id,
        SectionId::Export
            | SectionId::Start
            | SectionId::Element
            | SectionId::DataCount
            | SectionId::Code
            | SectionId::Data
    )
}

impl Writer {
    fn add_global(&mut self, globals: &mut GlobalSection) {
        globals.global(
            GlobalType {
                val_type: ValType::I64,
                mutable: true,
                shared: false,
            },
            &ConstExpr::i64_const(0),
        );
        self.global_written = true;
    }

    fn add_export(&mut self, exports: &mut ExportSection) {
        exports.export(FUEL_EXPORT, ExportKind::Global, self.count);
        self.export_written = true;
    }

    /// Takes `cost` from the count.
    fn charge(&self, f: &mut wasm_encoder::Function, cost: i64) {
        f.instruction(&Instruction::GlobalGet(self.count));
        f.instruction(&Instruction::I64Const(cost));
        f.instruction(&Instruction::I64Sub);
        f.instruction(&Instruction::GlobalSet(self.count));
    }

    /// Takes from the count the units the instruction that just ran counted: its last operand,
    /// kept in `scratch` before it ran (`LocalTee`).
    fn charge_units(&self, f: &mut wasm_encoder::Function, scratch: u32) {
        f.instruction(&Instruction::GlobalGet(self.count));
        f.instruction(&Instruction::LocalGet(scratch));
        f.instruction(&Instruction::I64ExtendI32U);
        f.instruction(&Instruction::I64Sub);
        f.instruction(&Instruction::GlobalSet(self.count));
    }

    /// Traps when the count is below zero.
    fn check(&self, f: &mut wasm_encoder::Function) {
        f.instruction(&Instruction::GlobalGet(self.count));
        f.instruction(&Instruction::I64Const(0));
        f.instruction(&Instruction::I64LtS);
        f.instruction(&Instruction::If(BlockType::Empty));
        f.instruction(&Instruction::Unreachable);
        f.instruction(&Instruction::End);
    }
}

impl Reencode for Writer {
    type Error = String;

    fn parse_global_section(
        &mut self,
        globals: &mut GlobalSection,
        section: wasmparser::GlobalSectionReader<'_>,
    ) -> Result<(), reencode::Error<String>> {
        utils::parse_global_section(self, globals, section)?;
        self.add_global(globals);
        Ok(())
    }

    fn parse_export_section(
        &mut self,
        exports: &mut ExportSection,
        section: wasmparser::ExportSectionReader<'_>,
    ) -> Result<(), reencode::Error<String>> {
        for export in section.clone() {
            if export?.name == FUEL_EXPORT {
                return Err(reencode::Error::UserError(format!(
                    "exports {FUEL_EXPORT}, a name the game keeps for itself"
                )));
            }
        }
        utils::parse_export_section(self, exports, section)?;
        self.add_export(exports);
        Ok(())
    }

    /// A module without a section of globals or of exports gets one, in its place.
    fn intersperse_section_hook(
        &mut self,
        module: &mut Module,
        _after: Option<SectionId>,
        before: Option<SectionId>,
    ) -> Result<(), reencode::Error<String>> {
        let past = before.is_none_or(after_globals);
        if past && !self.global_written {
            let mut globals = GlobalSection::new();
            self.add_global(&mut globals);
            module.section(&globals);
        }
        let past_exports = before.is_none_or(|id| after_globals(id) && id != SectionId::Export);
        if past_exports && !self.export_written {
            let mut exports = ExportSection::new();
            self.add_export(&mut exports);
            module.section(&exports);
        }
        Ok(())
    }

    fn parse_function_body(
        &mut self,
        code: &mut CodeSection,
        func: FunctionBody<'_>,
    ) -> Result<(), reencode::Error<String>> {
        let mut reader = func.get_operators_reader()?;
        let mut ops = Vec::new();
        while !reader.eof() {
            ops.push(reader.read()?);
        }
        let params =
            self.params.get(self.function).copied().ok_or_else(|| {
                reencode::Error::UserError("has more bodies than functions".into())
            })?;
        self.function += 1;
        // A local of its own for the units of a bulk instruction, after the function's own.
        let mut locals = Vec::new();
        let mut declared = 0u32;
        for pair in func.get_locals_reader()? {
            let (count, ty) = pair?;
            declared = declared.saturating_add(count);
            locals.push((count, self.val_type(ty)?));
        }
        let scratch = params.saturating_add(declared);
        if ops.iter().any(charges_its_units) {
            locals.push((1, ValType::I32));
        }
        let mut f = wasm_encoder::Function::new(locals);
        // The function's start is looked at, as every loop's head is.
        let mut look = true;
        let mut at = 0;
        while at < ops.len() {
            let last = ops[at..]
                .iter()
                .position(ends_a_piece)
                .map_or(ops.len() - 1, |n| at + n);
            let piece = &ops[at..=last];
            let mut cost: i64 = piece.iter().map(instruction_cost).sum();
            if at == 0 {
                cost += FUNCTION_COST;
            }
            if cost > 0 {
                self.charge(&mut f, cost);
            }
            if look {
                self.check(&mut f);
            }
            for op in piece {
                let units = charges_its_units(op);
                if units {
                    f.instruction(&Instruction::LocalTee(scratch));
                }
                f.instruction(&self.instruction(op.clone())?);
                if units {
                    self.charge_units(&mut f, scratch);
                }
            }
            look = matches!(ops[last], Operator::Loop { .. });
            at = last + 1;
        }
        code.function(&f);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::module_check::check;

    fn instrumented(text: &str) -> Vec<u8> {
        let module = wat::parse_str(text).unwrap();
        let shape = check(&module).unwrap();
        instrument(&module, &shape).unwrap()
    }

    fn exports(module: &[u8]) -> Vec<(String, wasmparser::ExternalKind, u32)> {
        let mut found = Vec::new();
        for payload in wasmparser::Parser::new(0).parse_all(module) {
            if let wasmparser::Payload::ExportSection(section) = payload.unwrap() {
                for export in section {
                    let export = export.unwrap();
                    found.push((export.name.to_owned(), export.kind, export.index));
                }
            }
        }
        found
    }

    #[test]
    fn the_count_is_a_new_global_after_the_modules_own_and_exported() {
        let module = instrumented(
            r#"(module
                (import "m" "g" (global i32))
                (global (mut i32) (i32.const 0))
                (memory (export "memory") 1)
                (func (export "f") (result i32) i32.const 1))"#,
        );
        Validator::new_with_features(features())
            .validate_all(&module)
            .unwrap();
        let exports = exports(&module);
        assert!(exports.contains(&(FUEL_EXPORT.to_owned(), wasmparser::ExternalKind::Global, 2)));
        assert!(exports.iter().any(|(name, ..)| name == "memory"));
    }

    #[test]
    fn a_module_without_globals_or_exports_gets_them() {
        let module = instrumented("(module (func (loop br 0)))");
        Validator::new_with_features(features())
            .validate_all(&module)
            .unwrap();
        assert_eq!(
            exports(&module),
            [(FUEL_EXPORT.to_owned(), wasmparser::ExternalKind::Global, 0)]
        );
    }

    #[test]
    fn a_module_that_exports_the_counts_name_is_refused() {
        let module = wat::parse_str(format!(
            "(module (global (export \"{FUEL_EXPORT}\") i32 (i32.const 0)))"
        ))
        .unwrap();
        let why = instrument(&module, &check(&module).unwrap()).unwrap_err();
        assert!(why.contains("keeps for itself"), "{why}");
    }

    #[test]
    fn a_feature_the_game_does_not_take_is_refused_by_name() {
        let module = wat::parse_str("(module (func (drop (v128.const i64x2 0 0))))").unwrap();
        let why = instrument(&module, &check(&module).unwrap()).unwrap_err();
        assert!(why.contains("not enabled"), "{why}");
    }

    #[test]
    fn every_piece_is_charged_once_and_loops_and_functions_are_looked_at() {
        // One function: two pieces before the loop, the loop's body (ended by br_if), and the end.
        let module = instrumented(
            r#"(module (func (param i32)
                local.get 0
                drop
                loop
                  local.get 0
                  i32.const 1
                  i32.sub
                  local.tee 0
                  br_if 0
                end))"#,
        );
        let mut charges = Vec::new();
        let mut looks = 0;
        for payload in wasmparser::Parser::new(0).parse_all(&module) {
            if let wasmparser::Payload::CodeSectionEntry(body) = payload.unwrap() {
                let ops: Vec<Operator<'_>> = body
                    .get_operators_reader()
                    .unwrap()
                    .into_iter()
                    .map(Result::unwrap)
                    .collect();
                for window in ops.windows(3) {
                    if let [
                        Operator::GlobalGet { .. },
                        Operator::I64Const { value },
                        Operator::I64Sub,
                    ] = window
                    {
                        charges.push(*value);
                    }
                    if let [
                        Operator::GlobalGet { .. },
                        Operator::I64Const { value: 0 },
                        Operator::I64LtS,
                    ] = window
                    {
                        looks += 1;
                    }
                }
            }
        }
        // The function's run and local.get (drop and loop are free); the loop's body: four and
        // br_if.
        assert_eq!(charges, [FUNCTION_COST + 1, 5]);
        assert_eq!(looks, 2, "the function's start and the loop's head");
    }

    #[test]
    fn a_bulk_instruction_is_charged_its_units_through_a_local_of_its_own() {
        let module = instrumented(
            r#"(module (memory 1) (func (param i32) (local i64)
                (memory.fill (i32.const 0) (i32.const 0) (local.get 0))))"#,
        );
        for payload in wasmparser::Parser::new(0).parse_all(&module) {
            if let wasmparser::Payload::CodeSectionEntry(body) = payload.unwrap() {
                let locals: Vec<(u32, wasmparser::ValType)> = body
                    .get_locals_reader()
                    .unwrap()
                    .into_iter()
                    .map(Result::unwrap)
                    .collect();
                assert_eq!(
                    locals,
                    [(1, wasmparser::ValType::I64), (1, wasmparser::ValType::I32)]
                );
                let ops: Vec<Operator<'_>> = body
                    .get_operators_reader()
                    .unwrap()
                    .into_iter()
                    .map(Result::unwrap)
                    .collect();
                // The parameter and the i64 come first: the new local is the third.
                let at = ops
                    .iter()
                    .position(|op| matches!(op, Operator::LocalTee { local_index: 2 }))
                    .expect("the units kept");
                assert!(matches!(ops[at + 1], Operator::MemoryFill { .. }));
                assert!(matches!(ops[at + 3], Operator::LocalGet { local_index: 2 }));
            }
        }
    }
}
