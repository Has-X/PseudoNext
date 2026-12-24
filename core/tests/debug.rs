use pszkod_core::{
    Kind, Program, State, Value,
    debug::{Debugger, Frame, executable_lines, run_debug},
    parse, run,
};
use std::cell::RefCell;

const TABLE: &str = "Description     Identifier      Type            Nature\n________________________________________________________\n";
const MAIN: &str = "Counter         X               Integer         M\n";

#[derive(Default)]
struct Recorder {
    stops: RefCell<Vec<Vec<Frame>>>,
    output: RefCell<Vec<String>>,
    cancel_at: Option<usize>,
}
impl Debugger for Recorder {
    fn checkpoint(
        &self,
        line: usize,
        column: usize,
        depth: usize,
        frames: &dyn Fn() -> Vec<Frame>,
    ) -> bool {
        let stack = frames();
        assert_eq!(stack.len(), depth + 1);
        assert_eq!(stack.last().unwrap().name, "main");
        assert_eq!((stack[0].line, stack[0].column), (line, column));
        self.stops.borrow_mut().push(stack);
        self.cancel_at != Some(line)
    }
    fn output(&self, text: &str) {
        self.output.borrow_mut().push(text.to_owned());
    }
}

fn recursive() -> Program {
    let source = format!(
        "{TABLE}{MAIN}X <- 1\nBUMP(X,2)\nWrite: X\n{TABLE}Alias           A               Integer         I,O\nLimit           N               Integer         I\nBUMP(A,N)\nA <- A + 1\nif N > 1\n  BUMP(A,N-1)\nWrite: A,"
    );
    parse(source.as_bytes()).unwrap()
}

#[test]
fn recursive_frames_show_live_reference_bindings_before_each_write() {
    let program = recursive();
    let recorder = Recorder::default();
    let mut state = State::default();
    run_debug(&program, &[], &mut state, &recorder).unwrap();
    let stops = recorder.stops.borrow();
    assert_eq!(stops[0][0].variables[0].value, None);
    let nested = stops
        .iter()
        .find(|f| f.len() == 3 && f[0].line == 15)
        .unwrap();
    assert_eq!(
        nested
            .iter()
            .map(|f| (f.name.as_str(), f.line, f.column))
            .collect::<Vec<_>>(),
        [("BUMP", 15, 1), ("BUMP", 14, 3), ("main", 5, 1)]
    );
    for frame in nested {
        assert_eq!(frame.variables[0].kind, Kind::Int);
        assert_eq!(frame.variables[0].value, Some(Value::Int(3)));
    }
    assert_eq!(nested[0].variables[1].value, Some(Value::Int(1)));
    assert_eq!(nested[1].variables[1].value, Some(Value::Int(2)));
    assert_eq!(*recorder.output.borrow(), ["3", "3", "3\n"]);
    assert_eq!(state.output, "333\n");
    let mut normal = State::default();
    run(&program, &[], &mut normal).unwrap();
    assert_eq!(
        (state.variables, state.output, state.steps),
        (normal.variables, normal.output, normal.steps)
    );
}

#[test]
fn cancellation_precedes_statement_and_unwinds_locals() {
    let recorder = Recorder {
        cancel_at: Some(12),
        ..Default::default()
    };
    let mut state = State::default();
    let error = run_debug(&recursive(), &[], &mut state, &recorder).unwrap_err();
    assert_eq!(
        (error.line, error.column, error.message),
        (12, 1, "Debug session terminated")
    );
    assert_eq!(state.variables, vec![Some(Value::Int(1))]);
    assert!(state.output.is_empty());
    assert!(recorder.output.borrow().is_empty());
}

#[test]
fn loop_retests_and_branch_metadata_follow_the_taken_path() {
    let source = format!(
        "{TABLE}{MAIN}X <- 0
while X < 2
  X <- X + 1
do
  X <- X - 1
while X > 0
repeat
  X <- X + 1
until X = 2
for X <- 1, 2
  if false
    Write: 0
  else if X = 1
    Write: 1
  else
    Write: 2"
    );
    let program = parse(source.as_bytes()).unwrap();
    let recorder = Recorder::default();
    run_debug(&program, &[], &mut State::default(), &recorder).unwrap();
    let stops = recorder.stops.borrow();
    let lines = stops.iter().map(|f| f[0].line).collect::<Vec<_>>();
    assert_eq!(
        lines,
        [
            4, 5, 6, 5, 6, 5, 7, 8, 9, 8, 9, 10, 11, 12, 11, 12, 13, 14, 16, 17, 13, 14, 16, 19, 13
        ]
    );
    assert_eq!(
        executable_lines(&program).into_iter().collect::<Vec<_>>(),
        [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 19]
    );
    assert_eq!(
        stops.last().unwrap()[0].variables[0].value,
        Some(Value::Int(3))
    );
}

#[test]
fn function_return_checkpoint_precedes_evaluation_and_can_cancel() {
    let source = format!(
        "{TABLE}{MAIN}Read: X\nX <- F(X)\n{TABLE}Input           P               Integer         I\nF(P)\n/* comment */\nreturn P DIV 0"
    );
    let program = parse(source.as_bytes()).unwrap();
    assert_eq!(
        executable_lines(&program).into_iter().collect::<Vec<_>>(),
        [4, 5, 11]
    );
    let recorder = Recorder {
        cancel_at: Some(11),
        ..Default::default()
    };
    let mut state = State::default();
    let error = run_debug(&program, &["7".into()], &mut state, &recorder).unwrap_err();
    assert_eq!(error.message, "Debug session terminated");
    let stops = recorder.stops.borrow();
    let top = &stops.last().unwrap()[0];
    assert_eq!((top.name.as_str(), top.line, top.column), ("F", 11, 1));
    assert_eq!(top.variables[0].value, Some(Value::Int(7)));
    assert_eq!(state.variables, vec![Some(Value::Int(7))]);
}
