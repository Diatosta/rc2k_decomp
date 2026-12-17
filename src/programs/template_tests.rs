//! The new mod's program project, built as a modder builds it and started as the game starts it.
//!
//! The test makes a program mod with the game's own rule into a work folder (whose names have
//! spaces), runs the project's build script, and puts the program the script copied into the mod
//! through the game's checks: the scan, the start and a HUD frame. It runs cargo, so it is ignored
//! in an ordinary run; `tools/template_test.sh` runs it (and gives it a `PATH` with no C compiler
//! or linker, to hold the template to needing none).
//!
//! The project names `rc2k_program` by its version, as a modder's does. The test builds it
//! against this repository's crate with cargo's own patch on the command line, so the files under
//! test are the files a modder gets.
//!
//! The environment: `RC2K_TEMPLATE_WORK` (the work folder; it is emptied), `RC2K_TEMPLATE_TARGET`
//! (cargo's target folder for the project), `RC2K_TEMPLATE_PATH` (the `PATH` the build script
//! runs with), `RC2K_TEMPLATE_CARGO_ARGS` (more words for cargo, as `-j4`).

use super::interface::{CallResult, EventCall, InterfaceHost, Spec, Status};
use super::interpreter::Interpreter;
use rc2k_core::mods::new_mod::{FIRST_PIECE, Request};
use rc2k_core::programs::answers::Sources;
use rc2k_core::programs::interface::draw::DrawContext;
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext};
use rc2k_program::draw::DrawCmd;
use rc2k_program::event::Event;
use rc2k_program::hud::{CarState, HudBar, HudFrameIn, HudScreen, HudView, ViewMode};
use rc2k_program::registration::Param;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

/// The id of the mod the test makes: one with a `-`, which the program's name cannot have.
const ID: &str = "speed-line";

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

/// The project's build script run in `project`, with `more` passed on to cargo.
fn run_build_script(project: &Path, target: &Path, more: &[String]) {
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("cmd");
        command.arg("/c").arg("build.cmd");
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = Command::new("/bin/sh");
        command.arg("build.sh");
        command
    };
    command
        .current_dir(project)
        .args(more)
        .env("CARGO_TARGET_DIR", target)
        // The script finds the mods folder through the project's own file.
        .env_remove("RC2K_MOD_DIR");
    if let Some(path) = std::env::var_os("RC2K_TEMPLATE_PATH") {
        command.env("PATH", path);
    }
    let output = command.output().expect("the build script starts");
    assert!(
        output.status.success(),
        "the build script failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A frame of a race with one car at `speed`, as the game tells a HUD piece.
fn frame(speed: f32) -> Vec<u8> {
    HudFrameIn {
        view: HudView {
            player: 0,
            width: 800.0,
            height: 600.0,
            part_x: 0.0,
            part_y: 0.0,
            part_width: 800.0,
            part_height: 600.0,
            safe_inset: 0.0,
            aspect: 800.0 / 600.0,
            frame: 1,
            delta_ms: 16,
            mode: ViewMode::Race,
            camera: 0,
            weather: 0,
        },
        viewed: 0,
        screen: HudScreen {
            left: 0.0,
            top: 0.0,
            width: 800.0,
            height: 600.0,
        },
        bar: HudBar {
            left: 137.0,
            right: 687.0,
        },
        cars: vec![CarState {
            slot: 0,
            position: 1,
            lap: 0,
            checkpoint: 0,
            speed,
            rpm: 4000.0,
            gear: 3,
            steering: 0.0,
            throttle: 1.0,
            brake: 0.0,
            stage_ms: 0,
            penalty_ms: 0,
            splits: Vec::new(),
            damage: Vec::new(),
        }],
        course: rc2k_program::course::CourseIn::default(),
    }
    .block()
    .expect("a frame the game can tell")
}

#[test]
#[ignore = "runs cargo to build the template: tools/template_test.sh runs it"]
fn the_new_mods_project_builds_and_the_game_starts_its_program() {
    let work = env_path("RC2K_TEMPLATE_WORK")
        .unwrap_or_else(|| std::env::temp_dir().join("rc2k template test"));
    let _ = std::fs::remove_dir_all(&work);
    // Spaces in every folder's name: the scripts quote their paths.
    let mods = work.join("the game").join("mods");
    let project = work.join("my sources").join("speed line");
    std::fs::create_dir_all(&mods).unwrap();
    let target = env_path("RC2K_TEMPLATE_TARGET").unwrap_or_else(|| work.join("target"));

    let request = Request {
        id: ID,
        name: Some("Speed line"),
        program: true,
        ..Request::default()
    };
    let at = crate::mods::new_mod::Places {
        mods_root: mods.clone(),
        own_list: work.join("var").join("rc2k_own_mods.toml"),
    };
    let made = crate::mods::new_mod::make(&request, &at, Some(&project)).unwrap();
    let wasm_in_mod = made.folder.join(
        made.new
            .program_file()
            .unwrap()
            .replace('/', std::path::MAIN_SEPARATOR_STR),
    );
    assert!(!wasm_in_mod.exists());

    // The crate is named by its version; cargo is told where this repository's copy is.
    let crate_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("rc2k_program");
    let mut more = vec![
        "--config".to_owned(),
        format!(
            "patch.crates-io.rc2k_program.path={:?}",
            crate_path.display().to_string()
        ),
    ];
    if let Ok(words) = std::env::var("RC2K_TEMPLATE_CARGO_ARGS") {
        more.extend(words.split_whitespace().map(str::to_owned));
    }
    run_build_script(&project, &target, &more);
    assert!(wasm_in_mod.is_file(), "the script copied the program");

    // The project was moved: the same script still puts the program into the mod.
    let moved = work.join("moved project");
    std::fs::rename(&project, &moved).unwrap();
    std::fs::remove_file(&wasm_in_mod).unwrap();
    run_build_script(&moved, &target, &more);
    assert!(
        wasm_in_mod.is_file(),
        "the moved project's script copied it"
    );

    // The game reads the mod: accepted, with its interface program.
    let found = crate::mods::scan::scan(&mods, 0).unwrap();
    assert_eq!(found.len(), 1);
    let accepted = found[0].result.as_ref().expect("the mod is accepted");
    assert_eq!(accepted.programs.len(), 1);
    let program = &accepted.programs[0];
    assert_eq!(program.kind, rc2k_program::kind::Kind::Interface);

    // The game starts the program and asks it for its HUD piece.
    let wasm = std::fs::read(&wasm_in_mod).unwrap();
    let mut host = InterfaceHost::new(Arc::new(Interpreter::new()));
    host.reload(vec![Spec {
        mod_id: ID.to_owned(),
        mod_name: accepted.manifest.name.clone(),
        file: program.file.clone(),
        api: program.api,
        hash: program.hash,
        load: Box::new(move || Ok(wasm.clone())),
        world: 0,
        files: Box::new(|| Box::new(super::interface_tests::NoFiles)),
        watch: None,
        store: None,
        texts: Arc::default(),
        language: String::new(),
        pieces: accepted
            .manifest
            .hud_pieces
            .iter()
            .map(|piece| piece.id.clone())
            .collect(),
    }]);
    let mut sources = |_: &str| -> Result<Arc<Sources>, String> {
        Ok(Arc::new(Sources::new(
            super::interface_tests::registry(),
            Vec::new(),
        )))
    };
    let input = frame(123.4);
    let call = EventCall {
        event: Event::HudFrame,
        param: Param::Piece(FIRST_PIECE.into()),
        input: &input,
        context: ReplyContext {
            draw: DrawContext {
                fonts: 2,
                inputs: rc2k_program::hud::INPUT_ALL,
            },
        },
        menu_state: None,
    };
    let reply = host.call(ID, &call, &mut sources);
    assert_eq!(
        host.status(ID),
        Some(Status::Running),
        "{:?}",
        host.take_notices()
    );
    let CallResult::Reply(Decoded::Draw(list)) = reply else {
        panic!("the piece's frame is a draw list: {reply:?}");
    };
    let texts: Vec<&str> = list
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["SPEED 123"]);
}
