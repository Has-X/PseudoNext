use pszkod_core::{
    Error, State, parse, run,
    screen::{COLS, Cell, ROWS, Screen},
};

fn execute(hu: bool, body: &str, state: &mut State) -> Result<(), Error> {
    let (header, source) = if hu {
        (
            "Funkció         Azonosító       Típus           Jelleg",
            body.replace("PRINTXYMC", "KIIRAS")
                .replace("PRINTXY", "IR")
                .replace("CLRSCR", "KEPTORLES")
                .replace("COLOR", "KARSZIN")
                .replace("INVERSE", "INVERZIR")
                .replace("NORMAL", "NORMALIR")
                .replace("Write:", "Ki:"),
        )
    } else {
        (
            "Description     Identifier      Type            Nature",
            body.to_owned(),
        )
    };
    let text = format!(
        "{header}\r\n________________________________________________________\r\n{}\r\n",
        source.replace('\n', "\r\n")
    );
    let (bytes, _, errors) = encoding_rs::WINDOWS_1250.encode(&text);
    assert!(!errors);
    run(&parse(&bytes)?, &[], state)
}

#[test]
fn positioning_uses_columns_then_rows_and_separate_output() {
    for hu in [true, false] {
        let mut state = State::default();
        execute(
            hu,
            r#"Write: "stream"
COLOR(14)
PRINTXY("tűz",2,3)
INVERSE
PRINTXYMC("Őr",4,3,1)
NORMAL
PRINTXY('!',1,1)"#,
            &mut state,
        )
        .unwrap();
        assert_eq!(state.output, "stream\n");
        let s = &state.screen;
        assert_eq!(
            s.cells[2][2],
            Cell {
                ch: 'ű',
                color: 14,
                inverse: false
            }
        );
        assert_eq!(
            s.cells[2][3],
            Cell {
                ch: 'Ő',
                color: 13,
                inverse: true
            }
        );
        assert_eq!(
            s.cells[0][0],
            Cell {
                ch: '!',
                color: 0,
                inverse: false
            }
        );
        assert_eq!(s.cursor, (2, 1));
        assert!(s.warnings.is_empty());
        let snapshot = s.snapshot();
        assert_eq!(snapshot.lines().count(), ROWS);
        assert!(snapshot.lines().all(|line| line.chars().count() == COLS));
        assert!(snapshot.ends_with('\n'));
        assert!(snapshot.lines().nth(2).unwrap().starts_with(" tűŐr"));
    }
}

#[test]
fn cursor_offsets_clipping_and_clear() {
    for hu in [true, false] {
        let mut state = State::default();
        for offset in 0..=3 {
            execute(hu, &format!("PRINTXYMC(\"Őr!\",5,2,{offset})"), &mut state).unwrap();
            assert_eq!(state.screen.cursor, (5 + offset, 2));
        }
        execute(hu, "PRINTXYMC(\"Őr!\",79,40,3)", &mut state).unwrap();
        let s = &state.screen;
        assert_eq!(s.cursor, (80, 40));
        assert_eq!(s.cells[39][79].ch, 'r');
        assert_eq!(s.warnings.len(), 1);
        assert_eq!(
            (
                s.warnings[0].line,
                s.warnings[0].column,
                s.warnings[0].message
            ),
            (3, 1, "Screen text truncated")
        );
        execute(
            hu,
            "INVERSE\nCOLOR(0)\nPRINTXY(\"x\",80,40)\nCLRSCR",
            &mut state,
        )
        .unwrap();
        assert_eq!(state.screen.snapshot(), Screen::default().snapshot());
        assert_eq!(state.screen.cursor, (1, 1));
        assert!(!state.screen.inverse);
        assert!(state.screen.warnings.is_empty());
    }
}

#[test]
fn invalid_arguments_leave_previous_cells_untouched() {
    for hu in [true, false] {
        for (cmd, expected) in [
            ("COLOR(-1)", "Invalid screen color"),
            ("COLOR(15)", "Invalid screen color"),
            ("PRINTXY(\"x\",0,1)", "Invalid screen position"),
            ("PRINTXY(\"x\",81,1)", "Invalid screen position"),
            ("PRINTXY(\"x\",1,0)", "Invalid screen position"),
            ("PRINTXY(\"x\",1,41)", "Invalid screen position"),
            ("PRINTXYMC(\"Ő\",1,1,-1)", "Invalid screen cursor offset"),
            ("PRINTXYMC(\"Ő\",1,1,2)", "Invalid screen cursor offset"),
        ] {
            let mut state = State::default();
            let e = execute(hu, &format!("PRINTXY(\"a\",1,1)\n{cmd}"), &mut state).unwrap_err();
            assert_eq!((e.line, e.column, e.message), (4, 1, expected), "{cmd}");
            assert_eq!(state.screen.cells[0][0].ch, 'a');
            assert_eq!(state.screen.cursor, (2, 1));
        }
    }
}

#[test]
fn clipping_never_wraps_and_control_bytes_do_not_create_rows() {
    for hu in [true, false] {
        let print = if hu { "KIIRAS" } else { "PRINTXY" };
        let mut state = State::default();
        execute(
            hu,
            &format!("COLOR(12)\nCLRSCR\n{print}(CHR(10), 80, 1)\n{print}(\"AB\",80,2)"),
            &mut state,
        )
        .unwrap();
        let screen = &state.screen;
        assert_eq!(
            screen.cells[0][79],
            Cell {
                ch: '#',
                color: 12,
                inverse: false
            }
        );
        assert_eq!(screen.cells[1][79].ch, 'A');
        assert_eq!(screen.cells[2][0], Cell::default());
        assert_eq!(screen.snapshot().lines().count(), ROWS);
        assert_eq!(screen.warnings.len(), 1);
        assert_eq!(screen.warnings[0].line, 6);
    }
}
