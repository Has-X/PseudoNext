use encoding_rs::WINDOWS_1250;
use pszkod_core::completion::{Completion, complete};

fn suggest(marked: &str, hu: bool) -> Vec<Completion> {
    let (a, b) = marked.split_once('|').unwrap();
    let line = a.split('\n').count();
    let column = a.rsplit('\n').next().unwrap().chars().count() + 1;
    let src = format!("{a}{b}").replace('\n', "\r\n");
    let (bytes, _, bad) = WINDOWS_1250.encode(&src);
    assert!(!bad);
    complete(&bytes, line, column, hu)
}
fn has(items: &[Completion], label: &str, kind: &str) -> bool {
    items.iter().any(|x| x.label == label && x.kind == kind)
}

#[test]
fn language_and_prefix() {
    let hu = suggest("kept|", true);
    assert!(has(&hu, "KEPTORLES", "builtin"));
    assert!(!has(&suggest("kept|", false), "KEPTORLES", "builtin"));
    assert!(has(&suggest("printxy|", false), "PRINTXYMC", "builtin"));
    assert!(has(&suggest("  whi|", true), "while", "keyword"));
    assert!(has(&suggest("Ki: mer|", true), "MERET", "builtin"));
    assert!(has(&suggest("Egé|", true), "Egész", "type"));
    assert!(complete(b"", 0, 1, false).is_empty());
    assert!(complete(b"x", 1, 3, false).is_empty());
}

#[test]
fn incomplete_program_with_forward_routine_and_scope() {
    let src = "Constant\nLIMIT=10\nType\nPAIR Record X Integer, Y Integer\nDescription     Identifier      Type            Nature\n________________________________________________________\nTotal           GLOBAL          Integer         M\n\nWrite: |\nDescription     Identifier      Type            Nature\n________________________________________________________\nInput           LOCAL           Float           I\n\nPROCESS(LOCAL)\nWrite: @";
    let main = suggest(src, false);
    assert!(has(&main, "GLOBAL", "variable"));
    assert!(has(&main, "PAIR", "type"));
    assert!(has(&main, "LIMIT", "constant"));
    assert!(has(&main, "PROCESS", "routine"));
    assert!(!has(&main, "LOCAL", "variable"));
    let local = suggest(&src.replace('|', "").replace('@', "|"), false);
    assert!(has(&local, "GLOBAL", "variable"));
    assert!(
        local
            .iter()
            .any(|c| c.label == "LOCAL" && c.detail == "Float")
    );
    assert!(local.windows(2).all(|pair| pair[0].label < pair[1].label));
}

#[test]
fn nested_record_fields_with_one_based_cp1250_cursor() {
    let text = "Típus\nPONT Rekord\n  ÉRTÉK Egész\n  NÉV Sztring\nCSAPAT Rekord ADAT PONT, SORSZÁM Egész\nSOR Egydimenziós CSAPAT tömb[3]\nFunkció         Azonosító       Típus           Jelleg\n________________________________________________________\nTömb            T               SOR             M\n\nKi: T[1].ADAT.é|";
    let list = suggest(text, true);
    assert_eq!(list.len(), 1);
    assert!(has(&list, "ÉRTÉK", "field"));
    assert_eq!(list[0].detail, "Egész");
    assert!(suggest(&text.replace("T[1]", "NINCS"), true).is_empty());
    assert_eq!(suggest(&text.replace("é|", "|"), true).len(), 2);
}

#[test]
fn ignore_strings_comments_and_fake_declarations() {
    for text in [
        "/* old\n  Wri| */",
        "Write: \"pr|\"",
        "Write: 'a|'",
        "/*|",
        "Write: \"unterminated|",
    ] {
        assert!(suggest(text, false).is_empty(), "{text}");
    }
    assert!(has(&suggest("/* test */ Wri|", false), "Write", "keyword"));
    assert!(has(
        &suggest("Write: \"/*literal*/\", SQ|", true),
        "SQRT",
        "builtin"
    ));
    assert!(!has(
        &suggest("Constant\n/* FAKE 12 */\n|", false),
        "FAKE",
        "constant"
    ));
}
