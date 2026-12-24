use std::{
    fs,
    path::{Path, PathBuf},
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};

struct DataDir(PathBuf);

impl DataDir {
    fn new(lang: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("pszkod-files-{lang}-{}-{nonce}", process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        for name in ["diagonal.txt", "sides.bin"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn check_files(lang: &str, label: &str, expected_text: &[u8]) {
    let dir = DataDir::new(lang);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples")
        .join(format!("files_{lang}.txt"));
    let out = Command::new(env!("CARGO_BIN_EXE_pszkod"))
        .args(["--lang", lang, "--data-dir"])
        .arg(&dir.0)
        .arg(path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{lang}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, format!("{label} 5\n3 4 5\n").as_bytes());
    assert_eq!(fs::read(dir.0.join("diagonal.txt")).unwrap(), expected_text);
    let records: Vec<_> = [3_i32, 4, 5]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect();
    assert_eq!(fs::read(dir.0.join("sides.bin")).unwrap(), records);
}

#[test]
fn hungarian_text_and_integer_files() {
    check_files("hu", "Átló", b"\xc1tl\xf3\r\n5\r\n");
}

#[test]
fn english_text_and_integer_files() {
    check_files("en", "Diagonal", b"Diagonal\r\n5\r\n");
}

#[test]
fn independent_runs_share_only_the_selected_directory() {
    let dir = DataDir::new("disk");
    let project = dir.0.join("roundtrip.txt");
    let run = |body: &str| {
        let source = format!(
            "Description     Identifier      Type            Nature\n________________________________________________________\nFile            F               Textfile        M\nValue           V               String          M\n{body}"
        );
        fs::write(&project, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_pszkod"))
            .arg("--data-dir")
            .arg(&dir.0)
            .arg(&project)
            .output()
            .unwrap()
    };
    let out = run("OPEN(F,\"diagonal.txt\",\"O\")\nWrite F: \"first\"\nCLOSE(F)");
    assert!(out.status.success());
    let out = run("OPEN(F,\"diagonal.txt\",\"A\")\nWrite F: \"second\"\nCLOSE(F)");
    assert!(out.status.success());
    let out =
        run("OPEN(F,\"diagonal.txt\",\"I\")\nwhile NOT EOF(F)\n  Read F: V\n  Write: V\nCLOSE(F)");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"first\nsecond\n");
    let out = run("OPEN(F,\"../outside.txt\",\"I\")");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Invalid data filename"));
    fs::remove_file(project).unwrap();
}
