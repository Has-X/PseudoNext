use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn cli(lang: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_pszkod"));
    cmd.args(["--lang", lang]).stdin(Stdio::null());
    cmd
}

#[test]
fn check_needs_no_program_input_and_completion_uses_one_based_columns() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    for (lang, name, line, column, expected) in [
        ("hu", "osszeg.txt", "3", "36", "Egész\ttype\ttípus"),
        (
            "en",
            "parameters_en.txt",
            "9",
            "10",
            "POINTS\tvariable\tInteger",
        ),
    ] {
        let file = examples.join(name);
        let check = cli(lang).arg("--check").arg(&file).output().unwrap();
        assert!(
            check.status.success(),
            "{}",
            String::from_utf8_lossy(&check.stderr)
        );
        let result = cli(lang)
            .args(["--complete", line, column])
            .arg(file)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let text = String::from_utf8(result.stdout).unwrap();
        assert!(text.lines().any(|row| row == expected), "{lang}: {text:?}");
    }
}

// LSP framing counts UTF-8 bytes, while cursor offsets count UTF-16 code units.
fn session(lang: &str, messages: &[Value]) -> Vec<Value> {
    let mut child = cli(lang)
        .arg("--lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for message in messages {
        let body = message.to_string();
        write!(input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut rest = std::str::from_utf8(&output.stdout).unwrap();
    let mut replies = vec![];
    while !rest.is_empty() {
        let (header, bytes) = rest.split_once("\r\n\r\n").unwrap();
        let size = header
            .lines()
            .find_map(|s| s.strip_prefix("Content-Length:"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let (body, next) = bytes.split_at(size);
        replies.push(serde_json::from_str(body).unwrap());
        rest = next;
    }
    replies
}

#[test]
fn lsp_lifecycle_diagnostics_and_completion() {
    let uri = "file:///example.txt";
    for (lang, header, prefix, label, unknown) in [
        (
            "hu",
            "Funkció         Azonosító       Típus           Jelleg",
            "Ki: \"Ősz\", KEPT",
            "KEPTORLES",
            "Ismeretlen változó",
        ),
        (
            "en",
            "Description     Identifier      Type            Nature",
            "Write: \"Fall\", CLRS",
            "CLRSCR",
            "Unknown variable",
        ),
    ] {
        let source =
            format!("{header}\r\n________________________________________________________\r\n");
        let text = format!("{source}{prefix}");
        let correct = format!(
            "{source}{}",
            if lang == "hu" { "Ki: 1" } else { "Write: 1" }
        );
        let replies = session(
            lang,
            &[
                json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":null,"capabilities":{}}}),
                json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
                json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"pszkod","version":1,"text":text}}}),
                json!({"jsonrpc":"2.0","id":2,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":2,"character":prefix.encode_utf16().count()}}}),
                json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":correct}]}}),
                json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":uri}}}),
                json!({"jsonrpc":"2.0","id":3,"method":"shutdown","params":null}),
                json!({"jsonrpc":"2.0","method":"exit","params":null}),
            ],
        );
        let response = |id: i32| replies.iter().find(|r| r["id"] == id).unwrap();
        assert!(response(1)["result"]["capabilities"]["completionProvider"].is_object());
        let items = response(2)["result"].as_array().unwrap();
        assert!(
            items
                .iter()
                .any(|v| v["label"] == label && v["kind"].is_number() && v["detail"].is_string()),
            "{items:?}"
        );
        let diag: Vec<_> = replies
            .iter()
            .filter(|v| v["method"] == "textDocument/publishDiagnostics")
            .map(|v| {
                assert_eq!(v["params"]["uri"], uri);
                &v["params"]
            })
            .collect();
        assert_eq!(diag.len(), 3, "{replies:?}");
        assert_eq!(diag[0]["version"], 1);
        assert_eq!(diag[0]["diagnostics"][0]["range"]["start"]["line"], 2);
        assert!(
            diag[0]["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains(unknown),
            "{diag:?}"
        );
        assert_eq!(diag[1]["version"], 2);
        assert_eq!(diag[1]["diagnostics"], json!([]));
        assert!(diag[2].get("version").is_none());
        assert_eq!(diag[2]["diagnostics"], json!([]));
        assert_eq!(response(3).get("result"), Some(&Value::Null));
    }
}

const URI: &str = "file:///unsaved/%C5%90sz.txt";

fn example(name: &str, lang: &str) -> String {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../examples/{name}_{lang}.txt")),
    )
    .unwrap();
    encoding_rs::WINDOWS_1250
        .decode_without_bom_handling(&bytes)
        .0
        .into_owned()
}

fn run_text(text: &str) -> String {
    let (bytes, _, bad) = encoding_rs::WINDOWS_1250.encode(text);
    assert!(!bad);
    let program = pszkod_core::parse(&bytes).unwrap_or_else(|e| panic!("{e:?}\n{text}"));
    let mut state = pszkod_core::State::default();
    pszkod_core::run(&program, &[], &mut state).unwrap();
    state.output
}

// Apply the server's UTF-16 ranges as a client would. Each supported character
// occupies one UTF-16 code unit. Any split or reordered CRLF is observable.
fn apply(text: &str, edits: &Value) -> String {
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    let mut edits = edits.as_array().unwrap().clone();
    let pos = |e: &Value, key: &str| {
        let p = &e["range"][key];
        (
            p["line"].as_u64().unwrap() as usize,
            p["character"].as_u64().unwrap() as usize,
        )
    };
    edits.sort_by_key(|e| pos(e, "start"));
    let mut bound = (usize::MAX, 0);
    for e in edits.iter().rev() {
        let (row, start) = pos(e, "start");
        let (last, end) = pos(e, "end");
        assert_eq!(row, last);
        assert!(start <= end && (row, end) <= bound);
        bound = (row, start);
        let mut line: Vec<_> = lines[row].chars().collect();
        line.splice(start..end, e["newText"].as_str().unwrap().chars());
        lines[row] = line.into_iter().collect();
    }
    lines.join("\n")
}

fn editor(lang: &str, text: &str, requests: &[(&str, Value)]) -> Vec<Value> {
    let mut messages = vec![
        json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"capabilities":{"workspace":{"workspaceEdit":{"documentChanges":lang=="hu"}}}}}),
        json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":URI,"version":1,"languageId":"pszkod","text":""}}}),
        json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":URI,"version":7},"contentChanges":[{"text":text}]}}),
    ];
    for (n, (method, params)) in requests.iter().enumerate() {
        let mut params = params.clone();
        params["textDocument"] = json!({"uri":URI});
        let method = if method.contains('/') {
            method.to_string()
        } else {
            format!("textDocument/{method}")
        };
        messages.push(json!({"jsonrpc":"2.0","id":n+1,"method":method,"params":params}));
    }
    messages.push(json!({"jsonrpc":"2.0","id":requests.len()+1,"method":"shutdown"}));
    messages.push(json!({"jsonrpc":"2.0","method":"exit"}));
    let replies: Vec<_> = session(lang, &messages)
        .into_iter()
        .filter(|v| v.get("id").is_some())
        .collect();
    assert_eq!(replies.len(), requests.len() + 2);
    let caps = &replies[0]["result"]["capabilities"];
    for field in [
        "definitionProvider",
        "referencesProvider",
        "documentFormattingProvider",
    ] {
        assert_eq!(caps[field], true);
    }
    assert_eq!(caps["renameProvider"]["prepareProvider"], true);
    assert!(caps["signatureHelpProvider"]["triggerCharacters"].is_array());
    replies
}

fn rename_edits<'a>(response: &'a Value, lang: &str) -> &'a Value {
    let edit = &response["result"];
    if lang == "hu" {
        let doc = &edit["documentChanges"][0];
        assert_eq!(
            doc["textDocument"],
            json!({"uri":URI,"version":7}),
            "{response}"
        );
        &doc["edits"]
    } else {
        &edit["changes"][URI]
    }
}

#[test]
fn editor_resolves_calls_and_applies_fixed_column_rename() {
    for lang in ["hu", "en"] {
        let text = example("debug", lang);
        let name = if lang == "hu" { "ÉRTÉK" } else { "TOTAL" };
        let row = text.lines().nth(7).unwrap();
        let col = row.chars().count() - 4;
        let pos = json!({"line":7,"character":col});
        let r = editor(
            lang,
            &text,
            &[
                ("definition", json!({"position":pos})),
                (
                    "references",
                    json!({"position":pos,"context":{"includeDeclaration":false}}),
                ),
                (
                    "references",
                    json!({"position":pos,"context":{"includeDeclaration":true}}),
                ),
                ("prepareRename", json!({"position":pos})),
                ("rename", json!({"position":pos,"newName":name})),
                ("definition", json!({"position":{"line":5,"character":1}})),
                (
                    "rename",
                    json!({"position":{"line":16,"character":0},"newName":"DELTA"}),
                ),
                ("rename", json!({"position":pos,"newName":"BAD NAME"})),
                ("rename", json!({"position":pos,"newName":"😀"})),
                (
                    "rename",
                    json!({"position":{"line":5,"character":1},"newName":"ADD_BONUS"}),
                ),
            ],
        );
        assert_eq!(r[1]["result"]["uri"], URI, "{r:?}");
        assert_eq!(
            r[1]["result"]["range"]["start"],
            json!({"line":2,"character":16})
        );
        assert_eq!(r[2]["result"].as_array().unwrap().len(), 5);
        assert_eq!(r[3]["result"].as_array().unwrap().len(), 6);
        assert_eq!(r[4]["result"]["placeholder"], "SCORE");
        assert_eq!(
            r[4]["result"]["range"]["start"],
            json!({"line":7,"character":col-1})
        );
        let renamed = apply(&text, rename_edits(&r[5], lang));
        assert_eq!(renamed.matches(name).count(), 6);
        assert_eq!(run_text(&renamed), run_text(&text));
        assert_eq!(
            r[6]["result"]["range"]["start"],
            json!({"line":14,"character":0})
        );
        for response in &r[7..=9] {
            assert!(response["error"]["message"].is_string(), "{response}");
        }
        let renamed = apply(&text, rename_edits(&r[10], lang));
        assert_eq!(renamed.matches("ADD_BONUS").count(), 2);
        assert_eq!(run_text(&renamed), run_text(&text));
    }
}

#[test]
fn editor_formatting_and_record_navigation_preserve_behavior() {
    for lang in ["hu", "en"] {
        let text = example("structures", lang).replace("I <- I + 1", "I<-I+1");
        let options = json!({"options":{"tabSize":4,"insertSpaces":true}});
        let pos = json!({"line":28,"character":5});
        let r = editor(
            lang,
            &text,
            &[
                ("formatting", options.clone()),
                ("definition", json!({"position":pos})),
                ("rename", json!({"position":pos,"newName":"HOME_SCORE"})),
            ],
        );
        let pretty = apply(&text, &r[1]["result"]);
        assert!(pretty.contains("\n        I <- I + 1\r\n"), "{pretty}");
        assert_eq!(pretty.matches("\r\n").count(), text.matches("\r\n").count());
        assert_eq!(run_text(&pretty), run_text(&text));
        let again = editor(lang, &pretty, &[("formatting", options)]);
        assert_eq!(again[1]["result"], json!([]));
        assert_eq!(r[2]["result"]["range"]["start"]["line"], 1, "{:?}", r[2]);
        let renamed = apply(&text, rename_edits(&r[3], lang));
        assert!(renamed.contains("S.HOME_SCORE"));
        assert_eq!(run_text(&renamed), run_text(&text));
    }
}

#[test]
fn signature_help_uses_nested_argument_positions_in_unfinished_buffers() {
    for lang in ["hu", "en"] {
        let text = example("parameters", lang);
        let prefix = "SCORE(ZONE, POINTS, ";
        let builtin = if lang == "hu" { "KIIRAS" } else { "PRINTXYMC" };
        let call = format!("{builtin}(COPY(\"Ő,sz\", 1, 2), P[1,2], ");
        let broken = format!("{text}\r\n{call}");
        let line = broken.lines().count() - 1;
        let r = editor(
            lang,
            &broken,
            &[
                (
                    "signatureHelp",
                    json!({"position":{"line":11,"character":prefix.len()}}),
                ),
                (
                    "signatureHelp",
                    json!({"position":{"line":line,"character":call.chars().count()}}),
                ),
                (
                    "signatureHelp",
                    json!({"position":{"line":7,"character":12}}),
                ),
            ],
        );
        for (i, name) in [(1, "SCORE"), (2, builtin)] {
            let result = &r[i]["result"];
            assert_eq!(result["activeParameter"], 2, "{result}");
            let sig = &result["signatures"][0];
            assert!(sig["label"].as_str().unwrap().starts_with(name));
            assert_eq!(sig["parameters"].as_array().unwrap().len(), 4);
        }
        assert!(
            r[1]["result"]["signatures"][0]["label"]
                .as_str()
                .unwrap()
                .contains("I,O")
        );
        assert!(r[3]["result"].is_null());
    }
}

#[test]
fn format_on_save_is_negotiated_and_ignores_closed_documents() {
    for lang in ["hu", "en"] {
        let text = example("debug", lang).replace("SCORE <- 10", "SCORE<-10");
        for enabled in [false, true] {
            let replies = session(
                lang,
                &[
                    json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{"textDocument":{"synchronization":{"willSaveWaitUntil":true}}},"initializationOptions":{"formatOnSave":enabled}}}),
                    json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
                    json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":URI,"version":1,"languageId":"pszkod","text":text}}}),
                    json!({"jsonrpc":"2.0","id":2,"method":"textDocument/willSaveWaitUntil","params":{"textDocument":{"uri":URI},"reason":1}}),
                    json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":URI}}}),
                    json!({"jsonrpc":"2.0","id":3,"method":"textDocument/willSaveWaitUntil","params":{"textDocument":{"uri":URI},"reason":1}}),
                    json!({"jsonrpc":"2.0","id":4,"method":"shutdown"}),
                    json!({"jsonrpc":"2.0","method":"exit"}),
                ],
            );
            let result = |id: i32| &replies.iter().find(|r| r["id"] == id).unwrap()["result"];
            if enabled {
                assert_eq!(
                    result(1)["capabilities"]["textDocumentSync"]["willSaveWaitUntil"],
                    true
                );
                assert_eq!(apply(&text, result(2)), example("debug", lang));
            } else {
                assert_eq!(result(2), &json!([]));
            }
            assert_eq!(result(3), &json!([]));
        }
    }
}

#[test]
#[ignore = "reads the original bilingual recursion samples"]
fn original_recursion_samples_survive_lsp_edits() {
    for lang in ["hu", "en"] {
        let file = support::samples().join(format!("bug11_recursive_for_{lang}.txt"));
        let bytes = std::fs::read(file).unwrap();
        let text = encoding_rs::WINDOWS_1250
            .decode_without_bom_handling(&bytes)
            .0;
        let pos = json!({"line":14,"character":5});
        let r = editor(
            lang,
            &text,
            &[
                ("definition", json!({"position":pos})),
                (
                    "references",
                    json!({"position":pos,"context":{"includeDeclaration":true}}),
                ),
                (
                    "rename",
                    json!({"position":pos,"newName":if lang=="hu"{"LÉPÉS"}else{"DESCEND"}}),
                ),
                (
                    "formatting",
                    json!({"options":{"tabSize":4,"insertSpaces":true}}),
                ),
                (
                    "signatureHelp",
                    json!({"position":{"line":14,"character":8}}),
                ),
            ],
        );
        assert_eq!(r[1]["result"]["range"]["start"]["line"], 10, "{r:?}");
        assert_eq!(r[2]["result"].as_array().unwrap().len(), 3);
        let renamed = apply(&text, rename_edits(&r[3], lang));
        assert_eq!(run_text(&renamed), run_text(&text));
        let formatted = apply(&text, &r[4]["result"]);
        assert!(formatted.contains("\n        REC("));
        assert_eq!(run_text(&formatted), run_text(&text));
        assert_eq!(r[5]["result"]["activeParameter"], 0);
    }
}

#[test]
fn stock_field_preview_matches_rename_from_declaration_and_usage() {
    for (lang, name) in [("hu", "DARABSZÁM"), ("en", "QUANTITY")] {
        let text = example("stock", lang);
        let declaration = json!({"line":6,"character":2});
        let usage = json!({"line":41,"character":10});
        let r = editor(
            lang,
            &text,
            &[
                ("prepareRename", json!({"position":usage})),
                ("definition", json!({"position":usage})),
                (
                    "references",
                    json!({"position":declaration,"context":{"includeDeclaration":false}}),
                ),
                (
                    "references",
                    json!({"position":usage,"context":{"includeDeclaration":true}}),
                ),
                ("rename", json!({"position":declaration,"newName":name})),
                ("rename", json!({"position":usage,"newName":name})),
                ("rename", json!({"position":usage,"newName":"PRICE"})),
            ],
        );
        assert_eq!(r[1]["result"]["placeholder"], "QTY", "{r:?}");
        assert_eq!(r[2]["result"]["range"]["start"], declaration);
        let preview = r[4]["result"].as_array().unwrap();
        assert_eq!(preview.len(), 4);
        assert_eq!(preview[0], r[2]["result"]);
        assert_eq!(preview[1..], r[3]["result"].as_array().unwrap()[..]);
        let edits = rename_edits(&r[5], lang);
        assert_eq!(edits, rename_edits(&r[6], lang));
        assert_eq!(edits.as_array().unwrap().len(), preview.len());
        for (reference, edit) in preview.iter().zip(edits.as_array().unwrap()) {
            assert_eq!(reference["uri"], URI);
            assert_eq!(reference["range"], edit["range"]);
        }
        let renamed = apply(&text, edits);
        assert_eq!(renamed, text.replace("QTY", name));
        assert_eq!(run_text(&renamed), run_text(&text));
        assert!(r[7]["error"]["message"].is_string(), "{:?}", r[7]);
        assert!(r[7].get("result").is_none());
    }
}

#[test]
fn stock_rename_excludes_identical_record_layout_comments_and_strings() {
    for lang in ["hu", "en"] {
        let stock = example("stock", lang);
        let layout = &stock[stock.find("ITEM ").unwrap()..stock.find("INVENTORY ").unwrap()];
        let extra = layout.replacen("ITEM ", "OTHER ", 1);
        let text = stock
            .replacen("INVENTORY ", &format!("{extra}INVENTORY "), 1)
            .replacen("LIST[1].NAME", "Copy            BACKUP          OTHER           M\r\n\r\nBACKUP.QTY <- 3\r\nLIST[1].NAME",1)
            .replace("LIST[1].QTY <- 3", "LIST[1].QTY <- BACKUP.QTY /* P.QTY */")
            .replace("P.QTY * P.PRICE","P.QTY * P.PRICE + P.QTY - P.QTY")
            .replace("LIST[2].NAME <- \"Toll\"", "LIST[2].NAME <- \"P.QTY\"")
            .replace("LIST[2].NAME <- \"Pen\"", "LIST[2].NAME <- \"P.QTY\"");
        let pos = json!({"line":6,"character":3});
        let r = editor(
            lang,
            &text,
            &[("rename", json!({"position":pos,"newName":"UNITS"}))],
        );
        let renamed = apply(&text, rename_edits(&r[1], lang));
        assert_eq!(renamed.matches("UNITS").count(), 6);
        assert_eq!(renamed.matches("BACKUP.QTY").count(), 2);
        assert!(renamed.contains(&extra));
        assert!(renamed.contains("/* P.QTY */"));
        assert!(renamed.contains("\"P.QTY\""));
        assert_eq!(run_text(&renamed), run_text(&text));
    }
}

#[test]
fn signature_plan_is_versioned_and_updates_both_callers_without_mutating_the_buffer() {
    for lang in ["hu", "en"] {
        let source = example("parameters", lang).replace("\r\n", "\n");
        let lines: Vec<_> = source.lines().collect();
        let method = "pszkod/changeSignature";
        let mut declaration = lines[18..27].join("\n");
        declaration.push_str("\nSCORE(T, Z, M)");
        let params = json!({"name":"SCORE","header":18,"code":27,"end":lines.len(),"version":7,
            "body":lines[28..].join("\n"),"declaration":declaration,
            "parameters":[{"index":2},{"index":0},{"index":3}]});
        let mut stale = params.clone();
        stale["version"] = json!(6);
        let mut invalid = params.clone();
        invalid["parameters"][0] = json!({"index":null,"argument":"42"});
        let replies = editor(
            lang,
            &source,
            &[
                (method, stale),
                (method, invalid),
                (method, params),
                (
                    "references",
                    json!({"position":{"line":27,"character":1},"context":{"includeDeclaration":false}}),
                ),
            ],
        );
        assert!(replies[1]["error"].is_object());
        assert!(replies[2]["error"].is_object());
        let plan = &replies[3]["result"];
        assert_eq!(plan["calls"], json!([11, 14]), "{replies:?}");
        assert_eq!(
            plan["text"],
            source
                .replace("SCORE(Z, P, T, M)", "SCORE(T, Z, M)")
                .replace(
                    "SCORE(ZONE, POINTS, TOTAL, MARK)",
                    "SCORE(TOTAL, ZONE, MARK)"
                )
        );
        assert_eq!(replies[4]["result"].as_array().unwrap().len(), 2);
    }
}

mod support;
