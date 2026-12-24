//! DAP frame snapshots and expression requests handled by the paused interpreter.
use pszkod_core::debug::{Live, Variable};
use pszkod_core::{Key, Kind, Value as Data, character, debug::Frame, sets};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

type Reply<T> = Result<T, String>;

fn allocate(next: &mut usize) -> usize {
    let id = (*next).max(1);
    *next = id + 1;
    id
}

fn arg(args: &Value, key: &str) -> Option<usize> {
    args.get(key)?.as_u64()?.try_into().ok()
}

fn label(hu: bool, en: &'static str, local: &'static str) -> &'static str {
    if hu { local } else { en }
}

fn kind_name(kind: &Kind, hu: bool) -> String {
    let l = |en, local| label(hu, en, local);
    match kind {
        Kind::Int => l("Integer", "Egész"),
        Kind::Real => l("Float", "Valós"),
        Kind::Bool => l("Logical", "Logikai"),
        Kind::Char => l("Character", "Karakter"),
        Kind::Text => l("String", "Sztring"),
        Kind::ShortText(n) => return format!("{}[{n}]", l("String", "Sztring")),
        Kind::IntSet => l("Integer set", "Egészhalmaz"),
        Kind::CharSet => l("Character set", "Karakterhalmaz"),
        Kind::EmptySet => l("Empty set", "Üreshalmaz"),
        Kind::TextFile => l("Textfile", "Szövegfájl"),
        Kind::TypedFile(elem) => {
            return format!(
                "{} {}",
                kind_name(elem, hu),
                l("typed file", "típusos fájl")
            );
        }
        Kind::Array(bounds, elem) => {
            let sizes = bounds
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",");
            return format!("{} {}[{sizes}]", kind_name(elem, hu), l("array", "tömb"));
        }
        Kind::Record(_) => l("Record", "Rekord"),
    }
    .into()
}

struct Node {
    path: String,
    kind: Kind,
    value: Option<Data>,
}

pub(super) fn render_log(v: pszkod_core::debug::Variable, hu: bool) -> String {
    Node {
        path: v.name,
        kind: v.kind,
        value: v.value,
    }
    .render(hu)
}
impl Node {
    fn render(&self, hu: bool) -> String {
        match &self.value {
            Some(Data::Int(n)) => n.to_string(),
            Some(Data::Real(x)) => x.to_string(),
            Some(Data::Bool(b)) => match (*b, hu) {
                (true, true) => "igaz".into(),
                (false, true) => "hamis".into(),
                _ => b.to_string(),
            },
            Some(Data::Text(t)) => format!("{t:?}"),
            Some(Data::Char(c)) => {
                let text = character::decode(*c);
                if text.chars().any(char::is_control) || text == "'" {
                    format!("#{c}")
                } else {
                    format!("'{text}'")
                }
            }
            Some(Data::Set(s)) => sets::render(s),
            Some(Data::Composite(..)) => kind_name(&self.kind, hu),
            None => label(hu, "<uninitialized>", "<nincs érték>").into(),
        }
    }
    fn child(&self, key: Key, hu: bool) -> Reply<Self> {
        let bad_index = || label(hu, "Invalid index", "Érvénytelen index").to_owned();
        let (suffix, kind) = match (&self.kind, &key) {
            (Kind::Record(fields), Key::Field(field)) => {
                let ty = fields.get(field).ok_or_else(|| {
                    format!("{}: {field}", label(hu, "Unknown field", "Ismeretlen mező"))
                })?;
                (format!(".{field}"), ty.clone())
            }
            (Kind::Array(bounds, elem), Key::Index(ix)) => {
                if ix.len() != bounds.len()
                    || ix
                        .iter()
                        .zip(bounds)
                        .any(|(&n, &max)| n < 1 || n as usize > max)
                {
                    return Err(bad_index());
                }
                let indices = ix.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
                (format!("[{indices}]"), (**elem).clone())
            }
            (Kind::Text | Kind::ShortText(_), Key::Index(ix)) => {
                let [n] = ix.as_slice() else {
                    return Err(bad_index());
                };
                if *n < 1 {
                    return Err(bad_index());
                }
                let Some(Data::Text(s)) = &self.value else {
                    return Err(bad_index());
                };
                let c = s.chars().nth(*n as usize - 1).ok_or_else(bad_index)?;
                let text = c.to_string();
                let (bytes, _, bad) = encoding_rs::WINDOWS_1250.encode(&text);
                if bad {
                    return Err(bad_index());
                }
                return Ok(Self {
                    path: format!("{}[{n}]", self.path),
                    kind: Kind::Char,
                    value: Some(Data::Char(bytes[0])),
                });
            }
            _ => return Err(label(hu, "Invalid member path", "Érvénytelen mezőhivatkozás").into()),
        };
        let value = match &self.value {
            Some(Data::Composite(_, items)) => items.get(&key).cloned(),
            _ => None,
        };
        Ok(Self {
            path: format!("{}{suffix}", self.path),
            kind,
            value,
        })
    }
}

fn variable(frame: &Frame, name: &str, hu: bool) -> Reply<Node> {
    let var = frame
        .variables
        .iter()
        .find(|v| v.name == name)
        .ok_or_else(|| {
            format!(
                "{}: {name}",
                label(hu, "Unknown variable", "Ismeretlen változó")
            )
        })?;
    Ok(Node {
        path: name.to_owned(),
        kind: var.kind.clone(),
        value: var.value.clone(),
    })
}

fn ident(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !c.is_alphanumeric() && c != '_')
        .unwrap_or(text.len());
    text.split_at(end)
}

// Resolve a stored location, not arbitrary expression results. Only the live
// interpreter handles expression evaluation.
fn variable_path(frame: &Frame, text: &str, hu: bool) -> Reply<Node> {
    let invalid = || label(hu, "Expected a variable path", "Változóhivatkozást vártam").to_owned();
    let (name, mut rest) = ident(text.trim());
    if name.is_empty() {
        return Err(invalid());
    }
    let mut node = variable(frame, name, hu)?;
    while !rest.trim().is_empty() {
        let key;
        if let Some(after) = rest.trim_start().strip_prefix('.') {
            let (field, tail) = ident(after.trim_start());
            if field.is_empty() {
                return Err(invalid());
            }
            key = Key::Field(field.into());
            rest = tail;
        } else if let Some(after) = rest.trim_start().strip_prefix('[') {
            let (indices, tail) = after.split_once(']').ok_or_else(invalid)?;
            let mut ix = Vec::new();
            for part in indices.split(',').map(str::trim) {
                let n = if let Ok(n) = part.parse::<i32>() {
                    n
                } else if !part.is_empty() && ident(part).1.is_empty() {
                    let Some(Data::Int(n)) = variable(frame, part, hu)?.value else {
                        return Err(invalid());
                    };
                    n
                } else {
                    return Err(invalid());
                };
                ix.push(n);
            }
            key = Key::Index(ix);
            rest = tail;
        } else {
            return Err(invalid());
        }
        node = node.child(key, hu)?;
    }
    Ok(node)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    Locals(usize),
    Constants,
}

// IDs are allocated from the session counter; a new stop cannot reuse stale IDs.
pub(super) struct Inspection {
    frames: Vec<Frame>,
    constants: Vec<Variable>,
    constant_id: usize,
    ids: Vec<(usize, usize)>,
    source: Value,
    hu: bool,
    line_base: usize,
    col_base: usize,
    refs: BTreeMap<(Scope, String), usize>,
    children: BTreeMap<usize, (Scope, Node)>,
}

impl Inspection {
    pub(super) fn new(
        frames: Vec<Frame>,
        constants: Vec<Variable>,
        path: &Path,
        hu: bool,
        lines_start_at_one: bool,
        columns_start_at_one: bool,
        next_id: &mut usize,
    ) -> Self {
        let ids = frames
            .iter()
            .map(|_| (allocate(next_id), allocate(next_id)))
            .collect();
        Self {
            frames,
            constants,
            constant_id: allocate(next_id),
            ids,
            source: json!({"path":path.to_string_lossy(),"name":path.file_name().unwrap_or_default().to_string_lossy()}),
            hu,
            line_base: usize::from(!lines_start_at_one),
            col_base: usize::from(!columns_start_at_one),
            refs: BTreeMap::new(),
            children: BTreeMap::new(),
        }
    }
    fn frame(&self, args: &Value) -> Reply<usize> {
        self.ids
            .iter()
            .position(|&(id, _)| arg(args, "frameId") == Some(id))
            .ok_or_else(|| label(self.hu, "Invalid frame ID", "Érvénytelen keretazonosító").into())
    }
    fn describe(
        &mut self,
        scope: Scope,
        node: Node,
        name: Option<String>,
        next: &mut usize,
    ) -> Value {
        let mut item = json!({"variablesReference":0,"type":kind_name(&node.kind,self.hu)});
        if scope == Scope::Constants {
            item["presentationHint"] = json!({"attributes":["readOnly"]});
        }
        let rendered = node.render(self.hu);
        if let Some(name) = name {
            item["name"] = json!(name);
            item["evaluateName"] = json!(node.path);
            item["value"] = json!(rendered)
        } else {
            item["result"] = json!(rendered)
        }
        match &node.kind {
            Kind::Array(bounds, _) => {
                item["indexedVariables"] =
                    json!(bounds.iter().copied().fold(1usize, usize::saturating_mul))
            }
            Kind::Record(fields) => item["namedVariables"] = json!(fields.len()),
            _ => return item,
        }
        let id = *self
            .refs
            .entry((scope, node.path.clone()))
            .or_insert_with(|| allocate(next));
        self.children.entry(id).or_insert((scope, node));
        item["variablesReference"] = json!(id);
        item
    }

    fn variables(&mut self, args: &Value, next: &mut usize) -> Reply<Value> {
        let bad = || {
            label(
                self.hu,
                "Invalid variables reference",
                "Érvénytelen változóhivatkozás",
            )
            .to_owned()
        };
        let id = arg(args, "variablesReference").ok_or_else(bad)?;
        let start = arg(args, "start").unwrap_or(0);
        let count = arg(args, "count").filter(|&n| n > 0).unwrap_or(usize::MAX);
        let filter = args["filter"].as_str();
        let mut nodes = vec![];
        let index;
        let root = if id == self.constant_id {
            Some((Scope::Constants, &self.constants))
        } else {
            self.ids
                .iter()
                .position(|&(_, scope)| id == scope)
                .map(|i| (Scope::Locals(i), &self.frames[i].variables))
        };
        if let Some((scope, vars)) = root {
            index = scope;
            if filter != Some("indexed") {
                for v in vars.iter().skip(start).take(count) {
                    nodes.push((
                        v.name.clone(),
                        Node {
                            path: v.name.clone(),
                            kind: v.kind.clone(),
                            value: v.value.clone(),
                        },
                    ));
                }
            }
        } else {
            let (i, parent) = self.children.get(&id).ok_or_else(bad)?;
            index = *i;
            match &parent.kind {
                Kind::Record(fields) if filter != Some("indexed") => {
                    for (name, _) in fields.iter().skip(start).take(count) {
                        nodes.push((
                            name.clone(),
                            parent.child(Key::Field(name.clone()), self.hu)?,
                        ));
                    }
                }
                Kind::Array(bounds, _) if filter != Some("named") => {
                    let total = bounds.iter().copied().fold(1usize, usize::saturating_mul);
                    let end = total.min(start.saturating_add(count));
                    // A sparse array can declare billions of entries. Never materialize its entire shape.
                    if end.saturating_sub(start) > 65536 {
                        return Err(label(
                            self.hu,
                            "Request a smaller array page",
                            "Kérj kisebb tömbrészletet",
                        )
                        .into());
                    }
                    for offset in start..end {
                        let ix = match bounds.as_slice() {
                            [_] => vec![(offset + 1) as i32],
                            [_, n] => vec![(offset / n + 1) as i32, (offset % n + 1) as i32],
                            _ => return Err(bad()),
                        };
                        let child = parent.child(Key::Index(ix), self.hu)?;
                        nodes.push((child.path[parent.path.len()..].to_owned(), child));
                    }
                }
                _ => (),
            }
        }
        let list: Vec<_> = nodes
            .into_iter()
            .map(|(name, node)| self.describe(index, node, Some(name), next))
            .collect();
        Ok(json!({"variables":list}))
    }

    // setVariable names are *single* children, never free-form paths.
    // Reconstruct the target from declared names and checked integer indices.
    fn target(&self, args: &Value) -> Reply<(usize, String)> {
        let bad = || {
            label(
                self.hu,
                "Invalid variables reference",
                "Érvénytelen változóhivatkozás",
            )
            .to_owned()
        };
        let invalid = || label(self.hu, "Invalid child name", "Érvénytelen elemnév").to_owned();
        let id = arg(args, "variablesReference").ok_or_else(bad)?;
        let read_only =
            || label(self.hu, "Read-only constant", "Csak olvasható konstans").to_owned();
        if id == self.constant_id {
            return Err(read_only());
        }
        let name = args["name"].as_str().ok_or_else(invalid)?;
        if let Some(frame) = self.ids.iter().position(|&(_, scope)| id == scope) {
            let root = variable(&self.frames[frame], name, self.hu)?;
            return Ok((frame, root.path));
        }
        let &(Scope::Locals(frame), ref parent) = self.children.get(&id).ok_or_else(bad)? else {
            return Err(read_only());
        };
        let base = variable_path(&self.frames[frame], &parent.path, self.hu).map_err(|_| {
            label(self.hu, "Read-only expression", "Csak olvasható kifejezés").to_owned()
        })?;
        let key = match &base.kind {
            Kind::Record(_) => Key::Field(name.to_owned()),
            Kind::Array(..) => {
                let indices = name
                    .strip_prefix('[')
                    .and_then(|s| s.strip_suffix(']'))
                    .ok_or_else(invalid)?;
                let ix = indices
                    .split(',')
                    .map(str::parse::<i32>)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| invalid())?;
                Key::Index(ix)
            }
            _ => return Err(invalid()),
        };
        let node = base.child(key, self.hu)?;
        Ok((frame, node.path))
    }

    fn refresh(&mut self, live: &mut Live<'_>) {
        // Alias writes can touch another frame. Preserve IDs and repopulate
        // open nodes even when their parent expression uses a changed index.
        self.frames = live.frames();
        self.children.retain(|_, (scope, node)| {
            let Scope::Locals(frame) = scope else {
                return true;
            };
            if let Ok(updated) = variable_path(&self.frames[*frame], &node.path, self.hu) {
                node.value = updated.value;
                node.kind = updated.kind;
                true
            } else if let Ok(updated) = live.evaluate(*frame, &node.path) {
                node.value = updated.value;
                node.kind = updated.kind;
                true
            } else {
                false
            }
        });
        self.refs.retain(|_, id| self.children.contains_key(id));
    }

    pub(super) fn live_request(
        &mut self,
        cmd: &str,
        args: &Value,
        next: &mut usize,
        live: &mut Live<'_>,
    ) -> Reply<Value> {
        if !matches!(cmd, "setVariable" | "setExpression" | "evaluate") {
            return self.request(cmd, args, next);
        }
        let hu = self.hu;
        let (frame, path) = if cmd == "setVariable" {
            self.target(args)?
        } else {
            let frame = if args.get("frameId").is_some() {
                self.frame(args)?
            } else {
                0
            };
            if frame >= self.frames.len() {
                return Err(label(hu, "No stack frame", "Nincs aktív keret").into());
            }
            let expr = args["expression"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| label(hu, "Missing expression", "Hiányzó kifejezés").to_owned())?;
            (frame, expr.to_owned())
        };
        let var = if cmd == "evaluate" {
            live.evaluate(frame, &path)
                .map_err(|e| super::debug_error(e, hu))?
        } else {
            let expr = args["value"]
                .as_str()
                .ok_or_else(|| label(hu, "Missing value", "Hiányzó érték").to_owned())?;
            let result = live
                .assign(frame, &path, expr)
                .map_err(|e| super::debug_error(e, hu))?;
            self.refresh(live);
            result
        };
        let root = path
            .strip_suffix(']')
            .and_then(|p| p.split_once('['))
            .map_or(path.as_str(), |(name, _)| name.trim_end());
        let scope = if cmd == "evaluate"
            && self
                .constants
                .binary_search_by(|v| v.name.as_str().cmp(root))
                .is_ok()
        {
            Scope::Constants
        } else {
            Scope::Locals(frame)
        };
        let mut item = self.describe(
            scope,
            Node {
                path,
                kind: var.kind,
                value: var.value,
            },
            None,
            next,
        );
        if cmd != "evaluate" {
            let object = item.as_object_mut().unwrap();
            let value = object.remove("result").unwrap();
            object.insert("value".into(), value);
        }
        Ok(item)
    }
    pub(super) fn request(
        &mut self,
        command: &str,
        args: &Value,
        next_id: &mut usize,
    ) -> Reply<Value> {
        match command {
            "stackTrace" => {
                if args.get("threadId").is_some() && arg(args, "threadId") != Some(1) {
                    return Err(
                        label(self.hu, "Invalid thread ID", "Érvénytelen szálazonosító").into(),
                    );
                }
                let start = arg(args, "startFrame").unwrap_or(0);
                let levels = arg(args, "levels").filter(|&n| n > 0).unwrap_or(usize::MAX);
                let stack:Vec<_>=self.frames.iter().zip(&self.ids).skip(start).take(levels).map(|(f,(id,_))|json!({
 "id":id,"name":f.name,"source":self.source,"line":f.line.saturating_sub(self.line_base),"column":f.column.saturating_sub(self.col_base)
 })).collect();
                Ok(json!({"stackFrames":stack,"totalFrames":self.frames.len()}))
            }
            "scopes" => {
                let i = self.frame(args)?;
                Ok(json!({"scopes": [
                    {
                        "name": label(self.hu, "Locals", "Helyi változók"),
                        "presentationHint": "locals",
                        "variablesReference": self.ids[i].1,
                        "namedVariables": self.frames[i].variables.len(),
                        "expensive": false
                    },
                    {
                        "name": label(self.hu, "Constants", "Konstansok"),
                        "presentationHint": "globals",
                        "variablesReference": self.constant_id,
                        "namedVariables": self.constants.len(),
                        "expensive": false
                    }
                ]}))
            }
            "variables" => self.variables(args, next_id),
            _ => Err(label(self.hu, "Unsupported request", "Nem támogatott kérés").into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(next: &mut usize, hu: bool) -> Inspection {
        let ty = Kind::Array(vec![2, 3], Kind::Int.into());
        let matrix = Data::Composite(
            ty.clone(),
            BTreeMap::from([(Key::Index(vec![2, 1]), Data::Int(42))]).into(),
        );
        let frame = Frame {
            name: "REC".into(),
            line: 7,
            column: 5,
            variables: vec![
                Variable {
                    name: "I".into(),
                    kind: Kind::Int,
                    value: Some(Data::Int(2)),
                },
                Variable {
                    name: "M".into(),
                    kind: ty,
                    value: Some(matrix),
                },
                Variable {
                    name: "S".into(),
                    kind: Kind::Text,
                    value: Some(Data::Text("Ősz".into())),
                },
            ],
        };
        let main = Frame {
            name: "main".into(),
            line: 2,
            column: 1,
            variables: vec![],
        };
        Inspection::new(
            vec![frame, main],
            vec![],
            Path::new("program.txt"),
            hu,
            false,
            true,
            next,
        )
    }

    #[test]
    fn stack_scopes_paging_and_stale_references() {
        let mut next = 1;
        let mut stop = snapshot(&mut next, false);
        let stack = stop
            .request("stackTrace", &json!({"threadId":1,"levels":1}), &mut next)
            .unwrap();
        assert_eq!(stack["totalFrames"], 2);
        let f = &stack["stackFrames"][0];
        assert_eq!(f["line"], 6);
        assert_eq!(f["column"], 5);
        let scopes = stop
            .request("scopes", &json!({"frameId":f["id"]}), &mut next)
            .unwrap();
        let locals = &scopes["scopes"][0]["variablesReference"];
        let vars = stop
            .request(
                "variables",
                &json!({"variablesReference":locals,"start":1,"count":1}),
                &mut next,
            )
            .unwrap();
        let m = &vars["variables"][0];
        assert_eq!(m["indexedVariables"], 6);
        let children = json!({"variablesReference":m["variablesReference"],"start":3,"count":1});
        let page = stop.request("variables", &children, &mut next).unwrap();
        assert_eq!(page["variables"][0]["evaluateName"], "M[2,1]");
        assert_eq!(page["variables"][0]["value"], "42");
        let mut again = snapshot(&mut next, true);
        assert!(
            again
                .request("variables", &children, &mut next)
                .unwrap_err()
                .contains("Érvénytelen")
        );
        assert!(
            again
                .request("scopes", &json!({"frameId":f["id"]}), &mut next)
                .is_err()
        );
    }

    #[test]
    fn only_direct_children_are_assignable() {
        let mut next = 1;
        let mut stop = snapshot(&mut next, false);
        let scope = stop.ids[0].1;
        let vars = stop
            .request("variables", &json!({"variablesReference":scope}), &mut next)
            .unwrap();
        let m = &vars["variables"][1]["variablesReference"];
        let target =
            |id: &Value, name: &str| stop.target(&json!({"variablesReference":id,"name":name}));
        assert_eq!(target(m, "[2,1]").unwrap(), (0, "M[2,1]".to_string()));
        assert!(target(&json!(scope), "M[2,1]").is_err());
        assert!(target(&json!(0), "I").is_err());
        for name in ["[1,2].X", "[3,1]", "[I,1]", "[0,0]", "[1,2][1]", "I"] {
            assert!(target(m, name).is_err(), "{name}");
        }
        let mut temp = variable(&stop.frames[0], "M", false).unwrap();
        temp.path = "(M)".into();
        let handle = stop.describe(Scope::Locals(0), temp, None, &mut next);
        assert!(
            stop.target(&json!({"variablesReference":handle["variablesReference"],"name":"[2,1]"}))
                .is_err()
        );
    }

    #[test]
    fn live_changes_survive_resume_and_refresh_cached_values() {
        struct Probe;
        impl pszkod_core::debug::Debugger for Probe {
            fn paused(&self, line: usize, _: usize, _: usize, live: &mut Live<'_>) -> bool {
                if line != 8 {
                    return true;
                }
                let mut next = 1;
                let mut stop = Inspection::new(
                    live.frames(),
                    live.constants(),
                    Path::new("x.txt"),
                    false,
                    true,
                    true,
                    &mut next,
                );
                let (frame, scope) = stop.ids[0];
                let mut request =
                    |cmd: &str, args: Value| stop.live_request(cmd, &args, &mut next, live);
                let m = request("evaluate", json!({"frameId":frame,"expression":"M"})).unwrap();
                let id = &m["variablesReference"];
                assert_eq!(
                    request("evaluate", json!({"expression":"I + M[1]"})).unwrap()["result"],
                    "5"
                );
                assert!(
                    request(
                        "setExpression",
                        json!({"frameId":frame,"expression":"I + 1","value":"7"})
                    )
                    .is_err()
                );
                let assigned = request(
                    "setVariable",
                    json!({"variablesReference":id,"name":"[1]","value":"I + 6"}),
                )
                .unwrap();
                assert_eq!(assigned["value"], "8");
                let vars = request("variables", json!({"variablesReference":id})).unwrap();
                assert_eq!(vars["variables"][0]["value"], "8");
                let updated = request(
                    "setExpression",
                    json!({"frameId":frame,"expression":"I","value":"M[1] * 2"}),
                )
                .unwrap();
                assert_eq!(updated["value"], "16");
                let locals = request("variables", json!({"variablesReference":scope})).unwrap();
                assert_eq!(locals["variables"][1]["value"], "16");
                true
            }
        }
        let src=b"Description     Identifier      Type            Nature\n________________________________________________________\nVector          M               Integer[2]      M\nCounter         I               Integer         M\n\nI <- 2\nM[1] <- 3\nWrite: I, M[1]\n";
        let mut state = pszkod_core::State::default();
        pszkod_core::debug::run_debug(&pszkod_core::parse(src).unwrap(), &[], &mut state, &Probe)
            .unwrap();
        assert_eq!(state.output, "16 8\n");
    }
    #[test]
    fn record_paths_follow_declarations() {
        let program=pszkod_core::parse(b"Type\nP Record Z Integer, A Integer\nDescription     Identifier      Type            Nature\n________________________________________________________\nPoint           T               P               M\nT.Z <- 5\n").unwrap();
        let kind = program.declarations()[0].kind.clone();
        let value = Data::Composite(
            kind.clone(),
            BTreeMap::from([(Key::Field("Z".into()), Data::Int(5))]).into(),
        );
        let f = Frame {
            name: "main".into(),
            line: 1,
            column: 1,
            variables: vec![Variable {
                name: "T".into(),
                kind,
                value: Some(value),
            }],
        };
        let mut next = 1;
        let mut stop = Inspection::new(
            vec![f],
            vec![],
            Path::new("record.txt"),
            false,
            true,
            true,
            &mut next,
        );
        let t = stop.describe(
            Scope::Locals(0),
            variable(&stop.frames[0], "T", false).unwrap(),
            None,
            &mut next,
        );
        let fields = stop
            .request(
                "variables",
                &json!({"variablesReference":t["variablesReference"]}),
                &mut next,
            )
            .unwrap();
        assert_eq!(fields["variables"][0]["name"], "Z");
        assert_eq!(fields["variables"][1]["value"], "<uninitialized>");
        let id = &t["variablesReference"];
        assert_eq!(
            stop.target(&json!({"variablesReference":id,"name":"Z"}))
                .unwrap()
                .1,
            "T.Z"
        );
        assert!(
            stop.target(&json!({"variablesReference":id,"name":"Z.A"}))
                .is_err()
        );
    }

    #[test]
    fn refreshes_caller_array_after_editing_a_reference_parameter() {
        struct Probe;
        impl pszkod_core::debug::Debugger for Probe {
            fn paused(&self, _: usize, _: usize, depth: usize, live: &mut Live<'_>) -> bool {
                if depth != 1 {
                    return true;
                }
                let mut next = 1;
                let mut stop = Inspection::new(
                    live.frames(),
                    live.constants(),
                    Path::new("x.txt"),
                    true,
                    true,
                    true,
                    &mut next,
                );
                let caller = stop.ids[1].0;
                let local_scope = stop.ids[0].1;
                let mut request = |cmd: &str, args: Value| {
                    stop.live_request(cmd, &args, &mut next, live).unwrap()
                };
                let caller_array = request("evaluate", json!({"frameId":caller,"expression":"M"}));
                request(
                    "setVariable",
                    json!({"variablesReference":local_scope,"name":"X","value":"X + 4"}),
                );
                let children = request(
                    "variables",
                    json!({"variablesReference":caller_array["variablesReference"]}),
                );
                assert_eq!(children["variables"][0]["value"], "9");
                true
            }
        }
        let src=b"Description     Identifier      Type            Nature\n________________________________________________________\nVector          M               Integer[2]      M\nM[1] <- 5\nUPDATE(M[1])\nWrite: M[1]\nDescription     Identifier      Type            Nature\n________________________________________________________\nShared          X               Integer         I,O\nUPDATE(X)\nX <- X + 1\n";
        let mut state = pszkod_core::State::default();
        pszkod_core::debug::run_debug(&pszkod_core::parse(src).unwrap(), &[], &mut state, &Probe)
            .unwrap();
        assert_eq!(state.output, "10\n");
    }
}

#[cfg(test)]
mod constant_tests {
    use super::*;
    use pszkod_core::debug::{Debugger, run_debug};

    struct Probe(bool);

    impl Debugger for Probe {
        fn paused(&self, _: usize, _: usize, _: usize, live: &mut Live<'_>) -> bool {
            let mut next = 1;
            let mut stop = Inspection::new(
                live.frames(),
                live.constants(),
                Path::new("matrix.txt"),
                self.0,
                true,
                true,
                &mut next,
            );
            let frame = stop.ids[0].0;
            let mut request =
                |cmd: &str, args: Value| stop.live_request(cmd, &args, &mut next, live);
            let response = request("scopes", json!({"frameId":frame})).unwrap();
            let scopes = &response["scopes"];
            assert_eq!(scopes[0]["presentationHint"], "locals");
            assert_eq!(
                scopes[1]["name"],
                if self.0 { "Konstansok" } else { "Constants" }
            );
            assert_eq!(scopes[1]["namedVariables"], 2);
            let id = &scopes[1]["variablesReference"];
            let root = request(
                "variables",
                json!({"variablesReference":id,"start":1,"count":1,"filter":"named"}),
            )
            .unwrap();
            let matrix = &root["variables"][0];
            assert_eq!(matrix["name"], "SCALE");
            assert_eq!(matrix["indexedVariables"], 4);
            assert_eq!(matrix["presentationHint"]["attributes"][0], "readOnly");
            let children = &matrix["variablesReference"];
            let element = request("evaluate", json!({"expression":"SCALE[2,1]"})).unwrap();
            assert_eq!(element["presentationHint"]["attributes"][0], "readOnly");
            let watch = request("evaluate", json!({"expression":"SCALE"})).unwrap();
            assert_eq!(watch["variablesReference"], *children);
            for (reference, name) in [(id, "BASE"), (children, "[2,1]")] {
                let err = request(
                    "setVariable",
                    json!({"variablesReference":reference,"name":name,"value":"9"}),
                )
                .unwrap_err();
                assert_eq!(
                    err,
                    if self.0 {
                        "Csak olvasható konstans"
                    } else {
                        "Read-only constant"
                    }
                );
            }
            assert!(
                request(
                    "setExpression",
                    json!({"expression":"SCALE[2,1]","value":"7"})
                )
                .is_err()
            );
            request("setVariable",json!({"variablesReference":scopes[0]["variablesReference"],"name":"I","value":"BASE"})).unwrap();
            let page = request(
                "variables",
                json!({"variablesReference":children,"filter":"indexed","start":2,"count":1}),
            )
            .unwrap();
            let cells = page["variables"].as_array().unwrap();
            assert_eq!(cells.len(), 1);
            assert_eq!(cells[0]["name"], "[2,1]");
            assert_eq!(cells[0]["evaluateName"], "SCALE[2,1]");
            assert_eq!(cells[0]["value"], "3");
            assert_eq!(cells[0]["presentationHint"]["attributes"][0], "readOnly");
            true
        }
    }

    #[test]
    fn read_only_constant_pages_survive_local_writes_hu_en() {
        for (hu, header, table, row, out) in [
            (
                true,
                "Konstans",
                "Funkció         Azonosító       Típus           Jelleg",
                "Index           I               Egész           M",
                "Ki",
            ),
            (
                false,
                "Constant",
                "Description     Identifier      Type            Nature",
                "Index           I               Integer         M",
                "Write",
            ),
        ] {
            let src = format!(
                "{header}\nBASE = 5\nSCALE = ((1,2),(3,4))\n{table}\n________________________________________________________\n{row}\n{out}: I, SCALE[2,1]\n"
            );
            let (bytes, _, invalid) = encoding_rs::WINDOWS_1250.encode(&src);
            assert!(!invalid);
            let program = pszkod_core::parse(&bytes).unwrap();
            let mut state = pszkod_core::State::default();
            run_debug(&program, &[], &mut state, &Probe(hu)).unwrap();
            assert_eq!(state.output, "5 3\n");
        }
    }

    #[test]
    fn large_sparse_variable_pages_preserve_one_based_indices() {
        for hu in [true, false] {
            let frame = Frame {
                name: "main".into(),
                line: 1,
                column: 1,
                variables: vec![Variable {
                    name: "A".into(),
                    kind: Kind::Array(vec![1_000_000], Kind::Int.into()),
                    value: None,
                }],
            };
            let mut next = 1;
            let mut stop = Inspection::new(
                vec![frame],
                vec![],
                Path::new("x.txt"),
                hu,
                true,
                true,
                &mut next,
            );
            let root = stop
                .variables(&json!({"variablesReference":stop.ids[0].1}), &mut next)
                .unwrap();
            let array = &root["variables"][0];
            assert_eq!(array["indexedVariables"], 1_000_000);
            let id = &array["variablesReference"];
            let page = stop
                .variables(
                    &json!({"variablesReference":id,"start":999_999,"count":128}),
                    &mut next,
                )
                .unwrap();
            let cells = page["variables"].as_array().unwrap();
            assert_eq!(cells.len(), 1);
            assert_eq!(cells[0]["evaluateName"], "A[1000000]");
            assert!(cells[0].get("presentationHint").is_none());
        }
    }
}
