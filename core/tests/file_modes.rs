//! Exercise the real parser and interpreter in a fresh virtual directory per run.
use encoding_rs::WINDOWS_1250;
use pszkod_core::{Error, State, parse, run};

const EN: &str = "\
Description         Identifier      Type                            Nature
____________________________________________________________________________
Text file           F               Textfile                        M
Integer data        G               Integer element typed file      M
First               A               Integer                         M
Second              B               Integer                         M
Label               L               String                          M
";

const HU: &str = "\
Funkció             Azonosító       Típus                           Jelleg
____________________________________________________________________________
Szöveges fájl       F               Szövegfájl                      M
Egész számok        G               Egész elemű típusos fájl        M
Első                A               Egész                           M
Második             B               Egész                           M
Felirat             L               Sztring                         M
";

// Use exactly the same scenarios and expected bytes for the two keyword sets.
fn execute(header: &str, body: &str) -> Result<State, Error> {
    let mut body = body.to_owned();
    if header == HU {
        for (en, hu) in [
            ("OPEN(", "NYIT("),
            ("CLOSE(", "ZAR("),
            ("SEEK(", "POZICIONAL("),
            ("POSITION(", "POZICIO("),
            ("FILESIZE(", "FAJLMERET("),
            ("EOF(", "FAJLVEGE("),
            ("FILEEXISTS(", "FAJLVAN("),
            ("Read ", "Be "),
            ("Write", "Ki"),
        ] {
            body = body.replace(en, hu);
        }
    }
    let source = format!("{header}\n{body}").replace('\n', "\r\n");
    let (bytes, _, invalid) = WINDOWS_1250.encode(&source);
    assert!(!invalid);
    let program = parse(&bytes).unwrap_or_else(|e| panic!("{e:?}\n{source}"));
    let mut state = State::default();
    run(&program, &[], &mut state)?;
    Ok(state)
}

#[test]
fn typed_update_seek_and_append() {
    for lang in [EN, HU] {
        let state = execute(
            lang,
            r#"
Write: FILEEXISTS("n.bin")
A <- 12
B <- 34
OPEN(G, "n.bin", "O+")
Write: POSITION(G), FILESIZE(G), EOF(G)
Write G: A, B
Write: POSITION(G), FILESIZE(G), EOF(G)
SEEK(G, 0)
Read G: A
Write: A, POSITION(G), EOF(G)
CLOSE(G)
Write: FILEEXISTS("n.bin")
OPEN(G, "n.bin", "I+")
Write: POSITION(G), FILESIZE(G), EOF(G)
SEEK(G, 1)
B <- 56
Write G: B
SEEK(G, 0)
Read G: A, B
Write: A, B, EOF(G)
CLOSE(G)
OPEN(G, "n.bin", "A")
Write: POSITION(G), EOF(G)
A <- -1
Write G: A
CLOSE(G)
OPEN(G, "n.bin", "I")
SEEK(G, 2)
Read G: A
Write: A, POSITION(G), FILESIZE(G), EOF(G)
CLOSE(G)
"#,
        )
        .unwrap();
        assert_eq!(
            state.output,
            "false\n0 0 true\n2 2 true\n12 1 false\ntrue\n0 2 false\n12 56 true\n2 true\n-1 3 3 true\n"
        );
        assert_eq!(
            state.files.data["n.bin"],
            [12, 0, 0, 0, 56, 0, 0, 0, 255, 255, 255, 255]
        );
    }
}

#[test]
fn output_plus_truncates_an_existing_typed_file() {
    for lang in [EN, HU] {
        let state = execute(
            lang,
            r#"
A <- 8
OPEN(G, "t.bin", "O")
Write G: A
CLOSE(G)
OPEN(G, "t.bin", "O+")
Write: FILESIZE(G), POSITION(G), EOF(G)
CLOSE(G)
"#,
        )
        .unwrap();
        assert_eq!(state.output, "0 0 true\n");
        assert!(state.files.data["t.bin"].is_empty());
    }
}

#[test]
fn trailing_commas_keep_the_text_cursor_and_append_preserves_bytes() {
    for lang in [EN, HU] {
        let state = execute(
            lang,
            r#"
OPEN(F, "adat.txt", "O")
Write F: "17 ",
Write F: 23, 41
CLOSE(F)
OPEN(F, "adat.txt", "A")
Write F: "Őr",
Write F: "ül"
CLOSE(F)
OPEN(F, "adat.txt", "I")
Read F: A,
Read F: B
Write: A, B, EOF(F)
Read F: L
Write: L, EOF(F)
CLOSE(F)
"#,
        )
        .unwrap();
        // B shares the first line with A. Omitting its comma discards 41.
        assert_eq!(state.output, "17 23 false\nŐrül true\n");
        assert_eq!(state.files.data["adat.txt"], b"17 23 41\r\n\xd5r\xfcl\r\n");
    }
}

#[test]
fn invalid_modes_and_misaligned_records() {
    for lang in [EN, HU] {
        for (body, expected) in [
            (r#"OPEN(F, "a", "O+")"#, "Invalid file mode"),
            (r#"OPEN(G, "a", "Q")"#, "Invalid file mode"),
            (r#"OPEN(G, "a", "I+")"#, "File not found"),
            ("OPEN(F, \"a\", \"O\")\nRead F: A", "File not readable"),
            (
                "OPEN(F, \"a\", \"O\")\nCLOSE(F)\nOPEN(F, \"a\", \"I\")\nWrite F: 1",
                "File not writable",
            ),
            (
                "OPEN(G, \"a\", \"O+\")\nSEEK(G, 1)",
                "Invalid file position",
            ),
            (
                "OPEN(F, \"a\", \"O\")\nWrite F: \"X\",\nCLOSE(F)\nOPEN(G, \"a\", \"I\")",
                "Invalid typed record",
            ),
        ] {
            let err = execute(lang, body).unwrap_err();
            assert_eq!(err.message, expected, "{body} {err:?}");
        }
    }
}

#[test]
fn typed_record_round_trip_in_declaration_order() {
    for hu in [false, true] {
        let mut source = String::from(
            "Type\nPAIR Record Z Integer, A Character\nDescription         Identifier      Type                            Nature\n____________________________________________________________________________\nData                G               PAIR element typed file         M\nFirst               X               PAIR                            M\nSecond              Y               PAIR                            M\nX.Z <- 255\nX.A <- 'Ő'\nOPEN(G,\"pairs.dat\",\"O+\")\nWrite G: X\nSEEK(G,0)\nRead G: Y\nWrite: Y.Z,Y.A\nCLOSE(G)",
        );
        if hu {
            source = source
                .replace(
                    "Type\nPAIR Record Z Integer, A Character",
                    "Típus\nPAIR Rekord Z Egész, A Karakter",
                )
                .replace(
                    "Description         Identifier      Type                            Nature",
                    "Funkció             Azonosító       Típus                           Jelleg",
                )
                .replace(
                    "PAIR element typed file         ",
                    "PAIR elemű típusos fájl         ",
                )
                .replace("OPEN(", "NYIT(")
                .replace("Write", "Ki")
                .replace("SEEK(", "POZICIONAL(")
                .replace("Read ", "Be ")
                .replace("CLOSE(", "ZAR(");
        }
        let (bytes, _, bad) = WINDOWS_1250.encode(&source);
        assert!(!bad);
        let mut s = State::default();
        run(&parse(&bytes).unwrap(), &[], &mut s).unwrap();
        assert_eq!(s.output, "255 Ő\n");
        assert_eq!(s.files.data["pairs.dat"], [255, 0, 0, 0, 213]);
    }
}
