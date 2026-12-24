use std::{path::Path, process::Command};

fn keyboard_example(lang: &str, choice: &str, key: &str, screen: bool) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples")
        .join(format!("screen_{lang}.txt"));
    let mut cli = Command::new(env!("CARGO_BIN_EXE_pszkod"));
    cli.args(["--lang", lang]);
    if screen {
        cli.arg("--screen");
    }
    let out = cli.arg(path).args(["SPACE", choice, key]).output().unwrap();
    assert!(
        out.status.success(),
        "{lang} {choice} {key}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    let mut expected = format!("{choice} {key}\n");
    if screen {
        let messages = match lang {
            "hu" => [
                "Billentyűpróba",
                "Kezdés: szóköz",
                "Válassz: A vagy B",
                "F1: súgó, q: kilépés",
                if key == "F1" {
                    "Súgó: az A és a B közül választhatsz."
                } else {
                    "Kilépés."
                },
            ],
            "en" => [
                "Keyboard practice",
                "Press Space to start",
                "Choose A or B",
                "F1: help, q: quit",
                if key == "F1" {
                    "Help: choose either A or B."
                } else {
                    "Goodbye."
                },
            ],
            _ => unreachable!(),
        };
        let mut rows = vec![[' '; 80]; 40];
        for (i, message) in messages.iter().enumerate() {
            for (j, c) in message.chars().enumerate() {
                rows[i * 2][2 + j] = c;
            }
        }
        rows[39][79] = '*';
        for row in rows {
            expected.extend(row);
            expected.push('\n');
        }
    }
    assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
}

#[test]
fn function_key_and_normal_key_in_both_languages() {
    for lang in ["hu", "en"] {
        keyboard_example(lang, "A", "F1", true);
        keyboard_example(lang, "B", "q", true);
    }
}

#[test]
fn conventional_output_excludes_the_grid_by_default() {
    for lang in ["hu", "en"] {
        keyboard_example(lang, "A", "F1", false);
    }
}

#[test]
fn wait_skips_nonspace_and_reports_exhaustion_in_both_languages() {
    for (lang, missing, name) in [
        ("hu", "Hiányzó bemenet", "VARAKOZAS"),
        ("en", "Missing input", "WAIT"),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../examples")
            .join(format!("screen_{lang}.txt"));
        let mut cli = Command::new(env!("CARGO_BIN_EXE_pszkod"));
        cli.args(["--lang", lang])
            .arg(path)
            .args(["F1", "x", "ENTER"]);
        let failed = cli.output().unwrap();
        let err = String::from_utf8(failed.stderr).unwrap();
        assert!(
            !failed.status.success() && err.contains(missing) && err.contains(name),
            "{err}"
        );
        let ok = cli.args(["#32", "B", "q"]).output().unwrap();
        assert!(ok.status.success());
        assert_eq!(ok.stdout, b"B q\n");
    }
}
