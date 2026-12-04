// The foundation tells the systems apart by name as the program does (`rc2k_platform/system_cfgs.rs`,
// one file the build scripts include): the browser build's console shows the program's log
// (`program_log`), and a build with the debug window keeps the log's last lines for it.
include!("../rc2k_platform/system_cfgs.rs");

fn main() {
    println!("cargo:rerun-if-changed=../rc2k_platform/system_cfgs.rs");
    let _ = emit_system_cfgs();
}
