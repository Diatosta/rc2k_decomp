//! The connected rally's editor document against the joins file: for each of the game's twelve
//! rally targets, a document of entries of all the kinds gives, through the builder (the first
//! phase and the second), the bytes the builder gives when the same entries are the joins file's
//! tables, and the editor's way of the second phase (the numbers kept) is the same course. Needs a
//! game install, so the tests are ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install RC2K_JOINS=joins.toml \
//! cargo test --release --lib connected_joins_golden -- --ignored --nocapture
//! ```

use crate::programs::course_build;
use crate::programs::game_files::GameFiles;
use crate::programs::runtime::Limits;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::programs::output::{
    EditorInput, EntryInput, StageInput, course_builder_input, course_builder_input_for,
    course_builder_plan_input,
};
use rc2k_joined::Direction;
use rc2k_joined::course::CourseImage;
use rc2k_joined::doc_entries::{self, DocEntry};
use rc2k_joined::inspect::face_corners;
use rc2k_joined::join_doc::Entry;
use rc2k_joined::join_edit::{
    ANY_KIND, AnchorText, CornerLightText, CornerRefText, CornerText, FaceKey, FaceRef,
    FacesOverText, FacesSwitchesText, FacesTextureText, MergeAt, MergeText, QuadText, TextureText,
    key_of,
};
use rc2k_joined::joins::{GroundText, LightText, ObjectText, RunText, SideText, TreeWallText};
use rc2k_joined::program::{self, Finish, JOINS_FILE, ReadError, Request, Source};
use rc2k_program::block::Block;
use rc2k_program::editor::build_in::RacePlan;
use rc2k_program::tags::course_builder as tag;
use std::collections::HashMap;
use std::time::Instant;

/// The game's files, the mod's joins text and the mod's documents.
struct Mod {
    joins: Vec<u8>,
    docs: HashMap<String, Vec<u8>>,
}

impl Files for Mod {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        if key == JOINS_FILE {
            return Ok(self.joins.clone());
        }
        if let Some(name) = key
            .strip_prefix("programs/joins/")
            .and_then(|k| k.strip_suffix(".toml"))
        {
            return self.docs.get(name).cloned().ok_or(FileError::NotFound);
        }
        GameFiles.load(key, most)
    }
}

impl Source for Mod {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        self.load(key, MAX_FILE_BYTES).map_err(|e| match e {
            FileError::NotFound => ReadError::NotFound,
            FileError::TooBig => ReadError::Failed("too large".into()),
            FileError::Failed(why) => ReadError::Failed(why),
        })
    }

    fn progress(&mut self, _done: u32, _total: u32) -> Result<(), String> {
        Ok(())
    }
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

fn name_of(key: FaceKey) -> FaceRef {
    FaceRef::of(&key)
}

/// The entries that shape the build: one of each of the four kinds, at the rally's first join.
fn before_entries(places: &[u32]) -> Vec<DocEntry> {
    let (a, b) = (places[0], places[1]);
    let e = |entry| DocEntry {
        join: a,
        to: None,
        entry,
    };
    vec![
        e(Entry::Run(RunText {
            stage: a,
            side: SideText::Left,
            from: 12.0,
            to: 40.0,
            height: Some(3.0),
            distance: Some(8.0),
            picture: Some(rc2k_joined::joins::PictureText::Named("wall".into())),
        })),
        e(Entry::Ground(GroundText {
            stage: a,
            side: SideText::Right,
            from: 10.0,
            to: 60.0,
            widen: 4.0,
            lower: 1.5,
        })),
        e(Entry::TreeWall(TreeWallText {
            stage: b,
            side: SideText::Right,
            from: 0.0,
            to: 80.0,
            action: "drop".into(),
            part: Some("wall".into()),
            distance: None,
        })),
        e(Entry::Light(LightText {
            stage: a,
            side: SideText::Left,
            from: 0.0,
            to: 40.0,
            value: 90,
        })),
    ]
}

/// An object put on the ground of `image` (a course built from the same stages): standing on the
/// last face that has ground under its middle.
fn object_entry(image: &CourseImage, join: u32) -> DocEntry {
    // A face from the end of the course: the document's way stands the object on the course the first
    // phase built, the joins file's on the course its edits have changed, so the ground must be one
    // no entry of the first join's edits (the course's start) takes away.
    let among: Vec<usize> = (0..image.faces.len()).collect();
    let at = image
        .faces
        .iter()
        .rev()
        .filter(|f| rc2k_joined::course::is_ground(f))
        .find_map(|face| {
            let corners = face_corners(image, face);
            let n = corners.len() as f64;
            let middle: [f64; 3] =
                std::array::from_fn(|k| corners.iter().map(|c| c[k]).sum::<f64>() / n);
            let above = [middle[0], middle[1] + 0.5, middle[2]];
            rc2k_joined::inspect::ground_under(image, &among, above, None).map(|_| above)
        })
        .expect("a course with ground");
    DocEntry {
        join,
        to: None,
        entry: Entry::Object(ObjectText {
            kind: 88,
            // A document keeps a place in whole millimetres: the joins text gets the same.
            at: at.map(|v| (v * 1000.0).round() / 1000.0),
            turn: 30.0,
            record: None,
            skins: vec![[18, 311]],
            pictures: vec![129],
        }),
    }
}

/// The entries that change the finished course, naming faces of `image` (the first phase's course):
/// made faces and stage faces of the first join.
fn after_entries(
    image: &CourseImage,
    frame: &rc2k_joined::join_frame::RouteFrame,
    textures: &[u32],
    resolves: &mut dyn FnMut(&FaceRef) -> bool,
) -> Vec<DocEntry> {
    let mut stage_faces = Vec::new();
    let mut pieces = Vec::new();
    let mut piece_faces = Vec::new();
    let mut centres = Vec::new();
    for n in 0..image.faces.len() {
        let Some((key, join)) = key_of(image, frame, n) else {
            continue;
        };
        if join != 0 || image.faces[n][0] >= 4 {
            continue;
        }
        let name = name_of(key);
        // A made face far off a bend is not found again from its name: left out, as is a
        // triangle (the entries name its corner 3).
        if matches!(key, FaceKey::Piece { .. })
            && (face_corners(image, &image.faces[n]).len() < 4 || !resolves(&name))
        {
            continue;
        }
        match key {
            FaceKey::Stage { .. } => stage_faces.push(name),
            FaceKey::Piece { .. } => {
                pieces.push(name);
                piece_faces.push(n);
                centres.push(centre_name(image, n));
            }
            FaceKey::Centre { .. } => {}
        }
        if stage_faces.len() >= 4 && pieces.len() >= 12 {
            break;
        }
    }
    assert!(
        stage_faces.len() >= 2 && pieces.len() >= 8,
        "the first join has {} stage faces and {} made faces",
        stage_faces.len(),
        pieces.len()
    );
    // The faces' names are those of the first join: its first stage is the entries' join.
    let join = frame_first_stage(frame);
    let e = |entry| DocEntry {
        join,
        to: None,
        entry,
    };
    // The first merge's corners of pieces 3, 4 and 5: corners 0, 1 and 2, or (where the builder made
    // those at one place, so the merge would move nothing and be left out) the next corners round.
    let place_of = |i: usize, k: usize| face_corners(image, &image.faces[piece_faces[i]])[k];
    let first_corners = (0..4)
        .map(|r| [r, (r + 1) % 4, (r + 2) % 4])
        .find(|ks| {
            let at = [place_of(3, ks[0]), place_of(4, ks[1]), place_of(5, ks[2])];
            at.iter().any(|p| *p != at[0])
        })
        .expect("the first join's made faces have corners at more than one place");
    let corner = |face: &FaceRef, corner| CornerRefText {
        face: face.clone(),
        corner,
        place: None,
    };
    vec![
        e(Entry::Hide(pieces[0].clone())),
        e(Entry::Corner(CornerText {
            face: pieces[1].clone(),
            corner: 1,
            by: [0.25, 0.5, -0.125],
            turn: None,
        })),
        e(Entry::Texture(TextureText {
            face: centres[2].clone(),
            from: any_picture(&stage_faces[0]),
        })),
        e(Entry::Merge(MergeText {
            corners: (3..6)
                .zip(first_corners)
                .map(|(i, k)| corner(&pieces[i], k))
                .collect(),
            place: MergeAt::Middle,
        })),
        e(Entry::Merge(MergeText {
            corners: vec![corner(&pieces[6], 3), corner(&stage_faces[1], 0)],
            place: MergeAt::Last,
        })),
        e(Entry::Quad(QuadText {
            like: pieces[7].clone(),
            flip: false,
            shape: None,
            corner: [(&pieces[8], 0usize), (&pieces[9], 1), (&pieces[10], 2)]
                .iter()
                .map(|&(f, c)| AnchorText {
                    face: f.clone(),
                    corner: c,
                    by: [0.0, 0.25, 0.0],
                })
                .collect(),
        })),
        // Faces no other entry changes (a changed picture or place changes the name a face is found by).
        e(Entry::CornerLight(CornerLightText {
            corners: vec![corner(&pieces[7], 0), corner(&pieces[8], 1)],
            to: Some(77),
            step: None,
            runs: Vec::new(),
        })),
        e(Entry::CornerLight(CornerLightText {
            corners: vec![corner(&pieces[7], 3), corner(&stage_faces[0], 3)],
            to: None,
            step: Some(-35),
            runs: Vec::new(),
        })),
        // Stage faces, which a changed picture does not rename: a texture of the course's table
        // (named by its kind) and switch bits on two of them.
        e(Entry::FacesTexture(FacesTextureText {
            faces: vec![any_picture(&stage_faces[0]), any_picture(&stage_faces[1])],
            texture: *textures.get(2).expect("the course's table has textures"),
            first_only: false,
            order: None,
            second_order: None,
            record: None,
            runs: Vec::new(),
        })),
        // The picture over a stage face's own, and its opacity at corners of other faces.
        e(Entry::FacesOver(FacesOverText {
            faces: vec![any_picture(&stage_faces[2])],
            texture: Some(*textures.get(3).expect("the course's table has textures")),
            runs: Vec::new(),
        })),
        e(Entry::CornerOpacity(CornerLightText {
            corners: vec![corner(&stage_faces[3], 1), corner(&stage_faces[3], 2)],
            to: Some(120),
            step: None,
            runs: Vec::new(),
        })),
        // Lamp light given to corners of a stage's face.
        e(Entry::CornerLamp(CornerLightText {
            corners: vec![corner(&stage_faces[3], 0)],
            to: Some(150),
            step: None,
            runs: Vec::new(),
        })),
        e(Entry::FacesSwitches(FacesSwitchesText {
            faces: vec![any_picture(&stage_faces[1])],
            set: 0xC00,
            clear: 0x80,
            runs: Vec::new(),
        })),
    ]
}

/// The kinds of the entries of the texture table the first phase made.
fn table_kinds(first: &[u8]) -> Vec<u32> {
    let block = Block::parse(first).unwrap();
    rc2k_program::built::Parts::read(&block)
        .unwrap()
        .textures
        .unwrap_or_default()
        .iter()
        .map(|t| t.kind)
        .collect()
}

/// A made face named by where its centre is.
fn centre_name(image: &CourseImage, n: usize) -> FaceRef {
    let c = face_corners(image, &image.faces[n]);
    let mean =
        |k: usize| (c.iter().map(|p| p[k]).sum::<f64>() / c.len() as f64 * 100.0).round() / 100.0;
    name_of(FaceKey::Centre {
        at: [mean(0), mean(1), mean(2)],
        kind: rc2k_joined::course::texture_of(&image.faces[n]),
    })
}

/// A stage face named without its picture.
fn any_picture(face: &FaceRef) -> FaceRef {
    FaceRef {
        kind: ANY_KIND,
        ..face.clone()
    }
}

fn frame_first_stage(frame: &rc2k_joined::join_frame::RouteFrame) -> u32 {
    frame.joins().next().expect("the frame has a first join")[0]
}

fn course_of(output: &[u8]) -> Vec<u8> {
    Block::parse(output)
        .unwrap()
        .required(tag::OUT_COURSE)
        .unwrap()
        .to_vec()
}

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL) and a joins file (RC2K_JOINS)"]
fn a_document_gives_the_bytes_the_joins_text_gives() {
    let _lock = crate::test_support::test_lock();
    let install = env("RC2K_GOLDEN_INSTALL");
    let joins = std::fs::read(env("RC2K_JOINS")).unwrap();
    let only: Option<String> = std::env::var("RC2K_TARGET").ok();
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let mut failures = Vec::new();
    for target in doc_entries::legacy_targets() {
        if only.as_ref().is_some_and(|o| *o != target) {
            continue;
        }
        let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
        let backward = direction == Direction::Backward;
        let request = Request::game(places.clone(), direction);
        // The first phase with the entries that shape the build, to name the faces the others change.
        let mut before_list = before_entries(&places);
        let mut native = Mod {
            joins: joins.clone(),
            docs: HashMap::new(),
        };
        // An object stands where the course built without it has ground; the course is then built with it.
        {
            let pre_text = doc_entries::joins_text(&before_list, &places, backward, |_| true);
            let pre = program::output(&program::build(&mut native, &request, &pre_text).unwrap())
                .unwrap();
            let (pre_image, _) = program::course_of(&mut native, &pre, &request).unwrap();
            before_list.push(object_entry(&pre_image, places[0]));
        }
        // The first phase is built with the entries that shape the build alone: the object is put by
        // the second phase, as the other entries of the finished course are.
        let before_text = doc_entries::joins_text(&before_list, &places, backward, |k| {
            !doc_entries::is_after_build(k)
        });
        let first =
            program::output(&program::build(&mut native, &request, &before_text).unwrap()).unwrap();
        let (image, frame) = program::course_of(&mut native, &first, &request).unwrap();
        let mut all = before_list;
        let mut resolves = |name: &FaceRef| {
            let one = vec![DocEntry {
                join: frame_first_stage(&frame),
                to: None,
                entry: Entry::Hide(name.clone()),
            }];
            let text = doc_entries::joins_text_numbered(&one, &[0], &places, backward, |_| true);
            // A name that finds no face leaves the entry out: the result lists it as skipped.
            program::second_numbered(&mut native, &first, &request, &text, Finish::Keep)
                .ok()
                .and_then(|out| {
                    let block = Block::parse(&out).ok()?;
                    rc2k_program::built::Parts::read(&block).ok()
                })
                .is_some_and(|parts| parts.skipped.is_empty())
        };
        all.extend(after_entries(
            &image,
            &frame,
            &table_kinds(&first),
            &mut resolves,
        ));
        // The object put by the document is then moved and turned by an entry that names it where it
        // stands, and a face a tool laid is added.
        let object_at = all.iter().find_map(|d| match &d.entry {
            Entry::Object(o) => Some(o.at),
            _ => None,
        });
        if let Some(at) = object_at {
            all.push(DocEntry {
                join: places[0],
                to: None,
                entry: Entry::Corner(CornerText {
                    face: FaceRef {
                        centre: Some(at),
                        kind: rc2k_joined::join_edit::OBJECT_KIND,
                        ..FaceRef::default()
                    },
                    corner: 0,
                    by: [1.0, 0.0, 0.5],
                    turn: Some(45.0),
                }),
            });
        }
        let table = table_kinds(&first);
        let mut record = format!("00{}", "00".repeat(63));
        record.replace_range(2..6, "8000");
        all.push(DocEntry {
            join: places[0],
            to: None,
            entry: Entry::Lay(rc2k_joined::join_edit::LayText {
                corner: vec![[10.0, 80.0, 10.0], [14.0, 80.0, 10.0], [14.0, 80.0, 14.0]],
                record,
                texture: table.get(1).copied().unwrap_or(0),
                over: 0,
            }),
        });
        // The document's way: the file is the game's text, the builder reads it.
        let text = doc_entries::document_text(&all).unwrap();
        assert_eq!(doc_entries::parse_document(&text).unwrap(), all);
        let stages: Vec<StageInput> = places
            .iter()
            .map(|&place| StageInput::game(place, backward))
            .collect();
        let input = course_builder_input(program::REVISION, &stages, &[]).unwrap();
        let mut by_document = Mod {
            joins: joins.clone(),
            docs: HashMap::from([(target.clone(), text.into_bytes())]),
        };
        let begun = Instant::now();
        let document = program::run(&mut by_document, &input).unwrap();
        let document_time = begun.elapsed();
        // The race's way in two phases (the plan, the first phase, the second): the same bytes.
        let by_phases = in_two_phases(&mut by_document, &stages);
        // The joins file's way: every entry a table of the joins file.
        let mut text = String::from_utf8(joins.clone()).unwrap();
        text.push('\n');
        text.push_str(&doc_entries::joins_text(&all, &places, backward, |_| true));
        let mut by_joins = Mod {
            joins: text.into_bytes(),
            docs: HashMap::new(),
        };
        let begun = Instant::now();
        let file = program::run(&mut by_joins, &input).unwrap();
        let file_time = begun.elapsed();
        // The second phase alone, both ways.
        let after_text =
            doc_entries::joins_text(&all, &places, backward, doc_entries::is_after_build);
        let begun = Instant::now();
        let again = program::second(&mut native, &first, &request, &after_text, Finish::Pack);
        let second_time = begun.elapsed();
        let again = again.unwrap();
        let begun = Instant::now();
        let kept =
            program::second(&mut native, &first, &request, &after_text, Finish::Keep).unwrap();
        let kept_time = begun.elapsed();
        // The object stands: the report says nothing of it left out.
        {
            let block = Block::parse(&document).unwrap();
            let report = String::from_utf8_lossy(block.required(tag::OUT_REPORT).unwrap());
            assert!(!report.contains("not put"), "{target}: {report}");
            // Every entry applies: one left out is listed by its number in the document's output
            // alone (a joins file's tables have none), so the two ways could not give one course.
            assert!(!report.contains("was left out"), "{target}: {report}");
        }
        let same = document == file;
        if !same {
            let (a, b) = (
                Block::parse(&document).unwrap(),
                Block::parse(&file).unwrap(),
            );
            for (x, y) in a.records().zip(b.records()) {
                if x.data != y.data {
                    let first = x.data.iter().zip(y.data).position(|(p, q)| p != q);
                    println!(
                        "  record {:#06x} differs: {} bytes against {}, first at {first:?}",
                        x.tag,
                        x.data.len(),
                        y.data.len()
                    );
                    if x.tag == tag::OUT_REPORT {
                        println!(
                            "{}\n----\n{}",
                            String::from_utf8_lossy(x.data),
                            String::from_utf8_lossy(y.data)
                        );
                    }
                }
            }
        }
        // The numbers-kept course, its hidden faces taken away and packed, is the packed course.
        let mut kept_image = CourseImage::parse(&course_of(&kept)).unwrap();
        kept_image.retain_faces(|_, f| f[0] != 0x80);
        let kept_packed = kept_image.pack().file();
        let packed_same = kept_packed == course_of(&document);
        println!(
            "{target}: document {:.2} s, joins {:.2} s, second phase {:.3} s (numbers kept {:.3} s), {} entries, output {} bytes, document vs joins {}, numbers kept vs packed {}, first phase vs second {}, in two phases {}",
            document_time.as_secs_f64(),
            file_time.as_secs_f64(),
            second_time.as_secs_f64(),
            kept_time.as_secs_f64(),
            all.len(),
            document.len(),
            if same { "SAME" } else { "DIFFERENT" },
            if packed_same { "SAME" } else { "DIFFERENT" },
            if again == document {
                "SAME"
            } else {
                "DIFFERENT"
            },
            if by_phases == document {
                "SAME"
            } else {
                "DIFFERENT"
            },
        );
        if !same || !packed_same || again != document || by_phases != document {
            failures.push(target);
        }
    }
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
    assert!(failures.is_empty(), "differ: {failures:?}");
}

/// The course the game builds in two phases from the program's plan (the editor's first phase on
/// the entries before the build, then the second on the entries after it, for a race).
fn in_two_phases(source: &mut Mod, stages: &[StageInput]) -> Vec<u8> {
    let plan = program::run(
        source,
        &course_builder_plan_input(program::REVISION, stages, &[], None).unwrap(),
    )
    .unwrap();
    let plan = RacePlan::read(&plan)
        .unwrap()
        .expect("the target has a document");
    let entry = |e: &rc2k_program::editor::build_in::EntryIn<'_>| EntryInput {
        phase: e.phase.code(),
        kind: e.kind,
        id: e.id,
        payload: e.payload.to_vec(),
    };
    let before: Vec<EntryInput> = plan
        .entries
        .iter()
        .filter(|e| e.phase == rc2k_program::editor::entry::Phase::BeforeBuild)
        .map(entry)
        .collect();
    let after: Vec<EntryInput> = plan
        .entries
        .iter()
        .filter(|e| e.phase == rc2k_program::editor::entry::Phase::AfterBuild)
        .map(entry)
        .collect();
    let make = |base: Option<&[u8]>, entries: &[EntryInput]| {
        let editor = EditorInput {
            target: plan.target,
            base,
            pack: base.is_some(),
            entries,
        };
        course_builder_input_for(program::REVISION, stages, &[], Some(&editor)).unwrap()
    };
    let first = program::run(source, &make(None, &before)).unwrap();
    if after.is_empty() {
        return first;
    }
    program::run(source, &make(Some(&first), &after)).unwrap()
}

#[test]
fn the_join_editors_mode_is_one_the_game_takes() {
    let mode = rc2k_joined::editor_mode::mode();
    rc2k_core::programs::editor::registration::check_mode(&mode, "connected")
        .unwrap_or_else(|e| panic!("the mode is refused: {e}"));
    assert_eq!(mode.kinds.len(), 23);
}

/// The second phase in the interpreter, on a target (`RC2K_TARGET`, `kielder_fwd` by default: the
/// rally of the largest course): the same bytes as the native second phase that keeps the numbers,
/// and how long it takes.
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL), a joins file (RC2K_JOINS) and the built program (RC2K_CONNECTED_WASM)"]
fn the_second_phase_in_the_interpreter_is_the_native_one_and_is_timed() {
    let _lock = crate::test_support::test_lock();
    let install = env("RC2K_GOLDEN_INSTALL");
    let joins = std::fs::read(env("RC2K_JOINS")).unwrap();
    let module = std::fs::read(env("RC2K_CONNECTED_WASM")).unwrap();
    let target = std::env::var("RC2K_TARGET").unwrap_or_else(|_| "kielder_fwd".to_owned());
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
    let backward = direction == Direction::Backward;
    let request = Request::game(places.clone(), direction);
    let mut native = Mod {
        joins: joins.clone(),
        docs: HashMap::new(),
    };
    let first = program::output(&program::build(&mut native, &request, "").unwrap()).unwrap();
    let (image, frame) = program::course_of(&mut native, &first, &request).unwrap();
    let mut resolves = |_: &FaceRef| true;
    let entries = after_entries(&image, &frame, &table_kinds(&first), &mut resolves);
    let after_text = doc_entries::joins_text(&entries, &places, backward, |_| true);
    let begun = Instant::now();
    let expected =
        program::second(&mut native, &first, &request, &after_text, Finish::Keep).unwrap();
    let native_time = begun.elapsed();
    let inputs: Vec<EntryInput> = entries
        .iter()
        .enumerate()
        .map(|(n, e)| {
            let (kind, payload) = doc_entries::encode(e).unwrap();
            EntryInput {
                phase: 1,
                kind,
                id: n as u32,
                payload,
            }
        })
        .collect();
    let stages: Vec<StageInput> = places
        .iter()
        .map(|&place| StageInput::game(place, backward))
        .collect();
    let editor = EditorInput {
        target: &target,
        base: Some(&first),
        pack: false,
        entries: &inputs,
    };
    let input = course_builder_input_for(program::REVISION, &stages, &[], Some(&editor)).unwrap();
    let begun = Instant::now();
    let built = course_build::run(
        "connected",
        module,
        1,
        input,
        Box::new(Mod {
            joins,
            docs: HashMap::new(),
        }),
        Limits::standard(),
    )
    .unwrap_or_else(|e| panic!("the program was refused: {e}"));
    let wasm_time = begun.elapsed();
    println!(
        "{target}: {} entries; native second phase {:.3} s, in the interpreter {:.3} s ({} instructions, {} MB, {} reads), {}",
        entries.len(),
        native_time.as_secs_f64(),
        wasm_time.as_secs_f64(),
        built.stats.fuel,
        built.stats.memory >> 20,
        built.stats.reads,
        if built.output == expected {
            "SAME"
        } else {
            "DIFFERENT"
        }
    );
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
    assert!(built.output == expected, "the interpreter's course differs");
}

/// The second phase in the interpreter, each kind of after-build entry alone, and how long each
/// takes (the editor's wait after an edit of that kind).
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL), a joins file (RC2K_JOINS) and the built program (RC2K_CONNECTED_WASM)"]
fn the_second_phase_in_the_interpreter_is_timed_by_the_kind_of_entry() {
    let _lock = crate::test_support::test_lock();
    let install = env("RC2K_GOLDEN_INSTALL");
    let joins = std::fs::read(env("RC2K_JOINS")).unwrap();
    let module = std::fs::read(env("RC2K_CONNECTED_WASM")).unwrap();
    let target = std::env::var("RC2K_TARGET").unwrap_or_else(|_| "wales_fwd".to_owned());
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
    let request = Request::game(places.clone(), direction);
    let mut native = Mod {
        joins: joins.clone(),
        docs: HashMap::new(),
    };
    let first = program::output(&program::build(&mut native, &request, "").unwrap()).unwrap();
    let (image, frame) = program::course_of(&mut native, &first, &request).unwrap();
    let mut resolves = |_: &FaceRef| true;
    let entries = after_entries(&image, &frame, &table_kinds(&first), &mut resolves);
    let stages: Vec<StageInput> = places
        .iter()
        .map(|&place| StageInput::game(place, direction == Direction::Backward))
        .collect();
    let time_of = |list: &[DocEntry]| {
        let inputs: Vec<EntryInput> = list
            .iter()
            .enumerate()
            .map(|(n, e)| {
                let (kind, payload) = doc_entries::encode(e).unwrap();
                EntryInput {
                    phase: 1,
                    kind,
                    id: n as u32,
                    payload,
                }
            })
            .collect();
        let editor = EditorInput {
            target: &target,
            base: Some(&first),
            pack: false,
            entries: &inputs,
        };
        let input =
            course_builder_input_for(program::REVISION, &stages, &[], Some(&editor)).unwrap();
        let begun = Instant::now();
        let built = course_build::run(
            "connected",
            module.clone(),
            1,
            input,
            Box::new(Mod {
                joins: joins.clone(),
                docs: HashMap::new(),
            }),
            Limits::standard(),
        )
        .unwrap_or_else(|e| panic!("the program was refused: {e}"));
        (begun.elapsed(), built.stats.fuel)
    };
    for (n, entry) in entries.iter().enumerate() {
        let (took, fuel) = time_of(std::slice::from_ref(entry));
        println!(
            "entry {n} ({}): {:.0} ms, {fuel} instructions",
            entry.entry.describe(),
            took.as_secs_f64() * 1000.0
        );
    }
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
}

/// A target's saved document (`RC2K_DOCS`/`<RC2K_TARGET>.toml`, `wales_fwd` by default) built as
/// the editor builds it, in the program: the first phase on the entries before the build, then
/// the second on the entries after it, the second phase run three times on the same module (the
/// editor's wait after each edit, the module compiled once). Each phase gives the bytes the native
/// build gives.
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL), a joins file (RC2K_JOINS), the built program (RC2K_CONNECTED_WASM) and a folder of documents (RC2K_DOCS)"]
fn a_documents_two_phases_in_the_program_are_the_native_ones_and_are_timed() {
    let _lock = crate::test_support::test_lock();
    let install = env("RC2K_GOLDEN_INSTALL");
    let joins = std::fs::read(env("RC2K_JOINS")).unwrap();
    let module = std::fs::read(env("RC2K_CONNECTED_WASM")).unwrap();
    let target = std::env::var("RC2K_TARGET").unwrap_or_else(|_| "wales_fwd".to_owned());
    let text = std::fs::read(format!("{}/{target}.toml", env("RC2K_DOCS"))).unwrap();
    let base = format!("{}/", install.trim_end_matches('/'));
    let before_dir = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
    let stages: Vec<StageInput> = places
        .iter()
        .map(|&place| StageInput::game(place, direction == Direction::Backward))
        .collect();
    let source = || Mod {
        joins: joins.clone(),
        docs: HashMap::from([(target.clone(), text.clone())]),
    };
    let plan = program::run(
        &mut source(),
        &course_builder_plan_input(program::REVISION, &stages, &[], None).unwrap(),
    )
    .unwrap();
    let plan = RacePlan::read(&plan)
        .unwrap()
        .expect("the target has a document");
    let entries = |phase| -> Vec<EntryInput> {
        plan.entries
            .iter()
            .filter(|e| e.phase == phase)
            .map(|e| EntryInput {
                phase: e.phase.code(),
                kind: e.kind,
                id: e.id,
                payload: e.payload.to_vec(),
            })
            .collect()
    };
    let before = entries(rc2k_program::editor::entry::Phase::BeforeBuild);
    let after = entries(rc2k_program::editor::entry::Phase::AfterBuild);
    let input = |base: Option<&[u8]>, entries: &[EntryInput]| {
        let editor = EditorInput {
            target: plan.target,
            base,
            pack: base.is_some(),
            entries,
        };
        course_builder_input_for(program::REVISION, &stages, &[], Some(&editor)).unwrap()
    };
    let in_program = |input: Vec<u8>| {
        let begun = Instant::now();
        let built = course_build::run(
            "connected",
            module.clone(),
            1,
            input,
            Box::new(source()),
            Limits::standard(),
        )
        .unwrap_or_else(|e| panic!("the program was refused: {e}"));
        (built, begun.elapsed())
    };
    let first_input = input(None, &before);
    let native_first = program::run(&mut source(), &first_input).unwrap();
    let (first, took) = in_program(first_input);
    println!(
        "{target}: first phase ({} entries) in the program {:.3} s, {} instructions, {}",
        before.len(),
        took.as_secs_f64(),
        first.stats.fuel,
        if first.output == native_first {
            "SAME"
        } else {
            "DIFFERENT"
        }
    );
    let second_input = input(Some(&first.output), &after);
    let native_second = program::run(&mut source(), &second_input).unwrap();
    let mut same = first.output == native_first;
    for run in 1..=3 {
        let (second, took) = in_program(second_input.clone());
        println!(
            "{target}: second phase ({} entries) run {run} in the program {:.3} s, {} instructions, {}",
            after.len(),
            took.as_secs_f64(),
            second.stats.fuel,
            if second.output == native_second {
                "SAME"
            } else {
                "DIFFERENT"
            }
        );
        same &= second.output == native_second;
    }
    crate::files::state::write_directory(0, &before_dir, true, "test").unwrap();
    assert!(same, "the program's course differs from the native one");
}
