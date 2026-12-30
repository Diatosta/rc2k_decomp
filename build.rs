// The program links SDL3. On Windows its ready-made library comes from `tools/fetch_sdl3.sh`
// (or tools/windows/build.ps1) into `third_party/sdl3` (not in git); `link_windows_sdl`
// (`rc2k_platform/system_cfgs.rs`, which the platform crate's own tests use too) gives the search
// path and copies SDL3.dll next to what is built. On Linux and
// macOS SDL is built from its source and linked into the program (`sdl3-sys`'s
// `build-from-source-static`): one program runs with nothing else installed. The films are
// decoded by `rc2k_core::film`, in Rust: no media library is linked. The Windows program carries
// `assets/icon.ico` as its icon (Explorer's, the taskbar's and the window's).
include!("rc2k_platform/system_cfgs.rs");

/// The stack the Windows program's first thread reserves.
const WINDOWS_MAIN_STACK_BYTES: u32 = 8 * 1024 * 1024;

fn main() {
    println!("cargo:rerun-if-changed=rc2k_platform/system_cfgs.rs");
    let os = emit_system_cfgs();
    // SDL's `@available` checks call `__isPlatformVersionAtLeast`, in clang's runtime library,
    // which Rust's link leaves out. Built on a Mac, the runtime of the compiler there is added;
    // crossed from Linux, `tools/mac/cross/cc.sh` and `tools/ios/cc.sh` add it themselves.
    if matches!(os.as_str(), "macos" | "ios")
        && std::env::var("HOST").is_ok_and(|host| host.contains("apple-darwin"))
    {
        link_clang_runtime(if os == "ios" { "ios" } else { "osx" });
    }
    if os == "android" {
        // SDL's shared library, built by `tools/android/build.sh` (its Java glue must match it);
        // the system log's library for `platform::ffi::android`.
        println!("cargo:rerun-if-env-changed=RC2K_ANDROID_SDL_LIB");
        if let Ok(dir) = std::env::var("RC2K_ANDROID_SDL_LIB") {
            println!("cargo:rustc-link-search=native={dir}");
        }
        println!("cargo:rustc-link-lib=dylib=SDL3");
        println!("cargo:rustc-link-lib=dylib=log");
        return;
    }
    if os == "macos" {
        // SDL's haptics for controllers: on every Mac since 10.15 (SDL looks for it before use),
        // missing from Darling, where the tests run; weak, so the program starts without it.
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,CoreHaptics");
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    link_windows_sdl(&dir);
    // The program's own thread runs the whole game, and Windows gives it 1 MiB unless the file asks
    // for more (Linux gives 8 MiB): the same room, so deep menu and drawing frames fit.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:{WINDOWS_MAIN_STACK_BYTES}");
    } else {
        // The MinGW linkers' spelling (the `gnullvm` target).
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,{WINDOWS_MAIN_STACK_BYTES}");
    }
    icon_resource(&dir);
}

/// `assets/icon.ico` as the program's icon: a resource file written here (each image of the
/// `.ico` as an icon resource, and the group that lists them) and handed to the linker, which
/// takes `.res` files as they are (MSVC's link and LLVM's lld-link alike): no resource compiler
/// is needed on any host.
fn icon_resource(dir: &str) {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    let path = std::path::Path::new(dir).join("assets/icon.ico");
    println!("cargo:rerun-if-changed={}", path.display());
    let ico = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let word = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let dword = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]);
    assert!(
        ico.len() >= 6 && word(0) == 0 && word(2) == 1,
        "{} is not an icon file",
        path.display()
    );
    let count = usize::from(word(4));

    // One resource: its header (numeric type and name, so 32 bytes) and its data, padded to
    // four bytes.
    fn entry(res: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
        res.extend_from_slice(&(data.len() as u32).to_le_bytes());
        res.extend_from_slice(&32u32.to_le_bytes());
        for v in [0xFFFF, kind, 0xFFFF, name] {
            res.extend_from_slice(&u16::to_le_bytes(v));
        }
        res.extend_from_slice(&0u32.to_le_bytes()); // data version
        res.extend_from_slice(&flags.to_le_bytes());
        res.extend_from_slice(&0x0409u16.to_le_bytes()); // US English, as resource compilers give
        res.extend_from_slice(&0u32.to_le_bytes()); // version
        res.extend_from_slice(&0u32.to_le_bytes()); // characteristics
        res.extend_from_slice(data);
        res.resize(res.len().next_multiple_of(4), 0);
    }

    // The file starts with an empty resource that says it is a 32-bit resource file.
    let mut res = vec![0u8; 32];
    res[4] = 32;
    res[8..12].copy_from_slice(&[0xFF, 0xFF, 0, 0]);
    res[12..16].copy_from_slice(&[0xFF, 0xFF, 0, 0]);
    let mut group = Vec::new();
    for v in [0u16, 1, count as u16] {
        group.extend_from_slice(&v.to_le_bytes());
    }
    for i in 0..count {
        let at = 6 + 16 * i;
        let (size, offset) = (dword(at + 8) as usize, dword(at + 12) as usize);
        let id = (i + 1) as u16;
        entry(&mut res, RT_ICON, id, 0x1010, &ico[offset..offset + size]);
        // The directory entry of the file, with the resource's number in place of the offset.
        group.extend_from_slice(&ico[at..at + 12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    entry(&mut res, RT_GROUP_ICON, 1, 0x1030, &group);
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icon.res");
    std::fs::write(&out, res).unwrap();
    println!("cargo:rustc-link-arg-bin=rc2k={}", out.display());
}

/// Links clang's runtime library for `system` (`osx` or `ios`), found in the resource folder of
/// the Mac's own compiler; a warning when it is not there (the link then names what is missing).
fn link_clang_runtime(system: &str) {
    let resource_dir = std::process::Command::new("xcrun")
        .args(["clang", "-print-resource-dir"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned());
    let library = resource_dir
        .map(|dir| std::path::Path::new(&dir).join(format!("lib/darwin/libclang_rt.{system}.a")));
    match library {
        Some(path) if path.is_file() => println!("cargo:rustc-link-arg={}", path.display()),
        _ => println!(
            "cargo:warning=clang's runtime (libclang_rt.{system}.a) not found: the link may miss __isPlatformVersionAtLeast"
        ),
    }
}
