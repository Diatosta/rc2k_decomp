#![no_main]

use rc2k_core::programs::course::{CourseContext, validate_course};

// Any bytes a program returns as a course pass or are refused; the check never panics, and what
// passes has routes inside the limit.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(summary) = validate_course(data, &CourseContext::GAME) {
        assert!(summary.checks_forward <= CourseContext::GAME.most_checks);
        assert!(summary.checks_backward <= CourseContext::GAME.most_checks);
        assert!(summary.faces > 0);
    }
    let tight = CourseContext {
        most_bytes: 4096,
        most_checks: 3,
        object_kinds: 2,
        ..CourseContext::GAME
    };
    let _ = validate_course(data, &tight);
});
