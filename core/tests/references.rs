use pszkod_core::{Error, State, Value, parse, run};

fn table(fields: &[(&str, &str, &str)]) -> String {
    let mut s = String::from(
        "Description     Identifier      Type            Nature\n________________________________________________________\n",
    );
    for (name, kind, nature) in fields {
        s.push_str(&format!("{name:16}{name:16}{kind:16}{nature}\n"))
    }
    s
}
fn evaluate(
    hu: bool,
    main: &str,
    functions: &str,
    input: &[String],
    state: &mut State,
) -> Result<(), Error> {
    let vars = table(&[
        ("X", "Integer", "M"),
        ("Y", "Integer", "M"),
        ("A", "LIST", "M"),
        ("C", "Character", "M"),
        ("S", "String", "M"),
        ("T", "Integer set", "M"),
        ("L", "Character set", "M"),
    ]);
    let source = format!(
        "Type\nPAIR Record K Integer, V Character\nLIST One dimensional PAIR array[3]\n{vars}{main}\n{functions}"
    );
    let source = if hu {
        source
            .replace(
                "Description     Identifier      Type            Nature",
                "Funkció         Azonosító       Típus           Jelleg",
            )
            .replace("Integer set     ", "Egészhalmaz     ")
            .replace("Character set   ", "Karakterhalmaz  ")
            .replace("Integer         ", "Egész           ")
            .replace("Character       ", "Karakter        ")
            .replace("String          ", "Sztring         ")
            .replace("Type\n", "Típus\n")
            .replace("One dimensional PAIR array", "Egydimenziós PAIR tömb")
            .replace(
                "Record K Integer, V Character",
                "Rekord K Egész, V Karakter",
            )
            .replace("Write:", "Ki:")
            .replace("Read:", "Be:")
    } else {
        source
    };
    let (bytes, _, bad) = encoding_rs::WINDOWS_1250.encode(&source);
    assert!(!bad);
    run(&parse(&bytes)?, input, state)
}
fn both(main: &str, functions: &str, want: &str) {
    for hu in [true, false] {
        let mut s = State::default();
        evaluate(hu, main, functions, &["Ő".into()], &mut s).unwrap();
        assert_eq!(s.output, want);
        assert_eq!(s.variables.len(), 7);
    }
}

#[test]
fn shared_reference_is_live_and_input_is_a_snapshot() {
    let args = table(&[
        ("P", "Integer", "I,O"),
        ("Q", "Integer", "I,O"),
        ("R", "Integer", "I"),
    ]);
    both(
        "X <- 2\nALIAS(X, X, X)\nWrite: X",
        &format!("{args}ALIAS(P,Q,R)\nP <- 10\nWrite: Q, R\nQ <- P + 1\nWrite: P, R"),
        "10 2\n11 2\n11\n",
    );
}
#[test]
fn forwarding_recursion_and_captured_index() {
    let args = table(&[("I", "Integer", "I,O"), ("OUT", "Integer", "O")]);
    let recurse = table(&[("N", "Integer", "I"), ("Z", "Integer", "I,O")]);
    both(
        "X <- 1\nSET(X, A[X].K)\nWrite: X, A[1].K",
        &format!(
            "{args}SET(I,OUT)\nI <- 2\nOUT <- 1\nADD(3, OUT)\n{recurse}ADD(N,Z)\nZ <- Z + N\nif N > 1\n  ADD(N-1,Z)"
        ),
        "2 7\n",
    );
}
#[test]
fn overlapping_whole_and_part_references() {
    let args = table(&[("P", "LIST", "I,O"), ("K", "Integer", "I,O")]);
    both(
        "A[2].K <- 6\nUPDATE(A,A[2].K)\nWrite: A[2].K",
        &format!("{args}UPDATE(P,K)\nP[2].K <- K + 1\nK <- K + 1\nWrite: P[2].K"),
        "8\n8\n",
    );
}
#[test]
fn function_and_for_loop_write_through() {
    let args = table(&[("P", "Integer", "O")]);
    both(
        "Y <- F(X)\nWrite: X,Y",
        &format!("{args}F(P)\nfor P <- 1,3\n  Write: P,\nreturn P + 1"),
        "1234 5\n",
    );
}
#[test]
fn read_char_and_set_by_reference() {
    let args = table(&[("P", "Character", "O"), ("Q", "Character set", "I,O")]);
    both(
        "L <- ['A']\nGET(A[1].V,L)\nWrite: A[1].V, ASC(A[1].V), L",
        &format!("{args}GET(P,Q)\nRead: P\nQ <- Q + [P]"),
        "Ő 213 ['A', 'Ő']\n",
    );
}
#[test]
fn errors_keep_prior_writes_and_unwind_locals() {
    let args = table(&[("P", "Integer", "O")]);
    for hu in [false, true] {
        for (main, reason) in [
            ("FAIL(2+2)", "Expected variable reference"),
            ("FAIL(C)", "Reference type mismatch"),
            ("FAIL(X)", "Division by zero!"),
        ] {
            let mut state = State::default();
            let err = evaluate(
                hu,
                main,
                &format!("{args}FAIL(P)\nP <- 8\nWrite: 1 DIV 0"),
                &[],
                &mut state,
            )
            .unwrap_err();
            assert_eq!(err.message, reason);
            assert_eq!(state.variables.len(), 7);
            assert_eq!(
                state.variables[0],
                if main == "FAIL(X)" {
                    Some(Value::Int(8))
                } else {
                    None
                }
            );
        }
    }
}
#[test]
fn character_comparison_concatenation_and_indexing() {
    both(
        "C <- #213\nS <- C + 'k'\nS[2] <- 'x'\nWrite: S, ASC(S[1]), S[2] IN ['x'], 'Ő' < 'á', #1",
        "",
        "Őx 213 true true ##\n",
    );
}
#[test]
fn set_algebra() {
    both(
        "T <- [1..4] + [4..6] - [2]\nL <- ['A'..'D'] * ['B','D','E']\nWrite: T, L, [1] <= T, L >= ['B'], [] = T - T, T <> []",
        "",
        "[1, 3, 4, 5, 6] ['B', 'D'] true true true true\n",
    );
}
#[test]
fn bad_sets_and_characters() {
    for hu in [true, false] {
        for (main, msg) in [
            ("T <- [256]", "Set element out of range"),
            ("T <- [-1]", "Set element out of range"),
            ("T <- [2..1]", "Invalid set range"),
            ("L <- ['A',1]", "Set element type mismatch"),
            ("T <- ['A']", "Set element type mismatch"),
            ("C <- \"A\"", "Type mismatch"),
            ("Read: C", "Invalid Windows-1250"),
        ] {
            assert_eq!(
                evaluate(hu, main, "", &["😀".into()], &mut State::default())
                    .unwrap_err()
                    .message,
                msg
            );
        }
    }
}
#[test]
fn string_character_reference_and_validation() {
    let args = table(&[("P", "Character", "O")]);
    let sub = format!("{args}SET(P)\nP <- 'Ő'");
    both("S <- \"abc\"\nSET(S[2])\nWrite: S", &sub, "aŐc\n");
    for hu in [true, false] {
        let mut state = State::default();
        let e = evaluate(hu, "S <- \"x\"\nSET(S[2])", &sub, &[], &mut state).unwrap_err();
        assert_eq!(e.message, "String index out of bounds");
        assert!(e.trace.is_empty());
    }
}

#[test]
fn empty_set_in_constant_array_keeps_inferred_type() {
    for hu in [true, false] {
        let source = if hu {
            "Konstans\nA=([],['a'])\nFunkció         Azonosító       Típus           Jelleg\n________________________________________________________\nKi: 1 IN A[1]"
        } else {
            "Constant\nA=([],['a'])\nDescription     Identifier      Type            Nature\n________________________________________________________\nWrite: 1 IN A[1]"
        };
        let (bytes, _, _) = encoding_rs::WINDOWS_1250.encode(source);
        let e = run(&parse(&bytes).unwrap(), &[], &mut State::default()).unwrap_err();
        assert_eq!(e.message, "Set element type mismatch");
    }
}
