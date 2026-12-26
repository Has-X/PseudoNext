//! Full-document LSP sync. Only editor buffers are read, never URI paths.
mod change;
mod editor;
use editor::Document;
use encoding_rs::WINDOWS_1250;
use pszkod_core::{completion::complete, parse};
use serde_json::{Value, json};
use std::{collections::HashMap, io};

use crate::wire::{receive, send};
fn diagnostics(text: &str, hu: bool) -> (Option<Vec<u8>>, Value) {
    let (encoded, _, bad) = WINDOWS_1250.encode(text);
    let bytes = (!bad).then(|| encoded.into_owned());
    let (line, col, width, message) = if let Some(source) = &bytes {
        let Err(e) = parse(source) else {
            return (bytes, json!([]));
        };
        let msg = if hu {
            super::messages::hu(e.message)
        } else {
            e.message
        };
        let detail = if hu {
            super::messages::detail(e.message, &e.detail)
        } else {
            e.detail.clone()
        };
        let msg = if detail.is_empty() {
            msg.to_owned()
        } else {
            format!("{msg} ({detail})")
        };
        let line = e.line.saturating_sub(1);
        let len = text
            .split('\n')
            .nth(line)
            .unwrap_or("")
            .trim_end_matches('\r')
            .chars()
            .count();
        let col = e.column.saturating_sub(1).min(len);
        (line, col, usize::from(col < len), msg)
    } else {
        let (mut line, mut col, mut width) = (0, 0, 1);
        for c in text.chars() {
            if c == '\n' {
                line += 1;
                col = 0;
                continue;
            }
            if !c.is_ascii() && WINDOWS_1250.encode(c.encode_utf8(&mut [0; 4])).2 {
                width = c.len_utf16();
                break;
            }
            col += 1;
        }
        (
            line,
            col,
            width,
            if hu {
                "A karakter nem kódolható Windows-1250 formátumban"
            } else {
                "Character cannot be encoded in Windows-1250"
            }
            .to_owned(),
        )
    };
    (
        bytes,
        json!([{"severity":1,"source":"pszkod","message":message,"range":{"start":{"line":line,"character":col},"end":{"line":line,"character":col+width}}}]),
    )
}

pub fn serve(hu: bool) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut docs = HashMap::<String, Document>::new();
    let mut versioned = false;
    let mut save_options = None;
    let mut stopped = false;
    while let Some(req) = receive(&mut input)? {
        let method = req["method"].as_str().unwrap_or("");
        let id = &req["id"];
        let params = &req["params"];
        let doc = &params["textDocument"];
        let uri = doc["uri"].as_str().unwrap_or("");
        let result = match method {
            "exit" => {
                return if stopped {
                    Ok(())
                } else {
                    Err(io::ErrorKind::UnexpectedEof.into())
                };
            }
            _ if stopped => {
                if !id.is_null() {
                    send(
                        &mut output,
                        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32600,"message":"Server shut down"}}),
                    )?;
                }
                continue;
            }
            "initialize" => {
                versioned =
                    params["capabilities"]["workspace"]["workspaceEdit"]["documentChanges"] == true;
                let init = &params["initializationOptions"];
                save_options=(init["formatOnSave"]==true && params["capabilities"]["textDocument"]["synchronization"]["willSaveWaitUntil"]==true)
                    .then(||json!({"tabSize":init["tabSize"]}));
                let sync = if save_options.is_some() {
                    json!({"openClose":true,"change":1,"willSaveWaitUntil":true})
                } else {
                    json!(1)
                };
                json!({"capabilities":{
                    "positionEncoding":"utf-16",
                    "textDocumentSync":sync,
                    "completionProvider":{"triggerCharacters":["."]},
                    "definitionProvider":true,
                    "referencesProvider":true,
                    "renameProvider":{"prepareProvider":true},
                    "documentFormattingProvider":true,
                    "signatureHelpProvider":{"triggerCharacters":["(",","],"retriggerCharacters":[")"]}
                }})
            }
            "shutdown" => {
                stopped = true;
                Value::Null
            }
            "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose" => {
                let mut errors = json!([]);
                let mut version = None;
                docs.remove(uri);
                if method != "textDocument/didClose" {
                    let text = if method == "textDocument/didOpen" {
                        doc["text"].as_str()
                    } else {
                        params["contentChanges"]
                            .as_array()
                            .and_then(|a| a.last())
                            .and_then(|c| c["text"].as_str())
                    };
                    let Some(text) = text else { continue };
                    version = doc["version"].as_i64();
                    let (bytes, diags) = diagnostics(text, hu);
                    errors = diags;
                    if let Some(bytes) = bytes {
                        docs.insert(uri.into(), Document { bytes, version });
                    }
                }
                let mut params = json!({"uri":uri,"diagnostics":errors});
                if let Some(version) = version {
                    params["version"] = json!(version);
                }
                send(
                    &mut output,
                    json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":params}),
                )?;
                continue;
            }
            "textDocument/willSaveWaitUntil" => match (docs.get(uri), save_options.as_ref()) {
                (Some(document), Some(options)) => editor::format(&document.bytes, options),
                _ => json!([]),
            },
            "pszkod/changeSignature"
            | "textDocument/definition"
            | "textDocument/references"
            | "textDocument/prepareRename"
            | "textDocument/rename"
            | "textDocument/signatureHelp"
            | "textDocument/formatting" => {
                if id.is_null() {
                    continue;
                }
                let answer = match docs.get(uri) {
                    Some(document) if method == "pszkod/changeSignature" => change::plan(document, params, hu),
                    Some(document) => document.request(method, params, uri, hu, versioned),
                    None if matches!(method, "textDocument/rename" | "pszkod/changeSignature") => Err(if hu {
                        "A dokumentum nincs megnyitva vagy nem kódolható Windows-1250 formátumban"
                    } else {
                        "Document is closed or cannot be encoded in Windows-1250"
                    }
                    .into()),
                    None => Ok(Value::Null),
                };
                match answer {
                    Ok(value) => value,
                    Err(message) => {
                        send(
                            &mut output,
                            json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":message}}),
                        )?;
                        continue;
                    }
                }
            }
            "textDocument/completion" => {
                let items = match (docs.get(uri), editor::position(params)) {
                    (Some(document), Some((line, col))) => complete(&document.bytes, line, col, hu),
                    _ => vec![],
                };
                Value::Array(
                    items
                        .into_iter()
                        .map(|c| {
                            let kind = match c.kind.as_str() {
                                "keyword" => 14,
                                "type" => 25,
                                "field" => 5,
                                "variable" => 6,
                                "constant" => 21,
                                _ => 3,
                            };
                            json!({"label":c.label,"kind":kind,"detail":c.detail})
                        })
                        .collect(),
                )
            }
            _ => {
                if !id.is_null() {
                    send(
                        &mut output,
                        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}}),
                    )?;
                }
                continue;
            }
        };
        if !id.is_null() {
            send(
                &mut output,
                json!({"jsonrpc":"2.0","id":id,"result":result}),
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrepresentable_character_gets_its_full_utf16_range() {
        for hu in [true, false] {
            let (bytes, errors) = diagnostics("Ő\r\nabc😀", hu);
            assert!(bytes.is_none());
            assert_eq!(
                errors[0]["range"],
                json!({"start":{"line":1,"character":3},"end":{"line":1,"character":5}})
            );
        }
    }
}
