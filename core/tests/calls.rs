use encoding_rs::WINDOWS_1250;
use pszkod_core::{
    State,
    calls::{rewrite, validate},
    parse, run,
};

fn encode(source: &str) -> Vec<u8> {
    let (bytes, _, bad) = WINDOWS_1250.encode(source);
    assert!(!bad);
    bytes.into_owned()
}

fn decode(bytes: &[u8]) -> String {
    let (text, bad) = WINDOWS_1250.decode_without_bom_handling(bytes);
    assert!(!bad);
    text.into_owned()
}

fn output(bytes: &[u8]) -> String {
    let mut state = State::default();
    run(&parse(bytes).unwrap(), &[], &mut state).unwrap();
    state.output
}

#[test]
fn stock_reorders_reference_and_adds_then_removes_an_argument() {
    for (hu, bytes) in [
        (
            true,
            include_bytes!("../../examples/stock_hu.txt").as_slice(),
        ),
        (
            false,
            include_bytes!("../../examples/stock_en.txt").as_slice(),
        ),
    ] {
        let expected = output(bytes);
        assert!(expected.ends_with(" 520\n"));
        let changed = rewrite(bytes, "ADDITEM", &[Ok(1), Ok(0), Err("1".into())], hu).unwrap();
        // Confirm exact CP1250/CRLF preservation outside the actual argument list.
        let original = decode(bytes);
        assert_eq!(
            decode(&changed),
            original.replace("ADDITEM(LIST[I], SUM)", "ADDITEM(SUM, LIST[I], 1)")
        );

        // The form updates the table and signature separately from call edits.
        let kind = if hu { "Egész" } else { "Integer" };
        let row = format!("{:<16}{:<16}{kind:<16}I", "Bonus", "BONUS");
        let with_header = encode(&decode(&changed).replace(
            "\r\n\r\nADDITEM(P, S)",
            &format!("\r\n{row}\r\n\r\nADDITEM(S, P, BONUS)"),
        ));
        validate(&with_header, "ADDITEM", hu).unwrap();
        assert_eq!(output(&with_header), expected);
        for incorrect in ["1", "LIST[I]", "SUM + 1"] {
            let invalid = decode(&with_header).replace(
                "ADDITEM(SUM, LIST[I]",
                &format!("ADDITEM({incorrect}, LIST[I]"),
            );
            let error = validate(&encode(&invalid), "ADDITEM", hu).unwrap_err();
            assert!(error.contains("25:") && error.contains("(S)"), "{error}");
        }
        let back = rewrite(&with_header, "ADDITEM", &[Ok(1), Ok(0)], hu).unwrap();
        let restored = decode(&back).replace(
            &format!("{row}\r\n\r\nADDITEM(S, P, BONUS)"),
            "\r\nADDITEM(P, S)",
        );
        assert_eq!(encode(&restored), bytes);
    }
}

const HEADER: &str = "Description     Identifier      Type            Nature\n________________________________________________________";

#[test]
fn recursive_procedure_preserves_reference_and_excludes_text_and_comments() {
    let src = format!(
        "{HEADER}
Total           TOTAL           Integer         M
TOTAL <- 0
ADD(3, TOTAL) /* ADD(1, TOTAL) */
Write: TOTAL, \"ADD(4, TOTAL)\"
{HEADER}
Number          N               Integer         I
Running sum     Z               Integer         I,O
ADD(N, Z)
Z <- Z + N
if N > 1
  ADD(N-1, Z)"
    );
    let changed = decode(&rewrite(src.as_bytes(), "ADD", &[Ok(1), Ok(0)], false).unwrap());
    assert_eq!(
        changed,
        src.replace("ADD(3, TOTAL)", "ADD(TOTAL, 3)")
            .replace("ADD(N-1, Z)", "ADD(Z, N-1)")
    );
    let program = changed.replace("ADD(N, Z)", "ADD(Z, N)");
    validate(program.as_bytes(), "ADD", false).unwrap();
    assert_eq!(output(program.as_bytes()), "6 ADD(4, TOTAL)\n");
}

#[test]
fn nested_functions_with_matrix_indices_and_sibling_calls() {
    let src = format!(
        "{HEADER}
Matrix          A               Integer[2,2]    M
A[1,2] <- 10
Write: DIFF(DIFF(A[1,2], 3), 2), DIFF(8, 1)
{HEADER}
First           X               Integer         I
Second          Y               Integer         I
DIFF(X, Y)
return X - Y"
    );
    let changed = decode(&rewrite(src.as_bytes(), "DIFF", &[Ok(1), Ok(0)], false).unwrap());
    assert!(
        changed.contains("DIFF(2, DIFF(3, A[1,2])), DIFF(1, 8)"),
        "{changed}"
    );
    let program = changed.replace("DIFF(X, Y)", "DIFF(Y, X)");
    validate(program.as_bytes(), "DIFF", false).unwrap();
    assert_eq!(output(program.as_bytes()), "5 7\n");
}

#[test]
fn empty_argument_lists_and_a_single_expression_with_a_comma() {
    let source = format!(
        "{HEADER}
Result          R               Integer         M
R <- VALUEOF()
Write: R
{HEADER}
Number          N               Integer         M
VALUEOF()
return 3"
    );
    let changed = decode(
        &rewrite(
            source.as_bytes(),
            "VALUEOF",
            &[Err("POW(2, 3)".into())],
            false,
        )
        .unwrap(),
    );
    assert_eq!(
        changed,
        source.replace("R <- VALUEOF()", "R <- VALUEOF(POW(2, 3))")
    );
    let parameterized = changed.replace("\nVALUEOF()\n", "\nVALUEOF(N)\n");
    let removed = decode(&rewrite(parameterized.as_bytes(), "VALUEOF", &[], false).unwrap());
    assert_eq!(removed, source.replace("\nVALUEOF()\n", "\nVALUEOF(N)\n"));
}
