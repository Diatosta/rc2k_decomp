// The systems the code tells apart by name, decided once for the program and the platform crate
// (each build script includes this file and calls `emit_system_cfgs`).

/// Sets the cfgs of the target's system (`handheld`, `phone`, `web`, `apple`, `debug_ui`,
/// `touch_screen`, `steam_support`, `discord_support`) and declares the profiling one. Gives the target's operating system.
fn emit_system_cfgs() -> String {
    // The debug UI: 64-bit builds with a window to draw it over (not 32-bit Windows, whose
    // Dear ImGui crate has no target; not the handheld, whose frames go to the framebuffer).
    println!("cargo:rustc-check-cfg=cfg(debug_ui)");
    // A build instrumented for profile-guided optimisation (`tools/pgo/pgo.sh` passes it
    // with `-C profile-generate`): the counts are written as the program ends.
    println!("cargo:rustc-check-cfg=cfg(rc2k_pgo)");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let bits = std::env::var("CARGO_CFG_TARGET_POINTER_WIDTH").unwrap_or_default();
    let handheld = os == "linux" && arch == "aarch64";
    let phone = matches!(os.as_str(), "android" | "ios");
    // The systems the code tells apart by name, each decided here once: `handheld` (the Anbernic
    // handheld: Linux on arm64, its frames on the framebuffer through GLES), `phone` (Android or
    // iOS), `web` (the browser build, Emscripten) and `apple` (macOS or iOS).
    for (name, on) in [
        ("handheld", handheld),
        ("phone", phone),
        ("web", os == "emscripten"),
        ("apple", matches!(os.as_str(), "macos" | "ios")),
    ] {
        println!("cargo:rustc-check-cfg=cfg({name})");
        if on {
            println!("cargo:rustc-cfg={name}");
        }
    }
    if bits == "64" && !handheld && !phone {
        println!("cargo:rustc-cfg=debug_ui");
    }
    println!("cargo:rerun-if-changed=build.rs");
    // A touch screen as the player's pointer: the menus take taps and drags (`platform::touch_menu`).
    // The phones and tablets; `RC2K_TOUCH_BUILD=1` builds it for any other system (a touch
    // laptop, trying it out).
    println!("cargo:rustc-check-cfg=cfg(touch_screen)");
    println!("cargo:rerun-if-env-changed=RC2K_TOUCH_BUILD");
    if phone || std::env::var_os("RC2K_TOUCH_BUILD").is_some() {
        println!("cargo:rustc-cfg=touch_screen");
    }
    // Network play through Steam: the desktop systems (not the handheld, which has no Steam, nor
    // the web). Valve's library is not linked; the program loads it while it runs when it is
    // there.
    println!("cargo:rustc-check-cfg=cfg(steam_support)");
    if !handheld && matches!(os.as_str(), "windows" | "linux" | "macos") {
        println!("cargo:rustc-cfg=steam_support");
    }
    // Discord's status (`platform::discord`): the desktop systems, as Steam.
    println!("cargo:rustc-check-cfg=cfg(discord_support)");
    if !handheld && matches!(os.as_str(), "windows" | "linux" | "macos") {
        println!("cargo:rustc-cfg=discord_support");
    }
    // The compiled engine for mods' programs (`programs::compiled`), the engine there: the 64-bit
    // desktop systems (x86-64 Linux, Windows and macOS; macOS on Arm). The game's Cargo.toml
    // links wasmtime for the same systems.
    println!("cargo:rustc-check-cfg=cfg(compiled_programs)");
    if (arch == "x86_64" && matches!(os.as_str(), "linux" | "windows" | "macos"))
        || (arch == "aarch64" && os == "macos")
    {
        println!("cargo:rustc-cfg=compiled_programs");
    }
    os
}

/// Windows: the search path of SDL3's ready-made library (`third_party/sdl3` under `root`, the
/// repository's folder) and SDL3.dll copied next to what is built (the program and the test
/// binaries in `deps`): Windows, and Wine running the tests, look for a program's DLLs in its own
/// folder, not on the build's search path.
#[allow(dead_code)] // the foundation's build script does not link SDL
fn link_windows_sdl(root: &str) {
    // 32 or 64 bits: SDL's folder for it.
    let sdl = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "third_party/sdl3/lib/x64",
        _ => "third_party/sdl3/lib/x86",
    };
    println!("cargo:rustc-link-search=native={root}/{sdl}");
    // OUT_DIR is <profile>/build/<crate>-<hash>/out (cargo 1.99) or
    // <profile>/build/<crate>/<hash>/out (cargo 1.100): the profile folder is the parent of
    // the `build` folder.
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let Some(profile) = out
        .ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == "build"))
        .and_then(std::path::Path::parent)
    else {
        return;
    };
    let from = std::path::Path::new(root).join(format!("{sdl}/SDL3.dll"));
    println!("cargo:rerun-if-changed={}", from.display());
    let Some(name) = from.file_name() else {
        return;
    };
    for to in [profile.to_path_buf(), profile.join("deps")] {
        // A missing DLL (a fresh checkout) is no build error: the link says what is missing.
        let _ = std::fs::create_dir_all(&to);
        let _ = std::fs::copy(&from, to.join(name));
    }
}
