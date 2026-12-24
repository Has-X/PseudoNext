//! Plan the entire refactor in memory. All coordinates refer to one LSP version.
use super::{Document, diagnostics};
use encoding_rs::WINDOWS_1250;
use pszkod_core::{calls, navigation};
use serde_json::{Value, json};

pub(super) fn plan(doc: &Document, p: &Value, hu: bool) -> Result<Value, String> {
    let bad = || {
        if hu {
            "Érvénytelen vagy elavult alprogramszerkesztés"
        } else {
            "Invalid or stale signature change"
        }
        .to_owned()
    };
    let number = |v: &Value| {
        v.as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(bad)
    };
    let text = |key: &str| p[key].as_str().ok_or_else(bad);
    let header = number(&p["header"])?;
    let code = number(&p["code"])?;
    let end = number(&p["end"])?;
    let name = text("name")?;
    let original = WINDOWS_1250.decode_without_bom_handling(&doc.bytes).0;
    let lines: Vec<_> = original.split('\n').collect();
    if doc.version.is_none()
        || doc.version != p["version"].as_i64()
        || header >= code
        || code >= end
        || end > lines.len()
    {
        return Err(bad());
    }
    let symbol = navigation::lookup(&doc.bytes, code + 1, 1).ok_or_else(bad)?;
    if symbol.name != name || symbol.definition.line != code + 1 {
        return Err(bad());
    }
    let encode = |s: &str| {
        let (bytes, _, loss) = WINDOWS_1250.encode(s);
        if loss {
            Err(bad())
        } else {
            Ok(bytes.into_owned())
        }
    };
    // Also make newly declared variables available to the edited body while
    // retaining the original signature for call resolution and parameter IDs.
    let mut draft = lines[..code].to_vec();
    if let Some(extra) = p["extra"].as_array() {
        for row in extra {
            let value = row.as_str().ok_or_else(bad)?;
            if value.contains(['\n', '\r']) {
                return Err(bad());
            }
            draft.push(value);
        }
    }
    let draft_code = draft.len();
    draft.push(lines[code]);
    let body = text("body")?;
    if !body.is_empty() {
        draft.extend(body.split('\n'));
    }
    draft.extend_from_slice(&lines[end..]);
    let mut bytes = encode(&draft.join("\n"))?;
    let mut order = Vec::new();
    for row in p["parameters"].as_array().ok_or_else(bad)? {
        if row["index"].is_null() {
            order.push(Err(row["argument"].as_str().ok_or_else(bad)?.to_owned()));
            continue;
        }
        order.push(Ok(number(&row["index"])?));
        if row["old"] == row["name"] {
            continue;
        }
        let line = number(&row["row"])?;
        let col = number(&row["column"])?;
        if line <= header || line >= code || col >= bytes.len() {
            return Err(bad());
        }
        let local = navigation::lookup(&bytes, line + 1, col + 1).ok_or_else(bad)?;
        if row["old"] != local.name || local.definition.line != line + 1 {
            return Err(bad());
        }
        let edits = navigation::rename(
            &bytes,
            line + 1,
            col + 1,
            row["name"].as_str().ok_or_else(bad)?,
            hu,
        )?;
        let starts: Vec<_> = std::iter::once(0)
            .chain(
                bytes
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &b)| (b == b'\n').then_some(i + 1)),
            )
            .collect();
        for (span, replacement) in edits.into_iter().rev() {
            let at = starts[span.line - 1];
            bytes.splice(
                at + span.start - 1..at + span.end - 1,
                encode(&replacement)?,
            );
        }
    }
    let rewritten = calls::rewrite(&bytes, name, &order, hu)?;
    let source = WINDOWS_1250.decode_without_bom_handling(&rewritten).0;
    let mut final_lines: Vec<_> = source.split('\n').collect();
    if final_lines.len() != draft.len() {
        return Err(bad());
    }
    final_lines.splice(header..=draft_code, text("declaration")?.split('\n'));
    let result = final_lines.join("\n");
    let (encoded, errors) = diagnostics(&result, hu);
    if let Some(first) = errors.as_array().and_then(|v| v.first()) {
        return Err(format!(
            "{} · {}",
            first["range"]["start"]["line"].as_u64().unwrap_or(0) + 1,
            first["message"].as_str().unwrap_or_default()
        ));
    }
    calls::validate(&encoded.ok_or_else(bad)?, name, hu)?;
    Ok(json!({"text":result,"calls":symbol.references.iter().map(|s|s.line-1).collect::<Vec<_>>()}))
}
