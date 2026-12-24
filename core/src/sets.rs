use super::{Kind, Pos, Result, Value};
use encoding_rs::WINDOWS_1250;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Domain {
    Unknown,
    Integers,
    Characters,
}

impl Domain {
    fn unify(self, other: Self, pos: Pos) -> Result<Self> {
        match (self, other) {
            (Self::Unknown, d) | (d, Self::Unknown) => Ok(d),
            (a, b) if a == b => Ok(a),
            _ => Err(pos.err("Set element type mismatch")),
        }
    }
}

// [] is polymorphic. A typed empty set keeps its domain even when all bits are clear.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    domain: Domain,
    bits: [u64; 4],
}

pub(crate) fn empty() -> Set {
    Set {
        domain: Domain::Unknown,
        bits: [0; 4],
    }
}

pub(crate) fn kind(set: &Set) -> Kind {
    match set.domain {
        Domain::Unknown => Kind::EmptySet,
        Domain::Integers => Kind::IntSet,
        Domain::Characters => Kind::CharSet,
    }
}

fn element(value: Value, pos: Pos) -> Result<(Domain, u8)> {
    match value {
        Value::Char(c) => Ok((Domain::Characters, c)),
        Value::Int(n) => u8::try_from(n)
            .map(|n| (Domain::Integers, n))
            .map_err(|_| pos.err("Set element out of range").with(n.to_string())),
        _ => Err(pos.err("Set element type mismatch")),
    }
}

fn bit(n: u8) -> (usize, u64) {
    (usize::from(n / 64), 1u64 << (n % 64))
}

pub(super) fn from_bitmap(kind: &Kind, bytes: &[u8; 32], pos: Pos) -> Result<Value> {
    let mut set = empty();
    for (word, chunk) in set.bits.iter_mut().zip(bytes.as_chunks::<8>().0) {
        *word = u64::from_le_bytes(*chunk);
    }
    convert(set, kind, pos)
}

impl Set {
    pub(super) fn bitmap(&self) -> [u8; 32] {
        let mut bytes = [0; 32];
        for (word, chunk) in self.bits.iter().zip(bytes.as_chunks_mut::<8>().0) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }

    fn contains(&self, n: u8) -> bool {
        let (word, mask) = bit(n);
        self.bits[word] & mask != 0
    }

    fn subset(&self, other: &Set) -> bool {
        self.bits.iter().zip(other.bits).all(|(&x, y)| x & !y == 0)
    }
}

pub(crate) fn insert(set: &mut Set, lo: Value, hi: Option<Value>, pos: Pos) -> Result<()> {
    let (domain, start) = element(lo, pos)?;
    let end = if let Some(value) = hi {
        let (other, n) = element(value, pos)?;
        domain.unify(other, pos)?;
        n
    } else {
        start
    };
    if start > end {
        return Err(pos.err("Invalid set range").with(format!("{start}..{end}")));
    }
    set.domain = set.domain.unify(domain, pos)?;
    for n in start..=end {
        let (word, mask) = bit(n);
        set.bits[word] |= mask;
    }
    Ok(())
}

pub(crate) fn convert(mut set: Set, kind: &Kind, pos: Pos) -> Result<Value> {
    let target = match kind {
        Kind::IntSet => Domain::Integers,
        Kind::CharSet => Domain::Characters,
        Kind::EmptySet if set.domain == Domain::Unknown => Domain::Unknown,
        _ => return Err(pos.err("Type mismatch")),
    };
    set.domain = set.domain.unify(target, pos)?;
    Ok(Value::Set(set))
}

pub(crate) fn op(pos: Pos, t: &str, a: Value, b: Value) -> Result<Value> {
    let Value::Set(rhs) = b else {
        return Err(pos.err("Invalid operands"));
    };
    if t == "IN" {
        let (domain, n) = element(a, pos)?;
        rhs.domain.unify(domain, pos)?;
        return Ok(Value::Bool(rhs.contains(n)));
    }
    let Value::Set(mut lhs) = a else {
        return Err(pos.err("Invalid operands"));
    };
    lhs.domain = lhs.domain.unify(rhs.domain, pos)?;
    match t {
        "=" => Ok(Value::Bool(lhs.bits == rhs.bits)),
        "<>" => Ok(Value::Bool(lhs.bits != rhs.bits)),
        "<=" => Ok(Value::Bool(lhs.subset(&rhs))),
        ">=" => Ok(Value::Bool(rhs.subset(&lhs))),
        "+" | "-" | "*" => {
            for (x, y) in lhs.bits.iter_mut().zip(rhs.bits) {
                *x = match t {
                    "+" => *x | y,
                    "-" => *x & !y,
                    _ => *x & y,
                };
            }
            Ok(Value::Set(lhs))
        }
        _ => Err(pos.err("Invalid operands")),
    }
}

pub fn render(set: &Set) -> String {
    let mut out = String::from("[");
    for n in 0..=u8::MAX {
        if !set.contains(n) {
            continue;
        }
        if out.len() > 1 {
            out.push_str(", ")
        }
        if set.domain == Domain::Characters {
            let bytes = [n];
            let text = WINDOWS_1250.decode_without_bom_handling(&bytes).0;
            if text == "'" || text.chars().any(char::is_control) {
                out.push('#');
                out.push_str(&n.to_string());
            } else {
                out.push('\'');
                out.push_str(&text);
                out.push('\'');
            }
        } else {
            out.push_str(&n.to_string())
        }
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::{Bool, Char, Int};
    const AT: Pos = Pos(4, 7);
    fn ints(numbers: &[i32]) -> Value {
        let mut set = empty();
        for &n in numbers {
            insert(&mut set, Int(n), None, AT).unwrap()
        }
        Value::Set(set)
    }
    #[test]
    fn arithmetic_and_comparisons() {
        let a = ints(&[1, 2, 2, 255]);
        let b = ints(&[2, 3]);
        for (t, want) in [
            ("+", ints(&[1, 2, 3, 255])),
            ("-", ints(&[1, 255])),
            ("*", ints(&[2])),
            ("=", Bool(false)),
            ("<>", Bool(true)),
            ("<=", Bool(false)),
            (">=", Bool(false)),
        ] {
            assert_eq!(op(AT, t, a.clone(), b.clone()).unwrap(), want);
        }
        assert_eq!(op(AT, "<=", ints(&[2]), b.clone()).unwrap(), Bool(true));
        assert_eq!(op(AT, ">=", b, ints(&[2])).unwrap(), Bool(true));
    }
    #[test]
    fn full_range_crosses_every_word() {
        let mut set = empty();
        insert(&mut set, Int(0), Some(Int(255)), AT).unwrap();
        for n in 0..=255 {
            assert_eq!(
                op(AT, "IN", Int(n), Value::Set(set.clone())).unwrap(),
                Bool(true)
            );
        }
        for n in [-1, 256] {
            let err = insert(&mut set, Int(n), None, AT).unwrap_err();
            assert_eq!(
                (err.line, err.column, err.message),
                (4, 7, "Set element out of range")
            );
        }
    }
    #[test]
    fn empty_domains_are_distinct() {
        let untyped = empty();
        assert_eq!(kind(&untyped), Kind::EmptySet);
        let chars = convert(untyped.clone(), &Kind::CharSet, AT).unwrap();
        let numbers = op(AT, "-", ints(&[1]), ints(&[1])).unwrap();
        assert_eq!(
            op(AT, "=", numbers.clone(), Value::Set(untyped)).unwrap(),
            Bool(true)
        );
        assert_eq!(op(AT, "IN", Char(1), chars.clone()).unwrap(), Bool(false));
        assert!(op(AT, "+", numbers, chars).is_err());
    }
    #[test]
    fn characters_and_invalid_ranges() {
        let mut set = empty();
        insert(&mut set, Char(213), None, AT).unwrap();
        insert(&mut set, Char(65), Some(Char(66)), AT).unwrap();
        insert(&mut set, Char(1), None, AT).unwrap();
        assert!(insert(&mut set, Char(5), Some(Char(4)), AT).is_err());
        assert!(insert(&mut set, Char(5), Some(Int(6)), AT).is_err());
        assert!(insert(&mut set, Int(1), None, AT).is_err());
        assert_eq!(render(&set), "[#1, 'A', 'B', 'Ő']");
        assert!(convert(set, &Kind::IntSet, AT).is_err());
    }
}
