use pszkod_core::{Error, State, parse, run};

fn execute(hu: bool, code: &str) -> Result<String, Error> {
    let (header, source) = if hu {
        (
            "Funkció         Azonosító       Típus           Jelleg",
            code.replace("Write:", "Ki:")
                .replace("ISNUM(", "SZAM(")
                .replace("LFILL", "BALTOLT")
                .replace("FSTR(", "VSTR("),
        )
    } else {
        (
            "Description     Identifier      Type            Nature",
            code.to_owned(),
        )
    };
    let text = format!(
        "{header}\r\n________________________________________________________\r\n{}\r\n",
        source.replace('\n', "\r\n")
    );
    let (bytes, _, errors) = encoding_rs::WINDOWS_1250.encode(&text);
    assert!(!errors);
    let mut state = State::default();
    run(&parse(&bytes)?, &[], &mut state)?;
    Ok(state.output)
}

#[test]
fn mathematical_functions() {
    for hu in [true, false] {
        let code = "Write: EXP(0), LOG(1), SIN(0), COS(0), SQR(-3), SQR(1.5), SQRT(9), POW(2, 10)\nWrite: FSTR(LOG(EXP(2)), 4), FSTR(SIN(1), 4), POW(-2,3)";
        assert_eq!(
            execute(hu, code).unwrap(),
            "1 0 0 1 9 2.25 3 1024\n2.0000 0.8415 -8\n"
        );
    }
}

#[test]
fn conversion_functions() {
    let code = r#"Write: STR(13), STR(1 * 3.14), STR(-0.03125), STR(0.0)
Write: FSTR(3.14, 1), FSTR(3.14, 4), FSTR(3.8, 0), FSTR(1, 16)
Write: VAL("13") DIV 2, VAL("3.14"), VAL("1E3"), INT(-3.8), INT(3.8)
Write: ISNUM("3.14"), ISNUM("apple"), ISNUM("."), VAL("."), ISNUM("1E-3"), ISNUM("1E"), ISNUM("NaN"), ISNUM("")
Write: VAL(STR(-0.125)), ISNUM(STR(2.0))"#;
    for hu in [true, false] {
        assert_eq!(
            execute(hu, code).unwrap(),
            "13 3.14000000000000E+0000 -3.12500000000000E-0002 0.00000000000000E+0000\n3.1 3.1400 4 1.0000000000000000\n6 3.14 1000 -3 3\ntrue false true 0 true false false false\n-0.125 true\n"
        );
    }
}

#[test]
fn string_functions() {
    let code = r#"Write: COPY("Raisins", 3, 2), COPY("something", 5, 8), LENGTH(COPY("Hello", 6, 1))
Write: COPY("tűzŐr",2,3), POS("Ő","tűzŐr"), POS("A","ananas"), POS('a',"ananas")
Write: LFILLCH("abc",'*',6), LFILLCH("Ő", 'ű', 3), LFILL("a",3), LFILL("abc",1)
Write: LENGTH(LFILL("",3)), LFILLCH("abc",'*',3)"#;
    for hu in [true, false] {
        assert_eq!(
            execute(hu, code).unwrap(),
            "is thing 0\nűzŐ 4 0 1\n***abc űűŐ   a abc\n3 abc\n"
        );
    }
}

#[test]
fn domain_and_range_errors() {
    for hu in [true, false] {
        for (expr, msg) in [
            ("LOG(0)", "Logarithm requires a positive number"),
            ("SQRT(-1)", "Square root requires a nonnegative number"),
            ("SQR(46341)", "Integer overflow!"),
            ("POW(-2,0.5)", "Invalid real power"),
            ("EXP(1000)", "Float number overflow!"),
            ("FSTR(3.14,17)", "Invalid decimal precision"),
            ("FSTR(3.14,-1)", "Invalid decimal precision"),
            ("INT(2147483648.0)", "Integer overflow!"),
            ("VAL(\"apple\")", "Invalid numeric string"),
            ("COPY(\"abc\",1)", "Wrong argument count"),
        ] {
            let err = execute(hu, &format!("Write: {expr}")).unwrap_err();
            assert_eq!(
                (err.line, err.column, err.message),
                (3, if hu { 5 } else { 8 }, msg),
                "{expr}"
            );
        }
    }
}
