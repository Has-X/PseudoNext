use super::*;
use encoding_rs::WINDOWS_1250;

pub(super) fn header(s: &str) -> Option<Vec<usize>> {
    // Called for each source line. Reject normal statements without allocations.
    if !matches!(s.split_whitespace().next(), Some("Description" | "Funkció")) {
        return None;
    }
    let mut names = Vec::with_capacity(5);
    let mut offsets = Vec::with_capacity(5);
    for word in s.split_whitespace() {
        if names.len() == 5 {
            return None;
        }
        let offset = word.as_ptr() as usize - s.as_ptr() as usize;
        offsets.push(s[..offset].chars().count());
        names.push(word);
    }
    match names.as_slice() {
        ["Description", "Identifier", "Type", "Nature"]
        | ["Description", "Identifier", "Type", "Nature", "Error"]
        | ["Funkció", "Azonosító", "Típus", "Jelleg"]
        | ["Funkció", "Azonosító", "Típus", "Jelleg", "Hiba"] => Some(offsets),
        _ => None,
    }
}
pub(super) fn ident(s: &str) -> bool {
    s.starts_with(char::is_alphabetic) && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}
// Keep original character columns for diagnostics and fixed-width tables.
pub(super) fn mask_comments(text: &str) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut start: Option<Pos> = None;
    for (i, line) in text.split_inclusive('\n').enumerate() {
        let mut quote = None;
        let mut chars = line.chars().enumerate().peekable();
        while let Some((j, ch)) = chars.next() {
            if ch == '\n' || ch == '\r' {
                out.push(ch);
                continue;
            }
            if start.is_some() {
                if ch == '*' && chars.next_if(|x| x.1 == '/').is_some() {
                    start = None;
                    out.push(' ');
                }
                out.push(' ');
            } else if quote.is_none() && ch == '/' && chars.next_if(|x| x.1 == '*').is_some() {
                start = Some(Pos(i + 1, j + 1));
                out.push_str("  ");
            } else {
                if quote == Some(ch) {
                    quote = None;
                } else if quote.is_none() && matches!(ch, '"' | '\'') {
                    quote = Some(ch);
                }
                out.push(ch);
            }
        }
    }
    if let Some(pos) = start {
        return Err(pos.err("Unclosed comment"));
    }
    Ok(out)
}

pub fn parse(bytes: &[u8]) -> Result<Program> {
    let text = WINDOWS_1250
        .decode_without_bom_handling_and_without_replacement(bytes)
        .ok_or(Pos(1, 1).err("Invalid Windows-1250"))?;
    let text = if text.contains("/*") {
        std::borrow::Cow::Owned(mask_comments(&text)?)
    } else {
        text
    };
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(i, s)| (i + 1, s.trim_end_matches(' ')))
        .filter(|(_, s)| !s.is_empty())
        .peekable();
    let mut constants = Constants::new();
    if matches!(lines.peek(), Some((_, "Konstans" | "Constant"))) {
        lines.next();
        while let Some(&(i, row)) = lines.peek() {
            if header(row).is_some() || matches!(row, "Type" | "Típus") {
                break;
            }
            let mut p = Parser::tokenize(row, i, &[], &constants, true)?;
            let name = p.take()?;
            if !ident(name) || constants.contains_key(name) {
                return Err(Pos(i, 1).err("Invalid or duplicate constant"));
            }
            let eq = p.eat("=");
            let value = if eq && p.eat("(") {
                p.array_constant()?
            } else {
                run::constant(&p.expr(0)?)?
            };
            p.finish()?;
            constants.insert(name.to_owned(), value);
            lines.next();
        }
    }
    let mut type_rows = vec![];
    if matches!(lines.peek(), Some((_, "Típus" | "Type"))) {
        lines.next();
        while let Some(&row) = lines.peek() {
            if header(row.1).is_some() {
                break;
            }
            type_rows.push(row);
            lines.next();
        }
    }
    let types = types::define(&type_rows, &constants)?;
    let mut routines = std::collections::BTreeMap::new();
    let mut main = None;
    while let Some(&(first, _)) = lines.peek() {
        let mut rows = vec![lines.next().unwrap()];
        while let Some(&(_, row)) = lines.peek() {
            if header(row).is_some() {
                break;
            }
            rows.push(lines.next().unwrap());
        }
        let followed_by_table = lines.peek().is_some();
        let mut lines = rows.into_iter().peekable();
        let (n, s) = lines.next().ok_or(Pos(1, 1).err("Missing table"))?;
        let cols = header(s)
            .filter(|c| c[0] == 0 && !s.contains('\t'))
            .ok_or(Pos(n, 1).err("Expected variable table"))?;
        let (m, sep) = lines.next().ok_or(Pos(n + 1, 1).err("Missing separator"))?;
        if !sep.chars().all(|c| c == '_') {
            return Err(Pos(m, 1).err("Expected underscores"));
        }
        let mut declarations = vec![];
        while let Some(&(i, row)) = lines.peek() {
            let field = |k: usize| {
                row.chars()
                    .skip(cols[k])
                    .take(cols.get(k + 1).map_or(usize::MAX, |x| x - cols[k]))
                    .collect::<String>()
                    .trim()
                    .to_owned()
            };
            let name = field(1);
            if row.contains('\t') {
                return Err(Pos(i, 1).err("Tab in table"));
            }
            if !ident(&name)
                || row.contains("<-")
                || row
                    .split_once('(')
                    .is_some_and(|(prefix, _)| ident(prefix.trim()) && !prefix.ends_with(' '))
                || [
                    "Write:", "Ki:", "Read:", "Be:", "Write ", "Ki ", "Read ", "Be ",
                ]
                .iter()
                .any(|x| row.trim_start().starts_with(x))
            {
                break;
            }
            let kind = types::kind(&field(2), Pos(i, cols[2] + 1), &types, &constants)?;
            if declarations.iter().any(|d: &Declaration| d.name == name) {
                return Err(Pos(i, cols[1] + 1).err("Duplicate variable"));
            }
            declarations.push(Declaration {
                name,
                kind,
                nature: field(3),
                description: field(0),
            });
            lines.next();
        }

        if declarations.iter().any(|d| constants.contains_key(&d.name)) {
            return Err(Pos(first, 1).err("Variable shadows constant"));
        }
        let mut code: Vec<_> = lines
            .map(|(i, row)| (i, row.len() - row.trim_start_matches(' ').len(), row))
            .collect();
        if let Some(&(i, _, _)) = code.iter().find(|x| x.2.contains('\t')) {
            return Err(Pos(i, 1).err("Unexpected tab"));
        }
        // A collection of helper routines may have a blank main algorithm.
        if code.is_empty() && (main.is_some() || !followed_by_table) {
            return Err(Pos(m + 1, 1).err("Missing algorithm"));
        }
        if main.is_none() {
            let body = block(&mut code.as_slice(), 0, 0, &declarations, &constants)?;
            main = Some((declarations, body));
        } else {
            let (i, pad, row) = code[0];
            let mut head = Parser::new(row, i, &declarations, &constants)?;
            let name = head.take()?;
            if pad != 0 || !ident(name) || routines.contains_key(name) {
                return Err(Pos(i, 1).err("Invalid or duplicate routine"));
            }
            head.expect("(")?;
            let mut params = vec![];
            if !head.eat(")") {
                loop {
                    let slot = head.slot()?;
                    if params.iter().any(|v: &Slot| v.1 == slot.1) {
                        return Err(slot.0.err("Duplicate parameter"));
                    }
                    params.push(slot);
                    if !head.eat(",") {
                        break;
                    }
                }
                head.expect(")")?;
            }
            head.finish()?;
            let (j, pad, last) = *code.last().unwrap();
            let result =
                if code.len() > 1 && pad == 0 && last.split_whitespace().next() == Some("return") {
                    let mut end = Parser::new(last, j, &declarations, &constants)?;
                    end.take()?;
                    let value = end.expr(0)?;
                    end.finish()?;
                    code.pop();
                    Some((Pos(j, pad + 1), value))
                } else {
                    None
                };
            if result.is_none() && code.len() == 1 {
                return Err(Pos(i, 1).err("Missing procedure body"));
            }
            let body = block(&mut &code[1..], 0, 0, &declarations, &constants)?;
            routines.insert(
                name.to_owned(),
                Routine {
                    declarations,
                    params,
                    body,
                    result,
                },
            );
        }
    }
    let (declarations, body) = main.ok_or(Pos(1, 1).err("Missing table"))?;
    Ok(Program {
        identity: Arc::new(()),
        types,
        constants,
        declarations,
        body,
        routines,
    })
}
fn block(
    rest: &mut &[(usize, usize, &str)],
    indent: usize,
    depth: usize,
    decl: &[Declaration],
    constants: &Constants,
) -> Result<Vec<Statement>> {
    let mut body = vec![];
    while let Some(&(line, pad, row)) = rest.first() {
        if pad < indent {
            break;
        }
        let pos = Pos(line, pad + 1);
        if pad != indent || depth > 32 {
            return Err(pos.err("Invalid indentation or nesting"));
        }
        *rest = &rest[1..];
        let mut p = Parser::new(row, line, decl, constants)?;
        let action = match p.peek() {
            "Read" | "Be" => {
                p.take()?;
                let file = if p.peek() == ":" {
                    None
                } else {
                    Some(p.slot()?)
                };
                p.expect(":")?;
                let mut v = vec![p.place()?];
                let mut nl = true;
                while p.eat(",") {
                    if file.is_some() && p.peek().is_empty() {
                        nl = false;
                        break;
                    }
                    v.push(p.place()?)
                }
                Action::Read(file, v, nl)
            }
            "Write" | "Ki" => {
                p.take()?;
                let file = if p.peek() == ":" {
                    None
                } else {
                    Some(p.slot()?)
                };
                p.expect(":")?;
                let mut v = vec![p.expr(0)?];
                let mut nl = true;
                while p.eat(",") {
                    if p.peek().is_empty() {
                        nl = false;
                        break;
                    }
                    v.push(p.expr(0)?)
                }
                Action::Write(file, v, nl)
            }
            "repeat" => {
                p.take()?;
                p.finish()?;
                let next = rest
                    .first()
                    .filter(|x| x.1 > indent)
                    .ok_or(pos.err("Missing repeat body"))?
                    .1;
                let inner = block(rest, next, depth + 1, decl, constants)?;
                let &(n, pad, row) = rest.first().ok_or(pos.err("Missing until"))?;
                let mut cond = Parser::new(row, n, decl, constants)?;
                if pad != indent || !cond.eat("until") {
                    return Err(cond.pos().err("Expected until"));
                }
                let at = cond.pos();
                let predicate = cond.expr(0)?;
                cond.finish()?;
                *rest = &rest[1..];
                Action::Repeat(inner, at, predicate)
            }
            "if" => {
                p.take()?;
                let at = p.pos();
                let condition = p.expr(0)?;
                p.finish()?;
                let next = rest
                    .first()
                    .filter(|x| x.1 > indent)
                    .ok_or(pos.err("Missing indented if body"))?
                    .1;
                let mut branches = vec![(
                    at,
                    condition,
                    block(rest, next, depth + 1, decl, constants)?,
                )];
                let mut fallback = vec![];
                // Consume only branches at the indentation of the original if.
                while let Some(&(n, pad, row)) = rest.first() {
                    if pad != indent || row.split_whitespace().next() != Some("else") {
                        break;
                    }
                    let mut branch = Parser::new(row, n, decl, constants)?;
                    branch.take()?;
                    *rest = &rest[1..];
                    let next = rest.first().filter(|x| x.1 > indent).map(|x| x.1);
                    if !branch.eat("if") {
                        branch.finish()?;
                        if let Some(next) = next {
                            fallback = block(rest, next, depth + 1, decl, constants)?;
                        }
                        break;
                    }
                    let at = branch.pos();
                    let condition = branch.expr(0)?;
                    branch.finish()?;
                    let next = next.ok_or(Pos(n, pad + 1).err("Missing indented if body"))?;
                    branches.push((
                        at,
                        condition,
                        block(rest, next, depth + 1, decl, constants)?,
                    ));
                }
                Action::If(branches, fallback)
            }
            "else" => return Err(pos.err("Unexpected else")),
            "while" => {
                p.take()?;
                let at = p.pos();
                let test = p.expr(0)?;
                p.finish()?;
                let next = rest
                    .first()
                    .filter(|x| x.1 > indent)
                    .ok_or(pos.err("Missing indented loop body"))?
                    .1;
                Action::While(at, test, block(rest, next, depth + 1, decl, constants)?)
            }
            "do" => {
                p.take()?;
                p.finish()?;
                let next = rest
                    .first()
                    .filter(|x| x.1 > indent)
                    .ok_or(pos.err("Missing indented loop body"))?
                    .1;
                let body = block(rest, next, depth + 1, decl, constants)?;
                let &(n, pad, row) = rest.first().ok_or(pos.err("Expected while after do"))?;
                let mut tail = Parser::new(row, n, decl, constants)?;
                if pad != indent || !tail.eat("while") {
                    return Err(tail.pos().err("Expected while after do"));
                }
                let at = tail.pos();
                let test = tail.expr(0)?;
                tail.finish()?;
                *rest = &rest[1..];
                Action::DoWhile(body, at, test)
            }
            "return" => return Err(pos.err("Return must be the final statement of a function")),
            name @ ("WAIT" | "VARAKOZAS" | "CLRSCR" | "KEPTORLES" | "INVERSE" | "INVERZIR"
            | "NORMAL" | "NORMALIR")
                if p.tokens[1].1.is_empty() =>
            {
                p.take()?;
                Action::Invoke(Call(pos, name.into(), vec![]))
            }
            name if ident(name) && p.tokens[1].1 == "(" => Action::Invoke(p.call()?),
            "for" => {
                p.take()?;
                let var = p.slot()?;
                p.expect("<-")?;
                let start = p.expr(0)?;
                p.expect(",")?;
                let end = p.expr(0)?;
                let step = if p.eat(",") { Some(p.expr(0)?) } else { None };
                let next = rest
                    .first()
                    .filter(|x| x.1 > indent)
                    .ok_or(pos.err("Missing loop body"))?
                    .1;
                Action::For(
                    var,
                    start,
                    end,
                    step,
                    block(rest, next, depth + 1, decl, constants)?,
                )
            }
            _ => {
                let var = p.place()?;
                p.expect("<-")?;
                let mut destinations = vec![var];
                while p.tokens[p.index..].iter().any(|(_, t)| *t == "<-") {
                    destinations.push(p.place()?);
                    p.expect("<-")?;
                }
                Action::Set(destinations, p.expr(0)?)
            }
        };
        if !p.peek().is_empty() {
            return Err(p.pos().err("Unexpected token"));
        }
        body.push(Statement(pos, action));
    }
    Ok(body)
}
struct Parser<'a> {
    tokens: Vec<(Pos, &'a str)>,
    index: usize,
    limit: usize,
    decl: &'a [Declaration],
    constants: &'a Constants,
}
impl<'a> Parser<'a> {
    fn new(
        row: &'a str,
        line: usize,
        decl: &'a [Declaration],
        constants: &'a Constants,
    ) -> Result<Self> {
        Self::tokenize(row, line, decl, constants, false)
    }
    fn tokenize(
        row: &'a str,
        line: usize,
        decl: &'a [Declaration],
        constants: &'a Constants,
        constant: bool,
    ) -> Result<Self> {
        let mut tokens = vec![];
        let mut s = row;
        let mut col = 1;
        while let Some(c) = s.chars().next() {
            let pos = Pos(line, col);
            if !constant && tokens.len() >= 128 {
                return Err(pos.err("Statement too complex"));
            }
            let len = if matches!(c, '"' | '\'') {
                let error = if c == '"' {
                    "Unclosed string"
                } else {
                    "Unclosed character literal"
                };
                s[1..].find(c).ok_or(pos.err(error))? + 2
            } else if c.is_alphabetic() {
                s.find(|x: char| !x.is_alphanumeric() && x != '_')
                    .unwrap_or(s.len())
            } else if c.is_ascii_digit() {
                // The pair of dots in 1..5 starts a range, not a decimal fraction.
                let digits = s.bytes().take_while(u8::is_ascii_digit).count();
                let tail = &s[digits..];
                if tail.starts_with('.') && !tail.starts_with("..") {
                    digits + 1 + tail[1..].bytes().take_while(u8::is_ascii_digit).count()
                } else {
                    digits
                }
            } else if ["<-", "<>", "<=", ">=", "//", "**", ".."]
                .iter()
                .any(|op| s.starts_with(op))
            {
                2
            } else {
                c.len_utf8()
            };
            let (t, r) = s.split_at(len);
            if t != " " {
                tokens.push((pos, t))
            }
            col += t.chars().count();
            s = r;
        }
        tokens.push((Pos(line, col), ""));
        Ok(Self {
            tokens,
            index: 0,
            limit: 128,
            decl,
            constants,
        })
    }
    fn finish(&self) -> Result<()> {
        if self.peek().is_empty() {
            Ok(())
        } else {
            Err(self.pos().err("Unexpected token"))
        }
    }
    fn peek(&self) -> &'a str {
        self.tokens[self.index].1
    }
    fn pos(&self) -> Pos {
        self.tokens[self.index].0
    }
    fn take(&mut self) -> Result<&'a str> {
        let t = self.peek();
        if t.is_empty() {
            return Err(self.pos().err("Unexpected end of line"));
        }
        self.index += 1;
        Ok(t)
    }
    fn eat(&mut self, t: &str) -> bool {
        if self.peek() == t {
            self.index += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, t: &str) -> Result<()> {
        if self.eat(t) {
            Ok(())
        } else {
            Err(self
                .pos()
                .err("Missing punctuation or operator")
                .with(format!("expected {t:?}, found {:?}", self.peek())))
        }
    }
    fn array_constant(&mut self) -> Result<Value> {
        let matrix = self.peek() == "(";
        let mut cells = BTreeMap::new();
        let mut element = None;
        let mut width = None;
        let mut row = 0;
        loop {
            row += 1;
            if matrix {
                self.expect("(")?
            }
            let mut col = 0;
            loop {
                col += 1;
                let pos = self.pos();
                // Bound expression complexity independently of array length.
                self.limit = self.index + 128;
                let value = run::constant(&self.expr(0)?)?;
                let kind = match &value {
                    Value::Int(_) => Kind::Int,
                    Value::Real(_) => Kind::Real,
                    Value::Bool(_) => Kind::Bool,
                    Value::Text(_) => Kind::Text,
                    Value::Char(_) => Kind::Char,
                    Value::Set(set) => sets::kind(set),
                    Value::Composite(..) => return Err(pos.err("Expected scalar value")),
                };
                match (&element, &kind) {
                    (None, _) | (Some(Kind::EmptySet), Kind::IntSet | Kind::CharSet) => {
                        element = Some(kind)
                    }
                    (Some(Kind::IntSet | Kind::CharSet), Kind::EmptySet) => (),
                    (Some(prev), next) if prev == next => (),
                    _ => return Err(pos.err("Type mismatch")),
                }
                let key = if matrix { vec![row, col] } else { vec![col] };
                cells.insert(Key::Index(key), value);
                if !self.eat(",") {
                    break;
                }
            }
            if *width.get_or_insert(col) != col {
                return Err(self.pos().err("Inconsistent matrix width"));
            }
            self.expect(")")?;
            if !matrix || !self.eat(",") {
                break;
            }
        }
        if matrix {
            self.expect(")")?
        }
        let mut bounds = vec![width.unwrap() as usize];
        if matrix {
            bounds.insert(0, row as usize)
        }
        let element = element.unwrap();
        // Empty literals acquire the same domain as their siblings.
        if matches!(element, Kind::IntSet | Kind::CharSet) {
            for value in cells.values_mut() {
                if let Value::Set(set) = value {
                    *value = sets::convert(set.clone(), &element, self.pos())?;
                }
            }
        }
        Ok(Value::Composite(
            Kind::Array(bounds, Arc::new(element)),
            Arc::new(cells),
        ))
    }
    fn slot(&mut self) -> Result<Slot> {
        let pos = self.pos();
        let t = self.take()?;
        self.decl
            .iter()
            .position(|v| v.name == t)
            .map(|i| Slot(pos, i))
            .ok_or_else(|| pos.err("Unknown variable").with(t))
    }
    fn selector(&mut self) -> Result<Option<Selector>> {
        let at = self.pos();
        if self.eat("[") {
            let mut indices = vec![self.expr(0)?];
            while self.eat(",") {
                indices.push(self.expr(0)?)
            }
            self.expect("]")?;
            Ok(Some(Selector::Index(at, indices)))
        } else if self.eat(".") {
            let pos = self.pos();
            let field = self.take()?;
            if !ident(field) {
                return Err(pos.err("Expected field name"));
            }
            Ok(Some(Selector::Field(pos, field.into())))
        } else {
            Ok(None)
        }
    }
    fn place(&mut self) -> Result<Place> {
        let slot = self.slot()?;
        let mut path = vec![];
        while let Some(sel) = self.selector()? {
            path.push(sel)
        }
        Ok(Place(slot, path))
    }
    fn call(&mut self) -> Result<Call> {
        let pos = self.pos();
        let name = self.peek();
        self.take()?;
        self.take()?;
        let mut args = vec![];
        if matches!(name, "TYPE" | "TIPUS" | "SIZE" | "MERET")
            && ident(self.peek())
            && self.tokens[self.index + 1].1 == ")"
            && !self.decl.iter().any(|d| d.name == self.peek())
            && !self.constants.contains_key(self.peek())
            && run::key_code(self.peek()).is_none()
            && !matches!(self.peek(), "true" | "false" | "igaz" | "hamis")
        {
            let ty = self.take()?;
            self.expect(")")?;
            return Ok(Call(pos, name.into(), vec![Expr::TypeName(ty.into())]));
        }
        if !self.eat(")") {
            loop {
                args.push(self.expr(0)?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(")")?;
        }
        Ok(Call(pos, name.into(), args))
    }
    fn set_literal(&mut self, pos: Pos) -> Result<Expr> {
        self.expect("[")?;
        let mut elements = vec![];
        if !self.eat("]") {
            loop {
                if matches!(self.peek(), "" | "]" | "," | "..") {
                    return Err(self.pos().err("Expected set element"));
                }
                let first = self.expr(0)?;
                let last = if self.eat("..") {
                    if matches!(self.peek(), "" | "]" | "," | "..") {
                        return Err(self.pos().err("Expected set element"));
                    }
                    Some(self.expr(0)?)
                } else {
                    None
                };
                elements.push((first, last));
                if !self.eat(",") {
                    break;
                }
            }
            self.expect("]")?;
        }
        Ok(Expr::Set(pos, elements))
    }
    fn expr(&mut self, min: u8) -> Result<Expr> {
        if self.index >= self.limit {
            return Err(self.pos().err("Statement too complex"));
        }
        let pos = self.pos();
        let mut lhs = match self.peek() {
            "[" => self.set_literal(pos)?,
            "#" => {
                self.take()?;
                let token = self.peek();
                if token.is_empty() || !token.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(pos.err("Expected integer character code"));
                }
                let byte = self
                    .take()?
                    .parse::<u8>()
                    .map_err(|_| pos.err("Character code out of range").with(token))?;
                Expr::Literal(Value::Char(byte))
            }
            t if t.starts_with('\'') => {
                self.take()?;
                Expr::Literal(Value::Char(character::encode(&t[1..t.len() - 1], pos)?))
            }
            "(" => {
                self.take()?;
                let e = self.expr(0)?;
                self.expect(")")?;
                e
            }
            "-" if self.tokens[self.index + 1].1 == "2147483648" => {
                self.index += 2;
                Expr::Literal(Value::Int(i32::MIN))
            }
            "-" | "+" | "NOT" => Expr::Unary(pos, self.take()?.into(), Box::new(self.expr(7)?)),
            "true" | "igaz" | "false" | "hamis" => {
                Expr::Literal(Value::Bool(matches!(self.take()?, "true" | "igaz")))
            }
            t if t.starts_with(|c: char| c.is_ascii_digit()) => {
                self.take()?;
                Expr::Literal(if t.contains('.') {
                    Value::Real(
                        t.parse::<f64>()
                            .ok()
                            .filter(|x| x.is_finite())
                            .ok_or(pos.err("Invalid float"))?,
                    )
                } else {
                    Value::Int(t.parse().map_err(|_| pos.err("Integer overflow!"))?)
                })
            }
            t if t.starts_with('"') => {
                self.take()?;
                let value = &t[1..t.len() - 1];
                if value.chars().count() > 255 {
                    return Err(pos.err("String too long"));
                }
                Expr::Literal(Value::Text(value.into()))
            }
            name if ident(name) && self.tokens[self.index + 1].1 == "(" => Expr::Call(self.call()?),
            name if self.constants.contains_key(name) => {
                self.take()?;
                Expr::NamedConstant(self.constants[name].clone())
            }
            name if !self.decl.iter().any(|d| d.name == name) && run::key_code(name).is_some() => {
                self.take()?;
                Expr::Literal(Value::Char(run::key_code(name).unwrap().0))
            }
            _ => Expr::Load(self.slot()?),
        };
        loop {
            if self.index > self.limit {
                return Err(self.pos().err("Statement too complex"));
            }
            if let Some(sel) = self.selector()? {
                lhs = Expr::Access(Box::new(lhs), sel);
                continue;
            }
            let prec = match self.peek() {
                "**" => 6,
                "*" | "/" | "DIV" | "//" | "MOD" | "%" | "AND" => 5,
                "+" | "-" | "OR" => 4,
                "=" | "<>" | "<" | ">" | "<=" | ">=" | "IN" => 3,
                _ => break,
            };
            if prec < min {
                break;
            }
            let at = self.pos();
            let op = self.take()?;
            let rhs_min = if op == "**" { prec } else { prec + 1 };
            lhs = Expr::Binary(at, op.into(), Box::new(lhs), Box::new(self.expr(rhs_min)?));
        }
        Ok(lhs)
    }
}

pub(super) fn debug_expression(
    source: &str,
    decl: &[Declaration],
    constants: &Constants,
) -> Result<Expr> {
    if source.contains(['\n', '\r']) {
        return Err(Pos(1, 1).err("Unexpected token"));
    }
    if WINDOWS_1250.encode(source).2 {
        return Err(Pos(1, 1).err("Invalid Windows-1250"));
    }
    let source = mask_comments(source)?;
    let mut parser = Parser::new(&source, 1, decl, constants)?;
    let value = parser.expr(0)?;
    parser.finish()?;
    Ok(value)
}

/// Zero-based character offsets in a comment-masked row.
pub(super) fn format_tokens(row: &str) -> Option<Vec<(usize, &str)>> {
    static EMPTY: Constants = Constants::new();
    let p = Parser::tokenize(row, 1, &[], &EMPTY, false).ok()?;
    Some(
        p.tokens
            .into_iter()
            .filter(|(_, t)| !t.is_empty())
            .map(|(pos, t)| (pos.1 - 1, t))
            .collect(),
    )
}
