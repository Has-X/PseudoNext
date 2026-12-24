use super::{Kind, Pos, Program, Result, types};
use std::sync::Arc;

// Prefer the original declaration when several records have the same layout.
// An alias may still share exactly the same shape as its original declaration.
fn declared_name<'a>(kind: &Kind, program: &'a Program) -> Option<&'a str> {
    let identity = program.types.iter().find(|(_, other)| match (kind, other) {
        (Kind::Record(a), Kind::Record(b)) => Arc::ptr_eq(a, b),
        (Kind::Array(d, a), Kind::Array(e, b)) => d == e && Arc::ptr_eq(a, b),
        _ => false,
    });
    identity
        .or_else(|| program.types.iter().find(|(_, other)| kind == *other))
        .map(|(name, _)| name.as_str())
}

fn component(kind: &Kind, program: &Program, hu: bool, pos: Pos) -> Result<String> {
    if matches!(kind, Kind::Record(_) | Kind::Array(..) | Kind::ShortText(_))
        && let Some(name) = declared_name(kind, program)
    {
        return Ok(name.to_owned());
    }
    describe(kind, program, hu, pos)
}

pub(super) fn describe(kind: &Kind, program: &Program, hu: bool, pos: Pos) -> Result<String> {
    let label = |en: &'static str, local: &'static str| if hu { local } else { en };
    let scalar = match kind {
        Kind::Int => label("Integer", "Egész"),
        Kind::Real => label("Float", "Valós"),
        Kind::Bool => label("Logical", "Logikai"),
        Kind::Char => label("Character", "Karakter"),
        Kind::Text => label("String", "Sztring"),
        Kind::ShortText(n) => return Ok(format!("{}[{n}]", label("String", "Sztring"))),
        Kind::IntSet => label("Integer set", "Egészhalmaz"),
        Kind::CharSet => label("Character set", "Karakterhalmaz"),
        Kind::EmptySet => return Err(pos.err("Empty set has no type")),
        Kind::TextFile => label("Textfile", "Szövegfájl"),
        Kind::TypedFile(elem) => {
            let item = component(elem, program, hu, pos)?;
            return Ok(format!(
                "{item} {}",
                label("element typed file", "elemű típusos fájl")
            ));
        }
        Kind::Array(dims, elem) => {
            let rank = match dims.len() {
                1 => label("One dimensional", "Egydimenziós"),
                2 => label("Two dimensional", "Kétdimenziós"),
                _ => return Err(pos.err("Invalid array dimensions")),
            };
            let item = component(elem, program, hu, pos)?;
            let sizes = dims
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",");
            return Ok(format!("{rank} {item} {}[{sizes}]", label("array", "tömb")));
        }
        Kind::Record(fields) => {
            let mut description = String::new();
            if let Some(name) = declared_name(kind, program) {
                description.push_str(name);
                description.push(' ');
            }
            description.push_str(label("Record", "Rekord"));
            for (field, ty) in fields.iter() {
                description.push(';');
                description.push_str(field);
                description.push(' ');
                description.push_str(&component(ty, program, hu, pos)?);
            }
            return Ok(description);
        }
    };
    Ok(scalar.into())
}

pub(super) fn parse_type(text: &str, program: &Program, pos: Pos) -> Result<Kind> {
    let text = text.trim();
    let invalid = || pos.err("Invalid type description").with(text);
    // TYPE on a named record includes both its name and its fields. Validate
    // the complete layout instead of blindly accepting a matching name.
    let mut definition = text;
    let mut named = None;
    if let Some((name, body)) = text.split_once(char::is_whitespace)
        && matches!(
            body.trim_start().split(';').next(),
            Some("Record" | "Rekord")
        )
    {
        named = Some(program.types.get(name).ok_or_else(invalid)?);
        definition = body.trim_start();
    }
    let ty =
        types::kind(definition, pos, &program.types, &program.constants).map_err(|_| invalid())?;
    if named.is_some_and(|decl| *decl != ty) {
        return Err(invalid());
    }
    Ok(ty)
}
