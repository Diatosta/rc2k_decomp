//! Reads each file named on the command line as a course file (plain or extended) and says whether
//! the extended course reader accepts it. Used by the one-time header conversion script.

fn main() {
    let mut bad = false;
    for path in std::env::args().skip(1) {
        let verdict = match std::fs::read(&path) {
            Ok(bytes) => match rc2k_core::race::extended_course::split(&bytes) {
                Ok(parts) => format!(
                    "OK {} extra texture(s), {} byte course",
                    parts.extras.textures.len(),
                    parts.course.len()
                ),
                Err(why) => {
                    bad = true;
                    format!("BAD {}", why.0)
                }
            },
            Err(e) => {
                bad = true;
                format!("BAD {e}")
            }
        };
        println!("{path}: {verdict}");
    }
    std::process::exit(i32::from(bad));
}
