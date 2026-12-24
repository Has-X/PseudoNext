//! Synchronous, transport-independent observation of the interpreter.
//! Locations use one-based lines and character columns. Main runs at depth zero.
use super::{
    Action, Declaration, Kind, Pos, Program, Result, State, Statement, Value, run, storage,
};
use super::{Call, Expr, Key, Selector, builtin, info, parse, sets};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    Line,
    Key,
}

pub trait Debugger {
    /// Called only after scripted input runs out. Return None to preserve the
    /// missing-input diagnostic. The live frame remains available during a wait.
    fn read_input(
        &self,
        _kind: InputKind,
        _depth: usize,
        _live: &mut Live<'_>,
    ) -> Option<std::io::Result<String>> {
        None
    }

    fn draw(&self, _screen: &super::screen::Screen) -> std::io::Result<()> {
        Ok(())
    }

    /// Called before executing a statement or testing a loop. Returning false
    /// cancels execution. The snapshot is built only when frames() is invoked.
    fn checkpoint(
        &self,
        line: usize,
        column: usize,
        depth: usize,
        frames: &dyn Fn() -> Vec<Frame>,
    ) -> bool {
        let _ = (line, column, depth, frames);
        true
    }

    /// The live view only exists during this synchronous call. The default
    /// keeps snapshot-only debuggers working without materializing unused frames.
    fn paused(&self, line: usize, column: usize, depth: usize, live: &mut Live<'_>) -> bool {
        self.checkpoint(line, column, depth, &|| live.frames())
    }

    /// A newly appended fragment of the ordinary output stream, including
    /// its newline if the statement supplied one.
    fn output(&self, _text: &str) {}
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub name: String,
    pub line: usize,
    pub column: usize,
    pub variables: Vec<Variable>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    pub name: String,
    pub kind: Kind,
    pub value: Option<Value>,
}

/// Run using the regular interpreter. Disk access stays disabled. Only the debugger can supply live input.
pub fn run_debug(
    program: &Program,
    input: &[String],
    state: &mut State,
    debugger: &dyn Debugger,
) -> Result<()> {
    run::run_host(program, input, state, None, None, Some(debugger))
}

/// Statement and condition lines that can receive a checkpoint. Excludes
/// declarations, headers, comments and plain else markers.
pub fn executable_lines(program: &Program) -> BTreeSet<usize> {
    locations(program).into_keys().collect()
}

fn locations(program: &Program) -> BTreeMap<usize, &[Declaration]> {
    fn visit<'a>(
        body: &[Statement],
        decl: &'a [Declaration],
        lines: &mut BTreeMap<usize, &'a [Declaration]>,
    ) {
        for Statement(pos, action) in body {
            lines.insert(pos.0, decl);
            match action {
                Action::If(branches, fallback) => {
                    for (at, _, body) in branches {
                        lines.insert(at.0, decl);
                        visit(body, decl, lines);
                    }
                    visit(fallback, decl, lines);
                }
                Action::While(_, _, body) | Action::For(_, _, _, _, body) => {
                    visit(body, decl, lines)
                }
                Action::DoWhile(body, at, _) | Action::Repeat(body, at, _) => {
                    visit(body, decl, lines);
                    lines.insert(at.0, decl);
                }
                Action::Read(..) | Action::Write(..) | Action::Set(..) | Action::Invoke(..) => (),
            }
        }
    }
    let mut lines = BTreeMap::new();
    visit(&program.body, &program.declarations, &mut lines);
    for routine in program.routines.values() {
        let decl = routine.declarations.as_slice();
        visit(&routine.body, decl, &mut lines);
        if let Some((at, _)) = &routine.result {
            lines.insert(at.0, decl);
        }
    }
    lines
}

// Borrow the interpreter's actual frame bindings. A reference parameter may
// point into a caller's record or array, not at the callee's own arena slots.
pub(super) struct Scope<'a> {
    pub debugger: &'a dyn Debugger,
    pub program: &'a Program,
    pub name: &'a str,
    pub declarations: &'a [Declaration],
    pub bindings: &'a [storage::Target],
    pub caller: Option<(&'a Scope<'a>, Pos)>,
}
impl Scope<'_> {
    pub fn live<'a>(&'a self, at: Pos, depth: usize, state: &'a mut State) -> Live<'a> {
        Live {
            scope: self,
            at,
            depth,
            state,
        }
    }
    pub fn checkpoint(&self, at: Pos, depth: usize, state: &mut State) -> Result<()> {
        let mut live = self.live(at, depth, state);
        if self.debugger.paused(at.0, at.1, depth, &mut live) {
            Ok(())
        } else {
            Err(at.err("Debug session terminated"))
        }
    }
}

/// A frame index starts at zero for the current routine and grows towards main.
pub struct Live<'a> {
    scope: &'a Scope<'a>,
    at: Pos,
    depth: usize,
    state: &'a mut State,
}

impl<'a> Live<'a> {
    pub fn frames(&self) -> Vec<Frame> {
        let mut result = Vec::with_capacity(self.depth + 1);
        let mut current = Some((self.scope, self.at));
        while let Some((scope, pos)) = current {
            let variables = scope
                .declarations
                .iter()
                .zip(scope.bindings)
                .map(|(d, b)| Variable {
                    name: d.name.clone(),
                    kind: d.kind.clone(),
                    value: b.load(self.state).ok(),
                })
                .collect();
            result.push(Frame {
                name: scope.name.into(),
                line: pos.0,
                column: pos.1,
                variables,
            });
            current = scope.caller;
        }
        result
    }

    fn scope(&self, frame: usize) -> Result<&'a Scope<'a>> {
        let mut scope = self.scope;
        for _ in 0..frame {
            scope = scope
                .caller
                .ok_or_else(|| self.at.err("Invalid debug frame").with(frame.to_string()))?
                .0;
        }
        Ok(scope)
    }

    fn check_location(&self, expr: &CompiledExpression) -> Result<()> {
        if self.at.0 != expr.line || !Arc::ptr_eq(&self.scope.program.identity, &expr.identity) {
            return Err(self.at.err("Condition belongs to a different location"));
        }
        Ok(())
    }

    /// Evaluate a precompiled condition at exactly the program location it belongs to.
    pub fn test(&mut self, condition: &Condition) -> Result<bool> {
        self.check_location(condition)?;
        run::test_condition(self.scope, self.state, &condition.expression, self.at)
    }

    /// Read a compiled log or watch expression using the current frame.
    pub fn evaluate_compiled(&mut self, expr: &CompiledExpression) -> Result<Variable> {
        self.check_location(expr)?;
        let (kind, value) = run::watch(self.scope, self.state, &expr.expression)?;
        Ok(Variable {
            name: expr.source.to_string(),
            kind,
            value,
        })
    }

    pub fn evaluate(&mut self, frame: usize, expr: &str) -> Result<Variable> {
        let scope = self.scope(frame)?;
        let expression = checked(scope.program, scope.declarations, expr)?;
        let (kind, value) = run::watch(scope, self.state, &expression)?;
        Ok(Variable {
            name: expr.trim().into(),
            kind,
            value,
        })
    }

    pub fn assign(&mut self, frame: usize, target: &str, expr: &str) -> Result<Variable> {
        let scope = self.scope(frame)?;
        let place = checked(scope.program, scope.declarations, target)?;
        let expression = checked(scope.program, scope.declarations, expr)?;
        let (kind, value) = run::edit(scope, self.state, &place, &expression)?;
        Ok(Variable {
            name: target.trim().into(),
            kind,
            value: Some(value),
        })
    }
}

/// Check names and side effects before the program runs. Values and condition
/// truth are intentionally not evaluated until the requested line is reached.
pub fn validate_condition(program: &Program, line: usize, expr: &str) -> Result<()> {
    compile_condition(program, line, expr).map(|_| ())
}

/// The parsed tree and the identity token are shared across clones. No
/// variable values are captured, including in recursive invocations.
#[derive(Clone, Debug)]
pub struct CompiledExpression {
    source: Arc<str>,
    identity: Arc<()>,
    line: usize,
    expression: Arc<Expr>,
}

pub type Condition = CompiledExpression;
pub use compile_expression as compile_condition;

pub fn compile_expression(
    program: &Program,
    line: usize,
    expr: &str,
) -> Result<CompiledExpression> {
    let scopes = locations(program);
    let declarations = scopes
        .get(&line)
        .ok_or(Pos(line, 1).err("Line is not executable"))?;
    Ok(CompiledExpression {
        source: expr.trim().into(),
        identity: program.identity.clone(),
        line,
        expression: Arc::new(checked(program, declarations, expr)?),
    })
}

fn checked(program: &Program, decl: &[Declaration], source: &str) -> Result<Expr> {
    let expr = parse::debug_expression(source, decl, &program.constants)?;
    inspect(program, decl, &expr)?;
    Ok(expr)
}

// Only declared shape information is needed for selector checks. No value is
// read here, even if a subscript or call would fail at runtime.
fn inspect(program: &Program, decl: &[Declaration], expr: &Expr) -> Result<Option<Kind>> {
    let check = |e: &Expr| inspect(program, decl, e);
    match expr {
        Expr::Call(Call(at, name, args)) => {
            let count = match name.as_str() {
                "TYPE" | "TIPUS" | "SIZE" | "MERET" => 1,
                _ => builtin::arity(name)
                    .ok_or_else(|| at.err("Call not allowed in debug expression").with(name))?,
            };
            if args.len() != count {
                return Err(at.err("Wrong argument count").with(name));
            }
            for arg in args {
                check(arg)?;
            }
        }
        Expr::TypeName(name) => {
            info::parse_type(name, program, Pos(1, 1))?;
        }
        Expr::Access(parent, selector) => {
            let ty = check(parent)?;
            let (at, key) = match selector {
                Selector::Field(at, name) => (*at, Key::Field(name.clone())),
                Selector::Index(at, indices) => {
                    for index in indices {
                        check(index)?;
                    }
                    (*at, Key::Index(vec![1; indices.len()]))
                }
            };
            if let Some(ty) = ty {
                return Ok(Some(ty.member(&key, at)?.clone()));
            }
        }
        Expr::Set(_, ranges) => {
            for (lo, hi) in ranges {
                check(lo)?;
                if let Some(hi) = hi {
                    check(hi)?;
                }
            }
        }
        Expr::Unary(_, _, e) => {
            check(e)?;
        }
        Expr::Binary(_, _, a, b) => {
            check(a)?;
            check(b)?;
        }
        Expr::Load(slot) => return Ok(Some(decl[slot.1].kind.clone())),
        Expr::Literal(value) | Expr::NamedConstant(value) => {
            return Ok(Some(match value {
                Value::Int(_) => Kind::Int,
                Value::Real(_) => Kind::Real,
                Value::Text(_) => Kind::Text,
                Value::Bool(_) => Kind::Bool,
                Value::Char(_) => Kind::Char,
                Value::Composite(k, _) => k.clone(),
                Value::Set(s) => sets::kind(s),
            }));
        }
    }
    Ok(None)
}

mod constants;
