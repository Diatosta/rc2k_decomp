#![no_main]

// The text files of a mod (its manifest, rallies, stages, sections, added assets, cars, records, a
// stage's edit list and lines file) and the editor's own beside them (wall presets, texture sets,
// saved settings) as an author may write them: whatever the text, each parser
// gives a value or a reason and does not panic or run long.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    use rc2k_core::mods::added::Added;
    use rc2k_core::mods::id::ModId;
    use rc2k_core::mods::manifest::Manifest;
    use rc2k_core::mods::rally::Rally;
    use rc2k_core::mods::rally_records::RecordsFile;
    use rc2k_core::mods::sections::SectionsDef;
    use rc2k_core::mods::stage::StageDef;
    use rc2k_core::stage_edit::edits::EditList;
    use rc2k_core::stage_edit::lines_file;
    use rc2k_core::stage_edit::references::References;
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let id = ModId::new("fuzz").unwrap();
    let _ = Manifest::parse(text);
    let _ = Rally::parse(&id, "r", text);
    let _ = StageDef::parse(&id, "s", text);
    let _ = SectionsDef::parse("s", text);
    let _ = Added::parse(&id, text, &["models/a.ro3", "pictures/a.pcx"]);
    let _ = RecordsFile::parse(text);
    let _ = EditList::parse(text);
    let _ = References::parse(text);
    let _ = lines_file::read(text, &Default::default());
    let _ = rc2k_core::stage_edit::wall_preset::PresetFile::parse(text);
    let _ = rc2k_core::stage_edit::road_preset::RoadPresetFile::parse(text);
    let _ = rc2k_core::stage_edit::mod_presets::ModPresets::parse(text);
    let _ = rc2k_core::stage_edit::texture_sets::TextureSets::parse(text);
    let _ = rc2k_core::race::car_def::CarPatch::parse("01", text);
    let _ = rc2k_core::race::car_def::CarFile::parse("01", text);
    let _ = rc2k_core::race::car_def::NewCar::parse("fast", text);
    let _ = rc2k_core::mods::setting_values::Saved::parse(text);
    let _ = rc2k_core::programs::hud::options::Saved::parse(text);
});
