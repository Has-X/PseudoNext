//! One UTF-8 JSON event per stdout line. Input requests consume one JSON string
//! each from stdin. Diagnostics stay on stderr. No terminal emulation required.
use pszkod_core::{Terminal, screen::Screen};
use serde_json::{Value, json};
use std::io::{self, Write};

pub struct IdeTerminal;

fn emit(event: Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &event)?;
    out.write_all(b"\n")?;
    out.flush()
}

fn request(kind: &str) -> io::Result<String> {
    emit(json!({"type":kind}))?;
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    // null cancels an outstanding request without interpreting a key as Ctrl+C.
    serde_json::from_str::<Option<String>>(line.trim_start_matches('\u{feff}'))?
        .ok_or_else(|| io::ErrorKind::Interrupted.into())
}

pub(crate) fn screen_body(screen: &Screen) -> Value {
    let mut text = screen.snapshot();
    text.pop(); // The frame has 40 rows, no empty 41st row.
    let colors: String = screen
        .cells
        .iter()
        .flatten()
        .map(|cell| char::from_digit(cell.color.into(), 16).unwrap_or('0'))
        .collect();
    let (x, y) = screen.cursor;
    json!({"text":text, "colors":colors, "x":x, "y":y})
}

impl Terminal for IdeTerminal {
    fn draw(&self, screen: &Screen) -> io::Result<()> {
        let mut body = screen_body(screen);
        body["type"] = json!("screen");
        emit(body)
    }

    fn read_key(&self) -> io::Result<String> {
        request("key")
    }

    fn read_line(&self) -> io::Result<String> {
        request("line")
    }

    fn write(&self, text: &str) -> io::Result<()> {
        emit(json!({"type":"write", "text":text}))
    }
}
