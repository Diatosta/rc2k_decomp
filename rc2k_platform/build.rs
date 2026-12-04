// The platform tells the systems apart by name as the program does (`system_cfgs.rs`, one file
// both build scripts include). The program's build script links the finished program; on
// Windows this one gives the platform's test binaries SDL3's search path and DLL.
include!("system_cfgs.rs");

fn main() {
    println!("cargo:rerun-if-changed=system_cfgs.rs");
    let os = emit_system_cfgs();
    // The platform's own tests link SDL3 too; the program's build script does the same for itself.
    if os == "windows" {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        link_windows_sdl(&format!("{manifest}/.."));
    }
}
