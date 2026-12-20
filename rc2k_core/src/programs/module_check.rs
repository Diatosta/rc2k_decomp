//! The bounds a module's sections are held to before an engine compiles it, for an engine that
//! has none of its own (the compiled one): the same bounds the interpreter applies while it reads
//! a module, so that a module either engine takes the other takes too.
//!
//! A section's count is bounded, not the module's total (imports are bounded by the API, which
//! gives only its own functions); a function type's parameters and results; the average size of a
//! function's code once the code is large (many tiny functions cost an engine far more than their
//! bytes); and there is no start function (a module runs nothing before the game calls it).

use wasmparser::{CompositeInnerType, Parser, Payload, TypeRef};

/// The most globals a module may define.
pub const MAX_GLOBALS: u32 = 1000;
/// The most functions a module may define.
pub const MAX_FUNCTIONS: u32 = 10_000;
/// The most tables a module may define.
pub const MAX_TABLES: u32 = 100;
/// The most memories a module may define.
pub const MAX_MEMORIES: u32 = 1;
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

/// What a module's sections declare that matters to the game beyond the bounds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    /// The functions the module imports (they are numbered before its own).
    pub imported_functions: u32,
    /// The globals the module imports (they are numbered before its own).
    pub imported_globals: u32,
    /// The globals the module defines.
    pub globals: u32,
    /// The parameters of each function the module defines, in their order (their first locals).
    pub params: Vec<u32>,
}

/// Why a module is refused: what it has too many or too much of, or a part that cannot be read.
pub fn check(bytes: &[u8]) -> Result<Shape, String> {
    let mut shape = Shape::default();
    // The parameters of each type, by its index (types that are not functions' have none).
    let mut type_params: Vec<u32> = Vec::new();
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
                            type_params.push(0);
                            continue;
                        };
                        type_params.push(u32::try_from(func.params().len()).unwrap_or(u32::MAX));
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
            Payload::ImportSection(section) => {
                for import in section.into_imports() {
                    match import.map_err(|e| e.to_string())?.ty {
                        TypeRef::Func(_) | TypeRef::FuncExact(_) => {
                            shape.imported_functions += 1;
                        }
                        TypeRef::Global(_) => shape.imported_globals += 1,
                        _ => {}
                    }
                }
                None
            }
            Payload::FunctionSection(section) => {
                let problem = over("functions", section.count(), MAX_FUNCTIONS);
                if problem.is_none() {
                    for ty in section {
                        let ty = ty.map_err(|e| e.to_string())?;
                        let params = type_params
                            .get(ty as usize)
                            .ok_or_else(|| format!("names the type {ty}, which it does not have"))?;
                        shape.params.push(*params);
                    }
                }
                problem
            }
            Payload::TableSection(section) => over("tables", section.count(), MAX_TABLES),
            Payload::MemorySection(section) => over("memories", section.count(), MAX_MEMORIES),
            Payload::GlobalSection(section) => {
                shape.globals = section.count();
                over("globals", section.count(), MAX_GLOBALS)
            }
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
    Ok(shape)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module(text: &str) -> Vec<u8> {
        wat::parse_str(text).unwrap()
    }

    #[test]
    fn a_plain_module_is_taken_with_its_imports_and_globals_counted() {
        let shape = check(&module(
            r#"(module
                (import "rc2k" "log" (func (param i32 i32 i32) (result i32)))
                (global (mut i32) (i32.const 0))
                (global i64 (i64.const 1))
                (memory (export "memory") 1)
                (func (export "f") (result i32) i32.const 7))"#,
        ))
        .unwrap();
        assert_eq!(
            shape,
            Shape {
                imported_functions: 1,
                imported_globals: 0,
                globals: 2,
                params: vec![0],
            }
        );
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
    fn bytes_that_are_no_module_are_refused() {
        assert!(check(b"not a module").is_err());
    }
}
