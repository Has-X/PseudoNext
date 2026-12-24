use super::*;

pub(crate) fn key_code(name: &str) -> Option<(u8, bool)> {
    let normal = match name {
        "ESC" => 27,
        "ENTER" => 13,
        "BACKSPACE" => 8,
        "TAB" => 9,
        "SPACE" => 32,
        _ => {
            return Some((
                match name {
                    "HOME" => 71,
                    "END" => 79,
                    "INSERT" => 82,
                    "DELETE" => 83,
                    "LEFT" => 75,
                    "RIGHT" => 77,
                    "UP" => 72,
                    "DOWN" => 80,
                    "PGUP" => 73,
                    "PGDN" => 81,
                    _ => match name.strip_prefix('F')?.parse::<u8>().ok()? {
                        n @ 1..=10 => 58 + n,
                        11 => 133,
                        12 => 134,
                        _ => return None,
                    },
                },
                true,
            ));
        }
    };
    Some((normal, false))
}
fn key_input(input: &str, p: Pos) -> Result<(u8, bool)> {
    if let Some(key) = key_code(input) {
        return Ok(key);
    }
    if let Some(n) = input.strip_prefix('#')
        && !n.is_empty()
    {
        return Ok((
            n.parse()
                .map_err(|_| p.err("Character code out of range"))?,
            false,
        ));
    }
    Ok((character::encode(input, p)?, false))
}
fn next_key(ctx: Context, s: &mut State, p: Pos, name: &str) -> Result<(u8, bool)> {
    let live;
    let raw = if let Some(raw) = ctx.input.get(s.consumed) {
        raw
    } else if let Some(read) = ctx.read_input(debug::InputKind::Key, p, s) {
        live = read.map_err(|e| io_error(p, e))?;
        &live
    } else {
        return Err(p.err("Missing input").with(name));
    };
    let key = key_input(raw, p)?;
    s.consumed += 1;
    Ok(key)
}
fn file_target(e: &Expr, ctx: Context, p: Pos) -> Result<(usize, Kind)> {
    let Expr::Load(slot) = e else {
        return Err(p.err("Expected file variable"));
    };
    file_slot(*slot, ctx)
}
pub(super) fn file_slot(slot: Slot, ctx: Context) -> Result<(usize, Kind)> {
    let t = &ctx.bindings[slot.1];
    if !matches!(t.kind, Kind::TextFile | Kind::TypedFile(_)) {
        return Err(slot.0.err("Expected file variable"));
    }
    Ok((t.slot.1, t.kind.clone()))
}
fn type_query(arg: &Expr, p: Pos, name: &str, s: &mut State, ctx: Context) -> Result<Value> {
    let size = matches!(name, "SIZE" | "MERET");
    let kind = match arg {
        Expr::TypeName(text) => info::parse_type(text, ctx.program, p)?,
        _ if is_reference(arg) => reference(arg, p, s, ctx)?.kind,
        _ => match eval(arg, s, ctx)? {
            Int(_) => Kind::Int,
            Real(_) => Kind::Real,
            Char(_) => Kind::Char,
            Bool(_) => Kind::Bool,
            Text(text) if size && !matches!(arg, Expr::NamedConstant(_)) => {
                info::parse_type(&text, ctx.program, p)?
            }
            Text(_) => Kind::Text,
            Set(set) => sets::kind(&set),
            Composite(k, _) => k,
        },
    };
    if size {
        let n = codec::size(&kind, p)?;
        Ok(Int(n.try_into().map_err(|_| p.err("Integer overflow!"))?))
    } else {
        Ok(Text(info::describe(
            &kind,
            ctx.program,
            name == "TIPUS",
            p,
        )?))
    }
}
pub(super) fn invoke(
    Call(pos, name, args): &Call,
    expression: bool,
    s: &mut State,
    ctx: Context,
) -> Option<Result<Option<Value>>> {
    let (count, function) = match name.as_str() {
        "WAIT" | "VARAKOZAS" | "CLRSCR" | "KEPTORLES" | "INVERSE" | "INVERZIR" | "NORMAL"
        | "NORMALIR" => (0, false),
        "KARSZIN" | "COLOR" => (1, false),
        "KIIRAS" if args.len() == 3 => (3, false),
        "KIIRAS" | "PRINTXYMC" => (4, false),
        "IR" | "PRINTXY" => (3, false),
        "NYIT" | "OPEN" => (3, false),
        "ZAR" | "CLOSE" | "RANDOMSEED" => (1, false),
        "POZICIONAL" | "SEEK" => (2, false),
        "READKEY" | "BILLBE" => (3, true),
        "TYPE" | "TIPUS" | "SIZE" | "MERET" | "READCHAR" | "JELBE" | "RANDOM" | "FILEEXISTS"
        | "FAJLVAN" | "EOF" | "FAJLVEGE" | "FILESIZE" | "FAJLMERET" | "POSITION" | "POZICIO" => {
            (1, true)
        }
        _ => return None,
    };
    let p = *pos;
    Some((|| {
        if expression != function {
            return Err(p
                .err(if function {
                    "Function requires an expression"
                } else {
                    "Procedure has no return value"
                })
                .with(name));
        }
        if args.len() != count {
            return Err(p
                .err("Wrong argument count")
                .with(format!("{name} expects {count}, got {}", args.len())));
        }
        if matches!(name.as_str(), "TYPE" | "TIPUS" | "SIZE" | "MERET") {
            return type_query(&args[0], p, name, s, ctx).map(Some);
        }
        if ctx.constant {
            return Err(p.err("Not allowed in constant").with(name));
        }
        match name.as_str() {
            "WAIT" | "VARAKOZAS" => {
                while next_key(ctx, s, p, name)? != (32, false) {}
                Ok(None)
            }
            "CLRSCR" | "KEPTORLES" | "INVERSE" | "INVERZIR" | "NORMAL" | "NORMALIR" | "KARSZIN"
            | "COLOR" | "KIIRAS" | "PRINTXYMC" | "IR" | "PRINTXY" => {
                let values = args
                    .iter()
                    .map(|arg| eval(arg, s, ctx))
                    .collect::<Result<Vec<_>>>()?;
                s.screen.apply(name, &values, p)?;
                if let Some(term) = ctx.terminal {
                    term.draw(&s.screen).map_err(|e| io_error(p, e))?;
                } else if let Some(scope) = ctx.debug {
                    scope.debugger.draw(&s.screen).map_err(|e| io_error(p, e))?;
                }
                Ok(None)
            }
            "OPEN" | "NYIT" => {
                let (id, kind) = file_target(&args[0], ctx, p)?;
                let Text(path) = eval(&args[1], s, ctx)? else {
                    return Err(p.err("Expected string"));
                };
                let mode = match eval(&args[2], s, ctx)? {
                    Text(t) => t,
                    Char(c) => character::decode(c),
                    _ => return Err(p.err("Invalid file mode")),
                };
                s.files.open(id, &kind, path, &mode, p)?;
                Ok(None)
            }
            "CLOSE" | "ZAR" => {
                s.files.close(file_target(&args[0], ctx, p)?.0, p)?;
                Ok(None)
            }
            "SEEK" | "POZICIONAL" => {
                let (id, _) = file_target(&args[0], ctx, p)?;
                let Int(n) = eval(&args[1], s, ctx)? else {
                    return Err(p.err("Invalid file position"));
                };
                s.files.seek(id, n, p)?;
                Ok(None)
            }
            "FILEEXISTS" | "FAJLVAN" => {
                let Text(path) = eval(&args[0], s, ctx)? else {
                    return Err(p.err("Expected string"));
                };
                Ok(Some(Bool(s.files.exists(&path, p)?)))
            }
            "RANDOMSEED" | "RANDOM" => {
                let Int(n) = eval(&args[0], s, ctx)? else {
                    return Err(p.err("Type mismatch"));
                };
                if name == "RANDOMSEED" {
                    s.rng = n as u64;
                    return Ok(None);
                }
                if n <= 0 {
                    return Err(p.err("Expected positive random bound"));
                }
                // Reproducible across runs and targets. Scale the upper 32 bits to [0,n).
                s.rng = s
                    .rng
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                Ok(Some(Int((((s.rng >> 32) * n as u64) >> 32) as i32)))
            }
            "READCHAR" | "JELBE" | "READKEY" | "BILLBE" => {
                let normal = eval(&args[0], s, ctx)?;
                let (special, output) = if count == 3 {
                    let set = eval(&args[1], s, ctx)?;
                    let target = reference(&args[2], p, s, ctx)?;
                    if target.kind != Kind::Bool {
                        return Err(p.err("Reference type mismatch"));
                    }
                    (set, Some(target))
                } else {
                    (Set(sets::empty()), None)
                };
                for v in [&normal, &special] {
                    if !matches!(v,Set(set) if matches!(sets::kind(set),Kind::CharSet|Kind::EmptySet))
                    {
                        return Err(p.err("Expected character set"));
                    }
                }
                loop {
                    let (code, is_special) = next_key(ctx, s, p, name)?;
                    let set = if is_special { &special } else { &normal };
                    if sets::op(p, "IN", Char(code), set.clone())? == Bool(true) {
                        if let Some(out) = output {
                            out.store(s, Bool(is_special))?
                        }
                        return Ok(Some(Char(code)));
                    }
                }
            }
            _ => s
                .files
                .query(file_target(&args[0], ctx, p)?.0, name, p)
                .map(Some),
        }
    })())
}
