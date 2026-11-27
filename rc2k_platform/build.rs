// The platform tells the systems apart by name as the program does (`system_cfgs.rs`, one file
// both build scripts include). SDL's linking is the program's build script's: it links the
// finished program.
include!("system_cfgs.rs");

fn main() {
    println!("cargo:rerun-if-changed=system_cfgs.rs");
    emit_system_cfgs();
}
