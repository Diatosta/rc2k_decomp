#![no_main]

use rc2k_core::programs::course::CourseContext;
use rc2k_core::programs::output::{ResultContext, decode_course_result};

// Any bytes a course builder returns decode into a result inside every limit or are refused.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let context = ResultContext {
        course: CourseContext::GAME,
        sky_slots: 8,
    };
    if let Ok(result) = decode_course_result(data, &context) {
        let routes = result
            .summary
            .checks_forward
            .min(result.summary.checks_backward);
        assert!(
            result
                .sections
                .iter()
                .all(|s| s.first <= s.last && (s.last as usize) < routes)
        );
        assert!(
            result
                .sections
                .iter()
                .all(|s| (s.bank as usize) < result.banks.len())
        );
        assert!(
            result
                .places
                .iter()
                .all(|p| (p.checkpoint as usize) < routes)
        );
        assert!(result.banks.iter().all(|b| b.sky_slot < 8));
    }
});
