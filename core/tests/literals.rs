use pszkod_core::{Error, State, parse, run};

fn program(hu: bool, code: &str) -> Vec<u8> {
    let (constant, types, array, desc, id, ty, nature, character, ints, chars) = if hu {
        (
            "Konstans",
            "Típus",
            "Egydimenziós Karakterhalmaz tömb[2]",
            "Funkció",
            "Azonosító",
            "Típus",
            "Jelleg",
            "Karakter",
            "Egészhalmaz",
            "Karakterhalmaz",
        )
    } else {
        (
            "Constant",
            "Type",
            "One dimensional Character set array[2]",
            "Description",
            "Identifier",
            "Type",
            "Nature",
            "Character",
            "Integer set",
            "Character set",
        )
    };
    let code = if hu {
        code.replace("Write:", "Ki:")
    } else {
        code.to_owned()
    };
    let text = format!("{constant}\nESC #27\n{types}\nGROUPS {array}\n{desc:16}{id:16}{ty:16}{nature}\n________________________________________________________\nLetter          C               {character:16}M\nNumbers         N               {ints:16}M\nLetters         S               {chars:16}M\nSets            A               GROUPS          M\n{code}\n").replace('\n',"\r\n");
    let (bytes, _, errors) = encoding_rs::WINDOWS_1250.encode(&text);
    assert!(!errors);
    bytes.into_owned()
}

fn execute(hu: bool, code: &str) -> Result<String, Error> {
    let mut state = State::default();
    run(&parse(&program(hu, code))?, &[], &mut state)?;
    Ok(state.output)
}

#[test]
fn characters_and_comments() {
    for hu in [true, false] {
        let out = execute(
            hu,
            r#"C <- 'Ő'
Write: ASC(C), ASC(ESC), ASC(#255), ASC('"') /* comment */
Write: "a'b", ASC(' '), 1.25"#,
        )
        .unwrap();
        assert_eq!(out, "213 27 255 34\na'b 32 1.25\n");
    }
}

#[test]
fn membership_ranges_and_array_elements() {
    for hu in [true, false] {
        let out=execute(hu,"N <- [1,3..5,255]\nS <- ['A'..'Z',#27,'Ő']\nA[1] <- S\nA[2] <- []\nWrite: 1 + 2 IN N, 2 IN N, 5 IN N, 255 IN N\nWrite: 'Z' IN A[1], ESC IN A[1], #213 IN S, 'X' IN A[2]").unwrap();
        assert_eq!(out, "true false true true\ntrue true true false\n");
    }
}

#[test]
fn rejected_literal_positions() {
    for hu in [true, false] {
        for (src, col, message) in [
            ("C <- 'Z", 6, "Unclosed character literal"),
            ("C <- #256", 6, "Character code out of range"),
            ("C <- #", 6, "Expected integer character code"),
            ("N <- [1..]", 10, "Expected set element"),
            ("N <- [1,]", 9, "Expected set element"),
        ] {
            let e = parse(&program(hu, src)).unwrap_err();
            assert_eq!((e.line, e.column, e.message), (11, col, message), "{src}");
        }
        for src in ["C <- ''", "C <- 'ab'", "N <- [1 2]"] {
            assert!(parse(&program(hu, src)).is_err(), "{src}");
        }
    }
}

#[test]
fn equivalent_hungarian_and_english_types() {
    use pszkod_core::Kind;
    for hu in [true, false] {
        let p = parse(&program(hu, "Write: 1")).unwrap();
        let d = p.declarations();
        assert_eq!(d[0].kind, Kind::Char);
        assert_eq!(d[1].kind, Kind::IntSet);
        assert_eq!(d[2].kind, Kind::CharSet);
        assert_eq!(d[3].kind, Kind::Array(vec![2], Kind::CharSet.into()));
    }
}
