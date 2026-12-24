use pszkod_core::{Error, State, parse, run};

fn execute(hu: bool, body: &str) -> Result<String, Error> {
    let (desc, id, ty, nature, integer) = if hu {
        ("Funkció", "Azonosító", "Típus", "Jelleg", "Egész")
    } else {
        ("Description", "Identifier", "Type", "Nature", "Integer")
    };
    let code = if hu {
        body.replace("Write:", "Ki:")
            .replace("true", "igaz")
            .replace("false", "hamis")
    } else {
        body.to_owned()
    };
    let text = format!(
        "{desc:16}{id:16}{ty:16}{nature}\r\n________________________________________________________\r\nCounter         I               {integer:16}M\r\n{}\r\n",
        code.replace('\n', "\r\n")
    );
    let (bytes, _, errors) = encoding_rs::WINDOWS_1250.encode(&text);
    assert!(!errors);
    let mut state = State::default();
    run(&parse(&bytes)?, &[], &mut state)?;
    Ok(state.output)
}

#[test]
fn nested_else_binds_by_indentation_in_both_languages() {
    let source = "for I <- 1, 4
  if I = 1
    if false
      Write: 0
    else
      Write: 1
  else if I = 2
    Write: 2
  else if I = 3
    Write: 3
  else
    Write: 4
if true
  Write: 5
else if 1 DIV 0 = 0
  Write: 0";
    for hu in [true, false] {
        assert_eq!(execute(hu, source).unwrap(), "1\n2\n3\n4\n5\n");
    }
}

#[test]
fn while_and_do_while_have_distinct_entry_conditions() {
    let source = "I <- 0
while false
  Write: 99
do
  I <- I + 1
while false
Write: I
while I < 3
  I <- I + 1
  Write: I
do
  I <- I - 1
  Write: I
while I > 0";
    for hu in [true, false] {
        assert_eq!(execute(hu, source).unwrap(), "1\n2\n3\n2\n1\n0\n");
    }
}

#[test]
fn control_errors_preserve_source_positions() {
    for hu in [true, false] {
        for (src, line, col, reason) in [
            ("else\n  Write: 1", 4, 1, "Unexpected else"),
            (
                "if true\n  Write: 1\nelse\n  Write: 2\nelse",
                8,
                1,
                "Unexpected else",
            ),
            ("while true", 4, 1, "Missing indented loop body"),
            ("while 1\n  Write: 1", 4, 7, "Expected logical condition"),
            ("do\n  Write: 1", 4, 1, "Expected while after do"),
            (
                "do\n  Write: 1\nwhile 1",
                6,
                7,
                "Expected logical condition",
            ),
            (
                "if false\n  Write: 1\nelse if 0\n  Write: 2",
                6,
                9,
                "Expected logical condition",
            ),
        ] {
            let e = execute(hu, src).unwrap_err();
            assert_eq!((e.line, e.column, e.message), (line, col, reason), "{src}");
        }
    }
}
