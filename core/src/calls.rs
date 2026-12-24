//! Signature refactoring. Only argument lists change here. The caller applies
//! the matching declaration edit and validates the resulting whole document.
use crate::{Declaration, Expr, Key, Kind, Selector, Value, navigation, parse};
use encoding_rs::WINDOWS_1250;
use std::result::Result;

/// A retained parameter is Ok(original zero-based index); an added one is
/// Err(expression to insert at every call). These edits preserve line numbers.
/// The new expression must parse in each caller, and may refer to its locals.
pub fn rewrite(
    bytes: &[u8],
    name: &str,
    order: &[Result<usize, String>],
    hu: bool,
) -> Result<Vec<u8>, String> {
    process(bytes, name, Some(order), hu)
}

/// Check final argument counts and statically identifiable type/reference
/// mismatches without executing any expressions.
pub fn validate(bytes: &[u8], name: &str, hu: bool) -> Result<(), String> {
    process(bytes, name, None, hu).map(drop)
}

fn process(
    bytes: &[u8],
    name: &str,
    order: Option<&[Result<usize, String>]>,
    hu: bool,
) -> Result<Vec<u8>, String> {
    let message = |h: &str, e: &str| format!("{name}: {}", if hu { h } else { e });
    let bad = || message("A hívások nem azonosíthatók.", "Cannot resolve calls.");
    let program = parse(bytes).map_err(|_| bad())?;
    let target = program.routines.get(name).ok_or_else(bad)?;
    let count = target.params.len();
    let mut retained = vec![false; count];
    if let Some(order) = order {
        for &i in order.iter().filter_map(|x| x.as_ref().ok()) {
            if i >= count || retained[i] {
                return Err(message(
                    "Hibás paramétersorrend.",
                    "Invalid parameter order.",
                ));
            }
            retained[i] = true;
        }
    }
    let text = WINDOWS_1250
        .decode_without_bom_handling_and_without_replacement(bytes)
        .ok_or_else(bad)?;
    let masked = parse::mask_comments(&text).map_err(|_| bad())?;
    let rows: Vec<_> = masked.lines().collect();
    // Identify each table's signature using its actual declaration count.
    // The main program has no signature.
    let significant: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.trim().is_empty())
        .collect();
    let mut scopes = std::collections::BTreeMap::new();
    scopes.insert(0, &program.declarations);
    let mut definition = None;
    for (i, _) in significant
        .iter()
        .enumerate()
        .filter(|(_, (_, r))| parse::header(r).is_some())
        .skip(1)
    {
        let (line, routine) = significant[i + 2..]
            .iter()
            .enumerate()
            .find_map(|(n, &(line, row))| {
                let id = row.split_once('(')?.0.trim();
                let routine = program.routines.get(id)?;
                (routine.declarations.len() == n).then_some((line, routine))
            })
            .ok_or_else(bad)?;
        scopes.insert(line, &routine.declarations);
        if std::ptr::eq(routine, target) {
            definition = Some(line);
        }
    }
    let line = definition.ok_or_else(bad)?;
    let symbol = navigation::lookup(bytes, line + 1, 1)
        .filter(|s| s.name == name && s.definition.line == line + 1)
        .ok_or_else(bad)?;
    let mut starts = vec![0];
    starts.extend(
        bytes
            .iter()
            .enumerate()
            .filter_map(|(i, &b)| (b == b'\n').then_some(i + 1)),
    );
    let mut refs = symbol.references;
    refs.sort_by_key(|s| (s.line, s.start));
    let mut out = bytes.to_vec();
    // Innermost and rightmost calls are processed first. Original CP1250
    // columns are byte offsets. Only nested edits shift the enclosing ranges.
    let mut changes = Vec::<(usize, isize)>::new();
    let mut previous_line = None;
    for span in refs.into_iter().rev() {
        let line = span.line - 1;
        let base = starts[line];
        if previous_line != Some(line) {
            changes.clear();
            previous_line = Some(line);
        }
        let error = |h: &str, e: &str| format!("{}:{} {}", span.line, span.start, message(h, e));
        let caller = scopes.range(..=line).next_back().ok_or_else(bad)?.1;
        let tokens = parse::format_tokens(rows[line].trim()).ok_or_else(bad)?;
        let indent = rows[line].chars().take_while(|&c| c == ' ').count();
        let k = tokens
            .iter()
            .position(|&(col, t)| col + indent + 1 == span.start && t == name)
            .ok_or_else(bad)?;
        let (open, "(") = *tokens.get(k + 1).ok_or_else(bad)? else {
            return Err(bad());
        };
        let mut begin = base + indent + open + 1;
        if let Some(&(close, ")")) = tokens.get(k + 2) {
            // Preserve a comment inside empty parentheses when adding a parameter.
            begin = base + indent + close;
        }
        let offset = |original: usize| {
            original
                .checked_add_signed(
                    changes
                        .iter()
                        .filter(|(at, _)| *at < original)
                        .map(|(_, delta)| delta)
                        .sum(),
                )
                .ok_or_else(bad)
        };
        let mut start = begin;
        let mut args = Vec::new();
        let mut depth = 0usize;
        let mut end = None;
        for &(col, token) in &tokens[k + 2..] {
            let at = offset(base + indent + col)?;
            match token {
                "(" | "[" => depth += 1,
                "," | ")" if depth == 0 => {
                    let arg = out[start..at].trim_ascii();
                    if !arg.is_empty() || token == "," {
                        args.push(arg);
                    }
                    if token == ")" {
                        end = Some(at);
                        break;
                    }
                    start = at + 1;
                }
                ")" | "]" => depth = depth.checked_sub(1).ok_or_else(bad)?,
                _ => {}
            }
        }
        let end = end.ok_or_else(bad)?;
        if args.len() != count {
            return Err(error("Hibás argumentumszám.", "Wrong argument count."));
        }
        let expression = |value: &str| {
            parse::debug_expression(value, caller, &program.constants).map_err(|_| {
                error(
                    "Érvénytelen argumentum ebben a hívásban.",
                    "Invalid argument in this caller.",
                )
            })
        };
        if let Some(order) = order {
            if order.len() == count && order.iter().enumerate().all(|(i, r)| r == &Ok(i)) {
                continue;
            }
            for (i, arg) in args.iter().enumerate() {
                if !retained[i] && arg.windows(2).any(|p| p == b"/*") {
                    let source = WINDOWS_1250.decode_without_bom_handling(arg).0;
                    if parse::mask_comments(&source).map_err(|_| bad())? == source {
                        continue;
                    }
                    return Err(error(
                        "A törölt argumentum megjegyzést tartalmaz.",
                        "Removed argument contains a comment.",
                    ));
                }
            }
            let mut list = Vec::new();
            for (j, item) in order.iter().enumerate() {
                if j > 0 {
                    list.extend_from_slice(b", ");
                }
                match item {
                    Ok(i) => list.extend_from_slice(args[*i]),
                    Err(value) => {
                        let value = value.trim_matches(' ');
                        expression(value)?;
                        list.extend_from_slice(&WINDOWS_1250.encode(value).0);
                    }
                }
            }
            changes.push((begin, list.len() as isize - (end - begin) as isize));
            out.splice(begin..end, list);
        } else {
            for (slot, arg) in target.params.iter().zip(args) {
                let formal = &target.declarations[slot.1];
                let value = expression(&WINDOWS_1250.decode_without_bom_handling(arg).0)?;
                if !compatible(formal, &value, caller) {
                    return Err(format!(
                        "{} ({})",
                        error(
                            "Nem megfelelő típusú vagy nem írható argumentum.",
                            "Incompatible type or non-writable argument."
                        ),
                        formal.name
                    ));
                }
            }
        }
    }
    Ok(out)
}

fn compatible(formal: &Declaration, expr: &Expr, caller: &[Declaration]) -> bool {
    let by_ref = matches!(formal.kind, Kind::TextFile | Kind::TypedFile(_))
        || formal
            .nature
            .split([',', ' ', '/'])
            .any(|s| matches!(s, "O" | "IO"));
    let mut current = expr;
    let mut selectors = Vec::new();
    while let Expr::Access(parent, sel) = current {
        selectors.push(sel);
        current = parent;
    }
    let mut kind = match current {
        Expr::Load(slot) => caller[slot.1].kind.clone(),
        _ if by_ref => return false,
        Expr::Literal(v) | Expr::NamedConstant(v) => match v {
            Value::Int(_) => Kind::Int,
            Value::Real(_) => Kind::Real,
            Value::Text(_) => Kind::Text,
            Value::Bool(_) => Kind::Bool,
            Value::Char(_) => Kind::Char,
            Value::Composite(k, _) => k.clone(),
            Value::Set(s) => crate::sets::kind(s),
        },
        _ => return true, // Dynamic result type, checked by the interpreter.
    };
    for sel in selectors.into_iter().rev() {
        let (at, key) = match sel {
            Selector::Index(p, indices) => (*p, Key::Index(vec![1; indices.len()])),
            Selector::Field(p, name) => (*p, Key::Field(name.clone())),
        };
        let Ok(member) = kind.member(&key, at) else {
            return false;
        };
        kind = member.clone();
    }
    kind == formal.kind
        || (!by_ref
            && matches!(
                (&formal.kind, kind),
                (Kind::Int | Kind::Real, Kind::Int | Kind::Real)
                    | (
                        Kind::Text | Kind::ShortText(_),
                        Kind::Char | Kind::Text | Kind::ShortText(_)
                    )
                    | (Kind::IntSet | Kind::CharSet, Kind::EmptySet)
            ))
}

#[cfg(test)]
mod tests {
    use super::*;
    const HEADER: &str = "Description     Identifier      Type            Nature\n________________________________________________________\nValue           A               Integer         I";
    fn source(main: &str, head: &str) -> Vec<u8> {
        format!("{HEADER}\n{main}\n{HEADER}\n{head}\nWrite: A").into_bytes()
    }

    #[test]
    fn only_a_single_expression_valid_in_caller_is_allowed() {
        let src = source("F(A)", "F(A)");
        for bad in [
            "",
            "1, 2",
            "3)",
            "4\nWrite: 5",
            "0\n",
            "NOT_DECLARED",
            "/*",
            "🦊",
        ] {
            assert!(
                rewrite(&src, "F", &[Ok(0), Err(bad.into())], false).is_err(),
                "{bad}"
            );
        }
        assert!(rewrite(&src, "F", &[Ok(0), Ok(0)], false).is_err());
        assert!(rewrite(&src, "F", &[Ok(1)], true).is_err());
        let unused = source("Write: 1", "F(A)");
        assert_eq!(
            rewrite(&unused, "F", &[Err(String::new())], true).unwrap(),
            unused
        );
    }

    #[test]
    fn keep_inline_comments_and_distinguish_quoted_delimiters() {
        let src = source("F(/*keep*/)", "F()");
        validate(&src, "F", false).unwrap();
        assert_eq!(
            rewrite(&src, "F", &[Err("1".into())], false).unwrap(),
            source("F(/*keep*/1)", "F()")
        );
        let src = source("F(/*keep*/A)", "F(A)");
        validate(&src, "F", true).unwrap();
        assert!(rewrite(&src, "F", &[], true).is_err());
        assert_eq!(
            rewrite(&src, "F", &[Err("3".into()), Ok(0)], false).unwrap(),
            source("F(3, /*keep*/A)", "F(A)")
        );
        assert_eq!(
            rewrite(&source("F(\"/*\")", "F(A)"), "F", &[], true).unwrap(),
            source("F()", "F(A)")
        );
    }

    #[test]
    fn validate_checks_types_and_arity_without_running_code() {
        for expr in ["F()", "F(1,2)", "F(\"abc\")", "F(true)"] {
            assert!(validate(&source(expr, "F(A)"), "F", false).is_err());
        }
        for expr in ["F(A)", "F(2.5)", "F(1 DIV 0)"] {
            validate(&source(expr, "F(A)"), "F", true).unwrap();
        }
    }
}
