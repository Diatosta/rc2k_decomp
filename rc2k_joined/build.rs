//! Hashes every source file of the crate into `RC2K_JOINED_SOURCE_HASH`: the kept connected rally's
//! key (`cache`) holds it, so a change to any rule the builder uses (or to the cache
//! format) makes the next start build the rally again, with nobody to remember to say so.

use std::path::{Path, PathBuf};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).expect("rc2k_joined/src can be read");
    for entry in entries {
        let path = entry.expect("a source entry can be read").path();
        if path.is_dir() {
            collect(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// FNV-1a over 128 bits.
fn feed(hash: &mut u128, bytes: &[u8]) {
    for &b in bytes {
        *hash = (*hash ^ u128::from(b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
}

fn main() {
    let src = Path::new("src");
    println!("cargo:rerun-if-changed=src");
    let mut files = Vec::new();
    collect(src, &mut files);
    files.sort();
    let mut hash: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for file in &files {
        // The path with `/` whatever the system, so the hash is the same on every machine.
        let name = file
            .strip_prefix(src)
            .expect("under src")
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = std::fs::read(file).expect("a source file can be read");
        feed(&mut hash, &(name.len() as u64).to_le_bytes());
        feed(&mut hash, name.as_bytes());
        feed(&mut hash, &(bytes.len() as u64).to_le_bytes());
        feed(&mut hash, &bytes);
    }
    println!("cargo:rustc-env=RC2K_JOINED_SOURCE_HASH={hash:032x}");
}
