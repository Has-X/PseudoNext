use super::{Constants, Kind, Pos, Result, Value};
use std::collections::BTreeMap;

pub(super) type Types = BTreeMap<String, Kind>;

fn identifier(name: &str) -> bool {
    name.starts_with(char::is_alphabetic) && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}
fn scalar(name: &str) -> Option<Kind> {
    match name {
        "Integer" | "Egész" => Some(Kind::Int),
        "Float" | "Valós" => Some(Kind::Real),
        "String" | "Sztring" => Some(Kind::Text),
        "Logical" | "Logikai" => Some(Kind::Bool),
        "Character" | "Karakter" => Some(Kind::Char),
        "Integer set" | "Egészhalmaz" | "Egész halmaz" => Some(Kind::IntSet),
        "Character set" | "Karakterhalmaz" | "Karakter halmaz" => Some(Kind::CharSet),
        "Empty set" | "Üreshalmaz" => Some(Kind::EmptySet),
        _ => None,
    }
}
fn record_body(text: &str) -> Option<&str> {
    let rest = text
        .strip_prefix("Record")
        .or_else(|| text.strip_prefix("Rekord"))?;
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) && !rest.starts_with([';', '(']) {
        return None;
    }
    let rest = rest
        .trim_start()
        .strip_prefix(';')
        .unwrap_or(rest.trim_start())
        .trim();
    Some(
        rest.strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(rest),
    )
}

// The offset is measured in decoded characters: a single CP1250 byte can become several UTF-8 bytes.
fn offset(pos: Pos, text: &str, bytes: usize) -> Pos {
    Pos(pos.0, pos.1 + text[..bytes].chars().count())
}

fn type_ref(text: &str, pos: Pos, types: &Types, constants: &Constants) -> Result<Kind> {
    if matches!(text, "Textfile" | "TextFile" | "Text file" | "Szövegfájl") {
        return Ok(Kind::TextFile);
    }
    let file = text
        .strip_suffix(" element typed file")
        .or_else(|| text.strip_suffix(" typed file"))
        .or_else(|| text.strip_suffix(" elemű típusos fájl"))
        .or_else(|| text.strip_suffix(" típusos fájl"))
        .or_else(|| text.strip_prefix("Typed file "))
        .or_else(|| text.strip_prefix("Típusos fájl "));
    if let Some(elem) = file {
        let kind = type_ref(elem.trim(), pos, types, constants)?;
        if matches!(kind, Kind::TextFile | Kind::TypedFile(_)) {
            return Err(pos.err("Invalid typed file element"));
        }
        return Ok(Kind::TypedFile(kind.into()));
    }
    let resolve = |name: &str| {
        scalar(name)
            .or_else(|| types.get(name).cloned())
            .ok_or_else(|| pos.err("Unsupported type").with(name))
    };
    let Some((head, tail)) = text.split_once('[') else {
        return resolve(text);
    };
    let bad = || pos.err("Invalid array dimensions").with(text);
    let bounds = tail.strip_suffix(']').ok_or_else(bad)?;
    let words: Vec<_> = head.split_whitespace().collect();
    let (rank, rest) = match words.as_slice() {
        ["One", "dimensional", rest @ ..] | ["Egydimenziós", rest @ ..] => (Some(1), rest),
        ["Two", "dimensional", rest @ ..] | ["Kétdimenziós", rest @ ..] => (Some(2), rest),
        rest => (None, rest),
    };
    let element = match rest {
        [name @ .., "típusú", "adatokból", "álló", "tömb"]
        | [name @ .., "element", "type", "array"]
        | [name @ .., "array" | "tömb"] => name,
        name if rank.is_none() => name,
        _ => return Err(bad()),
    };
    if element.is_empty() || element.len() > 2 {
        return Err(bad());
    }
    let element = element.join(" ");
    let mut sizes = Vec::new();
    let mut index = head.len() + 1;
    for raw in bounds.split(',') {
        let name = raw.trim();
        let n = match constants.get(name) {
            Some(Value::Int(n)) => Some(*n),
            Some(_) => None,
            None => name.parse::<i32>().ok(),
        };
        let size = n.filter(|&x| x > 0).ok_or_else(|| {
            offset(pos, text, index + raw.len() - raw.trim_start().len())
                .err("Invalid array bound")
                .with(name)
        })?;
        sizes.push(size as usize);
        index += raw.len() + 1;
    }
    if sizes.len() > 2 || rank.is_some_and(|r| r != sizes.len()) {
        return Err(bad());
    }
    // String[N] is a single string field, not an array of strings.
    if sizes.len() == 1 && matches!(head.trim(), "String" | "Sztring") {
        return Ok(Kind::ShortText(sizes[0]));
    }
    let elem = resolve(&element)?;
    if matches!(elem, Kind::TextFile | Kind::TypedFile(_)) {
        return Err(pos.err("Invalid typed file element"));
    }
    Ok(Kind::Array(sizes, elem.into()))
}

// Commas inside a matrix bound are not field delimiters.
fn fields(
    text: &str,
    pos: Pos,
    out: &mut super::Fields,
    types: &Types,
    constants: &Constants,
) -> Result<()> {
    let mut in_bounds = false;
    let mut start = 0;
    for (i, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ';')))
    {
        match c {
            '[' => in_bounds = true,
            ']' => in_bounds = false,
            ',' | ';' if !in_bounds || i == text.len() => {
                let raw = &text[start..i];
                let item = raw.trim_start();
                let at = offset(pos, text, i - item.len());
                let (name, desc) = item
                    .split_once(char::is_whitespace)
                    .ok_or(at.err("Invalid record field"))?;
                if !identifier(name) || desc.trim().is_empty() {
                    return Err(at.err("Invalid record field").with(name));
                }
                if out.get(name).is_some() {
                    return Err(at.err("Duplicate record field").with(name));
                }
                let ty_pos = offset(at, item, item.len() - desc.trim_start().len());
                let ty = type_ref(desc.trim(), ty_pos, types, constants)?;
                if matches!(ty, Kind::TextFile | Kind::TypedFile(_)) {
                    return Err(ty_pos.err("Invalid typed file element"));
                }
                out.0.push((name.into(), ty));
                start = i + 1;
            }
            _ => (),
        }
    }
    Ok(())
}

pub(super) fn kind(text: &str, pos: Pos, types: &Types, constants: &Constants) -> Result<Kind> {
    if let Some(body) = record_body(text) {
        if body.trim().is_empty() {
            return Err(pos.err("Empty record"));
        }
        let mut map = super::Fields::default();
        fields(
            body,
            offset(pos, text, text.find(body).unwrap()),
            &mut map,
            types,
            constants,
        )?;
        Ok(Kind::Record(map.into()))
    } else {
        type_ref(text, pos, types, constants)
    }
}

// Resolve in declaration order. Reusing an earlier type shares its immutable shape.
pub(super) fn define(rows: &[(usize, &str)], constants: &Constants) -> Result<Types> {
    let mut types = Types::new();
    let mut lines = rows.iter().copied().peekable();
    while let Some((line, row)) = lines.next() {
        let pos = Pos(line, 1);
        let (name, rest) = row
            .split_once(char::is_whitespace)
            .ok_or(pos.err("Invalid type declaration"))?;
        let desc = rest.trim_start();
        if !identifier(name) || desc.is_empty() {
            return Err(pos.err("Invalid type declaration"));
        }
        if scalar(name).is_some() || types.contains_key(name) || constants.contains_key(name) {
            return Err(pos.err("Duplicate type").with(name));
        }
        let at = offset(pos, row, row.len() - desc.len());
        let ty = if let Some(body) = record_body(desc) {
            let mut map = super::Fields::default();
            if !body.trim().is_empty() {
                fields(
                    body,
                    offset(at, desc, desc.find(body).unwrap()),
                    &mut map,
                    &types,
                    constants,
                )?
            }
            while let Some((n, raw)) = lines.next_if(|(_, r)| r.starts_with(' ')) {
                fields(raw, Pos(n, 1), &mut map, &types, constants)?;
            }
            if map.is_empty() {
                return Err(at.err("Empty record").with(name));
            }
            Kind::Record(map.into())
        } else {
            type_ref(desc.trim_end(), at, &types, constants)?
        };
        types.insert(name.into(), ty);
    }
    Ok(types)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equivalent_declarations() {
        let constants = Constants::from([("N".to_owned(), Value::Int(501))]);
        let hu = define(
            &[
                (2, "P Rekord"),
                (3, "  X Egész"),
                (4, "  Y Valós"),
                (5, "A Egydimenziós P tömb[N]"),
                (6, "B Kétdimenziós Egész tömb[2, 3]"),
            ],
            &constants,
        )
        .unwrap();
        let en = define(
            &[
                (2, "P Record X Integer, Y Float"),
                (3, "A One dimensional P array[501]"),
                (4, "B Two dimensional Integer array[2,3]"),
            ],
            &constants,
        )
        .unwrap();
        assert_eq!(hu, en);
        assert_eq!(en["A"], Kind::Array(vec![501], en["P"].clone().into()));
        assert_eq!(en["B"], Kind::Array(vec![2, 3], Kind::Int.into()));
    }
    #[test]
    fn compound_types() {
        let t = define(
            &[
                (2, "DATE Record"),
                (3, "  YEAR Integer"),
                (4, "PERSON Record"),
                (5, "  NAME String[30]"),
                (6, "  BIRTHDATE DATE"),
                (7, "NUMBERS One dimensional Integer element type array[5]"),
            ],
            &Constants::new(),
        )
        .unwrap();
        let Kind::Record(fields) = &t["PERSON"] else {
            panic!()
        };
        assert_eq!(fields["BIRTHDATE"], t["DATE"]);
        assert_eq!(fields["NAME"], Kind::ShortText(30));
        assert_eq!(t["NUMBERS"], Kind::Array(vec![5], Kind::Int.into()));
    }
    #[test]
    fn field_boundaries() {
        let t = define(
            &[
                (2, "P Record;X Float;Y Float"),
                (3, "T Record M Integer[2,3], A P"),
            ],
            &Constants::new(),
        )
        .unwrap();
        let Kind::Record(fields) = &t["T"] else {
            panic!()
        };
        assert_eq!(fields["A"], t["P"]);
        assert_eq!(fields["M"], Kind::Array(vec![2, 3], Kind::Int.into()));
    }
    #[test]
    fn rejects_bad_declarations() {
        for (row, msg) in [
            ("X Rekord A Egész, A Egész", "Duplicate record field"),
            ("A Egész[0]", "Invalid array bound"),
            (
                "A Two dimensional Integer array[7]",
                "Invalid array dimensions",
            ),
            ("R Record", "Empty record"),
            ("A Q", "Unsupported type"),
        ] {
            assert_eq!(
                define(&[(3, row)], &Constants::new()).unwrap_err().message,
                msg
            );
        }
        let e = define(&[(5, "A Egész[2, N]")], &Constants::new()).unwrap_err();
        assert_eq!((e.line, e.column), (5, 12));
    }
}
