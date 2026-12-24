use super::{Kind, Live, Value, Variable, sets};

impl Live<'_> {
    /// Program constants are shared by all frames. Composite snapshots share
    /// immutable storage with the interpreter until their children are requested.
    pub fn constants(&self) -> Vec<Variable> {
        self.scope
            .program
            .constants
            .iter()
            .map(|(name, value)| Variable {
                name: name.clone(),
                kind: match value {
                    Value::Int(_) => Kind::Int,
                    Value::Real(_) => Kind::Real,
                    Value::Text(_) => Kind::Text,
                    Value::Bool(_) => Kind::Bool,
                    Value::Char(_) => Kind::Char,
                    Value::Composite(k, _) => k.clone(),
                    Value::Set(s) => sets::kind(s),
                },
                value: Some(value.clone()),
            })
            .collect()
    }
}
