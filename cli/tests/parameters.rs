use std::{path::Path, process::Command};

fn check_score(lang: &str, label: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples")
        .join(format!("parameters_{lang}.txt"));
    for (points, mark, total) in [(1, '+', 11), (5, '+', 15), (6, '-', 10), (10, '+', 20)] {
        let out = Command::new(env!("CARGO_BIN_EXE_pszkod"))
            .args(["--lang", lang])
            .arg(&path)
            .arg(points.to_string())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{lang} {points}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.stderr.is_empty());
        // The second shot misses, updates the output marker, and keeps the total.
        // Resetting P inside SCORE must leave the caller's POINTS unchanged.
        let expected = format!("B {mark} {total}\nX - {total}\n{label} {points}\n");
        assert_eq!(out.stdout, expected.as_bytes(), "{lang} {points}");
    }
}

#[test]
fn hungarian_score_parameters() {
    check_score("hu", "Eredeti pontérték");
}

#[test]
fn english_score_parameters() {
    check_score("en", "Original point value");
}
