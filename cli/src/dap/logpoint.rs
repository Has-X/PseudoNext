//! Log templates use doubled braces for literal braces. Parse once, without
//! evaluating expressions until their source line actually executes.
use super::{debug_error, inspect::render_log};
use pszkod_core::{
    Program,
    debug::{CompiledExpression, Live, compile_expression},
};

enum Part {
    Literal(String),
    Expression(CompiledExpression),
}
pub(super) struct Template(Vec<Part>);

// Braces inside a quoted literal or a /* comment */ belong to the expression.
fn closing_brace(text: &str) -> Option<usize> {
    let mut chars = text.char_indices().peekable();
    let mut quote = None;
    let mut comment = false;
    while let Some((i, c)) = chars.next() {
        if comment {
            if c == '*' && chars.next_if(|&(_, c)| c == '/').is_some() {
                comment = false;
            }
        } else if quote.is_some() {
            if quote == Some(c) {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => quote = Some(c),
                '/' if chars.next_if(|&(_, c)| c == '*').is_some() => comment = true,
                '}' => return Some(i),
                '{' => return None,
                _ => (),
            }
        }
    }
    None
}

impl Template {
    pub(super) fn compile(
        program: &Program,
        line: usize,
        mut text: &str,
        hu: bool,
    ) -> Result<Self, String> {
        let malformed = || {
            if hu {
                "Hibás kapcsos zárójel vagy üres kifejezés a naplóüzenetben"
            } else {
                "Unmatched brace or empty expression in log message"
            }
            .to_owned()
        };
        let mut parts = vec![];
        let mut literal = String::new();
        while let Some(i) = text.find(['{', '}']) {
            literal.push_str(&text[..i]);
            let brace = text.as_bytes()[i] as char;
            text = &text[i + 1..];
            if let Some(after) = text.strip_prefix(brace) {
                literal.push(brace);
                text = after;
                continue;
            }
            if brace == '}' {
                return Err(malformed());
            }
            let end = closing_brace(text).ok_or_else(malformed)?;
            let expr = text[..end].trim();
            if expr.is_empty() {
                return Err(malformed());
            }
            if !literal.is_empty() {
                parts.push(Part::Literal(std::mem::take(&mut literal)))
            }
            let parsed = compile_expression(program, line, expr)
                .map_err(|e| format!("{{{expr}}}: {}", debug_error(e, hu)))?;
            parts.push(Part::Expression(parsed));
            text = &text[end + 1..];
        }
        literal.push_str(text);
        if !literal.is_empty() {
            parts.push(Part::Literal(literal))
        }
        Ok(Self(parts))
    }
    pub(super) fn render(&self, live: &mut Live<'_>, hu: bool) -> String {
        let mut out = String::new();
        for part in &self.0 {
            match part {
                Part::Literal(text) => out.push_str(text),
                Part::Expression(expr) => match live.evaluate_compiled(expr) {
                    Ok(var) => out.push_str(&render_log(var, hu)),
                    Err(e) => out.push_str(&format!("<{}>", debug_error(e, hu))),
                },
            }
        }
        out
    }
}
