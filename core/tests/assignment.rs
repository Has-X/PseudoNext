use pszkod_core::{Error, State, parse, run};
fn execute(hu: bool, body: &str, args: &[&str]) -> Result<State, Error> {
    let source = format!(
        "Type
ROW One dimensional Integer array[2]
Description     Identifier      Type            Nature
________________________________________________________
First           A               Integer         M
Second          B               Integer         M
Calls           N               Integer         M
Numbers         V               ROW             M
Key             C               Character       M
Special         K               Logical         M
Label           L               String          M

{body}
Description     Identifier      Type            Nature
________________________________________________________
Calls           X               Integer         I,O
NEXT(X)
X <- X + 1
return X + 40"
    );
    let source = if hu {
        source
            .replace(
                "Description     Identifier      Type            Nature",
                "Funkció         Azonosító       Típus           Jelleg",
            )
            .replace(
                "Type\nROW One dimensional Integer array",
                "Típus\nROW Egydimenziós Egész tömb",
            )
            .replace("Integer         ", "Egész           ")
            .replace("Character       ", "Karakter        ")
            .replace("Logical         ", "Logikai         ")
            .replace("String          ", "Sztring         ")
            .replace("Write:", "Ki:")
            .replace("Read:", "Be:")
            .replace("READCHAR", "JELBE")
            .replace("READKEY", "BILLBE")
    } else {
        source
    };
    let (bytes, _, bad) = encoding_rs::WINDOWS_1250.encode(&source);
    assert!(!bad);
    let mut s = State::default();
    let input = args.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    run(&parse(&bytes)?, &input, &mut s)?;
    Ok(s)
}
#[test]
fn one_evaluation_and_indexed_targets() {
    for hu in [false, true] {
        let result = execute(
            hu,
            "N <- 0\nA<-B<-V[1]<-V[2]<-NEXT(N)\nWrite: N,A,B,V[1],V[2]",
            &[],
        )
        .unwrap();
        assert_eq!(result.output, "1 41 41 41 41\n");
        assert_eq!(
            execute(hu, "A <- C <- 2", &[]).unwrap_err().message,
            "Assignment targets must have the same type"
        );
    }
}
#[test]
fn deterministic_keyboard() {
    for hu in [false, true] {
        let s=execute(hu,"C <- READCHAR(['Ő',ESC])\nWrite: C\nC <- READKEY(['y'],[F1],K)\nWrite: C = F1,K\nC <- READKEY(['y'],[F1],K)\nWrite: C,K\nRead: L\nWrite: L",&["z","Ő","F1","y","Árvíz"]).unwrap();
        assert_eq!(s.output, "Ő\ntrue true\ny false\nÁrvíz\n");
        assert_eq!(s.consumed, 5);
        assert_eq!(
            execute(hu, "C <- READCHAR(['x'])", &["y"])
                .unwrap_err()
                .message,
            "Missing input"
        );
    }
}
#[test]
fn repeatable_random_sequence() {
    for hu in [false, true] {
        let s=execute(hu,"RANDOMSEED(5)\nA <- RANDOM(6)\nB <- RANDOM(6)\nRANDOMSEED(5)\nWrite: A = RANDOM(6), B = RANDOM(6), A >= 0, A < 6, RANDOM(1)",&[]).unwrap();
        assert_eq!(s.output, "true true true true 0\n");
        assert_eq!(
            execute(hu, "Write: RANDOM(0)", &[]).unwrap_err().message,
            "Expected positive random bound"
        );
    }
}
