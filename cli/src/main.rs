mod dap;
mod ide_terminal;
mod lsp;
mod messages;
mod native;
mod wire;
use pszkod_core::{Error, State, completion::complete, parse, run_with_terminal};
use std::{env, fs, path::Path, process::ExitCode};

fn diagnostic(file: &Path, bytes: &[u8], runtime: bool, e: Error, hu: bool) -> String {
    let stage = match (hu, runtime) {
        (true, true) => "futási hiba",
        (true, false) => "feldolgozási hiba",
        (false, true) => "runtime",
        (false, false) => "parse",
    };
    let message = if hu {
        messages::hu(e.message)
    } else {
        e.message
    };
    let mut out = format!(
        "{}:{}:{}: {stage}: {message}",
        file.display(),
        e.line,
        e.column
    );
    if !e.detail.is_empty() {
        let detail = if hu {
            messages::detail(e.message, &e.detail)
        } else {
            e.detail.clone()
        };
        out.push_str(&format!(" ({detail})"));
    }
    if let Some(line) = e.source_line(bytes) {
        out.push_str(&format!(
            "\n  | {line}\n  | {}^",
            " ".repeat(e.column.saturating_sub(1))
        ));
    }
    for call in &e.trace {
        let args = call
            .arguments
            .iter()
            .map(|(name, v)| {
                use pszkod_core::Value::*;
                let rendered = match v {
                    Int(n) => n.to_string(),
                    Real(x) => x.to_string(),
                    Bool(b) => b.to_string(),
                    Text(t) => format!("{t:?}"),
                    Char(c) => format!("#{c}"),
                    Set(set) => pszkod_core::sets::render(set),
                    Composite(_, _) => {
                        if hu {
                            "<összetett>".into()
                        } else {
                            "<composite>".into()
                        }
                    }
                };
                format!("{name}={rendered}")
            })
            .collect::<Vec<_>>()
            .join(", ");
        if hu {
            out.push_str(&format!(
                "\n  hívás helye: {} ({}:{}) ({args})",
                call.name, call.line, call.column
            ))
        } else {
            out.push_str(&format!(
                "\n  called from {} at {}:{} ({args})",
                call.name, call.line, call.column
            ))
        }
    }
    out
}
fn start() -> Result<(), String> {
    let mut args = env::args_os().skip(1).peekable();
    let mut hu = false;
    let mut dap = false;
    let mut ide = false;
    let mut dir = None;
    let (mut screen, mut interactive, mut check, mut completion, mut lsp) =
        (false, false, false, None, false);
    while let Some(flag) = args.peek().and_then(|v| v.to_str()) {
        match flag {
            "--help" | "-h" => {
                println!(
                    "pszkod [--lang hu|en] [--interactive|--ide-terminal] [--screen] [--data-dir DIR] FILE.txt [INPUT ...]\npszkod [--lang hu|en] --check FILE.txt\npszkod [--lang hu|en] --complete LINE COLUMN FILE.txt\npszkod [--lang hu|en] --lsp\npszkod [--lang hu|en] --dap"
                );
                return Ok(());
            }
            "--screen" => {
                args.next();
                screen = true;
            }
            "--ide-terminal" => {
                args.next();
                ide = true;
            }
            "--interactive" => {
                args.next();
                interactive = true;
            }
            "--check" => {
                args.next();
                check = true;
            }
            "--dap" => {
                args.next();
                dap = true;
            }
            "--lsp" => {
                args.next();
                lsp = true;
            }
            "--complete" => {
                args.next();
                let mut coord = || {
                    args.next()
                        .and_then(|n| n.to_str()?.parse::<usize>().ok())
                        .filter(|n| *n > 0)
                        .ok_or("--complete LINE COLUMN FILE.txt")
                };
                completion = Some((coord()?, coord()?));
            }
            "--lang" => {
                args.next();
                hu = match args.next().as_deref().and_then(|x| x.to_str()) {
                    Some("hu") => true,
                    Some("en") => false,
                    _ => {
                        return Err(
                            "Használat / Usage: pszkod --lang hu|en FILE.txt [INPUT ...]".into(),
                        );
                    }
                };
            }
            "--data-dir" => {
                args.next();
                dir = Some(std::path::PathBuf::from(
                    args.next().ok_or("--data-dir DIR")?,
                ));
            }
            "--" => {
                args.next();
                break;
            }
            _ => break,
        }
    }
    if ide && (interactive || screen || check || completion.is_some() || dap || lsp) {
        return Err(
            "pszkod [--lang hu|en] --ide-terminal [--data-dir DIR] FILE.txt [INPUT ...]".into(),
        );
    }
    if dap {
        if lsp
            || interactive
            || screen
            || check
            || completion.is_some()
            || dir.is_some()
            || args.peek().is_some()
        {
            return Err("pszkod [--lang hu|en] --dap".into());
        }
        return dap::serve(hu).map_err(|e| e.to_string());
    }
    if lsp {
        return lsp::serve(hu).map_err(|e| e.to_string());
    }
    if dir.as_ref().is_some_and(|d| !d.is_dir()) {
        return Err(if hu {
            "Nincs ilyen adatkönyvtár"
        } else {
            "Data directory not found"
        }
        .into());
    }
    let file = args.next().ok_or(if hu {
        "Használat: pszkod --lang hu [--interactive|--ide-terminal] [--screen] [--check] [--complete SOR OSZLOP] [--data-dir MAPPA] FÁJL.txt [BEMENET ...]"
    } else {
        "Usage: pszkod [--lang hu|en] [--interactive|--ide-terminal] [--screen] [--check] [--complete LINE COLUMN] [--data-dir DIR] FILE.txt [INPUT ...]"
    })?;
    let file = Path::new(&file);
    let bytes = fs::read(file).map_err(|e| {
        if hu {
            format!("{}: A fájl nem olvasható ({e})", file.display())
        } else {
            format!("{}: {e}", file.display())
        }
    })?;
    if let Some((line, column)) = completion {
        for c in complete(&bytes, line, column, hu) {
            println!("{}\t{}\t{}", c.label, c.kind, c.detail);
        }
        return Ok(());
    }
    let program = parse(&bytes).map_err(|e| diagnostic(file, &bytes, false, e, hu))?;
    if check {
        return Ok(());
    }
    let input = args
        .map(|x| {
            x.into_string().map_err(|_| {
                if hu {
                    "Érvénytelen bemenet"
                } else {
                    "Invalid input"
                }
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut state = State::default();
    let terminal: Option<Box<dyn pszkod_core::Terminal>> = if ide {
        Some(Box::new(ide_terminal::IdeTerminal))
    } else if interactive {
        Some(Box::new(native::Native::open(hu)?))
    } else {
        None
    };
    let result = run_with_terminal(
        &program,
        &input,
        &mut state,
        dir.as_deref(),
        terminal.as_deref(),
    );
    drop(terminal);
    if !interactive && !ide {
        print!("{}", state.output);
    }
    if screen {
        if !state.output.is_empty() && !state.output.ends_with('\n') {
            println!();
        }
        print!("{}", state.screen.snapshot());
    }
    for w in &state.screen.warnings {
        let msg = if hu {
            messages::hu(w.message)
        } else {
            w.message
        };
        eprintln!("{}:{}:{}: {msg}", file.display(), w.line, w.column);
    }
    result.map_err(|e| diagnostic(file, &bytes, true, e, hu))
}
fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
