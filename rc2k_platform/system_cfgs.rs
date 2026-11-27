// The systems the code tells apart by name, decided once for the program and the platform crate
// (each build script includes this file and calls `emit_system_cfgs`).

/// Sets the cfgs of the target's system (`handheld`, `phone`, `web`, `apple`, `debug_ui`,
/// `touch_screen`, `steam_support`, `discord_support`) and declares the profiling one. Gives the target's operating system.
fn emit_system_cfgs() -> String {
    // The debug UI: 64-bit builds with a window to draw it over (not 32-bit Windows, whose
    // Dear ImGui crate has no target; not the handheld, whose frames go to the framebuffer).
    println!("cargo:rustc-check-cfg=cfg(debug_ui)");
    // A build instrumented for profile-guided optimisation (`tools/anbernic/pgo.sh` passes it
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
    os
}
