pub mod calls;
pub mod character;
mod codec;
mod files;
mod info;
pub mod sets;
mod storage;
mod types;
use std::{collections::BTreeMap, sync::Arc};
mod builtin;
mod parse;
mod run;
pub use parse::parse;
pub mod completion;
pub mod debug;
pub mod formatting;
pub mod navigation;
pub mod screen;
pub mod signature;
pub use run::{Terminal, run, run_with_dir, run_with_terminal};

#[derive(Debug, PartialEq, Clone)]
pub struct Error {
    pub line: usize,
    pub column: usize,
    pub message: &'static str,
    pub detail: String,
    pub trace: Vec<CallSite>,
}
#[derive(Debug, PartialEq, Clone)]
pub struct CallSite {
    pub arguments: Vec<(String, Value)>,
    pub name: String,
    pub line: usize,
    pub column: usize,
}
impl Error {
    fn with(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }
    pub fn source_line(&self, bytes: &[u8]) -> Option<String> {
        let row = bytes
            .split(|&b| b == b'\n')
            .nth(self.line.checked_sub(1)?)?;
        let text = encoding_rs::WINDOWS_1250.decode_without_bom_handling(row).0;
        Some(
            text.trim_end_matches('\r')
                .chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect(),
        )
    }
}
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, Debug)]
struct Pos(usize, usize);
impl Pos {
    fn err(self, message: &'static str) -> Error {
        Error {
            line: self.0,
            column: self.1,
            message,
            detail: String::new(),
            trace: vec![],
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Char(u8),
    Set(sets::Set),
    Int(i32),
    Real(f64),
    Bool(bool),
    Text(String),
    Composite(Kind, Arc<BTreeMap<Key, Value>>),
}
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    TextFile,
    TypedFile(Arc<Kind>),
    Char,
    IntSet,
    CharSet,
    EmptySet,
    Int,
    Real,
    Bool,
    Text,
    ShortText(usize),
    Array(Vec<usize>, Arc<Kind>),
    Record(Arc<Fields>),
}
// A record's physical layout follows its declaration, not alphabetical order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fields(Vec<(String, Kind)>);
impl Fields {
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Kind)> {
        self.0.iter().map(|(n, k)| (n, k))
    }
    pub fn get(&self, key: &str) -> Option<&Kind> {
        self.0.iter().find(|(n, _)| n == key).map(|(_, k)| k)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
}
impl std::ops::Index<&str> for Fields {
    type Output = Kind;
    fn index(&self, k: &str) -> &Kind {
        self.get(k).expect("unknown field")
    }
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Index(Vec<i32>),
    Field(String),
}
#[derive(Debug)]
enum Selector {
    Index(Pos, Vec<Expr>),
    Field(Pos, String),
}
#[derive(Debug)]
struct Place(Slot, Vec<Selector>);

#[derive(Debug)]
pub struct Declaration {
    pub name: String,
    pub kind: Kind,
    pub nature: String,
    pub description: String,
}
type Constants = std::collections::BTreeMap<String, Value>;
#[derive(Debug)]
struct Routine {
    declarations: Vec<Declaration>,
    params: Vec<Slot>,
    body: Vec<Statement>,
    result: Option<(Pos, Expr)>,
}
#[derive(Debug)]
pub struct Program {
    // Opaque identity for debugger expressions with pre-resolved variable slots.
    identity: Arc<()>,
    types: types::Types,
    constants: Constants,
    routines: std::collections::BTreeMap<String, Routine>,
    declarations: Vec<Declaration>,
    body: Vec<Statement>,
}
#[derive(Debug)]
struct Statement(Pos, Action);
#[derive(Debug)]
enum Action {
    If(Vec<(Pos, Expr, Vec<Statement>)>, Vec<Statement>),
    While(Pos, Expr, Vec<Statement>),
    DoWhile(Vec<Statement>, Pos, Expr),
    Invoke(Call),
    Repeat(Vec<Statement>, Pos, Expr),
    Read(Option<Slot>, Vec<Place>, bool),
    Write(Option<Slot>, Vec<Expr>, bool),
    Set(Vec<Place>, Expr),
    For(Slot, Expr, Expr, Option<Expr>, Vec<Statement>),
}
#[derive(Debug, Clone, Copy)]
struct Slot(Pos, usize);
#[derive(Debug)]
struct Call(Pos, String, Vec<Expr>);
#[derive(Debug)]
enum Expr {
    TypeName(String),
    Set(Pos, Vec<(Expr, Option<Expr>)>),
    Call(Call),
    Access(Box<Expr>, Selector),
    Literal(Value),
    NamedConstant(Value),
    Load(Slot),
    Unary(Pos, String, Box<Expr>),
    Binary(Pos, String, Box<Expr>, Box<Expr>),
}
#[derive(Debug, Default)]
pub struct State {
    pub screen: screen::Screen,
    pub files: files::Files,
    rng: u64,
    pub consumed: usize,
    pub output: String,
    pub variables: Vec<Option<Value>>,
    pub steps: usize,
}
impl Program {
    pub fn declarations(&self) -> &[Declaration] {
        &self.declarations
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn source(code: &str) -> Vec<u8> {
        format!("Description     Identifier      Type            Nature\n________________________________________________________\nCounter         I               Integer         M\nSecond          J               Integer         M\n\n{code}\n").into_bytes()
    }
    fn execute(code: &str) -> Result<String> {
        let mut s = State::default();
        run(&parse(&source(code))?, &[], &mut s)?;
        Ok(s.output)
    }
    #[test]
    fn numeric() {
        assert_eq!(
            execute("I <- -7 / 2\nWrite: I, 1 + 2 * 3, 5 DIV 2, 5 MOD 2, 3 / 2, 1.5 + 2").unwrap(),
            "-3 7 2 1 1.5 3.5\n"
        );
    }
    #[test]
    fn eager() {
        for x in ["false AND", "true OR"] {
            let err = execute(&format!("Write: {x} (1 DIV 0 = 0)")).unwrap_err();
            assert_eq!(err.message, "Division by zero!");
            assert_eq!(err.line, 6);
            assert_eq!(err.column, 12 + x.len());
        }
    }
    #[test]
    fn overflow() {
        for x in ["2147483647 + 1", "-2147483648 DIV -1", "-(-2147483648)"] {
            assert_eq!(
                execute(&format!("Write: {x}")).unwrap_err().message,
                "Integer overflow!"
            );
        }
    }
    #[test]
    fn nested() {
        assert_eq!(
            execute("for I <- 2, 1, -1\n  for J <- 1, I\n    Write: I, J").unwrap(),
            "2 1\n2 2\n1 1\n"
        );
        assert_eq!(
            execute("for I <- 1, 2, 0\n  Write: I").unwrap_err().message,
            "The step is 0!"
        );
    }
    #[test]
    fn errors() {
        assert_eq!(
            parse(&source("I <- X")).unwrap_err(),
            Error {
                line: 6,
                column: 6,
                message: "Unknown variable",
                detail: "X".into(),
                trace: vec![]
            }
        );
        assert_eq!(
            execute("Write: I").unwrap_err().message,
            "Uninitialized variable"
        );
        assert!(parse(&source("for I <- 1, 2\nWrite: I")).is_err());
    }
    #[test]
    fn restart() {
        let p = parse(&source("Read: I\nWrite: I,\nRead: J\nWrite: J")).unwrap();
        let mut state = State::default();
        assert!(run(&p, &["3".into()], &mut state).is_err());
        assert_eq!(state.consumed, 1);
        assert_eq!(state.output, "3");
        run(&p, &["1".into(), "2".into()], &mut state).unwrap();
        assert_eq!(state.output, "12\n");
        assert_eq!(state.consumed, 2);
    }
    #[test]
    fn cp1250() {
        let p = parse(include_bytes!("../../examples/osszeg.txt")).unwrap();
        assert_eq!(p.declarations()[2].description, "Összeg");
        assert_eq!(p.declarations()[2].nature, "O");
    }
}

#[cfg(test)]
mod function_tests {
    use super::*;
    const TABLE: &str = "Description     Identifier      Type            Nature\n________________________________________________________\nInput           X               Integer         I\n";
    fn program(code: &str) -> Result<Program> {
        let text = format!(
            "Constant\nLETTERS \"a b\"\n{TABLE}X <- 2\n{code}\n{TABLE}PICK(X)\nX <- X + 1\nreturn LETTERS[X]\n"
        );
        parse(text.as_bytes())
    }
    #[test]
    fn value_parameters_and_local_scope() {
        let mut s = State::default();
        run(
            &program("Write: PICK(X) + PICK(0), X").unwrap(),
            &[],
            &mut s,
        )
        .unwrap();
        assert_eq!(s.output, "ba 2\n");
    }
    #[test]
    fn frame_restored_after_error() {
        for (code, message) in [
            ("Write: PICK(3)", "String index out of bounds"),
            ("Write: PICK()", "Wrong argument count"),
            ("Write: PICK(false)", "Type mismatch"),
            ("Write: MISSING(X)", "Unknown function"),
        ] {
            let mut s = State::default();
            assert_eq!(
                run(&program(code).unwrap(), &[], &mut s)
                    .unwrap_err()
                    .message,
                message
            );
            assert_eq!(s.variables, vec![Some(Value::Int(2))]);
        }
    }
    #[test]
    fn repeat_is_post_tested() {
        let mut s = State::default();
        run(
            &program("repeat\n  X <- X + 1\nuntil X > 0\nWrite: X").unwrap(),
            &[],
            &mut s,
        )
        .unwrap();
        assert_eq!(s.output, "3\n");
        assert!(program("repeat\n  X <- 0").is_err());
        assert_eq!(
            run(&program("repeat\n  X <- 0\nuntil X").unwrap(), &[], &mut s)
                .unwrap_err()
                .message,
            "Expected logical condition"
        );
    }
    #[test]
    fn one_based_cp1250() {
        let text = format!("{TABLE}Write: \"Őr\"[1] + \"tű\"[2]");
        let (bytes, _, errors) = encoding_rs::WINDOWS_1250.encode(&text);
        assert!(!errors);
        let mut s = State::default();
        run(&parse(&bytes).unwrap(), &[], &mut s).unwrap();
        assert_eq!(s.output, "Őű\n");
        for i in [0, -1, 4] {
            assert_eq!(
                run(
                    &program(&format!("Write: LETTERS[{i}]")).unwrap(),
                    &[],
                    &mut s
                )
                .unwrap_err()
                .message,
                "String index out of bounds"
            );
        }
    }
    #[test]
    fn string_limit() {
        let mut s = State::default();
        let code = format!("Write: \"{}\" + \"x\"", "x".repeat(255));
        assert_eq!(
            run(&program(&code).unwrap(), &[], &mut s)
                .unwrap_err()
                .message,
            "String too long"
        );
        assert!(program("Write: \"missing").is_err());
    }
}

#[cfg(test)]
mod recursion_tests {
    use super::*;
    fn source(main: &str, body: &str) -> Vec<u8> {
        let table = "Description     Identifier      Type            Nature\n________________________________________________________\nLimit           N               Integer         I\nCounter         I               Integer         M\n";
        format!("{table}{main}\n{table}REC(N)\n{body}\n").into_bytes()
    }
    #[test]
    fn nested_calls_restore_counter_step_and_bound() {
        let p = parse(&source(
            "N <- 99\nI <- 88\nREC(3)\nWrite: N, I",
            "for I <- N * 2, N, -N\n  Write: N, I\n  if N > 1\n    REC(N - 1)\n  Write: N, I",
        ))
        .unwrap();
        let mut state = State::default();
        run(&p, &[], &mut state).unwrap();
        let leaf = "1 2\n1 2\n1 1\n1 1\n";
        let mid = format!("2 4\n{leaf}2 4\n2 2\n{leaf}2 2\n");
        assert_eq!(
            state.output,
            format!("3 6\n{mid}3 6\n3 3\n{mid}3 3\n99 88\n")
        );
    }
    #[test]
    fn failure_unwinds_all_frames() {
        let p = parse(&source(
            "N <- 7\nREC(3)",
            "if N > 1\n  REC(N - 1)\nWrite: 1 DIV (N - 1)",
        ))
        .unwrap();
        let mut state = State::default();
        let err = run(&p, &[], &mut state).unwrap_err();
        assert_eq!(err.message, "Division by zero!");
        assert_eq!(
            err.trace
                .iter()
                .map(|c| c.arguments[0].1.clone())
                .collect::<Vec<_>>(),
            [Value::Int(1), Value::Int(2), Value::Int(3)]
        );
        assert_eq!(
            err.trace
                .iter()
                .map(|x| (x.name.as_str(), x.line, x.column))
                .collect::<Vec<_>>(),
            [("REC", 13, 3), ("REC", 13, 3), ("REC", 6, 1)]
        );
        assert_eq!(state.variables, vec![Some(Value::Int(7)), None]);
    }
    #[test]
    fn procedure_diagnostics() {
        for (main, body, msg) in [
            ("REC()", "Write: N", "Wrong argument count"),
            ("Write: REC(1)", "Write: N", "Procedure has no return value"),
            ("REC(1)", "return N", "Function requires an expression"),
            ("REC(1)", "if N\n  Write: N", "Expected logical condition"),
            ("REC(1)", "REC(N)", "Call depth exceeded"),
        ] {
            let p = parse(&source(main, body)).unwrap();
            let e = run(&p, &[], &mut State::default()).unwrap_err();
            assert_eq!(e.message, msg);
            assert!(!e.detail.is_empty());
        }
        assert_eq!(
            parse(&source("REC(1)", "if N > 0\nWrite: N"))
                .unwrap_err()
                .message,
            "Missing indented if body"
        );
    }
}

#[cfg(test)]
mod character_tests {
    use super::*;
    fn execute(code: &str) -> Result<State> {
        let src = format!(
            "Description     Identifier      Type            Nature\n________________________________________________________\nValue           S               String          M\n{code}"
        );
        let mut state = State::default();
        run(&parse(src.as_bytes())?, &[], &mut state)?;
        Ok(state)
    }
    #[test]
    fn control_character_stays_in_literal() {
        let state =
            execute("S <- \"A\x01 + STR(2+2) + \x01B\"\nWrite: S\nWrite: ASC(S[2])").unwrap();
        assert_eq!(
            state.variables[0],
            Some(Value::Text("A\x01 + STR(2+2) + \x01B".into()))
        );
        assert_eq!(state.output, "A## + STR(2+2) + ##B\n1\n");
    }
    #[test]
    fn constructed_control_character() {
        for name in ["JOBBTOLTCH", "RFILLCH"] {
            let state = execute(&format!(
                "S <- {name}(\"a\", CHR(1), 5)\nKi: LENGTH(S), ASC(S[5]), S"
            ))
            .unwrap();
            assert_eq!(state.output, "5 1 a########\n");
            assert_eq!(
                state.variables[0],
                Some(Value::Text("a\x01\x01\x01\x01".into()))
            );
        }
    }
    #[test]
    fn builtin_diagnostics() {
        for (code, message) in [
            ("CHR(-1)", "Character code out of range"),
            ("CHR(256)", "Character code out of range"),
            ("CHR(1.0)", "Expected integer character code"),
            ("CHR()", "Wrong argument count"),
            ("LENGTH(1)", "Expected string"),
        ] {
            let error = execute(&format!("Write: {code}")).unwrap_err();
            assert_eq!((error.line, error.column, error.message), (4, 8, message));
        }
    }
}
