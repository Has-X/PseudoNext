//! Single-document navigation with one-based, half-open character columns.
use crate::{Declaration, Kind, Program, completion, parse, run};
use encoding_rs::WINDOWS_1250;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    pub line: usize,
    pub start: usize,
    pub end: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub definition: Span,
    pub references: Vec<Span>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Space {
    Constant,
    Type,
    Routine,
    Local(usize), // table header line
    Field(usize), // identity of a shared record layout, not structural equality
}
fn record_id(ty: &Kind) -> Option<Space> {
    if let Kind::Record(fields) = ty {
        Some(Space::Field(Arc::as_ptr(fields) as usize))
    } else {
        None
    }
}

#[derive(Default)]
struct Index {
    names: BTreeMap<(Space, String), Symbol>,
    fixed: BTreeMap<Span, Span>,
    unresolved_fields: BTreeSet<String>,
}

struct Token {
    text: String,
    span: Span,
}

fn tokens(line: usize, base: usize, s: &str) -> Vec<Token> {
    let mut result = Vec::new();
    let mut chars = s.chars().enumerate().peekable();
    while let Some((i, c)) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        if matches!(c, '\'' | '"') {
            for (_, ch) in chars.by_ref() {
                if ch == c {
                    break;
                }
            }
            continue;
        }
        let mut text = c.to_string();
        if c == '.' && chars.next_if(|(_, ch)| *ch == '.').is_some() {
            // A set range can end with a selector, e.g. [1..ITEM.QTY].
            // Its right operand starts a new path.
            text.push('.');
        } else if c.is_alphabetic() {
            while let Some((_, ch)) = chars.next_if(|(_, ch)| ch.is_alphanumeric() || *ch == '_') {
                text.push(ch)
            }
        }
        let start = base + i;
        let end = start + text.chars().count();
        result.push(Token {
            text,
            span: Span { line, start, end },
        });
    }
    result
}

impl Index {
    fn add(&mut self, space: Space, t: &Token, def: bool, cell: Option<Span>) {
        let key = (space, t.text.clone());
        let symbol = self.names.entry(key).or_insert_with(|| Symbol {
            name: t.text.clone(),
            definition: Span {
                line: 0,
                start: 0,
                end: 0,
            },
            references: vec![],
        });
        if def {
            symbol.definition = t.span
        } else {
            symbol.references.push(t.span)
        }
        if let Some(cell) = cell {
            self.fixed.insert(t.span, cell);
        }
    }

    fn at(&self, line: usize, column: usize) -> Option<(Space, &Symbol)> {
        let here = |span: &Span| span.line == line && span.start <= column && column < span.end;
        self.names.iter().find_map(|((space, _), sym)| {
            (sym.definition.line != 0 && (here(&sym.definition) || sym.references.iter().any(here)))
                .then_some((*space, sym))
        })
    }

    fn type_row(
        &mut self,
        program: &Program,
        ty: &Kind,
        row: &[Token],
        continuation: bool,
        cell: Option<Span>,
    ) {
        let mut field = continuation;
        let mut bounds = false;
        for (i, t) in row.iter().enumerate() {
            match t.text.as_str() {
                // In a continuation or after a separator the parser accepts
                // these words as existing field names.
                "Record" | "Rekord" if i == 0 && !continuation => field = true,
                "[" => bounds = true,
                "]" => bounds = false,
                "," | ";" if !bounds => field = true,
                name if parse::ident(name) => {
                    if field {
                        if let Some(space) = record_id(ty) {
                            self.add(space, t, true, cell)
                        }
                        field = false;
                    } else if bounds && program.constants.contains_key(name) {
                        self.add(Space::Constant, t, false, cell)
                    } else if program.types.contains_key(name) {
                        self.add(Space::Type, t, false, cell)
                    }
                }
                _ => (),
            }
        }
    }

    fn code(&mut self, program: &Program, scope: usize, decl: &[Declaration], row: &[Token]) {
        let mut current: Option<&Kind> = None;
        let mut indices = vec![];
        let mut calls = vec![];
        for (i, t) in row.iter().enumerate() {
            let name = t.text.as_str();
            let next = row.get(i + 1).map(|w| w.text.as_str());
            match name {
                "[" => {
                    indices.push(current.take());
                    continue;
                }
                "]" => {
                    current = match indices.pop().flatten() {
                        Some(Kind::Array(_, element)) => Some(element.as_ref()),
                        _ => None,
                    };
                    continue;
                }
                "(" => {
                    // A user routine's result type is not declared. Never bind a field
                    // on its result to a same-named field on the final argument.
                    calls.push(i > 0 && program.routines.contains_key(&row[i - 1].text));
                    current = None;
                    continue;
                }
                ")" => {
                    if calls.pop() == Some(true) {
                        current = None;
                    }
                    continue;
                }
                "." => continue,
                _ => (),
            }
            if i > 0 && row[i - 1].text == "." && parse::ident(name) {
                if let Some(ty @ Kind::Record(fields)) = current
                    && let Some(kind) = fields.get(name)
                {
                    self.add(record_id(ty).unwrap(), t, false, None);
                    current = Some(kind);
                } else {
                    self.unresolved_fields.insert(name.to_owned());
                    current = None;
                }
                continue;
            }
            current = None;
            if !parse::ident(name) {
                continue;
            }
            if next == Some("(") {
                if program.routines.contains_key(name) {
                    self.add(Space::Routine, t, false, None)
                }
            } else if let Some(d) = decl.iter().find(|d| d.name == name) {
                self.add(Space::Local(scope), t, false, None);
                current = Some(&d.kind);
            } else if program.constants.contains_key(name) {
                self.add(Space::Constant, t, false, None)
            } else if program.types.contains_key(name)
                && i >= 2
                && row[i - 1].text == "("
                && matches!(
                    row[i - 2].text.as_str(),
                    "TYPE" | "SIZE" | "TIPUS" | "MERET"
                )
                && next == Some(")")
            {
                self.add(Space::Type, t, false, None)
            }
        }
    }

    fn build(bytes: &[u8]) -> Option<Self> {
        let program = parse(bytes).ok()?;
        let source = WINDOWS_1250.decode_without_bom_handling_and_without_replacement(bytes)?;
        let masked = parse::mask_comments(&source).ok()?;
        let rows: Vec<_> = masked
            .lines()
            .enumerate()
            .map(|(i, row)| (i + 1, row.trim_end_matches(' ')))
            .filter(|(_, r)| !r.is_empty())
            .collect();
        let mut idx = Self::default();
        let mut types = false;
        let mut current = None;
        let mut offset = 0;
        while let Some(&(line, row)) = rows.get(offset) {
            if parse::header(row).is_some() {
                break;
            }
            offset += 1;
            if matches!(row, "Constant" | "Konstans") {
                continue;
            }
            if matches!(row, "Type" | "Típus") {
                types = true;
                continue;
            }
            let words = tokens(line, 1, row);
            let name = words.first()?;
            if !types {
                idx.add(Space::Constant, name, true, None);
                idx.code(&program, 0, &[], &words[1..]);
            } else if row.starts_with(' ') {
                idx.type_row(&program, current?, &words, true, None);
            } else {
                current = program.types.get(&name.text);
                idx.add(Space::Type, name, true, None);
                idx.type_row(&program, current?, &words[1..], false, None);
            }
        }
        let mut main = true;
        while offset < rows.len() {
            let (scope, header) = rows[offset];
            let cols = parse::header(header)?;
            let start = offset + 2;
            let block = rows.get(start..)?;
            let count = block
                .iter()
                .position(|(_, row)| parse::header(row).is_some())
                .unwrap_or(block.len());
            let block = &block[..count];
            offset = start + count;
            let decl = if main {
                &program.declarations
            } else {
                // A routine's header follows its declaration table.
                block.iter().enumerate().find_map(|(i, (_, row))| {
                    let name = row.split_once('(')?.0.trim();
                    let f = program.routines.get(name)?;
                    (f.declarations.len() == i).then_some(&f.declarations)
                })?
            };
            for ((line, row), d) in block.iter().zip(decl) {
                let field = |a: usize, b: usize| {
                    let value: String = row.chars().skip(a).take(b - a).collect();
                    let cell = Span {
                        line: *line,
                        start: a + 1,
                        end: a + 1 + value.chars().count(),
                    };
                    (tokens(*line, a + 1, &value), cell)
                };
                let (names, cell) = field(cols[1], cols[2]);
                let name = names.first()?;
                if name.text != d.name {
                    return None;
                }
                idx.add(Space::Local(scope), name, true, Some(cell));
                let (ty, cell) = field(cols[2], cols[3]);
                idx.type_row(&program, &d.kind, &ty, false, Some(cell));
            }
            for (i, &(line, row)) in block.get(decl.len()..)?.iter().enumerate() {
                let words = tokens(line, 1, row);
                let body = if i == 0 && !main {
                    idx.add(Space::Routine, words.first()?, true, None);
                    &words[1..]
                } else {
                    words.as_slice()
                };
                idx.code(&program, scope, decl, body);
            }
            main = false;
        }
        Some(idx)
    }
}

pub fn lookup(bytes: &[u8], line: usize, column: usize) -> Option<Symbol> {
    let idx = Index::build(bytes)?;
    idx.at(line, column).map(|(_, sym)| sym.clone())
}

fn collides(a: Space, b: Space) -> bool {
    match (a, b) {
        (Space::Field(x), Space::Field(y)) => x == y,
        (Space::Field(_), _) | (_, Space::Field(_)) => false,
        (Space::Local(x), Space::Local(y)) => x == y,
        _ => true,
    }
}

pub fn rename(
    bytes: &[u8],
    line: usize,
    column: usize,
    new_name: &str,
    hu: bool,
) -> std::result::Result<Vec<(Span, String)>, String> {
    let msg = |english: &str, hungarian: &str| {
        if hu {
            hungarian.to_owned()
        } else {
            english.to_owned()
        }
    };
    let missing = || {
        msg(
            "No symbol at this position",
            "Nincs azonosító ezen a helyen",
        )
    };
    let invalid = || {
        msg(
            "Invalid or reserved identifier",
            "Érvénytelen vagy foglalt azonosító",
        )
    };
    let failed = || {
        msg(
            "Rename would invalidate the program",
            "Átnevezés után a program érvénytelen lenne",
        )
    };
    let idx = Index::build(bytes).ok_or_else(|| {
        msg(
            "Fix syntax errors before renaming",
            "Átnevezés előtt javítsd a szintaktikai hibákat",
        )
    })?;
    let (space, symbol) = idx.at(line, column).ok_or_else(missing)?;
    if new_name == symbol.name {
        return Ok(vec![]);
    }
    if !parse::ident(new_name)
        || WINDOWS_1250.encode(new_name).2
        || run::key_code(new_name).is_some()
        || [true, false]
            .iter()
            .any(|hu| completion::language(*hu).contains_key(new_name))
    {
        return Err(invalid());
    }
    if idx
        .names
        .keys()
        .any(|(s, n)| n == new_name && collides(space, *s))
    {
        return Err(msg(
            "Name already in use in this scope",
            "A név ebben a hatókörben már foglalt",
        ));
    }
    if matches!(space, Space::Field(_)) && idx.unresolved_fields.contains(&symbol.name) {
        return Err(msg(
            "Cannot resolve all field references",
            "Nem minden mezőhivatkozás oldható fel",
        ));
    }

    // Edit entire fixed-width cells to preserve all following columns even
    // when several references occur in one type expression.
    let mut groups: BTreeMap<Span, Vec<Span>> = BTreeMap::new();
    for &span in std::iter::once(&symbol.definition).chain(&symbol.references) {
        let area = idx.fixed.get(&span).copied().unwrap_or(span);
        groups.entry(area).or_default().push(span);
    }
    let mut starts = vec![0];
    starts.extend(
        bytes
            .iter()
            .enumerate()
            .filter(|(_, b)| **b == b'\n')
            .map(|(i, _)| i + 1),
    );
    let mut edits = vec![];
    let mut updated = bytes.to_vec();
    // CP1250 uses one byte per character, including accented identifiers.
    for (area, mut parts) in groups.into_iter().rev() {
        let base = starts[area.line - 1];
        let range = base + area.start - 1..base + area.end - 1;
        let fixed = idx.fixed.contains_key(&parts[0]);
        let replacement = if fixed {
            let mut chars: Vec<_> = WINDOWS_1250
                .decode_without_bom_handling(&bytes[range.clone()])
                .0
                .chars()
                .collect();
            parts.sort_unstable();
            for p in parts.into_iter().rev() {
                chars.splice(p.start - area.start..p.end - area.start, new_name.chars());
            }
            let width = area.end - area.start;
            while chars.last() == Some(&' ') {
                chars.pop();
            }
            if chars.len() > width {
                return Err(msg(
                    "Name does not fit the table column",
                    "A név nem fér el a táblázat oszlopában",
                ));
            }
            chars.resize(width, ' ');
            chars.into_iter().collect::<String>()
        } else {
            new_name.to_owned()
        };
        let (encoded, _, bad) = WINDOWS_1250.encode(&replacement);
        if bad {
            return Err(invalid());
        }
        updated.splice(range, encoded.iter().copied());
        edits.push((area, replacement));
    }
    let check = Index::build(&updated).ok_or_else(failed)?;
    if !check.names.values().any(|s| {
        s.name == new_name
            && s.definition == symbol.definition_of_length(new_name)
            && s.references.len() == symbol.references.len()
    }) {
        return Err(failed());
    }
    edits.reverse();
    Ok(edits)
}
impl Symbol {
    fn definition_of_length(&self, name: &str) -> Span {
        Span {
            end: self.definition.start + name.chars().count(),
            ..self.definition
        }
    }
}
