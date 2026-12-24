use pszkod_core::{Error, State, parse, run};

fn execute(hu: bool, code: &str) -> Result<String, Error> {
    let header = if hu {
        "Konstans\nN 5\nT=(2,4,6,8,10)\nTípus\nPOINT Rekord X Valós, Y Valós\nLINE Egydimenziós POINT tömb[N]\n"
    } else {
        "Constant\nN 5\nT=(2,4,6,8,10)\nType\nPOINT Record X Float, Y Float\nLINE One dimensional POINT array[N]\n"
    };
    let columns = if hu {
        ["Funkció", "Azonosító", "Típus", "Jelleg"]
    } else {
        ["Description", "Identifier", "Type", "Nature"]
    };
    let row =
        |d: &str, id: &str, kind: &str, nature: &str| format!("{d:16}{id:16}{kind:32}{nature}\n");
    let mut source = header.to_string();
    source.push_str(&row(columns[0], columns[1], columns[2], columns[3]));
    source.push_str("________________________________________________________________________\n");
    source.push_str(&row("Point", "P", "POINT", "M"));
    source.push_str(&row("Line", "L", "LINE", "M"));
    source.push_str(&row(
        "Text",
        "F",
        if hu { "Szövegfájl" } else { "Textfile" },
        "M",
    ));
    source.push_str(&row(
        "Data",
        "G",
        if hu {
            "Egész elemű típusos fájl"
        } else {
            "Integer element typed file"
        },
        "M",
    ));
    source.push('\n');
    source.push_str(code);
    let (bytes, _, errors) = encoding_rs::WINDOWS_1250.encode(&source);
    assert!(!errors);
    let mut state = State::default();
    run(&parse(&bytes)?, &[], &mut state)?;
    Ok(state.output)
}

#[test]
fn english_information_functions() {
    let output = execute(
        false,
        r#"Write: TYPE(12), TYPE(3/2), TYPE("Winnie the Pooh"), TYPE([1..5])
Write: TYPE(F), TYPE(G)
Write: TYPE(POINT)
Write: TYPE(P)
Write: SIZE("Integer"), SIZE("String"), SIZE(POINT), SIZE(TYPE(P))
Write: SIZE(T) // SIZE(TYPE(T[1])), SIZE(TYPE(T)) DIV SIZE(TYPE(T[1]))
Write: SIZE(TYPE(L)), SIZE("String[40]")"#,
    )
    .unwrap();
    assert_eq!(
        output,
        "Integer Float String Integer set\nTextfile Integer element typed file\nPOINT Record;X Float;Y Float\nPOINT Record;X Float;Y Float\n4 256 16 16\n5 5\n80 41\n"
    );
}

#[test]
fn hungarian_information_functions() {
    let output = execute(
        true,
        r#"Ki: TIPUS(12), TIPUS(3/2), TIPUS("szöveg"), TIPUS([1..5])
Ki: TIPUS(F), TIPUS(G)
Ki: TIPUS(POINT)
Ki: TIPUS(P)
Ki: MERET("Egész"), MERET("Sztring"), MERET(POINT), MERET(TIPUS(P))
Ki: MERET(T) // MERET(TIPUS(T[1])), MERET(TIPUS(T)) DIV MERET(TIPUS(T[1]))
Ki: MERET(TIPUS(L)), MERET("Sztring[40]")"#,
    )
    .unwrap();
    assert_eq!(
        output,
        "Egész Valós Sztring Egészhalmaz\nSzövegfájl Egész elemű típusos fájl\nPOINT Rekord;X Valós;Y Valós\nPOINT Rekord;X Valós;Y Valós\n4 256 16 16\n5 5\n80 41\n"
    );
}

#[test]
fn invalid_information_queries() {
    for (hu, code) in [(false, "Write: TYPE([])"), (true, "Ki: TIPUS([])")] {
        assert_eq!(
            execute(hu, code).unwrap_err().message,
            "Empty set has no type"
        );
    }
    for (hu, code) in [
        (false, "Write: SIZE(\"NotAType\")"),
        (true, "Ki: MERET(\"POINT Rekord;X Egész\")"),
    ] {
        assert_eq!(
            execute(hu, code).unwrap_err().message,
            "Invalid type description"
        );
    }
    for (hu, code) in [
        (false, "Write: SIZE(F)"),
        (false, "Write: SIZE(TYPE(G))"),
        (true, "Ki: MERET(G)"),
        (true, "Ki: MERET(\"Szövegfájl\")"),
    ] {
        assert!(execute(hu, code).is_err(), "{code}");
    }
}

#[test]
fn string_constant_size_is_not_a_type_description() {
    for hu in [false, true] {
        let source = if hu {
            "Konstans\nNEV \"Júlia\"\nFunkció         Azonosító       Típus           Jelleg\n________________________________________________________\nKi: MERET(NEV), MERET(ESC)"
        } else {
            "Constant\nNAME \"Julia\"\nDescription     Identifier      Type            Nature\n________________________________________________________\nWrite: SIZE(NAME), SIZE(ESC)"
        };
        let (bytes, _, _) = encoding_rs::WINDOWS_1250.encode(source);
        let mut s = State::default();
        run(&parse(&bytes).unwrap(), &[], &mut s).unwrap();
        assert_eq!(s.output, "256 1\n");
    }
}
