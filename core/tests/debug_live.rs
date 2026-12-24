use pszkod_core::{
    Kind, Program, State, Value,
    debug::{Debugger, Live, run_debug, validate_condition},
    parse,
};

const TABLE: &str = "Description     Identifier      Type            Nature\n________________________________________________________";

fn sample() -> Program {
    let code = format!(
        "Constant
K 3
Type
PAIR Record X Integer, Y String
LIST One dimensional PAIR array[4]
{TABLE}
Number          N               Integer         M
Data            A               LIST            M
N <- 2
A[N].X <- 4
A[N].Y <- \"abcd\"
CHANGE(A[N].X)
Write: N, A[2].X, A[2].Y
{TABLE}
Alias           P               Integer         I,O
Local           L               Integer         M
CHANGE(P)
L <- P
Write: L"
    );
    parse(code.as_bytes()).unwrap()
}

struct Edit;
impl Debugger for Edit {
    fn paused(&self, line: usize, _: usize, depth: usize, live: &mut Live<'_>) -> bool {
        if line == 10 {
            let watch = live.evaluate(0, "N").unwrap();
            assert_eq!(watch.kind, Kind::Int);
            assert_eq!(watch.value, None);
            assert_eq!(
                live.evaluate(0, "N+1").unwrap_err().message,
                "Uninitialized variable"
            );
            assert_eq!(live.evaluate(0, "A[2].Y").unwrap().value, None);
        }
        if line == 20 {
            assert_eq!(depth, 1);
            assert_eq!(
                live.evaluate(1, "A[N].X + SQR(K)").unwrap().value,
                Some(Value::Int(13))
            );
            assert_eq!(
                live.evaluate(1, "SIZE(PAIR)").unwrap().value,
                Some(Value::Int(260))
            );
            assert_eq!(live.evaluate(0, "L").unwrap().value, None);
            assert_eq!(
                live.evaluate(0, "N").unwrap_err().message,
                "Unknown variable"
            );
            assert_eq!(
                live.evaluate(2, "N").unwrap_err().message,
                "Invalid debug frame"
            );
            let result = live.assign(0, "P", "P / 3").unwrap();
            assert_eq!(result.kind, Kind::Int);
            assert_eq!(result.value, Some(Value::Int(1)));
            assert_eq!(live.evaluate(1, "A[N].X").unwrap().value, result.value);
            live.assign(1, "A[N].X", "K + 7").unwrap();
            assert_eq!(live.frames()[0].variables[0].value, Some(Value::Int(10)));
            live.assign(1, "A[N].Y[K]", "'Z'").unwrap();
            live.assign(1, "N", "4").unwrap();
            // The alias captured A[2].X at call time, not A[4].X.
            live.assign(0, "P", "P+1").unwrap();
            assert_eq!(
                live.evaluate(1, "A[2].X").unwrap().value,
                Some(Value::Int(11))
            );
        }
        true
    }
}
#[test]
fn edits_use_the_selected_frame_and_real_bindings() {
    let mut state = State::default();
    run_debug(&sample(), &[], &mut state, &Edit).unwrap();
    assert_eq!(state.output, "11\n4 11 abZd\n");
}

#[test]
fn validate_without_evaluation_in_the_right_scope() {
    let p = sample();
    for expr in [
        "N = K",
        "1 DIV 0 = 0",
        "A[N].X > 3",
        "TYPE(PAIR) = \"x\"",
        "SQRT(-1) > 0",
    ] {
        validate_condition(&p, 10, expr).unwrap();
    }
    validate_condition(&p, 20, "P = L").unwrap();
    for (line, expr, error) in [
        (7, "N", "Line is not executable"),
        (10, "P", "Unknown variable"),
        (20, "N", "Unknown variable"),
        (10, "A[2].NOPE", "Unknown record field"),
        (10, "TYPE(UNKNOWN)", "Invalid type description"),
        (10, "LENGTH()", "Wrong argument count"),
        (10, "N <- K", "Unexpected token"),
        (10, "N +", "Unexpected end of line"),
    ] {
        assert_eq!(
            validate_condition(&p, line, expr).unwrap_err().message,
            error,
            "{expr}"
        );
    }
}

struct Reject;
impl Debugger for Reject {
    fn paused(&self, line: usize, _: usize, _: usize, live: &mut Live<'_>) -> bool {
        if line == 13 {
            let before = live.frames();
            for expr in [
                "RANDOM(3)",
                "READCHAR([])",
                "FILEEXISTS(\"x\")",
                "CHANGE(N)",
                "A[RANDOM(1)].X",
                "[1..RANDOM(2)]",
                "TYPE(READCHAR([]))",
                "1 DIV 0 + RANDOM(2)",
            ] {
                // Even a failing pure left operand must not run before purity checks.
                assert_eq!(
                    live.evaluate(0, expr).unwrap_err().message,
                    "Call not allowed in debug expression",
                    "{expr}"
                );
                assert!(live.assign(0, "N", expr).is_err());
            }
            for (dest, expr) in [
                ("A[RANDOM(2)].X", "3"),
                ("K", "2"),
                ("N + 0", "3"),
                ("A[2].X", "1 DIV 0"),
                ("A[2].Y[5]", "'Z'"),
                ("A[3].Y[1]", "'Z'"),
                ("A[2].X", "false"),
                ("A[0].X", "2"),
                ("N", "3.0 ** 80"),
            ] {
                assert!(live.assign(0, dest, expr).is_err(), "{dest} <- {expr}");
                assert_eq!(live.frames(), before);
            }
        }
        true
    }
}
#[test]
fn impure_calls_and_invalid_edits_leave_state_unchanged() {
    let program = sample();
    for expr in [
        "RANDOM(3)",
        "MERET(READCHAR([]))",
        "CHANGE(N)",
        "A[RANDOM(1)].X",
    ] {
        assert_eq!(
            validate_condition(&program, 13, expr).unwrap_err().message,
            "Call not allowed in debug expression"
        );
    }
    let mut state = State::default();
    run_debug(&program, &["Q".to_owned()], &mut state, &Reject).unwrap();
    assert_eq!(state.output, "4\n2 4 abcd\n");
    assert_eq!(state.consumed, 0);
}

#[test]
fn compiled_conditions_see_current_values_and_reject_wrong_location() {
    use pszkod_core::debug::{Condition, compile_condition};
    use std::cell::RefCell;
    struct Conditions {
        valid: Condition,
        wrong_program: Condition,
        wrong_line: Condition,
        non_logical: Condition,
        uninitialized: Condition,
        hits: RefCell<Vec<bool>>,
    }
    impl Debugger for Conditions {
        fn paused(&self, line: usize, _: usize, _: usize, live: &mut Live<'_>) -> bool {
            if line == 4 {
                assert_eq!(
                    live.test(&self.uninitialized).unwrap_err().message,
                    "Uninitialized variable"
                );
            }
            if line == 5 {
                for invalid in [&self.wrong_program, &self.wrong_line] {
                    assert_eq!(
                        live.test(invalid).unwrap_err().message,
                        "Condition belongs to a different location"
                    );
                }
                assert_eq!(
                    live.test(&self.non_logical).unwrap_err().message,
                    "Expected logical condition"
                );
                self.hits.borrow_mut().push(live.test(&self.valid).unwrap());
            }
            true
        }
    }
    let source = format!(
        "{TABLE}\nCounter         I               Integer         M\nI <- 0\nwhile I < 3\n  I <- I + 1"
    );
    let program = parse(source.as_bytes()).unwrap();
    let observer = Conditions {
        valid: compile_condition(&program, 5, "I = 2").unwrap(),
        wrong_program: compile_condition(&parse(source.as_bytes()).unwrap(), 5, "I = 2").unwrap(),
        wrong_line: compile_condition(&program, 6, "I = 2").unwrap(),
        non_logical: compile_condition(&program, 5, "I+2").unwrap(),
        uninitialized: compile_condition(&program, 4, "I = 0").unwrap(),
        hits: RefCell::default(),
    };
    run_debug(&program, &[], &mut State::default(), &observer).unwrap();
    assert_eq!(*observer.hits.borrow(), [false, false, true, false]);
}
