use std::{path::Path, process::Command};

fn check_scoreboard(lang: &str, expected: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples")
        .join(format!("structures_{lang}.txt"));
    let out = Command::new(env!("CARGO_BIN_EXE_pszkod"))
        .args(["--lang", lang])
        .arg(path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, expected.as_bytes());
}

#[test]
fn hungarian_scoreboard() {
    check_scoreboard(
        "hu",
        "1 3 2\nPiros vezet\n2 4 4\nDöntetlen\n3 6 8\nKék vezet\n",
    );
}

#[test]
fn english_scoreboard() {
    check_scoreboard("en", "1 3 2\nRed leads\n2 4 4\nTie\n3 6 8\nBlue leads\n");
}
