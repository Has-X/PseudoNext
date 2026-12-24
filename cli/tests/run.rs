use std::process::Command;
fn example() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_pszkod"));
    cmd.arg(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../examples/osszeg.txt"
    ));
    cmd
}
#[test]
fn sum() {
    for (n, result) in [("10", "55\n"), ("0", "0\n")] {
        let out = example().arg(n).output().unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, result.as_bytes());
        assert!(out.stderr.is_empty());
    }
}
#[test]
fn missing_input() {
    let out = example().output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.trim_end().ends_with(
            "osszeg.txt:7:5: runtime: Missing input (N (Int), argument 1)\n  | Be: N\n  |     ^"
        ),
        "{err}"
    );
    assert!(out.stdout.is_empty());
}

#[test]
#[ignore = "requires the external PszKodIDE reference sample"]
fn original_base_convert() {
    let run = |n: &str, b: &str| {
        Command::new(env!("CARGO_BIN_EXE_pszkod"))
            .arg(support::samples().join("base_convert.txt"))
            .args([n, b])
            .output()
            .unwrap()
    };
    for (n, b, want) in [
        ("0", "2", "0"),
        ("13", "2", "1101"),
        ("42", "3", "1120"),
        ("63", "8", "77"),
        ("12345", "10", "12345"),
        ("255", "16", "FF"),
        ("48879", "16", "BEEF"),
        ("2147483647", "16", "7FFFFFFF"),
    ] {
        let out = run(n, b);
        assert!(
            out.status.success(),
            "{n} {b}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.stdout, format!("{want}\n").as_bytes());
        assert!(out.stderr.is_empty());
    }
    for (n, b, want) in [
        ("1", "0", "24:22: Division by zero!"),
        ("16", "17", "24:19: String index out of bounds"),
    ] {
        let out = run(n, b);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let err = String::from_utf8(out.stderr).unwrap();
        let (at, msg) = want.rsplit_once(": ").unwrap();
        assert!(
            err.contains(&format!("base_convert.txt:{at}: runtime: {msg}")),
            "{err}"
        );
        assert!(
            err.contains("SZAMJEGYEK[") && err.contains("called from KONVERTAL at 12:7"),
            "{err}"
        );
    }
}

#[test]
#[ignore = "requires both external PszKodIDE samples"]
fn both_original_recursive_loops() {
    let expected = "3 1\n2 1\n1 1\n2 2\n1 1\n3 2\n2 1\n1 1\n2 2\n1 1\n3 3\n2 1\n1 1\n2 2\n1 1\n";
    for lang in ["hu", "en"] {
        let path = support::samples().join(format!("bug11_recursive_for_{lang}.txt"));
        let out = Command::new(env!("CARGO_BIN_EXE_pszkod"))
            .arg(path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{lang}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.stderr.is_empty());
        assert_eq!(out.stdout, expected.as_bytes(), "{lang}");
    }
}

#[test]
#[ignore = "requires both external CHR(1) samples"]
fn both_original_control_character_literals() {
    for lang in ["hu", "en"] {
        let path = support::samples().join(format!("chr1_desync_{lang}.txt"));
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes.iter().filter(|&&b| b == 1).count(), 2);
        let out = Command::new(env!("CARGO_BIN_EXE_pszkod"))
            .args(["--lang", lang])
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{lang}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.stderr.is_empty());
        assert_eq!(out.stdout, b"A## + STR(2+2) + ##B\n");
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}

#[test]
fn hungarian_missing_input() {
    let out = Command::new(env!("CARGO_BIN_EXE_pszkod"))
        .args(["--lang", "hu"])
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../examples/osszeg.txt"
        ))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.contains("7:5: futási hiba: Hiányzó bemenet (N (egész), bemenet sorszáma: 1)"),
        "{err}"
    );
    assert!(err.contains("Be: N\n  |     ^"));
}

#[test]
#[ignore = "requires both external bug_pocs samples"]
fn both_original_bug_pocs() {
    for (file, lang, pad) in [
        ("bug_pocs.txt", "hu", "JOBBTOLT"),
        ("bug_pocs_en.txt", "en", "RFILL"),
    ] {
        let path = support::samples().join(file);
        let before = std::fs::read(&path).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_pszkod"))
            .args(["--lang", lang])
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{file}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.stderr.is_empty());
        let expected = format!(
            "16777217 ** 1 = 16777217\nROUND(2.5), ROUND(3.5) = 2 4\nLENGTH({pad}('a', 1000)) = 1000\n{pad}CH CHR(1) len = 5\n"
        );
        assert_eq!(out.stdout, expected.as_bytes(), "{file}");
        assert_eq!(std::fs::read(path).unwrap(), before);
    }
}

mod support;
