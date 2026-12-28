#![no_main]

use libfuzzer_sys::fuzz_target;
use testwash::diff::parse_unified_diff;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let files = parse_unified_diff(text);
        // Exercise basic accessors on every parsed record to catch any panic or slice bug.
        for file in &files {
            let _ = file.path();
            for hunk in &file.hunks {
                for line in &hunk.lines {
                    let _ = line.content.len();
                }
            }
        }
    }
});
