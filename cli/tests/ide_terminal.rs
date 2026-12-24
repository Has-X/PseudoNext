use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};

fn start(lang: &str, sample: &str) -> Child {
    Command::new(env!("CARGO_BIN_EXE_pszkod"))
        .args(["--lang", lang, "--ide-terminal", "--"])
        .arg(format!("../examples/{sample}_{lang}.txt"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn reply(child: &mut Child, input: &str) {
    writeln!(
        child.stdin.as_mut().unwrap(),
        "{}",
        serde_json::to_string(input).unwrap()
    )
    .unwrap();
}

#[test]
fn interactive_screen_keys_and_wait() {
    for lang in ["hu", "en"] {
        let mut child = start(lang, "screen");
        let mut keys = ["x", "SPACE", "Z", "A", "F1"].into_iter();
        let mut frame = Value::Null;
        let mut output = String::new();
        let events = BufReader::new(child.stdout.take().unwrap());
        for line in events.lines() {
            let msg: Value = serde_json::from_str(&line.unwrap()).unwrap();
            match msg["type"].as_str().unwrap() {
                "screen" => {
                    let text = msg["text"].as_str().unwrap();
                    assert_eq!(text.split('\n').count(), 40);
                    assert!(text.split('\n').all(|row| row.chars().count() == 80));
                    assert_eq!(msg["colors"].as_str().unwrap().len(), 3200);
                    frame = msg;
                }
                "key" => {
                    let key = keys.next().unwrap();
                    if key == "x" {
                        let prompt = if lang == "hu" {
                            "Kezdés: szóköz"
                        } else {
                            "Press Space to start"
                        };
                        assert!(frame["text"].as_str().unwrap().contains(prompt));
                    }
                    reply(&mut child, key);
                }
                "write" => output.push_str(msg["text"].as_str().unwrap()),
                other => panic!("unexpected event {other}"),
            }
        }
        let result = child.wait_with_output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(keys.next(), None);
        assert_eq!(output, "A F1\n");
        assert_eq!(
            (frame["x"].as_u64(), frame["y"].as_u64()),
            (Some(80), Some(40))
        );
        assert!(frame["text"].as_str().unwrap().ends_with('*'));
        assert_eq!(&frame["colors"].as_str().unwrap()[2..3], "9");
    }
}

#[test]
fn interactive_line_data_and_cancellation() {
    for lang in ["hu", "en"] {
        for cancel in [false, true] {
            let mut child = start(lang, "parameters");
            let mut events = BufReader::new(child.stdout.take().unwrap()).lines();
            let request: Value = serde_json::from_str(&events.next().unwrap().unwrap()).unwrap();
            assert_eq!(request["type"], "line");
            if cancel {
                writeln!(child.stdin.as_mut().unwrap(), "null").unwrap();
            } else {
                reply(&mut child, "5");
            }
            let mut text = String::new();
            for line in events {
                let event: Value = serde_json::from_str(&line.unwrap()).unwrap();
                assert_eq!(event["type"], "write");
                text.push_str(event["text"].as_str().unwrap());
            }
            let result = child.wait_with_output().unwrap();
            assert_eq!(result.status.success(), !cancel);
            if cancel {
                assert!(text.is_empty());
                let expected = if lang == "hu" {
                    "A bevitelt megszakították"
                } else {
                    "Input cancelled"
                };
                assert!(String::from_utf8_lossy(&result.stderr).contains(expected));
            } else {
                assert!(text.starts_with("B + 15\nX - 15\n"));
                assert!(text.ends_with(" 5\n"));
            }
        }
    }
}
