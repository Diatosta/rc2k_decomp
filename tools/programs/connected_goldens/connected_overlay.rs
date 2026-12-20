//! The connected rally's editor overlay against a document like a long editing session's: while a
//! face is grabbed the document changes every frame, and no call of the overlay may run more
//! instructions than a fraction of the allowance (a handler that runs past it too often is switched
//! off). Needs the built program, so the test is ignored:
//!
//! ```text
//! RC2K_CONNECTED_EDITOR_WASM=mods/connected/programs/connected_editor.wasm \
//! cargo test --release --lib connected_overlay -- --ignored --nocapture
//! ```

use crate::programs::interface::{InterfaceHost, OverlayResult, Spec};
use crate::programs::interpreter::Interpreter;
use rc2k_core::content::registry::{GameCar, GameContent, GameStage, ModRows, Registry};
use rc2k_core::programs::answers::Sources;
use rc2k_core::programs::editor::queries::{DocumentEntries, EditorSnapshot, Revisions};
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::key::Digest;
use rc2k_core::stage_edit::image::{CourseImage, FACE, HEADER};
use rc2k_joined::doc_entries::{self, DocEntry};
use rc2k_joined::join_doc::Entry;
use rc2k_joined::join_edit::{
    AnchorText, CornerLightText, CornerRefText, CornerText, FaceRef, FacesOverText, MergeAt,
    MergeText, QuadText, TextureText,
};
use rc2k_program::editor::overlay3::OverlayIn;
use rc2k_program::editor::query::{EntryRecord, SelectionRecord};
use rc2k_program::limits::EDITOR_FUEL_OVERLAY;
use std::sync::Arc;

const MOD: &str = "connected";
/// Faces of the stage the course has, and the faces a corner of an entry may name.
const FACES: u32 = 4000;
/// Entries in the document, as in a long session.
const ENTRIES: u32 = 346;
/// The most instructions a call may run here: a tenth of the allowance, so that a longer document
/// or a slower step is still within it.
const MOST_USED: u64 = EDITOR_FUEL_OVERLAY / 10;

struct NoFiles;

impl Files for NoFiles {
    fn load(&mut self, _: &str, _: u64) -> Result<Vec<u8>, FileError> {
        Err(FileError::NotFound)
    }
}

fn sources(_: &str) -> Result<Arc<Sources>, String> {
    let game = GameContent {
        rally_names: (0..6).map(|n| format!("Rally {n}")).collect(),
        stages: (0..36)
            .map(|n| GameStage {
                name: format!("Stage {n}"),
                length_hundredth_miles: 500,
            })
            .collect(),
        cars: (0..34)
            .map(|n| GameCar {
                name: format!("Car {n}"),
                class: 1,
                drive_kind: 0,
                power_tenths_bhp: 3000,
                weight_tenths_lb: 22_000,
            })
            .collect(),
    };
    let registry = Registry::build(&game, &ModRows::default()).unwrap();
    Ok(Arc::new(Sources::new(registry, Vec::new())))
}

/// A stage of quads in a row, each with points of its own.
fn course() -> CourseImage {
    let mut image = CourseImage {
        pictures: Default::default(),
        header: [0; HEADER],
        points: Vec::new(),
        faces: Vec::new(),
    };
    for i in 0..FACES {
        let x = (i as i32 % 200) * 10 * 65536;
        let z = (i as i32 / 200) * 10 * 65536;
        let base = image.points.len() as u32;
        image.points.extend([
            [x, 0, z],
            [x + 8 * 65536, 0, z],
            [x, 0, z + 8 * 65536],
            [x + 8 * 65536, 0, z + 8 * 65536],
        ]);
        let mut quad = [0u8; FACE];
        quad[1] = 3;
        for k in 0..4 {
            quad[4 + 4 * k..8 + 4 * k].copy_from_slice(&(base + k as u32).to_le_bytes());
        }
        image.faces.push(quad);
    }
    image
}

fn stage_face(n: u32) -> FaceRef {
    FaceRef {
        stage: Some(41),
        face: Some(n % FACES),
        ..FaceRef::default()
    }
}

fn made_face(n: u32) -> FaceRef {
    FaceRef {
        centre: Some([f64::from(n), 10.0, f64::from(n) * 2.0]),
        kind: 7,
        ..FaceRef::default()
    }
}

fn corner_ref(n: u32, corner: usize) -> CornerRefText {
    CornerRefText {
        face: stage_face(n),
        corner,
        place: None,
    }
}

/// The entry number `n` of the document: the kinds in the shares a long session makes them, over
/// faces of the stage spread along it.
fn entry(n: u32, shift: f64) -> DocEntry {
    let at = n.wrapping_mul(2_654_435_761) >> 8;
    let entry = match n % 12 {
        0..=3 => Entry::Corner(CornerText {
            face: if n.is_multiple_of(3) {
                made_face(n)
            } else {
                stage_face(at)
            },
            corner: (n % 4) as usize,
            by: [shift, 0.5, -shift],
            turn: None,
        }),
        4 | 5 => Entry::Merge(MergeText {
            corners: (0..3 + n % 10).map(|k| corner_ref(at + k, 0)).collect(),
            place: MergeAt::Middle,
        }),
        6 => Entry::Texture(TextureText {
            face: stage_face(at),
            from: stage_face(at + 1),
        }),
        7 => Entry::CornerLight(CornerLightText {
            corners: (0..8).map(|k| corner_ref(at + k, 1)).collect(),
            to: Some(40),
            step: None,
            runs: Vec::new(),
        }),
        8 => Entry::FacesOver(FacesOverText {
            faces: (0..12).map(|k| stage_face(at + k)).collect(),
            texture: Some(3),
            runs: Vec::new(),
        }),
        9 => Entry::Quad(QuadText {
            like: stage_face(at),
            flip: false,
            shape: None,
            corner: (0..4)
                .map(|k| AnchorText {
                    face: stage_face(at + k),
                    corner: k as usize,
                    by: [0.0, 1.0, 0.0],
                })
                .collect(),
        }),
        10 => Entry::Hide(stage_face(at)),
        _ => Entry::Corner(CornerText {
            face: stage_face(at),
            corner: 2,
            by: [0.0, shift, 0.0],
            turn: None,
        }),
    };
    DocEntry {
        join: 41,
        to: None,
        entry,
    }
}

fn records(shift: f64, grabbed: u32) -> Vec<EntryRecord> {
    (0..ENTRIES)
        .map(|n| {
            // The entries of the face being grabbed are made again by each frame of the grab.
            let by = if n + grabbed >= ENTRIES { shift } else { 0.0 };
            let (kind, payload) = doc_entries::encode(&entry(n, by)).unwrap();
            EntryRecord {
                id: n,
                kind,
                payload,
                waiting: false,
            }
        })
        .collect()
}

fn snapshot(entries: Vec<EntryRecord>, revision: u32) -> EditorSnapshot {
    EditorSnapshot {
        image: Arc::new(course()),
        sources: vec!["stage 41".into()],
        origins: Vec::new(),
        hidden: Default::default(),
        revisions: Revisions {
            course: 0,
            document: revision,
            selection: 0,
        },
        selection: SelectionRecord {
            faces: Vec::new(),
            places: Vec::new(),
            hover: None,
            tool: "move".into(),
        },
        frame: None,
        documents: vec![DocumentEntries {
            name: doc_entries::DOCUMENT.into(),
            entries,
        }],
    }
}

/// The overlay's calls over a long session's document while a face is grabbed (its entries made
/// again every frame): each stays well under the allowance, and the handler stays on.
#[test]
#[ignore = "needs the built program (RC2K_CONNECTED_EDITOR_WASM)"]
fn the_overlay_stays_under_its_allowance_while_a_face_is_grabbed() {
    let wasm = std::fs::read(std::env::var("RC2K_CONNECTED_EDITOR_WASM").unwrap()).unwrap();
    let mut host = InterfaceHost::new(Arc::new(Interpreter::new()));
    host.reload(vec![Spec {
        mod_id: MOD.to_owned(),
        mod_name: "Connected rally".to_owned(),
        file: "programs/connected_editor.wasm".to_owned(),
        api: 1,
        hash: Digest::of(&wasm),
        load: Box::new(move || Ok(wasm.clone())),
        world: 0,
        files: Box::new(|| Box::new(NoFiles)),
        watch: None,
        store: None,
        texts: Default::default(),
        language: String::new(),
        // The pieces the mod's manifest lists.
        pieces: vec!["route_bar".to_owned()],
    }]);
    let modes = host.editor_modes(MOD, &mut sources);
    let mode = modes
        .first()
        .unwrap_or_else(|| panic!("no mode registered: {:?}", host.status(MOD)));
    let overlay = mode.overlays.first().expect("the mode has its overlay");
    let mut worst = 0;
    let mut total = 0;
    // The first calls find the faces the entries name (a few more each); then the grab.
    for frame in 0..160u32 {
        let shift = f64::from(frame.saturating_sub(100)) * 0.05;
        let snap = snapshot(records(shift, 12), frame);
        let input = OverlayIn {
            id: overlay.id.clone(),
            course_revision: 0,
            document_revision: frame,
            selection_revision: 0,
        };
        let result = host.call_overlay(MOD, mode.handler, &input, Arc::new(snap), &mut sources);
        let OverlayResult::Drawing(_) = result else {
            panic!("frame {frame}: no drawing ({})", describe(&result));
        };
        let used = host.last_editor_fuel(MOD).unwrap();
        worst = worst.max(used);
        total += used;
    }
    println!(
        "worst {worst}, mean {} of an allowance of {EDITOR_FUEL_OVERLAY}",
        total / 160
    );
    assert!(
        worst <= MOST_USED,
        "a call ran {worst} instructions, more than {MOST_USED}"
    );
}

fn describe(result: &OverlayResult) -> String {
    match result {
        OverlayResult::Drawing(_) => "drawing".into(),
        OverlayResult::Refused(why) => format!("refused: {why}"),
        OverlayResult::Skipped(why) => format!("skipped: {why}"),
        OverlayResult::Off => "off".into(),
    }
}
