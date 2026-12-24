//! Parameter help for incomplete projects. We read only the declaration tables
//! and the cursor's statement; no parse or execution of the project is needed.
use crate::{completion, parse};
use encoding_rs::WINDOWS_1250;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub label: String,
    pub parameters: Vec<String>,
    pub active: usize,
    pub documentation: String,
}

// Parenthesized subexpressions, array indices and sets each own their commas.
// The current line is a statement boundary, even in an unfinished document.
fn call_at(before: &str) -> Option<(&str, usize)> {
    let mut stack = Vec::new();
    for (i, c) in before.char_indices() {
        match c {
            '(' | '[' => {
                let left = before[..i].trim_end();
                let name = &left[left
                    .trim_end_matches(|c: char| c.is_alphanumeric() || c == '_')
                    .len()..];
                let named = c == '('
                    && parse::ident(name)
                    && !matches!(
                        name,
                        "if" | "while"
                            | "until"
                            | "return"
                            | "NOT"
                            | "AND"
                            | "OR"
                            | "DIV"
                            | "MOD"
                            | "IN"
                    );
                stack.push((c, named.then_some(name), 0usize));
            }
            ')' | ']' => {
                if !matches!((stack.pop()?.0, c), ('(', ')') | ('[', ']')) {
                    return None;
                }
            }
            ',' => {
                if let Some((_, _, n)) = stack.last_mut() {
                    *n += 1
                }
            }
            _ => {}
        }
    }
    stack
        .into_iter()
        .rev()
        .find_map(|(_, name, n)| name.map(|name| (name, n)))
}

fn documentation(name: &str, hu: bool) -> String {
    let (en, hungarian) = match name {
        "ABS" => ("Absolute value of x.", "Az x abszolút értéke."),
        "EXP" => ("Raise e to the power x.", "Az e szám x-edik hatványa."),
        "LOG" => (
            "Natural logarithm of positive x.",
            "A pozitív x természetes alapú logaritmusa.",
        ),
        "SIN" => ("Sine of x in radians.", "A radiánban megadott x szinusza."),
        "COS" => (
            "Cosine of x in radians.",
            "A radiánban megadott x koszinusza.",
        ),
        "SQR" => ("Square of x.", "Az x négyzete."),
        "SQRT" => (
            "Square root of nonnegative x.",
            "A nemnegatív x négyzetgyöke.",
        ),
        "POW" => ("Raise x to the power y.", "Az x szám y-adik hatványa."),
        "RANDOM" => (
            "Random integer from 0 to n−1.",
            "Véletlen egész 0 és n−1 között.",
        ),
        "RANDOMSEED" => (
            "Set the random seed to n.",
            "Az n lesz a véletlenszám-generátor kezdőértéke.",
        ),
        "ASC" => (
            "Windows-1250 code of c.",
            "A c karakter Windows-1250 kódja.",
        ),
        "CHR" => (
            "Character with Windows-1250 code n (0–255).",
            "Az n Windows-1250 kódú karakter (0–255).",
        ),
        "STR" => (
            "Convert number x to a string.",
            "Az x szám sztringgé alakítása.",
        ),
        "FSTR" | "VSTR" => (
            "Format x with n decimal places.",
            "Az x formázása n tizedesjeggyel.",
        ),
        "VAL" => (
            "Convert string s to a number.",
            "Az s sztring számmá alakítása.",
        ),
        "ISNUM" | "SZAM" => (
            "Test whether s is numeric.",
            "Megadja, hogy az s sztring számot tartalmaz-e.",
        ),
        "INT" => ("Truncate x towards zero.", "Az x csonkítása nulla felé."),
        "ROUND" => (
            "Round x to the nearest integer, ties to even.",
            "Kerekítés a legközelebbi egészre, félúton a párosra.",
        ),
        "LENGTH" => (
            "Number of characters in s.",
            "Az s sztring karaktereinek száma.",
        ),
        "COPY" => (
            "Copy up to n characters of s starting at position i (one-based).",
            "Az s sztring i-edik karakterétől legfeljebb n karakter másolása. Az első index 1.",
        ),
        "POS" => (
            "First position of s in t, or 0 if absent.",
            "Az s első előfordulása a t sztringben, vagy 0, ha nincs találat.",
        ),
        "LFILL" | "BALTOLT" => (
            "Pad s on the left with spaces to width n.",
            "Az s kitöltése balról szóközökkel n hosszúságúra.",
        ),
        "RFILL" | "JOBBTOLT" => (
            "Pad s on the right with spaces to width n.",
            "Az s kitöltése jobbról szóközökkel n hosszúságúra.",
        ),
        "LFILLCH" | "BALTOLTCH" => (
            "Pad s on the left with character c to width n.",
            "Az s kitöltése balról a c karakterrel n hosszúságúra.",
        ),
        "RFILLCH" | "JOBBTOLTCH" => (
            "Pad s on the right with character c to width n.",
            "Az s kitöltése jobbról a c karakterrel n hosszúságúra.",
        ),
        "READCHAR" | "JELBE" => (
            "Read a character from set s.",
            "Karakter beolvasása az s halmazból.",
        ),
        "READKEY" | "BILLBE" => (
            "Accept a character from s or a special key from f. Output b indicates a special key.",
            "Az s karakterhalmazból vagy az f speciális billentyűk közül olvas. A b kimenet speciális billentyűt jelez.",
        ),
        "SIZE" | "MERET" => (
            "Storage size of x in bytes.",
            "Az x tárolási mérete bájtokban.",
        ),
        "TYPE" | "TIPUS" => ("Type description of x.", "Az x típusleírása."),
        "FILEEXISTS" | "FAJLVAN" => (
            "Test whether file s exists.",
            "Megadja, hogy létezik-e az s nevű fájl.",
        ),
        "EOF" | "FAJLVEGE" => (
            "Test for the end of file f.",
            "Megadja, hogy elértük-e az f fájl végét.",
        ),
        "FILESIZE" | "FAJLMERET" => (
            "Number of records in typed file f.",
            "Az f típusos fájl rekordjainak száma.",
        ),
        "POSITION" | "POZICIO" => (
            "Zero-based record position in f.",
            "Az f fájl aktuális rekordpozíciója nullától számítva.",
        ),
        "OPEN" | "NYIT" => (
            "Open file s using file variable f and mode m (I, O, A, I+, O+).",
            "Az s nevű fájl megnyitása az f fájlváltozóval, m módban (I, O, A, I+, O+).",
        ),
        "CLOSE" | "ZAR" => ("Close file f.", "Az f fájl bezárása."),
        "SEEK" | "POZICIONAL" => (
            "Move to zero-based record index i in f.",
            "Ugrás az f fájl i-edik rekordjára, nullától számítva.",
        ),
        "PRINTXY" | "IR" => (
            "Display s at column x and row y.",
            "Az s kiírása az x oszlopba, az y sorba.",
        ),
        "PRINTXYMC" | "KIIRAS" => (
            "Display s at column x and row y with highlight h.",
            "Az s kiírása az x oszlopba, az y sorba, h kiemeléssel.",
        ),
        "COLOR" | "KARSZIN" => ("Select color c (0–14).", "A c szín kiválasztása (0–14)."),
        "CLRSCR" | "KEPTORLES" => ("Clear the screen.", "A képernyő törlése."),
        "NORMAL" | "NORMALIR" => ("Use normal display.", "Normál megjelenítés."),
        "INVERSE" | "INVERZIR" => ("Use inverse display.", "Inverz megjelenítés."),
        "WAIT" | "VARAKOZAS" => ("Wait for the space key.", "Várakozás a szóköz lenyomására."),
        _ => ("Built-in routine.", "Beépített alprogram."),
    };
    (if hu { hungarian } else { en }).to_owned()
}

fn builtin(name: &str, hu: bool) -> Option<Signature> {
    let name = name.to_uppercase();
    let item = [hu, !hu].into_iter().find_map(|lang| {
        completion::language(lang)
            .remove(&name)
            .filter(|i| i.kind == "builtin")
    })?;
    let label = if item.detail.contains('(') {
        item.detail
    } else {
        format!("{}()", item.label)
    };
    let (_, args) = label.split_once('(')?;
    let parameters = args
        .strip_suffix(')')?
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Some(Signature {
        label,
        parameters,
        active: 0,
        documentation: documentation(&name, hu),
    })
}

fn routine(rows: &[String], cursor: usize, wanted: &str, hu: bool) -> Option<Signature> {
    let mut main = true;
    let mut cols = None;
    let mut declarations = BTreeMap::new();
    for (i, row) in rows.iter().enumerate() {
        if let Some(header) = parse::header(row) {
            cols = (!main).then_some(header);
            main = false;
            declarations.clear();
            continue;
        }
        let Some(columns) = cols.as_ref() else {
            continue;
        };
        let text = row.trim();
        if text.is_empty() || text.chars().all(|c| c == '_') {
            continue;
        }
        if let Some((name, params)) = text.split_once('(')
            && parse::ident(name.trim())
        {
            cols = None;
            if i == cursor || name.trim() != wanted {
                continue;
            }
            let (params, _) = params.split_once(')')?;
            let parameters: Vec<String> = params
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|param| {
                    declarations
                        .get(param)
                        .cloned()
                        .unwrap_or_else(|| param.to_owned())
                })
                .collect();
            let label = format!("{wanted}({})", parameters.join(", "));
            let doc = if hu {
                "Saját alprogram. I = bemenet, O = kimenet, I,O = bemenet és kimenet."
            } else {
                "User routine. I = input, O = output, I,O = input and output."
            };
            return Some(Signature {
                label,
                parameters,
                active: 0,
                documentation: doc.into(),
            });
        }
        let field = |k: usize| {
            row.chars()
                .skip(columns[k])
                .take(
                    columns
                        .get(k + 1)
                        .map_or(usize::MAX, |next| next - columns[k]),
                )
                .collect::<String>()
                .trim()
                .to_owned()
        };
        let name = field(1);
        let ty = field(2);
        let nature = field(3);
        if parse::ident(&name) && !ty.is_empty() {
            let mut parameter = format!("{name}: {ty}");
            if !nature.is_empty() {
                parameter.push_str(&format!(" [{nature}]"))
            }
            declarations.insert(name, parameter);
        }
    }
    None
}

/// One-based line and insertion column. The active parameter is zero-based.
pub fn help(bytes: &[u8], line: usize, column: usize, hu: bool) -> Option<Signature> {
    let index = line.checked_sub(1)?;
    let offset = column.checked_sub(1)?;
    let text = WINDOWS_1250.decode_without_bom_handling(bytes).0;
    let rows = completion::clean(&text, line, column)?;
    let before: String = rows.get(index)?.chars().take(offset).collect();
    let (name, active) = call_at(&before)?;
    let mut signature = builtin(name, hu).or_else(|| routine(&rows, index, name, hu))?;
    signature.active = active.min(signature.parameters.len().saturating_sub(1));
    Some(signature)
}
