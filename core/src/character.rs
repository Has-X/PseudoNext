use super::*;
use encoding_rs::WINDOWS_1250;

pub(super) fn encode(text: &str, pos: Pos) -> Result<u8> {
    if text.chars().count() != 1 {
        return Err(pos.err("Expected single character"));
    }
    let (bytes, _, invalid) = WINDOWS_1250.encode(text);
    if invalid || bytes.len() != 1 {
        return Err(pos.err("Invalid Windows-1250"));
    }
    Ok(bytes[0])
}

pub fn decode(code: u8) -> String {
    WINDOWS_1250
        .decode_without_bom_handling(&[code])
        .0
        .into_owned()
}

pub(super) fn op(pos: Pos, t: &str, a: Value, b: Value) -> Result<Value> {
    use Value::*;
    fn text(v: Value, pos: Pos) -> Result<String> {
        match v {
            Char(c) => Ok(decode(c)),
            Text(s) => Ok(s),
            _ => Err(pos.err("Invalid operands")),
        }
    }
    let mut x = text(a, pos)?;
    let y = text(b, pos)?;
    if t == "+" {
        if x.chars().count() + y.chars().count() > 255 {
            return Err(pos.err("String too long"));
        }
        x.push_str(&y);
        return Ok(Text(x));
    }
    let x = WINDOWS_1250.encode(&x).0;
    let y = WINDOWS_1250.encode(&y).0;
    Ok(Bool(match t {
        "=" => x == y,
        "<>" => x != y,
        "<" => x < y,
        ">" => x > y,
        "<=" => x <= y,
        ">=" => x >= y,
        _ => return Err(pos.err("Invalid operands")),
    }))
}
