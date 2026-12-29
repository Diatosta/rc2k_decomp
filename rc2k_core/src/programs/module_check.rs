//! The bounds a module's sections are held to before an engine compiles it, for an engine that
//! has none of its own (the compiled one): the same bounds the interpreter applies while it reads
//! a module, so that a module either engine takes the other takes too.
//!
//! A section's count is bounded, not the module's total (imports are bounded by the API, which
//! gives only its own functions); a function type's parameters and results; the average size of a
//! function's code once the code is large (many tiny functions cost an engine far more than their
//! bytes); and there is no start function (a module runs nothing before the game calls it).
//! The engine is told the game's feature set ([`features`]).

use wasmparser::{CompositeInnerType, Parser, Payload, WasmFeatures};

/// The WebAssembly the game runs: version 2.0 of the specification without SIMD (the core
/// language with mutable globals, sign extension, saturating float-to-int conversion, multi-value,
/// bulk memory and reference types), the set the interpreter takes. A module using anything else
/// is refused when it is read.
pub fn features() -> WasmFeatures {
    WasmFeatures::WASM2.difference(WasmFeatures::SIMD)
}

/// The most globals a module may define.
pub const MAX_GLOBALS: u32 = 1000;
/// The most functions, tables and memories a module may define: the allowances' own, which the
/// engines hold a module to as well.
const MAX_FUNCTIONS: u32 = super::limits::MAX_FUNCTIONS;
const MAX_TABLES: u32 = super::limits::MAX_TABLES as u32;
const MAX_MEMORIES: u32 = super::limits::MAX_MEMORIES as u32;
/// The most element segments a module may have.
pub const MAX_ELEMENT_SEGMENTS: u32 = 1000;
/// The most data segments a module may have (or announce in its data count).
pub const MAX_DATA_SEGMENTS: u32 = 1000;
/// The most parameters a function type may have.
pub const MAX_PARAMS: usize = 32;
/// The most results a function type may have.
pub const MAX_RESULTS: usize = 32;
/// The code section's size from which its average bytes per function are held to
/// [`MIN_AVERAGE_FUNCTION_BYTES`].
pub const AVERAGE_CHECKED_FROM_BYTES: u32 = 1000;
/// The fewest bytes a function's code may average, once the code is large.
pub const MIN_AVERAGE_FUNCTION_BYTES: u32 = 40;

/// Why a module is refused: what it has too many or too much of, or a part that cannot be read.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    let over = |what: &str, count: u32, most: u32| {
        (count > most).then(|| format!("has {count} {what}, more than the {most} a module may"))
    };
    for payload in Parser::new(0).parse_all(bytes) {
        let payload = payload.map_err(|e| e.to_string())?;
        let problem = match payload {
            Payload::TypeSection(section) => {
                for group in section {
                    for ty in group.map_err(|e| e.to_string())?.into_types() {
                        // Other kinds of types (the GC proposal's) are refused by the engine.
                        let CompositeInnerType::Func(func) = &ty.composite_type.inner else {
                            continue;
                        };
                        if func.params().len() > MAX_PARAMS {
                            return Err(format!(
                                "has a function type of {} parameters, more than the {MAX_PARAMS} a module may",
                                func.params().len()
                            ));
                        }
                        if func.results().len() > MAX_RESULTS {
                            return Err(format!(
                                "has a function type of {} results, more than the {MAX_RESULTS} a module may",
                                func.results().len()
                            ));
                        }
                    }
                }
                None
            }
            Payload::FunctionSection(section) => over("functions", section.count(), MAX_FUNCTIONS),
            Payload::TableSection(section) => over("tables", section.count(), MAX_TABLES),
            Payload::MemorySection(section) => over("memories", section.count(), MAX_MEMORIES),
            Payload::GlobalSection(section) => over("globals", section.count(), MAX_GLOBALS),
            Payload::ElementSection(section) => {
                over("element segments", section.count(), MAX_ELEMENT_SEGMENTS)
            }
            Payload::DataCountSection { count, .. } => {
                over("data segments", count, MAX_DATA_SEGMENTS)
            }
            Payload::DataSection(section) => {
                over("data segments", section.count(), MAX_DATA_SEGMENTS)
            }
            Payload::StartSection { .. } => {
                Some("has a start function, which the game does not run".to_owned())
            }
            Payload::CodeSectionStart { count, size, .. } => over("functions", count, MAX_FUNCTIONS)
                .or_else(|| {
                    let average = size.checked_div(count)?;
                    (size >= AVERAGE_CHECKED_FROM_BYTES && average < MIN_AVERAGE_FUNCTION_BYTES)
                        .then(|| {
                            format!(
                                "has functions of {average} bytes on average, fewer than the {MIN_AVERAGE_FUNCTION_BYTES} a module may"
                            )
                        })
                }),
            // The other sections, and the functions' bodies (the engine reads those).
            _ => None,
        };
        if let Some(problem) = problem {
            return Err(problem);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module(text: &str) -> Vec<u8> {
        wat::parse_str(text).unwrap()
    }

    #[test]
    fn a_plain_module_is_taken() {
        check(&module(
            r#"(module
                (import "rc2k" "log" (func (param i32 i32 i32) (result i32)))
                (global (mut i32) (i32.const 0))
                (global i64 (i64.const 1))
                (memory (export "memory") 1)
                (func (export "f") (result i32) i32.const 7))"#,
        ))
        .unwrap();
    }

    /// One table more than the allowance, which is the one the engines hold a module to.
    #[test]
    fn more_tables_than_the_engines_take_are_refused() {
        let tables = "(table 1 funcref)".repeat(crate::programs::limits::MAX_TABLES + 1);
        let why = check(&module(&format!("(module {tables})"))).unwrap_err();
        assert!(why.contains("tables"), "{why}");
        let tables = "(table 1 funcref)".repeat(crate::programs::limits::MAX_TABLES);
        check(&module(&format!("(module {tables})"))).unwrap();
    }

    #[test]
    fn a_start_function_is_refused() {
        let why = check(&module("(module (func $s) (start $s))")).unwrap_err();
        assert!(why.contains("start function"), "{why}");
    }

    #[test]
    fn a_type_of_too_many_parameters_is_refused() {
        let params = "i32 ".repeat(MAX_PARAMS + 1);
        let why = check(&module(&format!("(module (type (func (param {params}))))"))).unwrap_err();
        assert!(why.contains("parameters"), "{why}");
        let params = "i32 ".repeat(MAX_PARAMS);
        check(&module(&format!("(module (type (func (param {params}))))"))).unwrap();
    }

    #[test]
    fn too_many_globals_are_refused() {
        let globals = "(global i32 (i32.const 0))".repeat(MAX_GLOBALS as usize + 1);
        let why = check(&module(&format!("(module {globals})"))).unwrap_err();
        assert!(why.contains("1001 globals"), "{why}");
    }

    #[test]
    fn a_large_code_of_tiny_functions_is_refused() {
        // Each `(func)` is a few bytes: past the size the average is looked at, it is too small.
        let funcs = "(func)".repeat(AVERAGE_CHECKED_FROM_BYTES as usize);
        let why = check(&module(&format!("(module {funcs})"))).unwrap_err();
        assert!(why.contains("on average"), "{why}");
        // Below that size they are taken.
        check(&module("(module (func) (func))")).unwrap();
    }

    #[test]
    fn a_feature_outside_the_games_set_is_refused_by_name() {
        let simd = module("(module (func (drop (v128.const i64x2 0 0))))");
        let why = wasmparser::Validator::new_with_features(features())
            .validate_all(&simd)
            .err()
            .expect("refused")
            .to_string();
        assert!(why.contains("SIMD"), "{why}");
        let plain = module("(module (func (drop (i32.const 0))))");
        assert!(
            wasmparser::Validator::new_with_features(features())
                .validate_all(&plain)
                .is_ok()
        );
    }

    #[test]
    fn bytes_that_are_no_module_are_refused() {
        assert!(check(b"not a module").is_err());
    }
}
