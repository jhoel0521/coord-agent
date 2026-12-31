//! Lo propio de Mac.

use super::*;

#[test]
fn there_is_no_temperature() {
    let (url, log) = grants();
    let pc = Pc::new("temp", &url);
    let done = pc.run(&["--ram", "100M", "--", "node", "-e", ""]);
    assert_eq!(done.code, 0, "{}", done.err);
    let host = &bodies(&log, RESERVE)[0]["host"];
    assert!(host["temp_c"].is_null() && host["ram_free_mb"].as_u64().unwrap() > 0, "{host}");
}
