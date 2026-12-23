#![no_main]

use rc2k_core::programs::editor::registration::decode_modes;
use rc2k_program::editor::mode::ModeSpec;
use rc2k_program::limits::*;
use rc2k_program::wire::{Out, Rec};

// Any bytes a program returns from its start-up are refused or give editor modes inside the limits
// that write and read back as themselves.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Ok(modes) = decode_modes(data, "m") else {
        return;
    };
    assert!(modes.len() <= MAX_EDITOR_MODES);
    for mode in &modes {
        assert!(mode.id.starts_with("m:"));
        assert!(mode.documents.len() <= MAX_EDITOR_DOCUMENTS);
        assert!(mode.kinds.len() <= MAX_EDITOR_KINDS);
        assert!(mode.tools.len() <= MAX_EDITOR_TOOLS);
        assert!(mode.commands.len() <= MAX_EDITOR_COMMANDS);
        assert!(mode.panels.len() <= MAX_EDITOR_PANELS);
        assert!(mode.overlays.len() <= MAX_EDITOR_OVERLAYS);
        assert!(
            mode.kinds
                .iter()
                .all(|k| k.fields.len() <= MAX_EDITOR_FIELDS)
        );
        let mut out = Out::new(1);
        mode.write(&mut out);
        let bytes = out.finish().unwrap();
        let again = ModeSpec::read(&mut Rec::open(&bytes).unwrap().fields);
        assert_eq!(again.as_ref(), Some(mode));
    }
});
