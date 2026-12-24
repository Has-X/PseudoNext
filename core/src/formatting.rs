//! Layout-only formatting for a complete Windows-1250 project.
use super::{Program, parse};
use encoding_rs::WINDOWS_1250;

/// Return decoded source, or no edit if parsing or safe reformatting fails.
/// The parser must see the same tokens at the same block depths on both passes.
pub fn format_source(bytes: &[u8], tab_size: usize) -> Option<String> {
    // Ignore nonsensical editor options before multiplying them across a project.
    if !(1..=256).contains(&tab_size) {
        return None;
    }
    let source = WINDOWS_1250.decode_without_bom_handling_and_without_replacement(bytes)?;
    let program = parse::parse(bytes).ok()?;
    let masked = parse::mask_comments(&source).ok()?;
    let before = layout(&masked, &program)?;
    let formatted = render(&source, &before, tab_size)?;
    if formatted == source {
        return Some(formatted);
    }
    let (encoded, _, errors) = WINDOWS_1250.encode(&formatted);
    if errors {
        return None;
    }
    let after_program = parse::parse(&encoded).ok()?;
    let after_mask = parse::mask_comments(&formatted).ok()?;
    let after = layout(&after_mask, &after_program)?;
    for (a, b) in before.iter().zip(&after) {
        match (a, b) {
            (None, None) => (),
            (Some((d, x)), Some((e, y)))
                if d == e && x.iter().map(|t| t.1).eq(y.iter().map(|t| t.1)) => {}
            _ => return None,
        }
    }
    if before.len() != after.len() || render(&formatted, &after, tab_size)? != formatted {
        return None;
    }
    Some(formatted)
}

// Only algorithm lines have tokens. Constants, type declarations, fixed-width
// tables, empty lines and standalone comments are copied byte-for-byte.
type Line<'a> = Option<(usize, Vec<(usize, &'a str)>)>;

fn layout<'a>(masked: &'a str, program: &Program) -> Option<Vec<Line<'a>>> {
    let rows: Vec<_> = masked.lines().collect();
    let mut starts = vec![false; rows.len()];
    starts[program.body.first()?.0.0 - 1] = true;
    for routine in program.routines.values() {
        let first = routine
            .body
            .first()
            .map(|s| s.0.0)
            .or_else(|| routine.result.as_ref().map(|(pos, _)| pos.0))?;
        // The last non-comment line before the first statement is the signature.
        let signature = rows[..first - 1]
            .iter()
            .rposition(|r| !r.trim_matches(' ').is_empty())?;
        starts[signature] = true;
    }
    let mut result = Vec::with_capacity(rows.len());
    let mut levels = Vec::new();
    for (raw, start) in rows.into_iter().zip(starts) {
        let row = raw.trim_end_matches(' ');
        if start {
            levels.clear();
            levels.push(0);
        } else if parse::header(row).is_some() {
            levels.clear();
        }
        if levels.is_empty() || row.is_empty() {
            result.push(None);
            continue;
        }
        let tokens = parse::format_tokens(row)?;
        let indent = tokens.first()?.0;
        while levels.last().is_some_and(|&n| n > indent) {
            levels.pop();
        }
        if *levels.last()? < indent {
            levels.push(indent);
        }
        result.push(Some((levels.len() - 1, tokens)));
    }
    Some(result)
}

fn prefix_position(previous: &str) -> bool {
    matches!(
        previous,
        "" | "("
            | "["
            | ","
            | ":"
            | ".."
            | "<-"
            | "if"
            | "until"
            | "while"
            | "return"
            | "NOT"
            | "AND"
            | "OR"
            | "IN"
            | "DIV"
            | "MOD"
            | "+"
            | "-"
            | "*"
            | "/"
            | "//"
            | "%"
            | "**"
            | "="
            | "<>"
            | "<"
            | ">"
            | "<="
            | ">="
    )
}

fn render(source: &str, plan: &[Line<'_>], tab_size: usize) -> Option<String> {
    let mut out = String::with_capacity(source.len());
    for (i, full) in source.split_inclusive('\n').enumerate() {
        let Some((depth, tokens)) = plan.get(i)? else {
            out.push_str(full);
            continue;
        };
        let row = full
            .strip_suffix("\r\n")
            .or_else(|| full.strip_suffix('\n'))
            .unwrap_or(full);
        let offsets: Vec<_> = row
            .char_indices()
            .map(|(n, _)| n)
            .chain(std::iter::once(row.len()))
            .collect();
        let width = depth.checked_mul(tab_size)?;
        let mut end = 0;
        let mut previous = "";
        let mut unary = false;
        for &(col, token) in tokens {
            let at = *offsets.get(col)?;
            let gap = row.get(end..at)?;
            if previous.is_empty() {
                if gap.trim_matches(' ').is_empty() {
                    out.try_reserve(width).ok()?;
                    out.extend(std::iter::repeat_n(' ', width));
                } else {
                    // A leading block comment also participates in the parser's
                    // indentation count. Never move or cut into its contents.
                    if width != col {
                        return None;
                    }
                    out.push_str(gap);
                }
            } else if !gap.trim_matches(' ').is_empty() {
                out.push(' ');
                out.push_str(gap.trim_matches(' '));
                out.push(' ');
            } else {
                let attached = unary
                    || matches!(token, ")" | "]" | "," | ":" | "." | "..")
                    || matches!(previous, "(" | "[" | "." | ".." | "#")
                    || (matches!(token, "(" | "[") && !prefix_position(previous));
                if !attached {
                    out.push(' ');
                }
            }
            out.push_str(token);
            unary = matches!(token, "+" | "-") && prefix_position(previous);
            previous = token;
            end = at + token.len();
        }
        let suffix = row.get(end..)?;
        if !suffix.trim_matches(' ').is_empty() {
            out.push(' ');
            out.push_str(suffix.trim_start_matches(' '));
        }
        out.push_str(&full[row.len()..]);
    }
    Some(out)
}
