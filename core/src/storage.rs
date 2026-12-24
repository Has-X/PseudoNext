use super::*;

impl Kind {
    pub(crate) fn empty(&self) -> Option<Value> {
        match self {
            Kind::Array(..) | Kind::Record(..) => {
                Some(Value::Composite(self.clone(), Arc::default()))
            }
            _ => None,
        }
    }
    pub(crate) fn member(&self, key: &Key, pos: Pos) -> Result<&Kind> {
        match (self, key) {
            (Kind::Text | Kind::ShortText(_), Key::Index(indices)) => {
                if indices.len() != 1 {
                    return Err(pos.err("Wrong index count"));
                }
                Ok(&Kind::Char)
            }
            (Kind::Array(bounds, element), Key::Index(indices)) => {
                if indices.len() != bounds.len() {
                    return Err(pos.err("Wrong index count").with(format!(
                        "{} / {}",
                        indices.len(),
                        bounds.len()
                    )));
                }
                for (axis, (&idx, &limit)) in indices.iter().zip(bounds).enumerate() {
                    if idx < 1 || idx as usize > limit {
                        return Err(pos
                            .err("Array index out of bounds")
                            .with(format!("[{}] = {idx}, 1..{limit}", axis + 1)));
                    }
                }
                Ok(element)
            }
            (Kind::Record(fields), Key::Field(field)) => fields
                .get(field)
                .ok_or_else(|| pos.err("Unknown record field").with(field)),
            (_, Key::Index(_)) => Err(pos.err("Expected array")),
            (_, Key::Field(_)) => Err(pos.err("Expected record")),
        }
    }
}

pub(crate) fn frame(declarations: &[Declaration]) -> Vec<Option<Value>> {
    declarations.iter().map(|d| d.kind.empty()).collect()
}

pub(crate) fn access(value: Value, key: Key, at: Pos) -> Result<Value> {
    match value {
        Value::Text(text) => {
            let Key::Index(indices) = key else {
                return Err(at.err("Expected record"));
            };
            let [i] = indices.as_slice() else {
                return Err(at.err("Wrong index count"));
            };
            if *i < 1 {
                return Err(at.err("String index out of bounds"));
            }
            text.chars()
                .nth(*i as usize - 1)
                .ok_or(at.err("String index out of bounds"))
                .and_then(|c| character::encode(&c.to_string(), at).map(Value::Char))
        }
        Value::Composite(kind, items) => {
            let ty = kind.member(&key, at)?;
            items
                .get(&key)
                .cloned()
                .or_else(|| ty.empty())
                .ok_or_else(|| at.err("Uninitialized member").with(key.label()))
        }
        _ => Err(at.err(match key {
            Key::Index(_) => "Expected array",
            Key::Field(_) => "Expected record",
        })),
    }
}
impl Key {
    fn label(&self) -> String {
        match self {
            Key::Field(f) => format!(".{f}"),
            Key::Index(idx) => format!("{idx:?}"),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Target {
    pub slot: Slot,
    pub kind: Kind,
    pub keys: Vec<Key>,
}
impl Target {
    pub fn load(&self, state: &State) -> Result<Value> {
        let Slot(pos, i) = self.slot;
        let mut value = state.variables[i]
            .clone()
            .ok_or(pos.err("Uninitialized variable"))?;
        for key in &self.keys {
            value = access(value, key.clone(), pos)?
        }
        Ok(value)
    }
    // Indices and types are checked before evaluating the RHS or mutating a frame.
    pub fn store(self, state: &mut State, value: Value) -> Result<()> {
        let Slot(pos, i) = self.slot;
        let root = &mut state.variables[i];
        if self.keys.is_empty() {
            *root = Some(value);
            return Ok(());
        }
        let mut current = root.as_mut().ok_or(pos.err("Uninitialized variable"))?;
        let mut path = self.keys.into_iter().peekable();
        while let Some(key) = path.next() {
            if let Value::Text(text) = current {
                let (Key::Index(indices), Value::Char(c)) = (key, value) else {
                    return Err(pos.err("Type mismatch"));
                };
                let i = indices[0];
                if i < 1 {
                    return Err(pos.err("String index out of bounds"));
                }
                let (offset, old) = text
                    .char_indices()
                    .nth(i as usize - 1)
                    .ok_or(pos.err("String index out of bounds"))?;
                text.replace_range(offset..offset + old.len_utf8(), &character::decode(c));
                return Ok(());
            }
            let Value::Composite(kind, entries) = current else {
                return Err(pos.err("Type mismatch"));
            };
            let items = Arc::make_mut(entries);
            if path.peek().is_none() {
                items.insert(key, value);
                return Ok(());
            }
            use std::collections::btree_map::Entry;
            current = match items.entry(key) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => {
                    let empty = kind
                        .member(e.key(), pos)?
                        .empty()
                        .ok_or(pos.err("Type mismatch"))?;
                    e.insert(empty)
                }
            };
        }
        Ok(())
    }
}
