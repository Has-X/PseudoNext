use encoding_rs::WINDOWS_1250;
use pszkod_core::signature::{Signature, help};

fn at(marked: &str, hu: bool) -> Option<Signature> {
    let (before, after) = marked.split_once('|').unwrap();
    let line = before.split('\n').count();
    let column = before.rsplit('\n').next().unwrap().chars().count() + 1;
    let source = format!("{before}{after}").replace('\n', "\r\n");
    let (bytes, _, bad) = WINDOWS_1250.encode(&source);
    assert!(!bad);
    help(&bytes, line, column, hu)
}

#[test]
fn selects_innermost_call_and_ignores_nested_commas() {
    let inner = at("Write: COPY(S, POW(2, |), N)", false).unwrap();
    assert_eq!(inner.label, "POW(x,y)");
    assert_eq!(inner.active, 1);
    let outer = at("Write: COPY(S, POW(2, 3) + M[1,2], |", false).unwrap();
    assert_eq!(outer.label, "COPY(s,i,n)");
    assert_eq!(outer.parameters, ["s", "i", "n"]);
    assert_eq!(outer.active, 2);
    assert_eq!(at("COPY(S, M[1, |", false).unwrap().active, 1);
    assert_eq!(at("COPY(S, (I + |", false).unwrap().active, 1);
    assert_eq!(
        at("READKEY(['a', ','], [F1,F2], |", false).unwrap().active,
        2
    );
}

#[test]
fn cursor_is_cp1250_and_does_not_count_comments_or_literals() {
    let hu = at(
        "/* előző sor\n ignored( */ Ki: JOBBTOLTCH(\"Ő,ű)\", /* , */ ',', |",
        true,
    )
    .unwrap();
    assert_eq!(hu.active, 2);
    assert_eq!(hu.label, "JOBBTOLTCH(s,c,n)");
    assert!(hu.documentation.contains("jobbról"));
    let en = at("Write: RFILLCH(\"abc\", '|', 3)", false);
    assert!(en.is_none());
    assert!(at("Write: RFILLCH(\"abc,|\", 'z', 3)", false).is_none());
    assert!(at("Write: POW(1, /* | */ 2)", false).is_none());
    assert_eq!(at("Write: pow(1, 2, |", false).unwrap().active, 1);
}

#[test]
fn routine_parameters_follow_header_order_and_include_types_and_modes() {
    for (hu, file) in [
        (
            true,
            include_bytes!("../../examples/parameters_hu.txt").as_slice(),
        ),
        (
            false,
            include_bytes!("../../examples/parameters_en.txt").as_slice(),
        ),
    ] {
        let text = WINDOWS_1250.decode_without_bom_handling(file).0;
        let marked = text.replace("\r\n", "\n").replacen(
            "SCORE(ZONE, POINTS, TOTAL, MARK)",
            "SCORE(ZONE, POINTS, |",
            1,
        );
        let sig = at(&marked, hu).unwrap();
        assert_eq!(sig.active, 2);
        assert_eq!(sig.parameters.len(), 4);
        assert!(sig.parameters[2].contains(if hu { "Egész" } else { "Integer" }));
        assert!(sig.parameters[2].contains("[I,O]"));
        assert!(sig.parameters[3].contains("[O]"));
        assert!(
            sig.documentation
                .contains(if hu { "bemenet" } else { "input" })
        );
    }
}

#[test]
fn no_hint_outside_call_or_at_invalid_position() {
    for text in [
        "COPY(S,I,N)|",
        "M[1,|",
        "/* COPY(|",
        "X <- (|",
        "NO_SUCH_ROUTINE(|",
    ] {
        assert!(at(text, false).is_none(), "{text}")
    }
    for (line, col) in [(0, 1), (1, 0), (2, 1), (1, 7)] {
        assert!(help(b"COPY(", line, col, false).is_none())
    }
}

#[test]
fn every_suggested_builtin_has_parameter_help() {
    for hu in [true, false] {
        let names = pszkod_core::completion::complete(b"", 1, 1, hu);
        for item in names.iter().filter(|x| x.kind == "builtin") {
            let sig = at(&format!("{}(|", item.label), hu).unwrap();
            assert!(sig.label.starts_with(&item.label));
            assert_eq!(sig.active, 0);
            assert!(!sig.documentation.is_empty());
        }
    }
}
