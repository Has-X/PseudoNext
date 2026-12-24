use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(8);

// Keep framing reads off the test thread, so a missing response fails instead
// of waiting forever on an interactive adapter's stdout.
fn read_packet(reader: &mut BufReader<ChildStdout>) -> Option<Value> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap() == 0 {
            return None;
        }
        if line == "\r\n" {
            break;
        }
        let (key, value) = line.split_once(':').expect("invalid DAP header");
        if key.eq_ignore_ascii_case("Content-Length") {
            length = Some(value.trim().parse::<usize>().unwrap());
        }
    }
    let mut bytes = vec![0; length.expect("missing Content-Length")];
    reader.read_exact(&mut bytes).unwrap();
    Some(serde_json::from_slice(&bytes).unwrap())
}

struct Adapter {
    child: Child,
    packets: Receiver<Value>,
    pending: Vec<Value>,
    seq: u64,
}

impl Drop for Adapter {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Adapter {
    fn start(lang: &str) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_pszkod"))
            .args(["--lang", lang, "--dap"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let (tx, packets) = mpsc::channel();
        thread::spawn(move || {
            while let Some(packet) = read_packet(&mut reader) {
                if tx.send(packet).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            packets,
            pending: vec![],
            seq: 0,
        }
    }

    fn wait_for(&mut self, label: &str, matches: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + TIMEOUT;
        loop {
            if let Some(i) = self.pending.iter().position(&matches) {
                return self.pending.remove(i);
            }
            let remaining = end.saturating_duration_since(Instant::now());
            let packet = self
                .packets
                .recv_timeout(remaining)
                .unwrap_or_else(|e| panic!("{label}: {e}; pending packets: {:?}", self.pending));
            self.pending.push(packet);
        }
    }

    fn exchange(&mut self, command: &str, arguments: Value) -> Value {
        self.seq += 1;
        let seq = self.seq;
        let payload = json!({
            "seq":seq, "type":"request", "command":command, "arguments":arguments
        })
        .to_string();
        let input = self.child.stdin.as_mut().unwrap();
        write!(input, "Content-Length: {}\r\n\r\n{payload}", payload.len()).unwrap();
        input.flush().unwrap();
        let response = self.wait_for(command, |v| {
            v["type"] == "response" && v["request_seq"] == seq
        });
        assert_eq!(response["command"], command);
        response
    }

    fn request(&mut self, command: &str, arguments: Value) -> Value {
        let response = self.exchange(command, arguments);
        assert_eq!(response["success"], true, "{response}");
        response["body"].clone()
    }

    fn event(&mut self, name: &str) -> Value {
        let event = self.wait_for(name, |v| v["type"] == "event" && v["event"] == name);
        event["body"].clone()
    }

    fn stopped(&mut self, reason: &str, lines: &[u64]) -> u64 {
        let stop = self.event("stopped");
        assert_eq!(stop["threadId"], 1);
        assert_eq!(stop["reason"], reason);
        let trace = self.request("stackTrace", json!({"threadId":1}));
        let frames = trace["stackFrames"].as_array().unwrap();
        assert_eq!(frames.len(), lines.len(), "{trace}");
        for (frame, line) in frames.iter().zip(lines) {
            assert_eq!(frame["line"], *line, "{frame}");
        }
        frames[0]["id"].as_u64().unwrap()
    }

    fn variable(&mut self, frame: u64, name: &str, expected: &str) {
        let scopes = self.request("scopes", json!({"frameId":frame}));
        for scope in scopes["scopes"].as_array().unwrap() {
            let reference = scope["variablesReference"].as_u64().unwrap();
            assert!(reference > 0);
            let vars = self.request("variables", json!({"variablesReference":reference}));
            if let Some(var) = vars["variables"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["name"] == name)
            {
                assert_eq!(var["value"], expected, "{var}");
                return;
            }
        }
        panic!("missing {name} in frame {frame}");
    }

    fn watch(&mut self, frame: u64, expected: &str) {
        let result = self.request(
            "evaluate",
            json!({
                "frameId":frame,"expression":"SCORE","context":"watch"
            }),
        );
        assert_eq!(result["result"], expected, "{result}");
    }

    fn disconnect(mut self) {
        self.request("disconnect", json!({}));
        self.child.stdin.take();
        let end = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success(), "{status}");
                break;
            }
            assert!(
                Instant::now() < end,
                "adapter did not exit after disconnect"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
}

fn debug_example(lang: &str, expected: &str) {
    let filename = format!("debug_{lang}.txt");
    let program = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("examples")
        .join(&filename);
    let mut dap = Adapter::start(lang);
    dap.request(
        "initialize",
        json!({
            "adapterID":"pszkod","linesStartAt1":true,"columnsStartAt1":true,"pathFormat":"path"
        }),
    );
    dap.request(
        "launch",
        json!({"program":program,"args":[],"stopOnEntry":true}),
    );
    dap.event("initialized");
    let bp = dap.request(
        "setBreakpoints",
        json!({
            "source":{"path":program,"name":filename},"breakpoints":[{"line":8},{"line":999}]
        }),
    );
    assert_eq!(bp["breakpoints"][0]["verified"], true, "{bp}");
    assert_eq!(bp["breakpoints"][1]["verified"], false, "{bp}");
    dap.request("configurationDone", json!({}));
    dap.stopped("entry", &[5]);
    let threads = dap.request("threads", json!({}));
    assert_eq!(threads["threads"][0]["id"], 1);

    dap.request("next", json!({"threadId":1}));
    let main = dap.stopped("step", &[6]);
    dap.variable(main, "SCORE", "10");
    dap.watch(main, "10");
    dap.evaluate(main, "SCORE + 1", "11");
    dap.evaluate(main, "2 * (SCORE - 3)", "14");

    dap.request("stepIn", json!({"threadId":1}));
    let bonus = dap.stopped("step", &[16, 6]);
    dap.variable(bonus, "N", "10");
    dap.request("next", json!({"threadId":1}));
    let bonus = dap.stopped("step", &[17, 6]);
    dap.variable(bonus, "DELTA", "5");

    dap.request("stepOut", json!({"threadId":1}));
    let main = dap.stopped("step", &[7]);
    dap.variable(main, "SCORE", "15");
    dap.watch(main, "15");

    dap.request("continue", json!({"threadId":1}));
    let main = dap.stopped("breakpoint", &[8]);
    dap.variable(main, "SCORE", "16");
    dap.watch(main, "16");
    dap.request("continue", json!({"threadId":1}));
    let output = dap.wait_for("stdout", |v| {
        v["type"] == "event" && v["event"] == "output" && v["body"]["category"] == "stdout"
    });
    assert_eq!(output["body"]["output"], expected);
    assert_eq!(dap.event("exited")["exitCode"], 0);
    dap.event("terminated");
    dap.disconnect();
}

#[test]
fn hungarian_debug_session() {
    debug_example("hu", "Összesen 16\n");
}

#[test]
fn english_debug_session() {
    debug_example("en", "Total 16\n");
}

fn example(file: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("examples")
        .join(file)
}
#[test]
fn replace_breakpoints_and_step_over_call() {
    let mut d = Adapter::start("en");
    let file = example("debug_en.txt");
    d.request(
        "initialize",
        json!({"adapterID":"pszkod","linesStartAt1":false,"columnsStartAt1":false}),
    );
    d.request("launch", json!({"program":file}));
    d.event("initialized");
    let source = json!({"path":file});
    let locations = d.request(
        "breakpointLocations",
        json!({"source":source,"line":0,"endLine":5}),
    );
    assert_eq!(locations["breakpoints"], json!([{"line":4},{"line":5}]));
    let points = d.request(
        "setBreakpoints",
        json!({"source":source,"breakpoints":[{"line":2},{"line":5},{"line":15}]}),
    );
    assert_eq!(points["breakpoints"][0]["verified"], false);
    d.request("configurationDone", json!({}));
    let caller = d.stopped("breakpoint", &[5]);
    d.watch(caller, "10");
    d.request("setBreakpoints", json!({"source":source,"breakpoints":[]}));
    d.request("next", json!({"threadId":1}));
    let after = d.stopped("step", &[6]);
    assert_ne!(after, caller);
    assert_eq!(
        d.exchange("scopes", json!({"frameId":caller}))["success"],
        false
    );
    d.watch(after, "15");
    d.request("terminate", json!({}));
    d.event("terminated");
    d.disconnect();
}

#[test]
fn repeated_breakpoint_and_structured_watches() {
    for lang in ["hu", "en"] {
        let mut d = Adapter::start(lang);
        let file = example(&format!("structures_{lang}.txt"));
        d.request("initialize", json!({"adapterID":"pszkod"}));
        d.request("launch", json!({"program":file}));
        d.event("initialized");
        d.request(
            "setBreakpoints",
            json!({"source":{"path":file},"breakpoints":[{"line":31}]}),
        );
        d.request("configurationDone", json!({}));
        for (total, round) in [("3", "3"), ("4", "1"), ("6", "2")] {
            let frame = d.stopped("breakpoint", &[31]);
            for (expr, value) in [("T[1]", total), ("S.RED", total), ("P[1,J]", round)] {
                let v = d.request(
                    "evaluate",
                    json!({"expression":expr,"frameId":frame,"context":"watch"}),
                );
                assert_eq!(v["result"], value);
            }
            d.request("continue", json!({"threadId":1}));
        }
        assert_eq!(d.event("exited")["exitCode"], 0);
        d.event("terminated");
        d.disconnect();
    }
}

#[test]
fn input_and_errors_stay_inside_dap_frames() {
    for (input, code, category, expected) in [
        (vec!["5"], 0, "stdout", "15\n"),
        (vec![], 1, "stderr", "Hiányzó bemenet"),
    ] {
        let mut d = Adapter::start("hu");
        d.request("initialize", json!({"adapterID":"pszkod"}));
        d.request(
            "launch",
            json!({"program":example("osszeg.txt"),"args":input}),
        );
        d.event("initialized");
        d.request("configurationDone", json!({}));
        let out = d.event("output");
        assert_eq!(out["category"], category);
        assert!(out["output"].as_str().unwrap().contains(expected), "{out}");
        assert_eq!(d.event("exited")["exitCode"], code);
        d.event("terminated");
        d.disconnect();
    }
}

impl Adapter {
    fn launch_with_conditions(lang: &str, sample: &str, points: Value) -> (Self, Value) {
        let mut d = Self::start(lang);
        let file = example(&format!("{sample}_{lang}.txt"));
        let caps = d.request("initialize", json!({"adapterID":"pszkod"}));
        for cap in [
            "supportsConditionalBreakpoints",
            "supportsSetVariable",
            "supportsSetExpression",
        ] {
            assert_eq!(caps[cap], true, "missing {cap}: {caps}");
        }
        d.request("launch", json!({"program":file,"stopOnEntry":false}));
        d.event("initialized");
        let body = d.request(
            "setBreakpoints",
            json!({"source":{"path":file},"breakpoints":points}),
        );
        d.request("configurationDone", json!({}));
        (d, body["breakpoints"].clone())
    }

    fn evaluate(&mut self, frame: u64, expr: &str, expected: &str) {
        let reply = self.request(
            "evaluate",
            json!({"frameId":frame,"expression":expr,"context":"watch"}),
        );
        assert_eq!(reply["result"], expected, "{expr}: {reply}");
    }

    fn rejects(&mut self, command: &str, args: Value) {
        let reply = self.exchange(command, args);
        assert_eq!(reply["success"], false, "{reply}");
        assert!(
            reply["message"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty()),
            "{reply}"
        );
    }

    fn locals(&mut self, frame: u64) -> u64 {
        let scopes = self.request("scopes", json!({"frameId":frame}));
        scopes["scopes"][0]["variablesReference"].as_u64().unwrap()
    }

    fn child(&mut self, parent: u64, name: &str) -> Value {
        let body = self.request("variables", json!({"variablesReference":parent}));
        body["variables"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == name)
            .unwrap_or_else(|| panic!("missing {name}: {body}"))
            .clone()
    }

    fn finish_with_output(mut self, expected: &str) {
        self.request("continue", json!({"threadId":1}));
        assert_eq!(self.event("exited")["exitCode"], 0);
        self.event("terminated");
        // wait_for queues events that arrive between a request and its response.
        let mut stdout = String::new();
        for packet in &self.pending {
            if packet["event"] == "output" && packet["body"]["category"] == "stdout" {
                stdout.push_str(packet["body"]["output"].as_str().unwrap());
            }
        }
        assert_eq!(stdout, expected);
        self.disconnect();
    }
}

#[test]
fn conditional_loop_mutates_record_and_matrix() {
    for lang in ["hu", "en"] {
        let (mut d, points) = Adapter::launch_with_conditions(
            lang,
            "structures",
            json!([{"line":31,"condition":"J >= 2"}]),
        );
        assert_eq!(points[0]["verified"], true, "{points}");
        let frame = d.stopped("breakpoint", &[31]);
        d.evaluate(frame, "J", "2");
        d.evaluate(frame, "T[1] + P[2,J] * 2", "8");
        let locals = d.locals(frame);
        let record = d.child(locals, "S")["variablesReference"].as_u64().unwrap();
        assert_eq!(d.child(record, "RED")["value"], "4");
        let edited = d.request(
            "setVariable",
            json!({"variablesReference":record,"name":"RED","value":"9"}),
        );
        assert_eq!(edited["value"], "9");
        d.evaluate(frame, "S.RED - S.BLUE", "5");
        d.rejects(
            "setExpression",
            json!({"frameId":frame,"expression":"P[2,4]","value":"17"}),
        );
        d.evaluate(frame, "P[2,3]", "4");
        let changed = d.request(
            "setExpression",
            json!({"frameId":frame,"expression":"P[2,3]","value":"1"}),
        );
        assert_eq!(changed["value"], "1");
        d.evaluate(frame, "P[2,3]", "1");

        d.request("continue", json!({"threadId":1}));
        let third = d.stopped("breakpoint", &[31]);
        d.evaluate(third, "J", "3");
        d.evaluate(third, "S.RED + S.BLUE", "11");
        // S.RED is recomputed each round, whereas the edited matrix cell persists.
        let lead = if lang == "hu" {
            "Piros vezet"
        } else {
            "Red leads"
        };
        d.finish_with_output(&format!("1 3 2\n{lead}\n2 9 4\n{lead}\n3 6 5\n{lead}\n"));
    }
}

#[test]
fn alias_edits_are_live_and_bad_changes_are_atomic() {
    for lang in ["hu", "en"] {
        let (mut d, points) = Adapter::launch_with_conditions(
            lang,
            "debug",
            json!([{"line":17,"condition":"N = 2 * DELTA"}]),
        );
        assert_eq!(points[0]["verified"], true, "{points}");
        let bonus = d.stopped("breakpoint", &[17, 6]);
        let stack = d.request("stackTrace", json!({"threadId":1}));
        let caller = stack["stackFrames"][1]["id"].as_u64().unwrap();
        let locals = d.locals(bonus);
        d.evaluate(bonus, "N + DELTA", "15");
        d.evaluate(caller, "SCORE", "10");
        for expr in ["RANDOM(2)", "BONUS(SCORE)", "SCORE <- 50", "1 DIV 0"] {
            d.rejects(
                "evaluate",
                json!({"frameId":caller,"expression":expr,"context":"watch"}),
            );
        }
        d.rejects(
            "setVariable",
            json!({"variablesReference":locals,"name":"N","value":"\"oops\""}),
        );
        d.rejects(
            "setExpression",
            json!({"frameId":bonus,"expression":"DELTA","value":"1 DIV 0"}),
        );
        d.evaluate(bonus, "N", "10");
        d.evaluate(bonus, "DELTA", "5");
        d.evaluate(caller, "SCORE", "10");
        let edit = d.request(
            "setVariable",
            json!({"variablesReference":locals,"name":"N","value":"20"}),
        );
        assert_eq!(edit["value"], "20");
        d.evaluate(bonus, "N", "20");
        d.evaluate(caller, "SCORE", "20");
        let change = d.request(
            "setExpression",
            json!({"frameId":bonus,"expression":"DELTA","value":"3"}),
        );
        assert_eq!(change["value"], "3");
        d.variable(bonus, "DELTA", "3");
        d.evaluate(bonus, "N + DELTA", "23");
        d.finish_with_output(if lang == "hu" {
            "Összesen 24\n"
        } else {
            "Total 24\n"
        });
    }
}

#[test]
fn malformed_conditions_fail_verification_and_evaluation_errors_pause() {
    for lang in ["hu", "en"] {
        let (mut d, points) = Adapter::launch_with_conditions(
            lang,
            "debug",
            json!([
                {"line":5,"condition":"SCORE +"},
                {"line":6,"condition":"1 DIV (SCORE - 10) = 0"},
                {"line":7,"condition":"SCORE + 1"},
                {"line":8,"condition":"UNKNOWN = 0"}
            ]),
        );
        for (i, verified) in [false, true, true, false].into_iter().enumerate() {
            assert_eq!(points[i]["verified"], verified, "{points}");
        }
        for (line, score) in [(6, "10"), (7, "15")] {
            if line == 7 {
                d.request("continue", json!({"threadId":1}));
            }
            let stop = d.event("stopped");
            assert_eq!(stop["reason"], "breakpoint", "{stop}");
            assert!(
                stop["description"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty()),
                "{stop}"
            );
            let stack = d.request("stackTrace", json!({"threadId":1}));
            let frame = &stack["stackFrames"][0];
            assert_eq!(frame["line"], line);
            d.evaluate(frame["id"].as_u64().unwrap(), "SCORE", score);
        }
        d.finish_with_output(if lang == "hu" {
            "Összesen 16\n"
        } else {
            "Total 16\n"
        });
    }
}

#[test]
fn same_line_conditions_and_live_replacement() {
    for lang in ["hu", "en"] {
        let mut d = Adapter::start(lang);
        let file = example(&format!("structures_{lang}.txt"));
        d.request(
            "initialize",
            json!({"adapterID":"pszkod","supportsInvalidatedEvent":true}),
        );
        d.request("launch", json!({"program":file}));
        d.event("initialized");
        let cond = if lang == "hu" {
            "(J = 2) AND igaz"
        } else {
            "(J = 2) AND true"
        };
        let points=d.request("setBreakpoints",json!({"source":{"path":file},"breakpoints":[
            {"line":31,"condition":"J > 9"},{"line":31,"condition":cond},{"line":31,"condition":"JELBE(['X']) = 'X'"}]}));
        assert_eq!(points["breakpoints"][2]["verified"], false);
        d.request("configurationDone", json!({}));
        let stop = d.event("stopped");
        assert_eq!(
            stop["hitBreakpointIds"],
            json!([points["breakpoints"][1]["id"]])
        );
        let trace = d.request("stackTrace", json!({"threadId":1}));
        let frame = trace["stackFrames"][0]["id"].as_u64().unwrap();
        d.evaluate(frame, "SQR(J) + T[1]", "8");
        let watch = if lang == "hu" { "TIPUS(J)" } else { "TYPE(J)" };
        d.evaluate(
            frame,
            watch,
            if lang == "hu" {
                "\"Egész\""
            } else {
                "\"Integer\""
            },
        );
        d.request(
            "setExpression",
            json!({"frameId":frame,"expression":"T[1]","value":"T[1] + 1"}),
        );
        assert_eq!(d.event("invalidated")["areas"], json!(["variables"]));
        d.request(
            "setBreakpoints",
            json!({"source":{"path":file},"breakpoints":[{"line":31,"condition":"S.RED = 7"}]}),
        );
        d.request("continue", json!({"threadId":1}));
        let frame = d.stopped("breakpoint", &[31]);
        d.evaluate(frame, "J", "3");
        d.evaluate(frame, "S.RED", "7");
        d.disconnect();
    }
}

#[test]
#[ignore = "requires both external recursive PszKodIDE samples"]
fn recursive_conditions_and_edits_are_frame_local() {
    for lang in ["hu", "en"] {
        let file = support::samples().join(format!("bug11_recursive_for_{lang}.txt"));
        let mut d = Adapter::start(lang);
        d.request("initialize", json!({"adapterID":"pszkod"}));
        d.request("launch", json!({"program":file}));
        d.event("initialized");
        d.request("setBreakpoints",json!({"source":{"path":file},"breakpoints":[{"line":13,"condition":"(N = 1) AND (I = 1)"}]}));
        d.request("configurationDone", json!({}));
        let inner = d.stopped("breakpoint", &[13, 15, 15, 4]);
        let trace = d.request("stackTrace", json!({"threadId":1}));
        let ids = |n: usize| trace["stackFrames"][n]["id"].as_u64().unwrap();
        for level in [1, 2] {
            let frame = ids(level);
            d.evaluate(frame, "I", "1");
            d.request(
                "setExpression",
                json!({"frameId":frame,"expression":"I","value":"N"}),
            );
        }
        d.evaluate(inner, "I", "1");
        d.evaluate(ids(1), "I", "2");
        d.evaluate(ids(2), "I", "3");
        d.finish_with_output("3 1\n2 1\n1 1\n");
    }
}

#[test]
fn logpoints_and_filtered_counts_preserve_program_output() {
    for lang in ["hu", "en"] {
        let file = example(&format!("structures_{lang}.txt"));
        let mut d = Adapter::start(lang);
        let caps = d.request(
            "initialize",
            json!({"adapterID":"pszkod","linesStartAt1":false}),
        );
        for flag in ["supportsLogPoints", "supportsHitConditionalBreakpoints"] {
            assert_eq!(caps[flag], true);
        }
        d.request("launch", json!({"program":file}));
        d.event("initialized");
        let label = if lang == "hu" { "Kör" } else { "Round" };
        let log =
            json!({"line":30,"logMessage":format!("{label} {{J}} {{{{S}}}} = {{S.RED + S.BLUE}}")});
        let count = json!({"line":30,"condition":"J >= 2","hitCondition":"2"});
        let first=d.request("setBreakpoints",json!({"source":{"path":file},"breakpoints":[log,count,{"line":30,"hitCondition":"%2"}]}));
        assert!(
            first["breakpoints"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v["verified"] == true)
        );
        d.request("configurationDone", json!({}));
        let stop = d.event("stopped");
        assert_eq!(
            stop["hitBreakpointIds"],
            json!([first["breakpoints"][2]["id"]])
        );
        let trace = d.request("stackTrace", json!({"threadId":1}));
        d.evaluate(trace["stackFrames"][0]["id"].as_u64().unwrap(), "J", "2");
        // Removing the other point must retain the first matching visit.
        let second = d.request(
            "setBreakpoints",
            json!({"source":{"path":file},"breakpoints":[count,log]}),
        );
        assert_eq!(
            first["breakpoints"][1]["id"],
            second["breakpoints"][0]["id"]
        );
        d.request("continue", json!({"threadId":1}));
        let stop = d.event("stopped");
        assert_eq!(
            stop["hitBreakpointIds"],
            json!([first["breakpoints"][1]["id"]])
        );
        for total in [5, 8, 14] {
            let event = d.wait_for("log", |v| {
                v["event"] == "output" && v["body"]["category"] == "console"
            });
            let body = &event["body"];
            assert_eq!(body["line"], 30);
            let j = match total {
                5 => 1,
                8 => 2,
                _ => 3,
            };
            assert_eq!(body["output"], format!("{label} {j} {{S}} = {total}\n"));
        }
        d.finish_with_output(if lang == "hu" {
            "1 3 2\nPiros vezet\n2 4 4\nDöntetlen\n3 6 8\nKék vezet\n"
        } else {
            "1 3 2\nRed leads\n2 4 4\nTie\n3 6 8\nBlue leads\n"
        });
    }
}

#[test]
fn broken_logs_are_diagnostic_only() {
    for lang in ["hu", "en"] {
        let (mut d, points) = Adapter::launch_with_conditions(
            lang,
            "debug",
            json!([
                {"line":6,"hitCondition":"%0"},
                {"line":6,"logMessage":"{}"},
                {"line":6,"logMessage":"{RANDOM(3)}"},
                {"line":6,"logMessage":"{UNKNOWN}"},
                {"line":6,"logMessage":"{SCORE"},
                {"line":6,"logMessage":"}"},
                {"line":6,"logMessage":"{1 DIV 0} / {SCORE}"},
                {"line":7,"condition":"1 DIV 0 = 0","logMessage":"ignored"},
                {"line":8,"logMessage":"{LENGTH(\"}\")} {SCORE /* } */ + 1}"}
            ]),
        );
        for (i, p) in points.as_array().unwrap().iter().enumerate() {
            assert_eq!(p["verified"], i >= 6, "{p}");
        }
        let mut logs = vec![];
        loop {
            let msg = d.wait_for("event", |v| v["type"] == "event");
            match msg["event"].as_str().unwrap() {
                "output" if msg["body"]["category"] == "console" => {
                    logs.push(msg["body"]["output"].as_str().unwrap().to_string())
                }
                "stopped" => panic!("logpoint stopped execution: {msg}"),
                "exited" => {
                    assert_eq!(msg["body"]["exitCode"], 0);
                    break;
                }
                _ => (),
            }
        }
        assert_eq!(logs.len(), 3);
        assert!(logs[0].ends_with(" / 10\n"));
        assert!(logs[1].contains(if lang == "hu" {
            "Hibás töréspontfeltétel"
        } else {
            "Breakpoint condition error"
        }));
        assert_eq!(logs[2], "1 17\n");
        d.event("terminated");
        d.disconnect();
    }
}

#[test]
#[ignore = "requires both external recursive PszKodIDE samples"]
fn recursive_log_reads_current_frame_and_counts_across_calls() {
    for lang in ["hu", "en"] {
        let file = support::samples().join(format!("bug11_recursive_for_{lang}.txt"));
        let mut d = Adapter::start(lang);
        d.request("initialize", json!({"adapterID":"pszkod"}));
        d.request("launch", json!({"program":file}));
        d.event("initialized");
        d.request(
            "setBreakpoints",
            json!({"source":{"path":file},"breakpoints":[
                {"line":13,"condition":"N = 2","hitCondition":"%2","logMessage":"{N}/{I}"},
                {"line":13,"hitCondition":"6"}
            ]}),
        );
        d.request("configurationDone", json!({}));
        let f = d.stopped("breakpoint", &[13, 4]);
        d.evaluate(f, "N", "3");
        d.evaluate(f, "I", "2");
        d.request("continue", json!({"threadId":1}));
        assert_eq!(d.event("exited")["exitCode"], 0);
        let logs: Vec<_> = d
            .pending
            .iter()
            .filter(|v| v["body"]["category"] == "console")
            .map(|v| v["body"]["output"].as_str().unwrap())
            .collect();
        assert_eq!(logs, ["2/2\n"; 3]);
        d.event("terminated");
        d.disconnect();
    }
}

fn interactive_session(lang: &str, sample: &str, args: &[&str]) -> Adapter {
    let mut dap = Adapter::start(lang);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("examples")
        .join(format!("{sample}_{lang}.txt"));
    dap.request("initialize", json!({"adapterID":"pszkod"}));
    dap.request(
        "launch",
        json!({"program":path,"interactive":true,"args":args,"stopOnEntry":true}),
    );
    dap.event("initialized");
    dap.request("configurationDone", json!({}));
    dap.stopped("entry", &[if sample == "screen" { 7 } else { 15 }]);
    dap.request("continue", json!({"threadId":1}));
    dap
}

#[test]
fn interactive_line_pause_step_and_stale_reply() {
    for lang in ["hu", "en"] {
        let mut d = interactive_session(lang, "inspect", &[]);
        let first = d.event("pszkodInput");
        assert_eq!(first["type"], "line");
        d.request("pause", json!({"threadId":1}));
        let frame = d.stopped("pause", &[17]);
        d.variable(frame, "LIMIT", "205");
        d.request("next", json!({"threadId":1}));
        let second = d.event("pszkodInput");
        assert_ne!(first["id"], second["id"]);
        assert_eq!(
            d.exchange("pszkodInput", json!({"id":first["id"],"value":"99"}))["success"],
            false
        );
        d.request("pszkodInput", json!({"id":second["id"],"value":"3"}));
        d.stopped("step", &[18]);
        d.request("continue", json!({"threadId":1}));
        d.event("output");
        assert_eq!(d.event("output")["output"], "48\n");
        d.event("terminated");
        d.disconnect();
    }
}

#[test]
fn interactive_screen_queued_key_and_cancellation() {
    for lang in ["hu", "en"] {
        let mut d = interactive_session(lang, "screen", &["SPACE"]);
        for key in ["A", "F1"] {
            let prompt = d.event("pszkodInput");
            assert_eq!(prompt["type"], "key");
            d.request("pszkodInput", json!({"id":prompt["id"],"value":key}));
        }
        assert_eq!(d.event("output")["output"], "A F1\n");
        d.event("terminated");
        assert!(d.pending.iter().any(|e| e["event"] == "pszkodScreen"
            && e["body"]["text"].as_str().unwrap().ends_with('*')
            && e["body"]["colors"].as_str().unwrap().len() == 3200));
        d.disconnect();
        let mut d = interactive_session(lang, "inspect", &[]);
        d.event("pszkodInput");
        d.disconnect();
        let mut d = interactive_session(lang, "screen", &[]);
        d.event("pszkodInput");
        d.request("terminate", json!({}));
        d.event("terminated");
    }
}

mod support;
