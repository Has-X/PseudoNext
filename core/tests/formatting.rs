use encoding_rs::WINDOWS_1250;
use pszkod_core::{State, formatting::format_source, parse, run};

fn encode(source: &str) -> Vec<u8> {
    let (bytes, _, errors) = WINDOWS_1250.encode(source);
    assert!(!errors);
    bytes.into_owned()
}

fn execute(bytes: &[u8]) -> String {
    let program = parse(bytes).unwrap();
    let mut state = State::default();
    run(&program, &[], &mut state).unwrap();
    state.output
}

fn check(source: &str, width: usize, expected: &str, result: &str) {
    let original = encode(source);
    assert_eq!(execute(&original), result);
    let formatted = format_source(&original, width).unwrap();
    assert_eq!(formatted, expected);
    let new_bytes = encode(&formatted);
    assert_eq!(execute(&new_bytes), result);
    assert_eq!(format_source(&new_bytes, width).unwrap(), formatted);
}

const EN: &str = "Description     Identifier      Type            Nature  \n________________________________________________________\nCounter         I               Integer         M       \n\n";
const HU: &str = "Funkció         Azonosító       Típus           Jelleg  \n________________________________________________________\nSzámláló        I               Egész           M       \n\n";

#[test]
fn hungarian_cp1250_crlf_comments_and_nested_control_flow() {
    let src = format!("{HU}I<-0\nwhile I<2\n      I<-I+1\n      if I=1\n          Ki : \"Őr  /* szó */\",I  /* Ű,  + */\n      else\n        Ki: - 2*I\n/* több\n   sor */\n").replace('\n', "\r\n");
    let want = format!("{HU}I <- 0\nwhile I < 2\n  I <- I + 1\n  if I = 1\n    Ki: \"Őr  /* szó */\", I /* Ű,  + */\n  else\n    Ki: -2 * I\n/* több\n   sor */\n").replace('\n', "\r\n");
    check(&src, 2, &want, "Őr  /* szó */ 1\n-4\n");
}

#[test]
fn english_mixed_endings_subroutine_and_operators() {
    let src = format!(
        "{EN}I<-5\r\nif I < -1\n Write:\"unused\"\nelse if I IN[1 .. 5]\n     Write:HALF ( I ),# 65,2.5**2\nelse\n Write:0\n\n{EN}HALF ( I )\nreturn I//2"
    );
    let want = format!(
        "{EN}I <- 5\r\nif I < -1\n    Write: \"unused\"\nelse if I IN [1..5]\n    Write: HALF(I), #65, 2.5 ** 2\nelse\n    Write: 0\n\n{EN}HALF(I)\nreturn I // 2"
    );
    check(&src, 4, &want, "2 A 6.25\n");
}

#[test]
fn constants_tables_ranges_and_comment_markers_inside_literals() {
    let declarations =
        format!("Constant\nX=(1,2,3)\nType\nPOINT Record X Integer, Y Integer\n\n{EN}");
    let src =
        format!("{declarations}I  <-X [ 2 ]\nWrite:I/* spaced  out */+1,'/',\"*/\",ABS(- 4)   \n");
    let want =
        format!("{declarations}I <- X[2]\nWrite: I /* spaced  out */ + 1, '/', \"*/\", ABS(-4)\n");
    check(&src, 2, &want, "3 / */ 4\n");
}

#[test]
fn invalid_source_is_never_repaired_by_formatting() {
    for body in [
        "I<-",
        "if true\nWrite:1",
        "Write: \"unclosed",
        "/* unclosed",
    ] {
        assert!(format_source(&encode(&format!("{EN}{body}")), 2).is_none());
    }
}

#[test]
fn existing_hungarian_and_english_examples_keep_results_and_line_counts() {
    for original in [
        include_bytes!("../../examples/structures_en.txt").as_slice(),
        include_bytes!("../../examples/structures_hu.txt").as_slice(),
        include_bytes!("../../examples/debug_en.txt").as_slice(),
        include_bytes!("../../examples/debug_hu.txt").as_slice(),
    ] {
        let formatted = format_source(original, 4).unwrap();
        assert_eq!(
            formatted.lines().count(),
            WINDOWS_1250
                .decode_without_bom_handling(original)
                .0
                .lines()
                .count()
        );
        let next = encode(&formatted);
        assert_eq!(format_source(&next, 4).unwrap(), formatted);
        assert_eq!(execute(original), execute(&next));
    }
}
