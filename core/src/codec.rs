//! Packed fixed-size records. Arrays vary their last index fastest.
//! Never depend on the layout of Rust structs or the host's byte order.
use super::{Key, Kind, Pos, Result, Value, sets};
use encoding_rs::WINDOWS_1250;
use std::collections::BTreeMap;

pub(super) fn size(kind: &Kind, p: Pos) -> Result<usize> {
    let overflow = || p.err("Typed record too large");
    let n = match kind {
        Kind::Int => 4,
        Kind::Real => 8,
        Kind::Bool | Kind::Char => 1,
        Kind::Text => 256,
        Kind::ShortText(n @ 1..=255) => n + 1,
        Kind::IntSet | Kind::CharSet => 32,
        Kind::Array(bounds, element) => {
            if !(1..=2).contains(&bounds.len())
                || bounds.iter().any(|&n| n == 0 || n > i32::MAX as usize)
            {
                return Err(p.err("Invalid array dimensions"));
            }
            bounds.iter().try_fold(size(element, p)?, |acc, &n| {
                acc.checked_mul(n).ok_or_else(overflow)
            })?
        }
        Kind::Record(fields) => fields.iter().try_fold(0usize, |acc, (_, ty)| {
            acc.checked_add(size(ty, p)?).ok_or_else(overflow)
        })?,
        _ => return Err(p.err("Invalid typed file element")),
    };
    if n == 0 {
        return Err(p.err("Invalid typed file element"));
    }
    if n > isize::MAX as usize {
        return Err(overflow());
    }
    Ok(n)
}

// Both directions must visit fields in declaration order, not lexicographic map order.
fn members(kind: &Kind, p: Pos, mut visit: impl FnMut(Key, &Kind) -> Result<()>) -> Result<()> {
    match kind {
        Kind::Record(fields) => {
            for (name, ty) in fields.iter() {
                visit(Key::Field(name.clone()), ty)?
            }
        }
        Kind::Array(bounds, element) => match *bounds.as_slice() {
            [count] => {
                for i in 1..=count {
                    visit(Key::Index(vec![i as i32]), element)?
                }
            }
            [rows, columns] => {
                for i in 1..=rows {
                    for j in 1..=columns {
                        visit(Key::Index(vec![i as i32, j as i32]), element)?
                    }
                }
            }
            _ => return Err(p.err("Invalid array dimensions")),
        },
        _ => return Err(p.err("Invalid typed file element")),
    }
    Ok(())
}

pub(super) fn encode(kind: &Kind, value: &Value, p: Pos) -> Result<Vec<u8>> {
    let length = size(kind, p)?;
    let mut out = Vec::new();
    // A sparse array can declare a very large bound with only a few initialized
    // elements. Check members before reserving storage for the whole record.
    append(&mut out, kind, value, p)?;
    debug_assert_eq!(length, out.len());
    Ok(out)
}

fn append(out: &mut Vec<u8>, kind: &Kind, value: &Value, p: Pos) -> Result<()> {
    if let Value::Composite(actual, items) = value {
        if actual != kind {
            return Err(p.err("Type mismatch"));
        }
        return members(kind, p, |key, ty| {
            let item = items
                .get(&key)
                .ok_or_else(|| p.err("Uninitialized member").with(format!("{key:?}")))?;
            append(out, ty, item, p)
        });
    }
    let width = size(kind, p)?;
    out.try_reserve(width)
        .map_err(|_| p.err("Typed record too large"))?;
    match (kind, value) {
        (Kind::Int, Value::Int(n)) => out.extend(n.to_le_bytes()),
        (Kind::Real, Value::Real(x)) if x.is_finite() => out.extend(x.to_le_bytes()),
        (Kind::Real, Value::Real(_)) => return Err(p.err("Invalid typed record")),
        (Kind::Char, Value::Char(c)) => out.push(*c),
        (Kind::Bool, Value::Bool(b)) => out.push(u8::from(*b)),
        (Kind::Text | Kind::ShortText(_), Value::Text(s)) => {
            let (data, _, invalid) = WINDOWS_1250.encode(s);
            if invalid {
                return Err(p.err("Invalid Windows-1250"));
            }
            if data.len() >= width {
                return Err(p.err("String too long"));
            }
            let end = out.len() + width;
            out.push(data.len() as u8);
            out.extend_from_slice(&data);
            out.resize(end, 0);
        }
        (Kind::IntSet | Kind::CharSet, Value::Set(set)) => {
            if sets::kind(set) != Kind::EmptySet && sets::kind(set) != *kind {
                return Err(p.err("Set element type mismatch"));
            }
            out.extend(set.bitmap())
        }
        _ => return Err(p.err("Type mismatch")),
    }
    Ok(())
}

pub(super) fn decode(kind: &Kind, bytes: &[u8], p: Pos) -> Result<Value> {
    if bytes.len() != size(kind, p)? {
        return Err(p.err("Invalid typed record"));
    }
    read(kind, bytes, p)
}

// The outer record length is verified before interpreting any byte.
fn read(kind: &Kind, data: &[u8], p: Pos) -> Result<Value> {
    let invalid = || p.err("Invalid typed record");
    Ok(match kind {
        Kind::Int => Value::Int(i32::from_le_bytes(data.try_into().map_err(|_| invalid())?)),
        Kind::Real => {
            let x = f64::from_le_bytes(data.try_into().map_err(|_| invalid())?);
            if !x.is_finite() {
                return Err(invalid());
            }
            Value::Real(x)
        }
        Kind::Char => Value::Char(data[0]),
        Kind::Bool => Value::Bool(match data[0] {
            0 => false,
            1 => true,
            _ => return Err(invalid()),
        }),
        Kind::Text | Kind::ShortText(_) => {
            let text = data[1..].get(..usize::from(data[0])).ok_or_else(invalid)?;
            Value::Text(
                WINDOWS_1250
                    .decode_without_bom_handling_and_without_replacement(text)
                    .ok_or_else(|| p.err("Invalid Windows-1250"))?
                    .into_owned(),
            )
        }
        Kind::IntSet | Kind::CharSet => {
            sets::from_bitmap(kind, data.try_into().map_err(|_| invalid())?, p)?
        }
        Kind::Array(..) | Kind::Record(..) => {
            let mut items = BTreeMap::new();
            let mut rest = data;
            members(kind, p, |key, ty| {
                let (chunk, tail) = rest.split_at_checked(size(ty, p)?).ok_or_else(invalid)?;
                rest = tail;
                items.insert(key, read(ty, chunk, p)?);
                Ok(())
            })?;
            Value::Composite(kind.clone(), items.into())
        }
        _ => return Err(p.err("Invalid typed file element")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: Pos = Pos(11, 7);
    fn exact(kind: Kind, value: Value, bytes: &[u8]) {
        assert_eq!(size(&kind, P).unwrap(), bytes.len());
        assert_eq!(encode(&kind, &value, P).unwrap(), bytes);
        assert_eq!(decode(&kind, bytes, P).unwrap(), value);
    }
    #[test]
    fn packed_scalars() {
        exact(Kind::Int, Value::Int(-2), &[254, 255, 255, 255]);
        exact(Kind::Real, Value::Real(1.5), &[0, 0, 0, 0, 0, 0, 248, 63]);
        exact(Kind::Bool, Value::Bool(true), &[1]);
        exact(Kind::Char, Value::Char(213), &[213]);
        exact(
            Kind::ShortText(4),
            Value::Text("Őű".into()),
            &[2, 213, 251, 0, 0],
        );
        exact(Kind::Text, Value::Text(String::new()), &[0; 256]);
        exact(Kind::Text, Value::Text("˙".repeat(255)), &[255; 256]);
    }
    #[test]
    fn set_byte_order_and_domain() {
        for kind in [Kind::IntSet, Kind::CharSet] {
            let mut set = sets::empty();
            for i in [0, 7, 8, 64, 255] {
                let v = if kind == Kind::IntSet {
                    Value::Int(i)
                } else {
                    Value::Char(i as u8)
                };
                sets::insert(&mut set, v, None, P).unwrap();
            }
            let mut bytes = [0; 32];
            bytes[0] = 129;
            bytes[1] = 1;
            bytes[8] = 1;
            bytes[31] = 128;
            exact(kind, Value::Set(set), &bytes);
        }
    }
    #[test]
    fn ordered_record_and_matrix() {
        let types = crate::types::define(
            &[
                (1, "T Record"),
                (2, "  Z Logical"),
                (3, "  A Two dimensional Integer array[2,2]"),
            ],
            &Default::default(),
        )
        .unwrap();
        let ty = &types["T"];
        let Kind::Record(fields) = ty else { panic!() };
        let mut matrix = BTreeMap::new();
        for (i, j, v) in [(1, 1, 1), (1, 2, 2), (2, 1, 3), (2, 2, 4)] {
            matrix.insert(Key::Index(vec![i, j]), Value::Int(v));
        }
        let values = BTreeMap::from([
            (Key::Field("Z".into()), Value::Bool(true)),
            (
                Key::Field("A".into()),
                Value::Composite(fields.get("A").unwrap().clone(), matrix.into()),
            ),
        ]);
        exact(
            ty.clone(),
            Value::Composite(ty.clone(), values.into()),
            &[1, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0],
        );
    }
    #[test]
    fn rejects_invalid_records() {
        for (kind, data) in [
            (Kind::Int, vec![0; 3]),
            (Kind::Bool, vec![2]),
            (Kind::Char, vec![0; 2]),
            (Kind::Real, f64::NAN.to_le_bytes().to_vec()),
            (Kind::ShortText(2), vec![3, 0, 0]),
        ] {
            assert_eq!(
                decode(&kind, &data, P).unwrap_err().message,
                "Invalid typed record"
            );
        }
        let huge = Kind::Array(vec![i32::MAX as usize; 2], Kind::Real.into());
        assert_eq!(
            size(&huge, P).unwrap_err().message,
            "Typed record too large"
        );
        assert!(encode(&Kind::ShortText(1), &Value::Text("AB".into()), P).is_err());
        let sparse = Kind::Array(vec![3], Kind::Bool.into());
        assert_eq!(
            encode(
                &sparse,
                &Value::Composite(sparse.clone(), Default::default()),
                P
            )
            .unwrap_err()
            .message,
            "Uninitialized member"
        );
    }
}
