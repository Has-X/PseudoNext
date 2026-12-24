mod special;
use super::*;
use Value::*;
pub(super) use special::key_code;
pub(super) fn real(x: f64, p: Pos) -> Result<Value> {
    if x.is_finite() {
        Ok(Real(x))
    } else {
        Err(p.err("Float number overflow!"))
    }
}
fn num(x: &Value, p: Pos) -> Result<f64> {
    match x {
        Int(i) => Ok((*i).into()),
        Real(f) => Ok(*f),
        _ => Err(p.err("Expected number")),
    }
}
pub(super) fn op(p: Pos, t: &str, a: Value, b: Value) -> Result<Value> {
    if t == "IN" || matches!(a, Set(_)) || matches!(b, Set(_)) {
        return sets::op(p, t, a, b);
    }
    if matches!(a, Char(_) | Text(_)) || matches!(b, Char(_) | Text(_)) {
        return character::op(p, t, a, b);
    }
    if let (Bool(x), Bool(y)) = (&a, &b) {
        return Ok(Bool(match t {
            "AND" => x & y,
            "OR" => x | y,
            "=" => x == y,
            "<>" => x != y,
            _ => return Err(p.err("Invalid logical operator")),
        }));
    }
    let (x, y) = (num(&a, p)?, num(&b, p)?);
    if matches!(t, "/" | "DIV" | "//" | "MOD" | "%") && y == 0.0 {
        return Err(p.err("Division by zero!"));
    }
    if let (Int(i), Int(j)) = (a, b)
        && matches!(t, "+" | "-" | "*" | "DIV" | "//" | "MOD" | "%")
    {
        return match t {
            "+" => i.checked_add(j),
            "-" => i.checked_sub(j),
            "*" => i.checked_mul(j),
            "DIV" | "//" => i.checked_div(j),
            _ => i.checked_rem(j),
        }
        .map(Int)
        .ok_or(p.err("Integer overflow!"));
    }
    match t {
        "+" => real(x + y, p),
        "-" => real(x - y, p),
        "*" => real(x * y, p),
        "**" if x == 0.0 && y < 0.0 => Err(p.err("Division by zero!")),
        "**" if x < 0.0 && y.fract() != 0.0 => Err(p.err("Invalid real power")),
        "**" => real(x.powf(y), p),
        "/" => real(x / y, p),
        "=" => Ok(Bool(x == y)),
        "<>" => Ok(Bool(x != y)),
        "<" => Ok(Bool(x < y)),
        ">" => Ok(Bool(x > y)),
        "<=" => Ok(Bool(x <= y)),
        ">=" => Ok(Bool(x >= y)),
        _ => Err(p.err("Invalid operands")),
    }
}
/// Optional host adapter. Scripted inputs take precedence over live input.
/// Key names follow the same convention as CLI arguments (e.g. F1 or ENTER).
pub trait Terminal {
    fn draw(&self, screen: &screen::Screen) -> std::io::Result<()>;
    fn read_key(&self) -> std::io::Result<String>;
    fn read_line(&self) -> std::io::Result<String>;
    fn write(&self, text: &str) -> std::io::Result<()>;
}
fn io_error(p: Pos, e: std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::Interrupted {
        p.err("Input cancelled")
    } else {
        p.err("Terminal error").with(e.to_string())
    }
}
#[derive(Clone, Copy)]
struct Context<'a> {
    program: &'a Program,
    input: &'a [String],
    terminal: Option<&'a dyn Terminal>,
    debug: Option<&'a debug::Scope<'a>>,
    depth: usize,
    constant: bool,
    bindings: &'a [storage::Target],
}
impl Context<'_> {
    fn read_input(
        self,
        kind: debug::InputKind,
        at: Pos,
        state: &mut State,
    ) -> Option<std::io::Result<String>> {
        if let Some(term) = self.terminal {
            return Some(match kind {
                debug::InputKind::Line => term.read_line(),
                debug::InputKind::Key => term.read_key(),
            });
        }
        let scope = self.debug?;
        scope
            .debugger
            .read_input(kind, self.depth, &mut scope.live(at, self.depth, state))
    }

    fn checkpoint(self, at: Pos, state: &mut State) -> Result<()> {
        if let Some(scope) = self.debug {
            scope.checkpoint(at, self.depth, state)?;
        }
        Ok(())
    }
}
fn invoke(call: &Call, expression: bool, s: &mut State, ctx: Context) -> Result<Option<Value>> {
    let Call(pos, name, args) = call;
    if let Some(result) = special::invoke(call, expression, s, ctx) {
        return result;
    }
    if let Some(count) = builtin::arity(name) {
        if !expression {
            return Err(pos.err("Function requires an expression").with(name));
        }
        if args.len() != count {
            return Err(pos
                .err("Wrong argument count")
                .with(format!("{name} expects {count}, got {}", args.len())));
        }
        let values = args
            .iter()
            .map(|arg| eval(arg, s, ctx))
            .collect::<Result<Vec<_>>>()?;
        return builtin::call(*pos, name, &values).map(Some);
    }
    let f = ctx.program.routines.get(name).ok_or_else(|| {
        pos.err(if expression {
            "Unknown function"
        } else {
            "Unknown procedure"
        })
        .with(name)
    })?;
    if expression != f.result.is_some() {
        return Err(pos
            .err(if expression {
                "Procedure has no return value"
            } else {
                "Function requires an expression"
            })
            .with(name));
    }
    if args.len() != f.params.len() {
        return Err(pos.err("Wrong argument count").with(format!(
            "{name} expects {}, got {}",
            f.params.len(),
            args.len()
        )));
    }
    if ctx.depth >= 25 {
        return Err(pos
            .err("Call depth exceeded")
            .with(format!("{name}, maximum 25")));
    }
    // Bind addresses in the caller, evaluating each subscript only once.
    // All active frames share a flat arena. References contain absolute slots
    // and paths, so aliasing survives both vector growth and recursive calls.
    let base = s.variables.len();
    let mut locals = storage::frame(&f.declarations);
    let mut bindings = bindings_for(&f.declarations, base);
    for (Slot(_, i), arg) in f.params.iter().zip(args) {
        let formal = &f.declarations[*i];
        let output = formal
            .nature
            .split([',', ' ', '/'])
            .any(|flag| flag == "O" || flag == "IO");
        if output || matches!(formal.kind, Kind::TextFile | Kind::TypedFile(_)) {
            let address = reference(arg, *pos, s, ctx).map_err(|mut err| {
                if err.message == "Expected variable reference" {
                    err.detail = format!("{name}: {}", formal.name)
                }
                err
            })?;
            if address.kind != formal.kind {
                return Err(address
                    .slot
                    .0
                    .err("Reference type mismatch")
                    .with(format!("{name}: {}", formal.name)));
            }
            bindings[*i] = address;
        } else {
            locals[*i] = Some(convert(formal.kind.clone(), eval(arg, s, ctx)?, *pos)?);
        }
    }
    s.variables.extend(locals);
    let initial: Vec<_> = f
        .params
        .iter()
        .filter_map(|Slot(_, i)| {
            bindings[*i]
                .load(s)
                .ok()
                .map(|value| (f.declarations[*i].name.clone(), value))
        })
        .collect();
    let scope = ctx.debug.map(|caller| debug::Scope {
        debugger: caller.debugger,
        program: ctx.program,
        name,
        declarations: &f.declarations,
        bindings: &bindings,
        caller: Some((caller, *pos)),
    });
    let child = Context {
        debug: scope.as_ref(),
        depth: ctx.depth + 1,
        bindings: &bindings,
        ..ctx
    };
    let result = execute(&f.body, &f.declarations, child, s).and_then(|_| {
        f.result
            .as_ref()
            .map(|(at, e)| {
                child.checkpoint(*at, s)?;
                eval(e, s, child)
            })
            .transpose()
    });
    s.variables.truncate(base);
    s.files.finish_frame(base, result.is_ok())?;
    result.map_err(|mut err| {
        err.trace.push(CallSite {
            arguments: initial,
            name: name.clone(),
            line: pos.0,
            column: pos.1,
        });
        err
    })
}
fn select(selector: &Selector, s: &mut State, ctx: Context) -> Result<(Pos, Key)> {
    match selector {
        Selector::Field(pos, name) => Ok((*pos, Key::Field(name.clone()))),
        Selector::Index(pos, indexes) => {
            let mut keys = vec![];
            for e in indexes {
                let Int(i) = eval(e, s, ctx)? else {
                    return Err(pos.err("Expected integer index"));
                };
                keys.push(i);
            }
            Ok((*pos, Key::Index(keys)))
        }
    }
}
fn bindings_for(decl: &[Declaration], base: usize) -> Vec<storage::Target> {
    decl.iter()
        .enumerate()
        .map(|(i, d)| storage::Target {
            slot: Slot(Pos(1, 1), base + i),
            kind: d.kind.clone(),
            keys: vec![],
        })
        .collect()
}
fn resolve<'a>(
    slot: Slot,
    selectors: impl Iterator<Item = &'a Selector>,
    s: &mut State,
    ctx: Context,
) -> Result<storage::Target> {
    let mut address = ctx.bindings[slot.1].clone();
    address.slot.0 = slot.0;
    for sel in selectors {
        let (at, key) = select(sel, s, ctx)?;
        let string_index = matches!(address.kind, Kind::Text | Kind::ShortText(_));
        address.kind = address.kind.member(&key, at)?.clone();
        address.keys.push(key);
        if string_index {
            // A character address can only refer to an existing string position.
            address.load(s).map_err(|mut err| {
                err.line = at.0;
                err.column = at.1;
                err
            })?;
        }
    }
    Ok(address)
}
fn is_reference(mut e: &Expr) -> bool {
    while let Expr::Access(parent, _) = e {
        e = parent
    }
    matches!(e, Expr::Load(_))
}
fn reference(mut arg: &Expr, p: Pos, s: &mut State, ctx: Context) -> Result<storage::Target> {
    let mut selectors = vec![];
    while let Expr::Access(parent, sel) = arg {
        selectors.push(sel);
        arg = parent
    }
    let Expr::Load(slot) = arg else {
        return Err(p.err("Expected variable reference"));
    };
    resolve(*slot, selectors.into_iter().rev(), s, ctx)
}
fn target(place: &Place, s: &mut State, ctx: Context) -> Result<storage::Target> {
    resolve(place.0, place.1.iter(), s, ctx)
}
fn eval(e: &Expr, s: &mut State, ctx: Context) -> Result<Value> {
    match e {
        Expr::TypeName(_) => Err(Pos(1, 1).err("Invalid type description")),
        Expr::Literal(v) | Expr::NamedConstant(v) => Ok(v.clone()),
        Expr::Access(base, selector) => {
            let value = eval(base, s, ctx)?;
            let (at, key) = select(selector, s, ctx)?;
            storage::access(value, key, at)
        }
        Expr::Call(call) => invoke(call, true, s, ctx)?.ok_or(call.0.err("Missing return value")),
        Expr::Load(Slot(p, i)) => ctx.bindings[*i].load(s).map_err(|mut e| {
            e.line = p.0;
            e.column = p.1;
            e
        }),
        Expr::Set(pos, elements) => {
            let mut set = sets::empty();
            for (lo, hi) in elements {
                let start = eval(lo, s, ctx)?;
                let end = hi.as_ref().map(|e| eval(e, s, ctx)).transpose()?;
                sets::insert(&mut set, start, end, *pos)?;
            }
            Ok(Set(set))
        }
        Expr::Binary(p, t, l, r) => {
            let a = eval(l, s, ctx)?;
            let b = eval(r, s, ctx)?;
            op(*p, t, a, b)
        }
        Expr::Unary(p, t, arg) => match (t.as_str(), eval(arg, s, ctx)?) {
            ("-", Int(x)) => x.checked_neg().map(Int).ok_or(p.err("Integer overflow!")),
            ("-", Real(x)) => Ok(Real(-x)),
            ("+", v @ (Int(_) | Real(_))) => Ok(v),
            ("NOT", Bool(b)) => Ok(Bool(!b)),
            _ => Err(p.err("Invalid unary operand")),
        },
    }
}
fn convert(k: Kind, v: Value, p: Pos) -> Result<Value> {
    match (k, v) {
        (kind @ (Kind::IntSet | Kind::CharSet | Kind::EmptySet), Set(set)) => {
            sets::convert(set, &kind, p)
        }
        (Kind::Char, Char(c)) => Ok(Char(c)),
        (kind @ (Kind::Text | Kind::ShortText(_)), Char(c)) => {
            convert(kind, Text(character::decode(c)), p)
        }
        (k, Composite(ty, entries)) if k == ty => Ok(Composite(ty, entries)),
        (Kind::Int, Real(x)) => {
            if (i32::MIN as f64..=i32::MAX as f64).contains(&x.trunc()) {
                Ok(Int(x as i32))
            } else {
                Err(p.err("Integer overflow!"))
            }
        }
        (Kind::Real, Int(x)) => Ok(Real(x.into())),
        (Kind::ShortText(limit), Text(text)) => {
            if text.chars().count() > limit {
                return Err(p
                    .err("Declared string length exceeded")
                    .with(limit.to_string()));
            }
            Ok(Text(text))
        }
        (Kind::Text, Text(ref text)) if text.chars().count() > 255 => Err(p.err("String too long")),
        (Kind::Text, v @ Text(_))
        | (Kind::Int, v @ Int(_))
        | (Kind::Real, v @ Real(_))
        | (Kind::Bool, v @ Bool(_)) => Ok(v),
        _ => Err(p.err("Type mismatch")),
    }
}
pub fn run(program: &Program, input: &[String], state: &mut State) -> Result<()> {
    run_with_dir(program, input, state, None)
}
pub fn run_with_dir(
    program: &Program,
    input: &[String],
    state: &mut State,
    dir: Option<&std::path::Path>,
) -> Result<()> {
    run_with_terminal(program, input, state, dir, None)
}
pub fn run_with_terminal(
    program: &Program,
    input: &[String],
    state: &mut State,
    dir: Option<&std::path::Path>,
    terminal: Option<&dyn Terminal>,
) -> Result<()> {
    run_host(program, input, state, dir, terminal, None)
}
pub(super) fn run_host(
    program: &Program,
    input: &[String],
    state: &mut State,
    dir: Option<&std::path::Path>,
    terminal: Option<&dyn Terminal>,
    debugger: Option<&dyn debug::Debugger>,
) -> Result<()> {
    *state = State {
        variables: storage::frame(&program.declarations),
        ..State::default()
    };
    state.files.root = dir.map(|d| d.to_owned());
    let bindings = bindings_for(&program.declarations, 0);
    let scope = debugger.map(|debugger| debug::Scope {
        debugger,
        program,
        name: "main",
        declarations: &program.declarations,
        bindings: &bindings,
        caller: None,
    });
    let result = execute(
        &program.body,
        &program.declarations,
        Context {
            program,
            input,
            terminal,
            depth: 0,
            constant: false,
            bindings: &bindings,
            debug: scope.as_ref(),
        },
        state,
    );
    state.files.finish_frame(0, result.is_ok())?;
    result
}
fn execute(body: &[Statement], decl: &[Declaration], ctx: Context, s: &mut State) -> Result<()> {
    for Statement(p, action) in body {
        if s.steps >= 100_000 {
            return Err(p.err("Step limit exceeded"));
        }
        ctx.checkpoint(*p, s)?;
        s.steps += 1;
        match action {
            Action::Invoke(call) => {
                invoke(call, false, s, ctx)?;
            }
            Action::If(branches, fallback) => {
                let mut selected = fallback;
                for (at, condition, body) in branches {
                    if at.0 != p.0 {
                        ctx.checkpoint(Pos(at.0, p.1), s)?;
                    }
                    match eval(condition, s, ctx)? {
                        Bool(true) => {
                            selected = body;
                            break;
                        }
                        Bool(false) => (),
                        Composite(..) => return Err(at.err("Expected logical condition")),
                        value => {
                            return Err(at
                                .err("Expected logical condition")
                                .with(format!("if received {value:?}")));
                        }
                    }
                }
                execute(selected, decl, ctx, s)?;
            }
            Action::While(at, test, body) => loop {
                match eval(test, s, ctx)? {
                    Bool(true) => {
                        execute(body, decl, ctx, s)?;
                        ctx.checkpoint(*p, s)?;
                    }
                    Bool(false) => break,
                    _ => return Err(at.err("Expected logical condition")),
                }
            },
            Action::DoWhile(body, at, test) => loop {
                execute(body, decl, ctx, s)?;
                ctx.checkpoint(Pos(at.0, p.1), s)?;
                match eval(test, s, ctx)? {
                    Bool(true) => (),
                    Bool(false) => break,
                    _ => return Err(at.err("Expected logical condition")),
                }
            },
            Action::Repeat(body, pos, test) => loop {
                execute(body, decl, ctx, s)?;
                ctx.checkpoint(Pos(pos.0, p.1), s)?;
                match eval(test, s, ctx)? {
                    Bool(true) => break,
                    Bool(false) => (),
                    _ => return Err(pos.err("Expected logical condition")),
                }
            },
            Action::Set(places, e) => {
                let targets = places
                    .iter()
                    .map(|place| target(place, s, ctx))
                    .collect::<Result<Vec<_>>>()?;
                let first = &targets[0];
                for other in targets.iter().skip(1) {
                    if other.kind != first.kind {
                        return Err(other
                            .slot
                            .0
                            .err("Assignment targets must have the same type"));
                    }
                }
                let value = convert(first.kind.clone(), eval(e, s, ctx)?, first.slot.0)?;
                for dest in targets {
                    dest.store(s, value.clone())?
                }
            }
            Action::Read(file, vars, nl) => {
                let id = file
                    .map(|slot| special::file_slot(slot, ctx))
                    .transpose()?
                    .map(|pair| pair.0);
                for (index, place) in vars.iter().enumerate() {
                    let dest = target(place, s, ctx)?;
                    if let Some(id) = id {
                        if !nl && s.files.typed(id, *p)?.is_some() {
                            return Err(p.err("Trailing comma in typed file"));
                        }
                        let value = s.files.read(
                            id,
                            &dest.kind,
                            *nl && index + 1 == vars.len(),
                            dest.slot.0,
                        )?;
                        let value = convert(dest.kind.clone(), value, dest.slot.0)?;
                        dest.store(s, value)?;
                        continue;
                    }
                    let name = &decl[place.0.1].name;
                    let at = &dest.slot.0;
                    let live;
                    let raw = if let Some(raw) = ctx.input.get(s.consumed) {
                        raw
                    } else if let Some(read) = ctx.read_input(debug::InputKind::Line, *p, s) {
                        live = read.map_err(|e| io_error(*at, e))?;
                        &live
                    } else {
                        return Err(at.err("Missing input").with(format!(
                            "{} ({:?}), argument {}",
                            name,
                            dest.kind,
                            s.consumed + 1
                        )));
                    };
                    let v = match dest.kind {
                        Kind::Char => Char(character::encode(raw, *at)?),
                        Kind::IntSet | Kind::CharSet | Kind::EmptySet => {
                            return Err(at.err("Cannot read set"));
                        }
                        Kind::Int => Int(raw.parse().map_err(|_| {
                            at.err("Invalid integer input")
                                .with(format!("{} expects i32", name))
                        })?),
                        Kind::Real => real(
                            raw.parse().map_err(|_| {
                                at.err("Invalid float input")
                                    .with(format!("{} expects f64", name))
                            })?,
                            *at,
                        )?,
                        Kind::Array(..) | Kind::Record(..) => {
                            return Err(at.err("Expected scalar value"));
                        }
                        Kind::Text | Kind::ShortText(_) => {
                            if encoding_rs::WINDOWS_1250.encode(raw).2 {
                                return Err(at.err("Invalid Windows-1250"));
                            }
                            convert(dest.kind.clone(), Text(raw.clone()), *at)?
                        }
                        Kind::TextFile | Kind::TypedFile(_) => {
                            return Err(at.err("Expected scalar value"));
                        }
                        Kind::Bool => return Err(at.err("Cannot read logical value")),
                    };
                    dest.store(s, v)?;
                    s.consumed += 1;
                }
            }
            Action::Write(file, exprs, nl) => {
                if let Some(slot) = file {
                    let (id, _) = special::file_slot(*slot, ctx)?;
                    let element = s.files.typed(id, *p)?.cloned();
                    let mut values = vec![];
                    for expr in exprs {
                        if let Some(k) = &element {
                            let place = reference(expr, *p, s, ctx)?;
                            if place.kind != *k {
                                return Err(place.slot.0.err("Type mismatch"));
                            }
                            values.push(place.load(s)?)
                        } else {
                            values.push(eval(expr, s, ctx)?)
                        }
                    }
                    s.files.write(id, &values, *nl, *p)?;
                    continue;
                }
                let mut parts = vec![];
                for e in exprs {
                    parts.push(match eval(e, s, ctx)? {
                        Int(x) => x.to_string(),
                        Real(x) => x.to_string(),
                        Bool(b) => b.to_string(),
                        Text(x) => builtin::printable(&x),
                        Char(c) => builtin::printable(&character::decode(c)),
                        Set(set) => sets::render(&set),
                        Composite(..) => return Err(p.err("Expected scalar value")),
                    })
                }
                let line = parts.join(" ");
                if s.output.len() + line.len() + 1 > 1024 * 1024 {
                    return Err(p.err("Output limit exceeded"));
                }
                let offset = s.output.len();
                s.output.push_str(&line);
                if *nl {
                    s.output.push('\n')
                }
                if let Some(scope) = ctx.debug {
                    scope.debugger.output(&s.output[offset..]);
                }
                if let Some(term) = ctx.terminal {
                    term.write(&s.output[offset..])
                        .map_err(|e| io_error(*p, e))?;
                }
            }
            Action::For(Slot(at, i), a, b, c, block) => {
                let k = decl[*i].kind.clone();
                let start = convert(k.clone(), eval(a, s, ctx)?, *at)?;
                let end = num(&eval(b, s, ctx)?, *p)?;
                let step = convert(
                    k,
                    match c {
                        Some(e) => eval(e, s, ctx)?,
                        None => Int(1),
                    },
                    *p,
                )?;
                let delta = num(&step, *p)?;
                if delta == 0.0 {
                    return Err(p.err("The step is 0!"));
                }
                let mut counter = ctx.bindings[*i].clone();
                counter.slot.0 = *at;
                counter.clone().store(s, start)?;
                // Bounds and step belong to this invocation, never to the shared AST.
                loop {
                    let x = num(&counter.load(s)?, *at)?;
                    if (delta > 0.0 && x > end) || (delta < 0.0 && x < end) {
                        break;
                    }
                    execute(block, decl, ctx, s)?;
                    let next = op(*p, "+", counter.load(s)?, step.clone())?;
                    counter.clone().store(s, next)?;
                    ctx.checkpoint(*p, s)?;
                }
            }
        }
    }
    Ok(())
}

// Constant expressions use the same arithmetic and indexing as the program,
// but have no access to any variables, user routines or input.
pub(super) fn constant(expr: &Expr) -> Result<Value> {
    let program = Program {
        identity: Arc::new(()),
        types: Default::default(),
        constants: Default::default(),
        declarations: vec![],
        routines: BTreeMap::new(),
        body: vec![],
    };
    eval(
        expr,
        &mut State::default(),
        Context {
            program: &program,
            input: &[],
            terminal: None,
            debug: None,
            depth: 0,
            constant: true,
            bindings: &bindings_for(&program.declarations, 0),
        },
    )
}

// Debug expressions use a selected frame's addresses but never delegate to
// a terminal, the debugger or user routines. Purity is checked on the full
// expression tree before entering either of these helpers.
fn watch_context<'a>(scope: &'a debug::Scope<'a>) -> Context<'a> {
    Context {
        program: scope.program,
        input: &[],
        terminal: None,
        debug: None,
        depth: 0,
        constant: true,
        bindings: scope.bindings,
    }
}

pub(super) fn watch(
    scope: &debug::Scope<'_>,
    state: &mut State,
    expr: &Expr,
) -> Result<(Kind, Option<Value>)> {
    let ctx = watch_context(scope);
    if is_reference(expr) {
        let t = reference(expr, Pos(1, 1), state, ctx)?;
        let value = match t.load(state) {
            Ok(value) => Some(value),
            Err(error)
                if matches!(
                    error.message,
                    "Uninitialized variable" | "Uninitialized member"
                ) =>
            {
                None
            }
            Err(error) => return Err(error),
        };
        return Ok((t.kind, value));
    }
    let value = eval(expr, state, ctx)?;
    let kind = match &value {
        Int(_) => Kind::Int,
        Real(_) => Kind::Real,
        Char(_) => Kind::Char,
        Bool(_) => Kind::Bool,
        Text(_) => Kind::Text,
        Set(set) => sets::kind(set),
        Composite(k, _) => k.clone(),
    };
    Ok((kind, Some(value)))
}

pub(super) fn edit(
    scope: &debug::Scope<'_>,
    state: &mut State,
    target: &Expr,
    expr: &Expr,
) -> Result<(Kind, Value)> {
    let ctx = watch_context(scope);
    let at = Pos(1, 1);
    let destination = reference(target, at, state, ctx)?;
    let kind = destination.kind.clone();
    let value = convert(kind.clone(), eval(expr, state, ctx)?, at)?;
    // A nested write may materialize missing parents. Use the arena's
    // copy-on-write semantics to roll back the whole root on failure.
    let index = destination.slot.1;
    let original = state.variables[index].clone();
    if let Err(error) = destination.store(state, value.clone()) {
        state.variables[index] = original;
        return Err(error);
    }
    Ok((kind, value))
}

pub(super) fn test_condition(
    scope: &debug::Scope<'_>,
    state: &mut State,
    expr: &Expr,
    at: Pos,
) -> Result<bool> {
    match eval(expr, state, watch_context(scope))? {
        Bool(value) => Ok(value),
        _ => Err(at.err("Expected logical condition")),
    }
}
