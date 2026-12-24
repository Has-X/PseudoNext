use encoding_rs::WINDOWS_1250;
use pszkod_core::{
    navigation::{Span, lookup, rename},
    parse,
};
const TABLE: &str = "Description     Identifier      Type            Nature\n________________________________________________________";
fn source(hu: bool) -> Vec<u8> {
    let text = format!(
        "Constant
K 2
L K + 1
Type
PAIR Record A Integer, B Integer
OTHER Record A Integer
BOX Record P PAIR
LIST One dimensional BOX array[K]
{TABLE}
Ár leírás       Ár              Integer         M
Q               Q               LIST            M
R               R               OTHER           M
Pair            Z               PAIR            M
Ár <- K
Q[Ár].P.A <- F(Ár)
R.A <- L
Z.A <- Q[K].P.A
Write: \"Ár K\", Ár, Z.A, SIZE(PAIR) /* Ár */
{TABLE}
Parameter       Ár              Integer         I
Local           I               Integer         M
F(Ár)
I <- Ár + K
return I"
    );
    let text = if hu {
        text.replace(TABLE,"Funkció         Azonosító       Típus           Jelleg\n________________________________________________________")
 .replace("Constant\n","Konstans\n").replace("Type\n","Típus\n")
 .replace("Record ","Rekord ").replace("One dimensional BOX array","Egydimenziós BOX tömb")
 .replace("Integer         ","Egész           ").replace("Integer","Egész").replace("Write:","Ki:").replace("SIZE(","MERET(")
    } else {
        text.replace('\n', "\r\n")
    };
    let (bytes, _, err) = WINDOWS_1250.encode(&text);
    assert!(!err);
    parse(&bytes).unwrap();
    bytes.into_owned()
}

fn apply(src: &[u8], edits: &[(Span, String)]) -> String {
    let mut text = WINDOWS_1250.decode_without_bom_handling(src).0.into_owned();
    for (s, value) in edits.iter().rev() {
        let before = text
            .split_inclusive('\n')
            .take(s.line - 1)
            .map(str::len)
            .sum::<usize>();
        let start = before + text[before..].char_indices().nth(s.start - 1).unwrap().0;
        let end = before
            + text[before..]
                .char_indices()
                .nth(s.end - 1)
                .map_or(text.len() - before, |x| x.0);
        text.replace_range(start..end, value);
    }
    parse(&WINDOWS_1250.encode(&text).0).unwrap();
    text
}
#[test]
fn accented_local_lf_and_crlf() {
    for hu in [true, false] {
        let src = source(hu);
        let sym = lookup(&src, 15, 2).unwrap();
        assert_eq!(sym.name, "Ár");
        assert_eq!(
            sym.definition,
            Span {
                line: 11,
                start: 17,
                end: 19
            }
        );
        assert_eq!(
            sym.references.iter().map(|x| x.line).collect::<Vec<_>>(),
            [15, 16, 16, 19]
        );
        assert_eq!(lookup(&src, 11, 1), None);
        assert_eq!(lookup(&src, 11, 19), None);
        let last_line = WINDOWS_1250
            .decode_without_bom_handling(&src)
            .0
            .lines()
            .nth(18)
            .unwrap()
            .to_owned();
        for (i, _) in last_line.match_indices("Ár").step_by(2) {
            assert!(lookup(&src, 19, last_line[..i].chars().count() + 1).is_none())
        }
        let edits = rename(&src, 16, 3, "Érték", hu).unwrap();
        assert_eq!(
            edits[0].0,
            Span {
                line: 11,
                start: 17,
                end: 33
            }
        );
        let text = apply(&src, &edits);
        let rows: Vec<_> = text.lines().collect();
        assert!(rows[10].contains("Érték           "));
        assert_eq!(rows[15], "Q[Érték].P.A <- F(Érték)");
        assert!(rows[18].contains("\"Ár K\", Érték,"));
        assert!(rows[18].ends_with("/* Ár */"));
        assert_eq!(rows[23], "F(Ár)");
        assert_eq!(rows[24], "I <- Ár + K");
    }
}
#[test]
fn parameters_and_routines() {
    let src = source(false);
    let sym = lookup(&src, 24, 3).unwrap();
    assert_eq!(sym.definition.line, 22);
    assert_eq!(sym.references.len(), 2);
    let text = apply(&src, &rename(&src, 24, 3, "Param", false).unwrap());
    assert!(text.contains("F(Param)\r\nI <- Param + K"));
    assert!(text.contains("F(Ár)\r\nR.A"));
    let call = lookup(&src, 16, 14).unwrap();
    assert_eq!(call.name, "F");
    assert_eq!(call.definition.line, 24);
    let edited = apply(&src, &rename(&src, 24, 1, "Plusz", false).unwrap());
    assert_eq!(edited.matches("Plusz(Ár)").count(), 2);
}
#[test]
fn constants_types_and_distinct_records() {
    for hu in [true, false] {
        let src = source(hu);
        let k = lookup(&src, 2, 1).unwrap();
        assert_eq!(
            k.references.iter().map(|r| r.line).collect::<Vec<_>>(),
            [3, 8, 15, 18, 25]
        );
        let changed = apply(&src, &rename(&src, 2, 1, "LIMIT", hu).unwrap());
        assert_eq!(changed.matches("LIMIT").count(), 6);
        let pair = lookup(&src, 14, 33).unwrap();
        assert_eq!(pair.definition.line, 5);
        assert_eq!(pair.references.len(), 3);
        let changed = apply(&src, &rename(&src, 5, 1, "COORD", hu).unwrap());
        assert_eq!(changed.matches("COORD").count(), 4);
        let a = lookup(&src, 16, 9).unwrap();
        assert_eq!(a.definition.line, 5);
        assert_eq!(a.references.len(), 4);
        let changed = apply(&src, &rename(&src, 16, 9, "VALUE", hu).unwrap());
        assert_eq!(changed.matches(".VALUE").count(), 4);
        assert!(changed.contains("R.A <- L"));
        assert_eq!(lookup(&src, 17, 3).unwrap().definition.line, 6);
    }
}
#[test]
fn invalid_reserved_colliding_and_too_wide() {
    let src = source(true);
    for name in [
        "",
        "9bad",
        "Á r",
        "λ",
        "while",
        "PRINTXY",
        "K",
        "R",
        "ABCDEFGHIJKLMNOPQ",
    ] {
        assert!(rename(&src, 15, 1, name, true).is_err(), "{name}");
    }
    assert!(rename(&src, 24, 3, "I", false).is_err());
    assert!(rename(&src, 16, 9, "B", false).is_err());
    assert!(rename(&src, 15, 1, "I", true).is_ok());
    assert!(rename(&src, 15, 1, "Ár", true).unwrap().is_empty());
}

#[test]
fn multiline_record_and_matrix_bounds_in_one_cell() {
    let src = format!(
        "Constant\nN 2\nType\nP Record\n  X Integer\n  Y Integer\n{TABLE}\nMatrix          A               P[N,N]          M\nA[1,2].X <- 5\nWrite: A[1,2].X"
    );
    let bytes = src.as_bytes();
    let edit = rename(bytes, 2, 1, "DIM", false).unwrap();
    assert_eq!(edit.len(), 2);
    assert!(apply(bytes, &edit).contains("P[DIM,DIM]      M"));
    let field = lookup(bytes, 10, 8).unwrap();
    assert_eq!(
        field.definition,
        Span {
            line: 5,
            start: 3,
            end: 4
        }
    );
    assert_eq!(field.references.len(), 2);
}

#[test]
fn refusal_when_function_result_field_has_no_static_owner() {
    let src = format!(
        "Type\nP Record X Integer\n{TABLE}\nPoint           A               P               M\nWrite: F(A).X\n{TABLE}\nPoint           B               P               I\nF(B)\nreturn B"
    );
    assert!(lookup(src.as_bytes(), 6, 13).is_none());
    assert!(rename(src.as_bytes(), 2, 10, "NEW", false).is_err());
}
