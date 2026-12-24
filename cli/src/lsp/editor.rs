//! Text positions in these buffers map one-to-one between Windows-1250 bytes
//! and UTF-16 code units. Unrepresentable documents never enter this module.
use pszkod_core::{
    formatting,
    navigation::{self, Span},
    signature,
};
use serde_json::{Value, json};

pub(super) struct Document {
    pub bytes: Vec<u8>,
    pub version: Option<i64>,
}

pub(super) fn position(params: &Value) -> Option<(usize, usize)> {
    let coordinate = |key: &str| {
        usize::try_from(params["position"][key].as_u64()?)
            .ok()?
            .checked_add(1)
    };
    Some((coordinate("line")?, coordinate("character")?))
}

fn range(span: &Span) -> Value {
    json!({"start":{"line":span.line-1,"character":span.start-1},
           "end":{"line":span.line-1,"character":span.end-1}})
}

fn location(uri: &str, span: &Span) -> Value {
    json!({"uri":uri,"range":range(span)})
}

pub(super) fn format(bytes: &[u8], options: &Value) -> Value {
    let size = options["tabSize"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(2);
    // Indentation is grammatical. The language permits spaces only.
    let Some(formatted) = formatting::format_source(bytes, size) else {
        return json!([]);
    };
    let original = encoding_rs::WINDOWS_1250
        .decode_without_bom_handling(bytes)
        .0;
    if original == formatted || original.lines().count() != formatted.lines().count() {
        return json!([]);
    }
    // Emit edits to changed lines only. Never replace the client's line endings.
    let edits = original
        .lines()
        .zip(formatted.lines())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (old, new))| {
            let span = Span {
                line: i + 1,
                start: 1,
                end: old.chars().count() + 1,
            };
            json!({"range":range(&span),"newText":new})
        })
        .collect();
    Value::Array(edits)
}

impl Document {
    pub(super) fn request(
        &self,
        method: &str,
        params: &Value,
        uri: &str,
        hu: bool,
        versioned: bool,
    ) -> Result<Value, String> {
        let bytes = &self.bytes;
        if method == "textDocument/formatting" {
            return Ok(format(bytes, &params["options"]));
        }
        let (line, col) = position(params).ok_or_else(|| {
            if hu {
                "Hiányzó vagy hibás pozíció"
            } else {
                "Missing or invalid position"
            }
            .to_owned()
        })?;
        if method == "textDocument/signatureHelp" {
            let Some(sig) = signature::help(bytes, line, col, hu) else {
                return Ok(Value::Null);
            };
            let parameters: Vec<_> = sig
                .parameters
                .iter()
                .map(|name| json!({"label":name}))
                .collect();
            let mut answer = json!({"signatures":[{"label":sig.label,"documentation":sig.documentation,"parameters":parameters}],"activeSignature":0});
            if !parameters.is_empty() {
                answer["activeParameter"] = json!(sig.active)
            }
            return Ok(answer);
        }
        if method == "textDocument/rename" {
            let name = params["newName"].as_str().ok_or_else(|| {
                if hu {
                    "Hiányzó új név"
                } else {
                    "Missing new name"
                }
                .to_owned()
            })?;
            let edits: Vec<_> = navigation::rename(bytes, line, col, name, hu)?
                .into_iter()
                .map(|(span, text)| json!({"range":range(&span),"newText":text}))
                .collect();
            return Ok(if versioned {
                json!({"documentChanges":[{"textDocument":{"uri":uri,"version":self.version},"edits":edits}]})
            } else {
                json!({"changes":{(uri):edits}})
            });
        }
        let Some(symbol) = navigation::lookup(bytes, line, col) else {
            return Ok(if method == "textDocument/references" {
                json!([])
            } else {
                Value::Null
            });
        };
        Ok(match method {
            "textDocument/definition" => location(uri, &symbol.definition),
            "textDocument/references" => {
                let mut refs = symbol.references;
                if params["context"]["includeDeclaration"] == true {
                    refs.push(symbol.definition);
                }
                refs.sort_by_key(|s| (s.line, s.start));
                Value::Array(refs.iter().map(|s| location(uri, s)).collect())
            }
            "textDocument/prepareRename" => {
                let current = std::iter::once(&symbol.definition)
                    .chain(&symbol.references)
                    .find(|s| s.line == line && s.start <= col && col <= s.end);
                match current {
                    Some(span) => json!({"range":range(span),"placeholder":symbol.name}),
                    None => Value::Null,
                }
            }
            _ => unreachable!(),
        })
    }
}
