//! Each run owns a virtual directory. Optional host storage is confined to
//! plain filenames in an explicitly selected directory. Writes commit on close.
use super::*;
use encoding_rs::WINDOWS_1250;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Default)]
pub struct Files {
    pub data: BTreeMap<String, Vec<u8>>,
    handles: BTreeMap<usize, Handle>,
    pub(super) root: Option<PathBuf>,
}
#[derive(Debug)]
struct Handle {
    name: String,
    offset: usize,
    element: Option<Kind>,
    stride: usize,
    read: bool,
    write: bool,
    dirty: bool,
    opened: Pos,
}
fn io_error(pos: Pos, e: std::io::Error) -> Error {
    pos.err("File I/O error").with(e.to_string())
}
fn regular(path: &Path, p: Pos) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(true),
        Ok(_) => Err(p.err("Invalid data filename")),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(io_error(p, e)),
    }
}
fn validate(name: &str, p: Pos) -> Result<()> {
    if name.is_empty()
        || name.contains(['/', '\\', ':', '\0'])
        || matches!(name, "." | "..")
        || name.ends_with([' ', '.'])
    {
        return Err(p.err("Invalid data filename").with(name));
    }
    Ok(())
}
impl Files {
    pub(super) fn exists(&self, name: &str, p: Pos) -> Result<bool> {
        validate(name, p)?;
        if self.data.contains_key(name) {
            return Ok(true);
        }
        match &self.root {
            Some(root) => regular(&root.join(name), p),
            None => Ok(false),
        }
    }
    pub(super) fn open(
        &mut self,
        id: usize,
        kind: &Kind,
        name: String,
        mode: &str,
        p: Pos,
    ) -> Result<()> {
        let element = match kind {
            Kind::TextFile => None,
            Kind::TypedFile(k) => Some((**k).clone()),
            _ => return Err(p.err("Expected file variable")),
        };
        let stride = match &element {
            Some(k) => codec::size(k, p)?,
            None => 1,
        };
        if self.handles.contains_key(&id) || self.handles.values().any(|h| h.name == name) {
            return Err(p.err("File already open").with(name));
        }
        let (read, write) = match mode {
            "I" => (true, false),
            "O" | "A" => (false, true),
            "I+" | "O+" if element.is_some() => (true, true),
            _ => return Err(p.err("Invalid file mode").with(mode)),
        };
        let exists = self.exists(&name, p)?;
        if mode.starts_with('I') && !exists {
            return Err(p.err("File not found").with(name));
        }
        let truncate = mode.starts_with('O');
        if truncate || !exists {
            self.data.insert(name.clone(), Vec::new());
        } else if !self.data.contains_key(&name) {
            let root = self.root.as_ref().ok_or(p.err("File not found"))?;
            self.data.insert(
                name.clone(),
                fs::read(root.join(&name)).map_err(|e| io_error(p, e))?,
            );
        }
        let len = self.data[&name].len();
        if !len.is_multiple_of(stride) {
            return Err(p.err("Invalid typed record").with(name));
        }
        self.handles.insert(
            id,
            Handle {
                name,
                offset: if mode == "A" { len } else { 0 },
                element,
                stride,
                read,
                write,
                dirty: truncate || !exists,
                opened: p,
            },
        );
        Ok(())
    }
    pub(super) fn close(&mut self, id: usize, p: Pos) -> Result<()> {
        let h = self.handles.remove(&id).ok_or(p.err("File not open"))?;
        if h.dirty
            && let Some(root) = &self.root
        {
            let path = root.join(&h.name);
            regular(&path, p)?;
            let mut temp = path.clone();
            // Never truncate an existing host file until the new contents are complete.
            let mut file = loop {
                temp.set_file_name(format!(
                    ".pszkod-{}-{}-{}.tmp",
                    std::process::id(),
                    id,
                    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                ));
                if temp == path {
                    continue;
                }
                match fs::File::create_new(&temp) {
                    Ok(f) => break f,
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(io_error(p, e)),
                }
            };
            let written = file
                .write_all(&self.data[&h.name])
                .and_then(|_| file.flush());
            drop(file);
            if let Err(e) = written.and_then(|_| fs::rename(&temp, &path)) {
                let _ = fs::remove_file(&temp);
                return Err(io_error(p, e));
            }
        }
        Ok(())
    }
    pub(super) fn finish_frame(&mut self, base: usize, success: bool) -> Result<()> {
        while let Some((&id, h)) = self.handles.range(base..).next() {
            if success {
                self.close(id, h.opened)?
            } else {
                self.handles.remove(&id);
            }
        }
        Ok(())
    }
    pub(super) fn query(&self, id: usize, name: &str, p: Pos) -> Result<Value> {
        let h = self.handles.get(&id).ok_or(p.err("File not open"))?;
        let len = self.data[&h.name].len();
        if matches!(name, "EOF" | "FAJLVEGE") {
            return Ok(Value::Bool(!h.read || h.offset >= len));
        }
        if h.element.is_none() {
            return Err(p.err("Expected typed file"));
        }
        let n = if matches!(name, "POSITION" | "POZICIO") {
            h.offset
        } else {
            len
        };
        Ok(Value::Int(
            (n / h.stride)
                .try_into()
                .map_err(|_| p.err("Integer overflow!"))?,
        ))
    }
    pub(super) fn seek(&mut self, id: usize, n: i32, p: Pos) -> Result<()> {
        let h = self.handles.get_mut(&id).ok_or(p.err("File not open"))?;
        if h.element.is_none() {
            return Err(p.err("Expected typed file"));
        }
        if n < 0 || n as usize > self.data[&h.name].len() / h.stride {
            return Err(p.err("Invalid file position").with(n.to_string()));
        }
        h.offset = n as usize * h.stride;
        Ok(())
    }
    pub(super) fn typed(&self, id: usize, p: Pos) -> Result<Option<&Kind>> {
        Ok(self
            .handles
            .get(&id)
            .ok_or(p.err("File not open"))?
            .element
            .as_ref())
    }
    pub(super) fn write(
        &mut self,
        id: usize,
        values: &[Value],
        newline: bool,
        p: Pos,
    ) -> Result<()> {
        let h = self.handles.get_mut(&id).ok_or(p.err("File not open"))?;
        if !h.write {
            return Err(p.err("File not writable"));
        }
        let mut bytes = Vec::new();
        if let Some(kind) = &h.element {
            if !newline {
                return Err(p.err("Trailing comma in typed file"));
            }
            for v in values {
                bytes.extend(codec::encode(kind, v, p)?)
            }
        } else {
            let mut parts = vec![];
            for v in values {
                parts.push(match v {
                    Value::Int(i) => i.to_string(),
                    Value::Real(x) => x.to_string(),
                    Value::Text(s) => s.clone(),
                    Value::Char(c) => character::decode(*c),
                    _ => return Err(p.err("Invalid text file value")),
                })
            }
            let text = parts.join(" ");
            let (encoded, _, bad) = WINDOWS_1250.encode(&text);
            if bad {
                return Err(p.err("Invalid Windows-1250"));
            }
            bytes.extend_from_slice(&encoded);
            if newline {
                bytes.extend_from_slice(b"\r\n")
            }
        }
        let data = self.data.get_mut(&h.name).unwrap();
        let end = h
            .offset
            .checked_add(bytes.len())
            .ok_or(p.err("Integer overflow!"))?;
        data.resize(data.len().max(end), 0);
        data[h.offset..end].copy_from_slice(&bytes);
        h.offset = end;
        h.dirty = true;
        Ok(())
    }
    pub(super) fn read(
        &mut self,
        id: usize,
        kind: &Kind,
        finish_line: bool,
        p: Pos,
    ) -> Result<Value> {
        let h = self.handles.get_mut(&id).ok_or(p.err("File not open"))?;
        if !h.read {
            return Err(p.err("File not readable"));
        }
        let bytes = &self.data[&h.name];
        if h.offset >= bytes.len() {
            return Err(p.err("End of file"));
        }
        if let Some(element) = &h.element {
            if element != kind {
                return Err(p.err("Type mismatch"));
            }
            let v = codec::decode(element, &bytes[h.offset..h.offset + h.stride], p)?;
            h.offset += h.stride;
            return Ok(v);
        }
        let mut i = h.offset;
        let v = match kind {
            Kind::Int | Kind::Real => {
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1
                }
                let start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1
                }
                let token = if start == i {
                    "0"
                } else {
                    std::str::from_utf8(&bytes[start..i])
                        .map_err(|_| p.err("Invalid numeric string"))?
                };
                if *kind == Kind::Int {
                    Value::Int(token.parse().map_err(|_| p.err("Invalid integer input"))?)
                } else {
                    run::real(token.parse().map_err(|_| p.err("Invalid float input"))?, p)?
                }
            }
            Kind::Char => {
                i += 1;
                Value::Char(bytes[i - 1])
            }
            Kind::Text | Kind::ShortText(_) => {
                let start = i;
                while i < bytes.len() && !matches!(bytes[i], b'\r' | b'\n') {
                    i += 1
                }
                Value::Text(
                    WINDOWS_1250
                        .decode_without_bom_handling(&bytes[start..i])
                        .0
                        .into_owned(),
                )
            }
            _ => return Err(p.err("Invalid text file value")),
        };
        if finish_line {
            while i < bytes.len() && !matches!(bytes[i], b'\r' | b'\n') {
                i += 1
            }
            if bytes.get(i) == Some(&b'\r') {
                i += 1
            }
            if bytes.get(i) == Some(&b'\n') {
                i += 1
            }
        }
        h.offset = i;
        Ok(v)
    }
}
static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
