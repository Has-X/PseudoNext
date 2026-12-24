use encoding_rs::WINDOWS_1250;
use pszkod_core::{
    State,
    navigation::{Span, lookup, rename},
    parse, run,
};

fn apply(bytes: &[u8], edits: &[(Span, String)]) -> Vec<u8> {
    let mut starts = vec![0];
    starts.extend(
        bytes
            .iter()
            .enumerate()
            .filter(|(_, c)| **c == b'\n')
            .map(|(i, _)| i + 1),
    );
    let mut result = bytes.to_vec();
    for (span, text) in edits.iter().rev() {
        let start = starts[span.line - 1];
        let (encoded, _, errors) = WINDOWS_1250.encode(text);
        assert!(!errors);
        result.splice(
            start + span.start - 1..start + span.end - 1,
            encoded.iter().copied(),
        );
    }
    result
}

fn output(bytes: &[u8]) -> String {
    let mut state = State::default();
    run(&parse(bytes).unwrap(), &[], &mut state).unwrap();
    state.output
}

#[test]
fn stock_rename_from_declaration_array_and_parameter() {
    for (hu, bytes, name) in [
        (
            true,
            include_bytes!("../../examples/stock_hu.txt").as_slice(),
            "Egységár",
        ),
        (
            false,
            include_bytes!("../../examples/stock_en.txt").as_slice(),
            "UnitPrice",
        ),
    ] {
        let field = lookup(bytes, 8, 3).unwrap();
        assert_eq!(field.name, "PRICE");
        assert_eq!(
            field.references.iter().map(|s| s.line).collect::<Vec<_>>(),
            [19, 22, 42]
        );
        let edits = rename(bytes, 8, 3, name, hu).unwrap();
        assert_eq!(edits.len(), 4);
        for span in field.references {
            assert_eq!(
                rename(bytes, span.line, span.start, name, hu).unwrap(),
                edits
            );
        }
        let changed = apply(bytes, &edits);
        assert_eq!(output(&changed), output(bytes));
        assert!(output(&changed).ends_with(" 520\n"));
        let reverse = rename(&changed, 8, 3, "PRICE", hu).unwrap();
        assert_eq!(apply(&changed, &reverse), bytes);
        assert!(rename(bytes, 8, 3, "QTY", hu).is_err());
    }
}

#[test]
fn range_endpoints_and_equal_layouts_keep_distinct_owners() {
    let src = b"Type
P Record X Integer
Q Record X Integer
ALIAS P
BOX Record V ALIAS[2]
Description     Identifier      Type            Nature
________________________________________________________
Box             R               BOX             M
Other           B               Q               M
Number          X               Integer         M
X <- 2
R.V[X].X <- 5
B.X <- 4
Write: \"R.V[X].X\", B.X, X IN [1..R.V[X].X] /* R.V[X].X */";
    let edits = rename(src, 2, 10, "Count", false).unwrap();
    assert_eq!(edits.len(), 3);
    let result = apply(src, &edits);
    assert_eq!(output(&result), output(src));
    assert!(result.ends_with(b"Write: \"R.V[X].X\", B.X, X IN [1..R.V[X].Count] /* R.V[X].X */"));
}

#[test]
fn record_keyword_can_be_an_existing_field_name() {
    let src = b"Type
P Record
  Rekord Integer
Description     Identifier      Type            Nature
________________________________________________________
Thing           V               P               M
V.Rekord <- 2
Write: V.Rekord";
    let edits = rename(src, 7, 3, "Amount", false).unwrap();
    assert_eq!(edits.len(), 3);
    assert_eq!(output(&apply(src, &edits)), "2\n");
}
