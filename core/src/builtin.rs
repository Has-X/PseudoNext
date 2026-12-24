use super::{Error, Pos, Value};
use super::{character, run};
use Value::{Bool, Char};
use Value::{Int, Real, Text};
use std::borrow::Cow;

pub(super) fn arity(name: &str) -> Option<usize> {
    match name {
        "CHR" | "LENGTH" | "ASC" | "ABS" | "ROUND" | "EXP" | "LOG" | "SIN" | "COS" | "SQR"
        | "SQRT" | "STR" | "VAL" | "INT" | "ISNUM" | "SZAM" => Some(1),
        "JOBBTOLT" | "RFILL" | "BALTOLT" | "LFILL" | "POW" | "POS" | "FSTR" | "VSTR" => Some(2),
        "JOBBTOLTCH" | "RFILLCH" | "BALTOLTCH" | "LFILLCH" | "COPY" => Some(3),
        _ => None,
    }
}

fn number(pos: Pos, value: &Value) -> Result<f64, Error> {
    match value {
        Int(i) => Ok(f64::from(*i)),
        Real(x) => Ok(*x),
        _ => Err(pos.err("Expected number")),
    }
}

fn string(pos: Pos, value: &Value) -> Result<Cow<'_, str>, Error> {
    match value {
        Text(s) => Ok(Cow::Borrowed(s)),
        Char(c) => Ok(Cow::Owned(character::decode(*c))),
        _ => Err(pos.err("Expected string")),
    }
}

// VAL and ISNUM deliberately share the same conversion rules.
fn parse_number(pos: Pos, text: &str) -> Result<Value, Error> {
    if text == "." {
        return Ok(Real(0.0));
    }
    let invalid = || pos.err("Invalid numeric string");
    if text.contains(['.', 'E', 'e']) {
        let value = text.parse::<f64>().map_err(|_| invalid())?;
        return run::real(value, pos);
    }
    text.parse::<i32>().map(Int).map_err(|error| {
        use std::num::IntErrorKind;
        match error.kind() {
            IntErrorKind::PosOverflow | IntErrorKind::NegOverflow => pos.err("Integer overflow!"),
            _ => invalid(),
        }
    })
}

// Fifteen significant digits and a signed, four-digit exponent.
fn scientific(value: f64) -> String {
    let formatted = format!("{value:.14E}");
    let Some((mantissa, exponent)) = formatted.split_once('E') else {
        return formatted;
    };
    let (sign, digits) = exponent
        .strip_prefix('-')
        .map_or(('+', exponent), |n| ('-', n));
    format!("{mantissa}E{sign}{digits:0>4}")
}

fn pad(text: &str, fill: &str, width: i32, left: bool) -> Value {
    let padding = fill.repeat((width as usize).saturating_sub(text.chars().count()));
    if left {
        Text(padding + text)
    } else {
        Text(text.to_owned() + &padding)
    }
}

pub(super) fn call(pos: Pos, name: &str, args: &[Value]) -> Result<Value, Error> {
    if arity(name) != Some(args.len()) {
        return Err(pos.err("Wrong argument count").with(name));
    }
    match (name, args) {
        ("ABS", [Int(n)]) => n.checked_abs().map(Int).ok_or(pos.err("Integer overflow!")),
        ("ABS", [Real(x)]) => Ok(Real(x.abs())),
        ("SQR", [Int(n)]) => n
            .checked_mul(*n)
            .map(Int)
            .ok_or(pos.err("Integer overflow!")),
        ("POW", [x, y]) => run::op(pos, "**", Real(number(pos, x)?), Real(number(pos, y)?)),
        ("EXP" | "LOG" | "SIN" | "COS" | "SQR" | "SQRT", [arg]) => {
            let x = number(pos, arg)?;
            let result = match name {
                "EXP" => x.exp(),
                "LOG" if x <= 0.0 => return Err(pos.err("Logarithm requires a positive number")),
                "LOG" => x.ln(),
                "SIN" => x.sin(),
                "COS" => x.cos(),
                "SQR" => x * x,
                "SQRT" if x < 0.0 => {
                    return Err(pos.err("Square root requires a nonnegative number"));
                }
                _ => x.sqrt(),
            };
            run::real(result, pos)
        }
        ("STR", [Int(n)]) => Ok(Text(n.to_string())),
        ("STR", [Real(n)]) => Ok(Text(scientific(*n))),
        ("FSTR" | "VSTR", [arg, Int(precision)]) => {
            if !(0..=16).contains(precision) {
                return Err(pos
                    .err("Invalid decimal precision")
                    .with(precision.to_string()));
            }
            Ok(Text(format!(
                "{:.*}",
                *precision as usize,
                number(pos, arg)?
            )))
        }
        ("FSTR" | "VSTR", _) => Err(pos.err("Invalid decimal precision")),
        ("VAL", [arg]) => parse_number(pos, &string(pos, arg)?),
        ("ISNUM" | "SZAM", [arg]) => Ok(Bool(parse_number(pos, &string(pos, arg)?).is_ok())),
        ("ROUND" | "INT", [Int(n)]) => Ok(Int(*n)),
        ("ROUND" | "INT", [Real(x)]) => {
            let n = if name == "INT" {
                x.trunc()
            } else {
                x.round_ties_even()
            };
            if !(i32::MIN as f64..=i32::MAX as f64).contains(&n) {
                return Err(pos.err("Integer overflow!"));
            }
            Ok(Int(n as i32))
        }
        ("ABS" | "ROUND" | "INT" | "STR", _) => Err(pos.err("Expected number").with(name)),
        ("COPY", [arg, Int(start), Int(count)]) => {
            let text = string(pos, arg)?;
            if *start < 1 || *count < 1 {
                return Ok(Text(String::new()));
            }
            Ok(Text(
                text.chars()
                    .skip((*start - 1) as usize)
                    .take(*count as usize)
                    .collect(),
            ))
        }
        ("COPY", _) => Err(pos
            .err("Type mismatch")
            .with("COPY(String, Integer, Integer)")),
        ("POS", [needle, haystack]) => {
            let needle = string(pos, needle)?;
            let haystack = string(pos, haystack)?;
            let index = if needle.is_empty() {
                0
            } else {
                haystack
                    .find(needle.as_ref())
                    .map_or(0, |byte| haystack[..byte].chars().count() as i32 + 1)
            };
            Ok(Int(index))
        }
        // Padding may produce a wider intermediate than a declared String can store.
        ("JOBBTOLT" | "RFILL" | "BALTOLT" | "LFILL", [arg, Int(width)]) => {
            let s = string(pos, arg)?;
            if !(0..=4096).contains(width) {
                return Err(pos.err("Invalid padding width").with(width.to_string()));
            }
            Ok(pad(&s, " ", *width, matches!(name, "LFILL" | "BALTOLT")))
        }
        ("JOBBTOLT" | "RFILL" | "BALTOLT" | "LFILL", _) => Err(pos
            .err("Type mismatch")
            .with(format!("{name}(String, Integer)"))),
        ("CHR", [Int(i)]) => {
            let code = u8::try_from(*i)
                .map_err(|_| pos.err("Character code out of range").with(i.to_string()))?;
            Ok(Char(code))
        }
        ("LENGTH", [Char(_)]) => Ok(Int(1)),
        ("ASC", [Char(c)]) => Ok(Int(*c as i32)),
        ("CHR", _) => Err(pos.err("Expected integer character code")),
        ("LENGTH", [Text(s)]) => Ok(Int(s.chars().count() as i32)),
        ("ASC", [Text(s)]) if s.chars().count() == 1 => Ok(Int(character::encode(s, pos)? as i32)),
        ("ASC", _) => Err(pos.err("Expected single character")),
        ("JOBBTOLTCH" | "RFILLCH" | "BALTOLTCH" | "LFILLCH", [arg, fill, Int(width)]) => {
            let s = string(pos, arg)?;
            let fill = match fill {
                Char(c) => character::decode(*c),
                Text(x) => x.clone(),
                _ => return Err(pos.err("Expected single character")),
            };
            if !(0..=255).contains(width) {
                return Err(pos.err("Invalid string width").with(width.to_string()));
            }
            if fill.chars().count() != 1 {
                return Err(pos.err("Expected single character"));
            }
            Ok(pad(
                &s,
                &fill,
                *width,
                matches!(name, "LFILLCH" | "BALTOLTCH"),
            ))
        }
        ("JOBBTOLTCH" | "RFILLCH" | "BALTOLTCH" | "LFILLCH", _) => Err(pos
            .err("Type mismatch")
            .with(format!("{name}(String, Character, Integer)"))),
        _ => Err(pos.err("Expected string")),
    }
}

// The interpreter keeps control characters as data. Escape only at the output boundary.
pub(super) fn printable(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_control() {
            out.push_str("##")
        } else {
            out.push(c)
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn apply(name: &str, args: &[Value]) -> Value {
        call(Pos(1, 1), name, args).unwrap()
    }
    #[test]
    fn control_character_is_data() {
        let one = apply("CHR", &[Int(1)]);
        for name in ["JOBBTOLTCH", "RFILLCH"] {
            let s = apply(name, &[Text("a".into()), one.clone(), Int(5)]);
            assert_eq!(s, Text("a\x01\x01\x01\x01".into()));
            assert_eq!(apply("LENGTH", &[s]), Int(5));
        }
        assert_eq!(apply("ASC", &[one]), Int(1));
        assert_eq!(printable("a\x01b"), "a##b");
    }
    #[test]
    fn single_byte_round_trip() {
        for i in 0..=255 {
            assert_eq!(apply("ASC", &[apply("CHR", &[Int(i)])]), Int(i))
        }
        assert_eq!(apply("CHR", &[Int(213)]), Char(213));
    }
    #[test]
    fn invalid_codes_and_width() {
        for i in [-1, 256] {
            assert!(call(Pos(1, 1), "CHR", &[Int(i)]).is_err());
            assert!(
                call(
                    Pos(1, 1),
                    "RFILLCH",
                    &[Text("a".into()), Text("x".into()), Int(i)]
                )
                .is_err()
            );
        }
    }
}
