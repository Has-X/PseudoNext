use pszkod_core::{Error, State, parse, run};

fn project(hu: bool, body: &str) -> Result<State, Error> {
    let source = format!(
        "Constant
N 501
D=(2,4,6)
M=((1,2+1),(4,D[3]))
Type
CELL Record
  ID Integer
  TAG String[3]
ROW One dimensional CELL array[N]
GRID Two dimensional Integer array[N,N]
BOOK Record ITEMS ROW, SCORES GRID

Description     Identifier      Type            Nature
________________________________________________________
First           A               BOOK            M
Second          B               BOOK            M
Single          C               CELL            M

{body}"
    );
    let source = if hu {
        source
            .replace("Constant", "Konstans")
            .replace("One dimensional", "Egydimenziós")
            .replace("Two dimensional", "Kétdimenziós")
            .replace("array", "tömb")
            .replace("Record", "Rekord")
            .replace("Integer", "Egész")
            .replace("String", "Sztring")
            .replace(
                "Description     Identifier      Type            Nature",
                "Funkció         Azonosító       Típus           Jelleg",
            )
            .replace("Type", "Típus")
            .replace("Write:", "Ki:")
            .replace("Read:", "Be:")
    } else {
        source
    };
    let (bytes, _, errors) = encoding_rs::WINDOWS_1250.encode(&source);
    assert!(!errors);
    let mut s = State::default();
    run(&parse(&bytes)?, &["42".into(), "17".into()], &mut s)?;
    Ok(s)
}

#[test]
fn nested_reads_value_copy_and_large_dimensions() {
    for hu in [false, true] {
        let result = project(
            hu,
            r#"Read: A.ITEMS[N].ID, A.SCORES[501,501]
A.ITEMS[N].TAG <- "abc"
B <- A
C <- A.ITEMS[N]
A.ITEMS[N].ID <- 8
B.SCORES[N,N] <- 99
C.TAG <- "hi"
Write: B.ITEMS[500+1].ID, A.ITEMS[N].ID, C.ID
Write: C.TAG, B.ITEMS[N].TAG, A.SCORES[N,N], B.SCORES[N,N]"#,
        )
        .unwrap();
        assert_eq!(result.output, "42 8 42\nhi abc 17 99\n");
        assert_eq!(result.consumed, 2);
    }
}
#[test]
fn constants_and_whole_array_copy() {
    for hu in [false, true] {
        let s=project(hu,"A.SCORES[1,2] <- M[2,2]\nB.SCORES <- A.SCORES\nA.SCORES[1,2] <- 0\nWrite: B.SCORES[1,2], M[1,2], D[2]").unwrap();
        assert_eq!(s.output, "6 3 4\n");
    }
}
#[test]
fn bounds_fields_and_types() {
    for hu in [false, true] {
        for (statement, msg) in [
            ("A.ITEMS[0].ID <- 1", "Array index out of bounds"),
            ("Write: A.ITEMS[N+1].ID", "Array index out of bounds"),
            ("A.SCORES[1,502] <- 2", "Array index out of bounds"),
            ("A.SCORES[1] <- 2", "Wrong index count"),
            ("Write: A.ITEMS[1.5].ID", "Expected integer index"),
            ("Write: A.ITEMS[1].ID", "Uninitialized member"),
            ("Write: A.UNKNOWN", "Unknown record field"),
            ("A.ITEMS <- A.SCORES", "Type mismatch"),
            ("C.ID <- A", "Type mismatch"),
            ("C.ID <- \"hello\"", "Type mismatch"),
            ("C.TAG <- \"long\"", "Declared string length exceeded"),
            ("C.ID[1] <- 3", "Expected array"),
            ("A.ITEMS.ID <- 3", "Expected record"),
            ("Write: A", "Expected scalar value"),
            ("Read: B", "Expected scalar value"),
        ] {
            let err = project(hu, statement).unwrap_err();
            assert_eq!(err.message, msg, "{statement}, HU={hu}");
            assert_eq!(err.line, 19);
        }
    }
}
#[test]
fn arrays_of_records_pass_by_value() {
    for hu in [false, true] {
        let s=project(hu,"A.ITEMS[1].ID <- 3\nCHANGE(A)\nWrite: A.ITEMS[1].ID\n\nDescription     Identifier      Type            Nature\n________________________________________________________\nInput           X               BOOK            I\n\nCHANGE(X)\nX.ITEMS[1].ID <- 4\nWrite: X.ITEMS[1].ID").unwrap();
        assert_eq!(s.output, "4\n3\n");
    }
}

#[test]
fn long_constant_is_not_one_large_expression() {
    let items = (1..=501)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let text = format!(
        "Constant\nBIG=({items})\nDescription     Identifier      Type            Nature\n________________________________________________________\nWrite: BIG[501]"
    );
    let mut state = State::default();
    run(&parse(text.as_bytes()).unwrap(), &[], &mut state).unwrap();
    assert_eq!(state.output, "501\n");
}
#[test]
fn rejects_malformed_constants() {
    for (array, why) in [
        ("((1,2),(3))", "Inconsistent matrix width"),
        ("(1,true)", "Type mismatch"),
    ] {
        let text = format!(
            "Constant\nA={array}\nDescription     Identifier      Type            Nature\n________________________________________________________\nWrite: 1"
        );
        assert_eq!(parse(text.as_bytes()).unwrap_err().message, why);
    }
}

#[test]
fn helper_library_and_calls_with_named_array_elements() {
    for hu in [false, true] {
        let source = "Constant
N 3
Type
NUM Integer
TXT String[N]
V One dimensional NUM element type array[N]
MAT Two dimensional TXT element type array[2,N]

Description     Identifier      Type            Nature
________________________________________________________
Vector          A               V               M
Matrix          B               MAT             M

@MAIN@

Description     Identifier      Type            Nature
________________________________________________________
Vector          X               V               O
Matrix          Y               MAT             O

FILLBOTH(X,Y)
X[N] <- 42
Y[2,N] <- \"abc\"";
        let source = if hu {
            source
                .replace("Constant", "Konstans")
                .replace(
                    "Description     Identifier      Type            Nature",
                    "Funkció         Azonosító       Típus           Jelleg",
                )
                .replace("Type", "Típus")
                .replace("Integer", "Egész")
                .replace("String", "Sztring")
                .replace("One dimensional", "Egydimenziós")
                .replace("Two dimensional", "Kétdimenziós")
                .replace("element type array", "típusú adatokból álló tömb")
        } else {
            source.to_owned()
        };
        let execute = |body: &str| {
            let text = source.replace("@MAIN@", body);
            let (bytes, _, errors) = encoding_rs::WINDOWS_1250.encode(&text);
            assert!(!errors);
            let mut state = State::default();
            run(&parse(&bytes).unwrap(), &[], &mut state).unwrap();
            state.output
        };
        assert_eq!(execute("       "), "");
        let write = if hu { "Ki" } else { "Write" };
        assert_eq!(
            execute(&format!("FILLBOTH(A,B)\n{write}: A[N], B[2,N]")),
            "42 abc\n"
        );
    }
}
