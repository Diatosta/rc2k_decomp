// The one system the foundation tells apart by name: the browser build (Emscripten), whose
// console shows the program's log (`program_log`). The program's own build script sets the same.
fn main() {
    println!("cargo:rustc-check-cfg=cfg(web)");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "emscripten") {
        println!("cargo:rustc-cfg=web");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
