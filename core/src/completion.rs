//! Tolerant, read-only completion for unfinished Windows-1250 projects.
//! Never evaluate code or constants while collecting editor suggestions.
use encoding_rs::WINDOWS_1250;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub label: String,
    pub kind: String,
    pub detail: String,
}

type Items = BTreeMap<String, Completion>;
fn add(items: &mut Items, label: &str, kind: &str, detail: &str) {
    items.insert(
        label.to_owned(),
        Completion {
            label: label.into(),
            kind: kind.into(),
            detail: detail.into(),
        },
    );
}

pub(super) fn language(hu: bool) -> Items {
    let mut out = Items::new();
    let keywords = if hu {
        "Konstans Típus Be Ki igaz hamis"
    } else {
        "Constant Type Read Write true false"
    };
    for label in "if else while do repeat until for return AND OR NOT DIV MOD IN"
        .split_whitespace()
        .chain(keywords.split_whitespace())
        .chain(["else if"])
    {
        add(
            &mut out,
            label,
            "keyword",
            if hu { "kulcsszó" } else { "keyword" },
        );
    }
    let names = if hu {
        "Egész|Valós|Logikai|Karakter|Sztring|Rekord|Egydimenziós|Kétdimenziós|tömb|Egészhalmaz|Karakterhalmaz|Szövegfájl|Típusos fájl"
    } else {
        "Integer|Float|Logical|Character|String|Record|One dimensional|Two dimensional|array|Integer set|Character set|Textfile|Typed file"
    };
    for name in names.split('|') {
        add(&mut out, name, "type", if hu { "típus" } else { "type" })
    }
    for key in "ESC ENTER BACKSPACE TAB SPACE HOME END INSERT DELETE LEFT RIGHT UP DOWN PGUP PGDN F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12".split_whitespace() {
        add(&mut out,key,"constant",if hu {"billentyű"} else {"key"});
    }
    let common = "ABS(x) EXP(x) LOG(x) SIN(x) COS(x) SQR(x) SQRT(x) RANDOM(n) POW(x,y) RANDOMSEED(n) ASC(c) CHR(n) STR(x) VAL(s) INT(x) ROUND(x) LENGTH(s) COPY(s,i,n) POS(s,t)";
    let local = if hu {
        "VSTR(x,n) JOBBTOLT(s,n) JOBBTOLTCH(s,c,n) BALTOLT(s,n) BALTOLTCH(s,c,n) JELBE(s) BILLBE(s,f,b) MERET(x) TIPUS(x) SZAM(s) FAJLVAN(s) FAJLVEGE(f) FAJLMERET(f) POZICIO(f) NYIT(f,s,m) ZAR(f) POZICIONAL(f,i) IR(s,x,y) KIIRAS(s,x,y,h) KARSZIN(c) KEPTORLES INVERZIR NORMALIR VARAKOZAS"
    } else {
        "FSTR(x,n) RFILL(s,n) RFILLCH(s,c,n) LFILL(s,n) LFILLCH(s,c,n) READCHAR(s) READKEY(s,f,b) SIZE(x) TYPE(x) ISNUM(s) FILEEXISTS(s) EOF(f) FILESIZE(f) POSITION(f) OPEN(f,s,m) CLOSE(f) SEEK(f,i) PRINTXY(s,x,y) PRINTXYMC(s,x,y,h) COLOR(c) CLRSCR INVERSE NORMAL WAIT"
    };
    for sig in common.split_whitespace().chain(local.split_whitespace()) {
        let label = sig.split('(').next().unwrap();
        add(&mut out, label, "builtin", sig);
    }
    out
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
fn ident(s: &str) -> bool {
    s.starts_with(char::is_alphabetic) && s.chars().all(word)
}

// Mask comments and literal contents one character at a time to preserve table
// columns. Quotes close at the end of their line, comments may cross lines.
pub(super) fn clean(text: &str, line: usize, column: usize) -> Option<Vec<String>> {
    let mut comment = false;
    let mut rows = Vec::new();
    for (n, row) in text.split('\n').enumerate() {
        let mut quote = None;
        let mut chars = row.trim_end_matches('\r').chars().peekable();
        let mut masked = String::new();
        let mut at = 1;
        loop {
            if n + 1 == line && column == at && (comment || quote.is_some()) {
                return None;
            }
            let Some(ch) = chars.next() else { break };
            at += 1;
            if comment {
                if ch == '*' && chars.next_if_eq(&'/').is_some() {
                    if n + 1 == line && column == at {
                        return None;
                    }
                    comment = false;
                    masked.push(' ');
                    at += 1;
                }
                masked.push(' ');
            } else if let Some(q) = quote {
                if q == ch {
                    quote = None
                }
                masked.push(' ');
            } else if ch == '/' && chars.next_if_eq(&'*').is_some() {
                masked.push_str("  ");
                comment = true;
                at += 1;
            } else if matches!(ch, '\'' | '"') {
                quote = Some(ch);
                masked.push(' ');
            } else {
                masked.push(ch)
            }
        }
        if n + 1 == line && column > at {
            return None;
        }
        rows.push(masked);
    }
    Some(rows)
}

#[derive(Default)]
struct Symbols {
    shared: Items,
    scopes: Vec<Items>,
    scope: usize,
    records: BTreeMap<String, Items>,
    aliases: BTreeMap<String, String>,
}

pub(super) fn table(row: &str) -> Option<[usize; 3]> {
    let mut words = row.split_whitespace();
    let cols = match words.next()? {
        "Description" => ["Identifier", "Type", "Nature"],
        "Funkció" => ["Azonosító", "Típus", "Jelleg"],
        _ => return None,
    };
    if !words.take(3).eq(cols) {
        return None;
    }
    Some(cols.map(|word| row[..row.find(word).unwrap()].chars().count()))
}

fn fields(decl: &str, items: &mut Items) {
    let mut depth = 0;
    for field in decl.trim_matches(['(', ')', ';']).split(|c| {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => (),
        }
        depth == 0 && (c == ',' || c == ';')
    }) {
        if let Some((name, ty)) = field.trim().split_once(char::is_whitespace)
            && ident(name)
        {
            add(items, name, "field", ty.trim());
        }
    }
}

fn symbols(rows: &[String], line: usize) -> Symbols {
    let mut syms = Symbols::default();
    let mut types = false;
    let mut constants = false;
    let mut record = None;
    let mut columns = None;
    for (n, row) in rows.iter().enumerate() {
        if let Some(cols) = table(row) {
            syms.scopes.push(Items::new());
            if n < line {
                syms.scope = syms.scopes.len() - 1
            }
            columns = Some(cols);
            continue;
        }
        let text = row.trim();
        if text.is_empty() || text.chars().all(|c| c == '_') {
            continue;
        }
        if syms.scopes.is_empty() {
            match text {
                "Constant" | "Konstans" => {
                    constants = true;
                    continue;
                }
                "Type" | "Típus" => {
                    constants = false;
                    types = true;
                    continue;
                }
                _ => (),
            }
            if constants {
                let name = text.split(|c| !word(c)).next().unwrap();
                if ident(name) {
                    add(&mut syms.shared, name, "constant", "")
                }
            }
            if types {
                if row.starts_with(' ') {
                    if let Some(name) = &record {
                        fields(text, syms.records.get_mut(name).unwrap())
                    }
                    continue;
                }
                record = None;
                if let Some((name, desc)) = text.split_once(char::is_whitespace)
                    && ident(name)
                {
                    let desc = desc.trim();
                    add(&mut syms.shared, name, "type", desc);
                    let head = desc.split(|c| !word(c)).next().unwrap();
                    if matches!(head, "Record" | "Rekord") {
                        record = Some(name.to_owned());
                        fields(
                            desc[head.len()..].trim(),
                            syms.records.entry(name.into()).or_default(),
                        );
                    } else {
                        syms.aliases.insert(name.into(), desc.into());
                    }
                }
            }
        } else if let Some([a, b, c]) = columns {
            let part = |start: usize, end: usize| {
                row.chars()
                    .skip(start)
                    .take(end - start)
                    .collect::<String>()
                    .trim()
                    .to_owned()
            };
            let name = part(a, b);
            let ty = part(b, c);
            if ident(&name)
                && !ty.is_empty()
                && !text.contains("<-")
                && !text.contains('(')
                && !text.contains(':')
            {
                add(syms.scopes.last_mut().unwrap(), &name, "variable", &ty);
                continue;
            }
            columns = None;
            if syms.scopes.len() > 1
                && let Some((name, _)) = text.split_once('(')
                && ident(name.trim())
            {
                add(&mut syms.shared, name.trim(), "routine", text);
            }
        }
    }
    syms
}

// Walk a suffix such as TEAM[I].MEMBERS[J]. backwards, skipping expressions
// inside brackets rather than evaluating or attempting to parse them.
fn member_path(mut prefix: &str) -> Option<Vec<(&str, usize)>> {
    let mut path = vec![];
    while let Some(left) = prefix.trim_end().strip_suffix('.') {
        prefix = left.trim_end();
        let mut count = 0;
        while prefix.ends_with(']') {
            let mut depth = 0;
            let (index, _) = prefix.char_indices().rev().find(|&(_, c)| {
                match c {
                    ']' => depth += 1,
                    '[' => depth -= 1,
                    _ => (),
                }
                depth == 0
            })?;
            prefix = prefix[..index].trim_end();
            count += 1;
        }
        let rest = prefix.trim_end_matches(word);
        let id = &prefix[rest.len()..];
        if !ident(id) {
            return None;
        }
        path.push((id, count));
        prefix = rest;
    }
    path.reverse();
    Some(path)
}

impl Symbols {
    fn members(&self, items: &Items, prefix: &str) -> Option<Items> {
        let mut items = items;
        for (name, mut dims) in member_path(prefix)? {
            let mut ty = items.get(name)?.detail.as_str();
            let mut budget = self.aliases.len() + 1;
            loop {
                if let Some(alias) = self.aliases.get(ty) {
                    budget = budget.checked_sub(1)?;
                    ty = alias;
                    continue;
                }
                if dims == 0 {
                    break;
                }
                let head = ty.split_once('[')?.0.trim();
                ty = head
                    .split_whitespace()
                    .find(|s| self.records.contains_key(*s) || self.aliases.contains_key(*s))?;
                dims -= 1;
            }
            items = self.records.get(ty)?;
        }
        Some(items.clone())
    }
}

/// One-based line and insertion column in decoded Windows-1250 text.
pub fn complete(bytes: &[u8], line: usize, column: usize, hu: bool) -> Vec<Completion> {
    let Some(index) = line.checked_sub(1) else {
        return vec![];
    };
    let Some(offset) = column.checked_sub(1) else {
        return vec![];
    };
    let text = WINDOWS_1250.decode_without_bom_handling(bytes).0;
    let Some(rows) = clean(&text, line, column) else {
        return vec![];
    };
    let Some(row) = rows.get(index) else {
        return vec![];
    };
    let left: String = row.chars().take(offset).collect();
    let before = left.trim_end_matches(word);
    let prefix = left[before.len()..].to_uppercase();
    let syms = symbols(&rows, line);
    let mut items = language(hu);
    items.extend(syms.shared.clone());
    if let Some(global) = syms.scopes.first() {
        items.extend(global.clone())
    }
    if let Some(local) = syms.scopes.get(syms.scope) {
        items.extend(local.clone())
    }
    if before.trim_end().ends_with('.') {
        items = syms.members(&items, before).unwrap_or_default();
    }
    items
        .into_values()
        .filter(|item| item.label.to_uppercase().starts_with(&prefix))
        .collect()
}
