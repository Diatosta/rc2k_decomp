#![no_main]

use rc2k_core::programs::interface::page::decode_page;
use rc2k_program::limits::{MAX_LIST_ITEMS, MAX_PAGE_WIDGETS};
use rc2k_program::page::Widget;

// Any bytes a program returns for a page are refused or give a page inside the limits.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(page) = decode_page(data) {
        assert!(page.widgets.len() <= MAX_PAGE_WIDGETS);
        let items: usize = page
            .widgets
            .iter()
            .map(|w| if let Widget::List(l) = w { l.len() } else { 0 })
            .sum();
        assert!(items <= MAX_LIST_ITEMS);
        for w in &page.widgets {
            if let Widget::Choice { options, selected, .. } = w {
                assert!((*selected as usize) < options.len());
            }
        }
    }
});
