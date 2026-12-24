use pszkod_core::{Error, State, Value, parse, run};

fn execute(body: &str) -> Result<State, Error> {
    let text = format!(
        "Description     Identifier      Type            Nature\n________________________________________________________\nResult          S               String          M\n{body}"
    );
    let mut state = State::default();
    run(&parse(text.as_bytes())?, &[], &mut state)?;
    Ok(state)
}

#[test]
fn comment_boundaries_and_positions() {
    let s=execute("/* ABS(-2147483648) */\nWrite: \"/*literal*/\", 1/* text */+2\n/* first\nsecond */\nWrite: 4").unwrap();
    assert_eq!(s.output, "/*literal*/ 3\n4\n");
    let e = execute("Write: 1 /*x*/ DIV 0").unwrap_err();
    assert_eq!((e.line, e.column, e.message), (4, 16, "Division by zero!"));
    let e = execute("Write: 1 /* unfinished").unwrap_err();
    assert_eq!((e.line, e.column, e.message), (4, 10, "Unclosed comment"));
}

#[test]
fn power_has_double_precision_and_binds_above_multiply() {
    let s = execute("Write: 16777217 ** 1, 3 * 2 ** 3, 2 ** -2, -2 ** 2, 2 ** 3 ** 2, 9 ** 0.5")
        .unwrap();
    assert_eq!(s.output, "16777217 24 0.25 4 512 3\n");
    assert_eq!(
        execute("Write: 2 ** 3 DIV 1").unwrap_err().message,
        "Invalid operands"
    );
    assert_eq!(
        execute("Write: (-1) ** 0.5").unwrap_err().message,
        "Invalid real power"
    );
    assert_eq!(
        execute("Write: 2 ** 1024").unwrap_err().message,
        "Float number overflow!"
    );
    assert_eq!(
        execute("Write: 0 ** -1").unwrap_err().message,
        "Division by zero!"
    );
}

#[test]
fn round_ties_even_and_checked_range() {
    assert_eq!(execute("Write: ROUND(2.5), ROUND(3.5), ROUND(-2.5), ROUND(-3.5), ROUND(0.5), ROUND(1.6), ROUND(-2147483648.5)").unwrap().output,"2 4 -2 -4 0 2 -2147483648\n");
    for n in ["2147483647.5", "-2147483648.6"] {
        assert_eq!(
            execute(&format!("Write: ROUND({n})")).unwrap_err().message,
            "Integer overflow!"
        );
    }
}

#[test]
fn abs_checked_independently_of_comments() {
    assert_eq!(
        execute("Write: ABS(-2147483647), ABS(-0.25)")
            .unwrap()
            .output,
        "2147483647 0.25\n"
    );
    for keyword in ["Ki", "Write"] {
        let e = execute(&format!("{keyword}: ABS(-2147483648)")).unwrap_err();
        assert_eq!(
            (e.line, e.column, e.message),
            (4, keyword.len() + 3, "Integer overflow!")
        );
    }
}

#[test]
fn temporary_width_and_storage_are_separate() {
    for name in ["JOBBTOLT", "RFILL"] {
        let text = format!(
            "S <- {name}(\"a\", 255)\nWrite: LENGTH(S), LENGTH({name}(\"a\", 1000)), {name}(\"abc\", 1), {name}(\"a\", 3) + \"!\""
        );
        let s = execute(&text).unwrap();
        assert_eq!(s.output, "255 1000 abc a  !\n");
        assert_eq!(
            s.variables[0],
            Some(Value::Text(format!("a{}", " ".repeat(254))))
        );
        assert_eq!(
            execute(&format!("S <- {name}(\"x\", 256)"))
                .unwrap_err()
                .message,
            "String too long"
        );
        for width in [-1, 4097, i32::MAX] {
            assert_eq!(
                execute(&format!("Write: {name}(\"x\", {width})"))
                    .unwrap_err()
                    .message,
                "Invalid padding width"
            );
        }
    }
}

#[test]
fn padded_control_character_is_preserved() {
    for name in ["JOBBTOLTCH", "RFILLCH"] {
        let s = execute(&format!(
            "S <- {name}(\"a\", CHR(1), 5)\nWrite: LENGTH(S), ASC(S[5])"
        ))
        .unwrap();
        assert_eq!(s.output, "5 1\n");
    }
}
