//! Single-program DAP adapter. The reader and interpreter serialize responses
//! and events under one lock. A stopped interpreter sleeps on the condition
//! variable with its Rust call stack intact.
mod input;
mod inspect;
mod logpoint;
mod points;
use crate::wire;
use inspect::Inspection;
use points::Breakpoints;
use pszkod_core::{
    Program, State,
    debug::{Debugger, Live, executable_lines, run_debug},
    parse,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
};

#[derive(Default, PartialEq, Eq)]
enum Phase {
    #[default]
    New,
    Ready,
    Configuring,
    Running,
    Stopped,
    Ending,
    Finished,
}

#[derive(Default)]
enum Motion {
    #[default]
    Continue,
    Entry,
    Into,
    Over(usize),
    Out(usize),
    Pause,
}
impl Motion {
    fn reason(&self, depth: usize, hit: bool) -> Option<&'static str> {
        match self {
            Self::Entry => Some("entry"),
            Self::Pause => Some("pause"),
            _ if hit => Some("breakpoint"),
            Self::Into => Some("step"),
            Self::Over(d) if depth <= *d => Some("step"),
            Self::Out(d) if depth < *d => Some("step"),
            _ => None,
        }
    }
}
fn debug_error(e: pszkod_core::Error, hu: bool) -> String {
    let msg = if e.message == "Expected variable reference" {
        if hu {
            "A cél csak módosítható változó, mező vagy indexelt elem lehet"
        } else {
            "Expected a writable variable, field or indexed element"
        }
    } else if hu {
        crate::messages::hu(e.message)
    } else {
        e.message
    };
    let detail = if hu {
        crate::messages::detail(e.message, &e.detail)
    } else {
        e.detail
    };
    let location = if hu {
        format!("{}. oszlop", e.column)
    } else {
        format!("column {}", e.column)
    };
    if detail.is_empty() {
        format!("{msg} ({location})")
    } else {
        format!("{msg} ({detail}, {location})")
    }
}

// Live values stay on the interpreter thread. The reader sends one request
// at a time and waits for the result before accepting the next command.
struct LiveRequest {
    cmd: String,
    args: Value,
    reply: mpsc::Sender<Result<Value, String>>,
}

struct Launch {
    program: Program,
    input: Vec<String>,
    bytes: Vec<u8>,
}
#[derive(Default)]
struct Session {
    hu: bool,
    seq: usize,
    next_id: usize,
    phase: Phase,
    path: PathBuf,
    launch: Option<Arc<Launch>>,
    task: Option<LiveRequest>,
    invalidation: bool,
    interactive: bool,
    prompt: input::Prompt,
    lines: BTreeSet<usize>,
    breaks: Breakpoints,
    motion: Motion,
    depth: usize,
    view: Option<Inspection>,
    one_line: bool,
    one_col: bool,
}
impl Session {
    fn msg(&self, hu: &str, en: &str) -> String {
        if self.hu { hu } else { en }.to_string()
    }
    fn send(&mut self, mut value: Value) -> io::Result<()> {
        self.seq += 1;
        value["seq"] = json!(self.seq);
        wire::send(&mut io::stdout().lock(), value)
    }
    fn event(&mut self, name: &str, body: Value) -> io::Result<()> {
        self.send(json!({"type":"event","event":name,"body":body}))
    }
    fn launch(&mut self, a: &Value) -> Result<(), String> {
        let path = PathBuf::from(
            a["program"]
                .as_str()
                .ok_or_else(|| self.msg("Hiányzik a program útvonala", "Missing program path"))?,
        );
        let path = fs::canonicalize(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if !path.is_file() {
            return Err(self.msg("A program nem fájl", "Expected a program file"));
        }
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let program =
            parse(&bytes).map_err(|e| crate::diagnostic(&path, &bytes, false, e, self.hu))?;
        let input = if a["args"].is_null() {
            vec![]
        } else {
            serde_json::from_value::<Vec<String>>(a["args"].clone()).map_err(|_| {
                self.msg(
                    "Az args sztringek listája legyen",
                    "Expected a string array in args",
                )
            })?
        };
        self.interactive = a["interactive"] == true;
        self.lines = executable_lines(&program);
        self.path = path;
        self.launch = Some(Arc::new(Launch {
            program,
            input,
            bytes,
        }));
        if a["stopOnEntry"] == true {
            self.motion = Motion::Entry;
        }
        self.phase = Phase::Configuring;
        Ok(())
    }
    fn same_source(&self, a: &Value) -> bool {
        a["source"]["path"].as_str().is_some_and(|s| {
            Path::new(s) == self.path || fs::canonicalize(s).is_ok_and(|p| p == self.path)
        })
    }
    fn line(&self, v: &Value) -> Option<usize> {
        usize::try_from(v.as_u64()?)
            .ok()?
            .checked_add(usize::from(!self.one_line))
    }
    fn dispatch(&mut self, cmd: &str, a: &Value) -> Result<Value, String> {
        use Phase::*;
        if !a["threadId"].is_null() && a["threadId"] != 1 {
            return Err(self.msg("Ismeretlen szál", "Unknown thread"));
        }
        match cmd {
            "initialize" if self.phase == New => {
                self.invalidation = a["supportsInvalidatedEvent"] == true;
                self.one_line = a["linesStartAt1"] != false;
                self.one_col = a["columnsStartAt1"] != false;
                self.phase = Ready;
                Ok(
                    json!({"supportsConfigurationDoneRequest":true,"supportsTerminateRequest":true,"supportsEvaluateForHovers":true,"supportsBreakpointLocationsRequest":true,
                    "supportsConditionalBreakpoints":true,"supportsHitConditionalBreakpoints":true,"supportsLogPoints":true,
                    "supportsSetVariable":true,
                    "supportsSetExpression":true}),
                )
            }
            "launch" if self.phase == Ready => {
                self.launch(a)?;
                Ok(json!({}))
            }
            "setBreakpoints" if matches!(self.phase, Configuring | Running | Stopped) => {
                self.set_breakpoints(a)
            }
            "breakpointLocations" if self.same_source(a) => {
                let start = self.line(&a["line"]).ok_or("line")?;
                let end = self.line(&a["endLine"]).unwrap_or(start);
                let lines: Vec<_> = self
                    .lines
                    .iter()
                    .filter(|&&n| n >= start && n <= end)
                    .map(|&n| json!({"line":n-usize::from(!self.one_line)}))
                    .collect();
                Ok(json!({"breakpoints":lines}))
            }
            "setExceptionBreakpoints" => Ok(json!({"breakpoints":[]})),
            "configurationDone" if self.phase == Configuring => {
                self.phase = Running;
                Ok(json!({}))
            }
            "threads" => Ok(json!({"threads":[{"id":1,"name":self.msg("Főprogram","Main")}]})),
            "stackTrace" | "variables" | "scopes" if self.phase == Stopped => self
                .view
                .as_mut()
                .unwrap()
                .request(cmd, a, &mut self.next_id),
            "continue" | "stepIn" | "stepOut" | "next" if self.phase == Stopped => {
                self.motion = match cmd {
                    "stepIn" => Motion::Into,
                    "stepOut" => Motion::Out(self.depth),
                    "next" => Motion::Over(self.depth),
                    _ => Motion::Continue,
                };
                self.phase = Running;
                self.view = None;
                Ok(if cmd == "continue" {
                    json!({"allThreadsContinued":true})
                } else {
                    json!({})
                })
            }
            "pszkodInput" if self.phase == Running => self.answer_input(a),
            "pause" if self.phase == Running => {
                self.motion = Motion::Pause;
                Ok(json!({}))
            }
            "disconnect" | "terminate" => {
                if self.phase != Finished {
                    self.phase = Ending;
                }
                Ok(json!({}))
            }
            _ => Err(format!(
                "{cmd}: {}",
                self.msg(
                    "A kérés ebben az állapotban nem támogatott",
                    "Request not supported in this state"
                )
            )),
        }
    }
}

#[derive(Default)]
struct Adapter {
    session: Mutex<Session>,
    resume: Condvar,
}
impl Debugger for Adapter {
    fn paused(&self, line: usize, _column: usize, depth: usize, live: &mut Live<'_>) -> bool {
        let mut s = self.session.lock().unwrap();
        if s.phase != Phase::Running {
            return false;
        }
        let hu = s.hu;
        let hit = s.breaks.test(line, live, hu);
        for output in hit.logs {
            let body = json!({"category":"console","output":format!("{output}\n"),
                "source":{"path":s.path.to_string_lossy()},"line":line-usize::from(!s.one_line)});
            if s.event("output", body).is_err() {
                return false;
            }
        }
        let Some(reason) = s.motion.reason(depth, !hit.ids.is_empty()) else {
            return true;
        };
        let mut body = json!({"reason":reason,"threadId":1,"allThreadsStopped":true});
        if !hit.ids.is_empty() {
            body["hitBreakpointIds"] = json!(hit.ids);
        }
        if let Some(message) = hit.error {
            body["description"] = json!(message);
            body["text"] = json!(message);
        }
        self.stop(s, depth, live, body).phase == Phase::Running
    }
    fn read_input(
        &self,
        kind: pszkod_core::debug::InputKind,
        depth: usize,
        live: &mut Live<'_>,
    ) -> Option<io::Result<String>> {
        let s = self.session.lock().unwrap();
        s.interactive.then(|| self.wait_input(s, kind, depth, live))
    }
    fn draw(&self, screen: &pszkod_core::screen::Screen) -> io::Result<()> {
        let mut s = self.session.lock().unwrap();
        if s.interactive && s.phase == Phase::Running {
            s.event("pszkodScreen", crate::ide_terminal::screen_body(screen))?;
        }
        Ok(())
    }
    fn output(&self, text: &str) {
        let mut s = self.session.lock().unwrap();
        if s.phase == Phase::Running
            && s.event("output", json!({"category":"stdout","output":text}))
                .is_err()
        {
            s.phase = Phase::Ending;
        }
    }
}
impl Adapter {
    fn stop<'a>(
        &self,
        mut s: std::sync::MutexGuard<'a, Session>,
        depth: usize,
        live: &mut Live<'_>,
        body: Value,
    ) -> std::sync::MutexGuard<'a, Session> {
        s.depth = depth;
        s.phase = Phase::Stopped;
        let mut next = s.next_id;
        s.view = Some(Inspection::new(
            live.frames(),
            live.constants(),
            &s.path,
            s.hu,
            s.one_line,
            s.one_col,
            &mut next,
        ));
        s.next_id = next;
        if s.event("stopped", body).is_err() {
            s.phase = Phase::Ending;
            return s;
        }
        while s.phase == Phase::Stopped {
            s = self.resume.wait(s).unwrap();
            if let Some(task) = s.task.take() {
                let Session { view, next_id, .. } = &mut *s;
                let reply = view
                    .as_mut()
                    .unwrap()
                    .live_request(&task.cmd, &task.args, next_id, live);
                let _ = task.reply.send(reply);
            }
        }
        s
    }
    fn execute(&self, launch: Arc<Launch>) -> io::Result<()> {
        let mut state = State::default();
        let result = run_debug(&launch.program, &launch.input, &mut state, self);
        let mut s = self.session.lock().unwrap();
        if s.phase != Phase::Running {
            return Ok(());
        }
        let code = if let Err(e) = result {
            let msg = crate::diagnostic(&s.path, &launch.bytes, true, e, s.hu);
            s.event(
                "output",
                json!({"category":"stderr","output":format!("{msg}\n")}),
            )?;
            1
        } else {
            0
        };
        s.phase = Phase::Finished;
        s.event("exited", json!({"exitCode":code}))?;
        s.event("terminated", json!({}))
    }
    fn requests(
        self: &Arc<Self>,
        worker: &mut Option<thread::JoinHandle<io::Result<()>>>,
    ) -> io::Result<()> {
        let mut input = io::stdin().lock();
        while let Some(req) = wire::receive(&mut input)? {
            if req["type"] != "request" {
                continue;
            }
            let cmd = req["command"].as_str().unwrap_or("");
            let mut s = self.session.lock().unwrap();
            let result = if s.phase == Phase::Stopped
                && matches!(cmd, "evaluate" | "setVariable" | "setExpression")
            {
                let (tx, rx) = mpsc::channel();
                s.task = Some(LiveRequest {
                    cmd: cmd.into(),
                    args: req["arguments"].clone(),
                    reply: tx,
                });
                self.resume.notify_one();
                drop(s);
                let result = rx
                    .recv()
                    .map_err(|_| io::Error::other("Interpreter disconnected"))?;
                s = self.session.lock().unwrap();
                result
            } else {
                s.dispatch(cmd, &req["arguments"])
            };
            let mut response = json!({"type":"response","command":cmd,"request_seq":req["seq"],"success":result.is_ok()});
            match result {
                Err(msg) => {
                    response["message"] = json!(msg);
                    s.send(response)?;
                    continue;
                }
                Ok(body) => response["body"] = body,
            }
            s.send(response)?;
            match cmd {
                "setVariable" | "setExpression" if s.invalidation => {
                    s.event("invalidated", json!({"areas":["variables"],"threadId":1}))?
                }
                "pszkodInput" | "pause" => self.resume.notify_one(),
                "launch" => s.event("initialized", json!({}))?,
                "configurationDone" => {
                    let adapter = self.clone();
                    let launch = s.launch.clone().unwrap();
                    *worker = Some(
                        thread::Builder::new()
                            .name("pszkod".into())
                            .stack_size(8 * 1024 * 1024)
                            .spawn(move || adapter.execute(launch))?,
                    );
                }
                "continue" | "stepIn" | "stepOut" | "next" => {
                    s.event(
                        "continued",
                        json!({"threadId":1,"allThreadsContinued":true}),
                    )?;
                    self.resume.notify_one();
                }
                "disconnect" | "terminate" => {
                    if s.phase == Phase::Ending {
                        s.event("terminated", json!({}))?;
                        s.phase = Phase::Finished;
                        self.resume.notify_one();
                    }
                    if cmd == "disconnect" {
                        break;
                    }
                }
                _ => (),
            }
        }
        Ok(())
    }
}
pub(super) fn serve(hu: bool) -> io::Result<()> {
    let adapter = Arc::new(Adapter {
        session: Mutex::new(Session {
            hu,
            next_id: 1,
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut worker = None;
    let result = adapter.requests(&mut worker);
    // Also release a suspended program when the client closes its pipe.
    adapter.session.lock().unwrap().phase = Phase::Ending;
    adapter.resume.notify_one();
    if let Some(worker) = worker {
        worker
            .join()
            .map_err(|_| io::Error::other("Interpreter thread failed"))??;
    }
    result
}
