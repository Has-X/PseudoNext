//! A read suspends only the worker. Pause invalidates its prompt, keeps the
//! original call stack and issues a fresh prompt on resume without replaying
//! the statement, its breakpoints or any previously consumed arguments.
use super::*;
use pszkod_core::debug::InputKind;
use std::sync::MutexGuard;

#[derive(Default)]
pub(super) enum Prompt {
    #[default]
    Idle,
    Waiting(usize),
    Answered(String),
}

impl Session {
    pub(super) fn answer_input(&mut self, a: &Value) -> Result<Value, String> {
        if matches!(self.motion, Motion::Pause)
            || !matches!(self.prompt,Prompt::Waiting(id) if a["id"].as_u64() == Some(id as u64))
        {
            return Err(self.msg(
                "Nincs ilyen aktív bemeneti kérés",
                "No matching input request",
            ));
        }
        let value = a["value"]
            .as_str()
            .ok_or_else(|| self.msg("A bemenet szöveg legyen", "Expected a string input"))?;
        self.prompt = Prompt::Answered(value.to_owned());
        Ok(json!({}))
    }
}

impl Adapter {
    pub(super) fn wait_input(
        &self,
        mut s: MutexGuard<'_, Session>,
        kind: InputKind,
        depth: usize,
        live: &mut Live<'_>,
    ) -> io::Result<String> {
        let kind = match kind {
            InputKind::Line => "line",
            InputKind::Key => "key",
        };
        while s.phase == Phase::Running {
            if let Prompt::Answered(value) = &mut s.prompt {
                let value = std::mem::take(value);
                s.prompt = Prompt::Idle;
                return Ok(value);
            }
            if matches!(s.motion, Motion::Pause) {
                s.prompt = Prompt::Idle;
                s = self.stop(
                    s,
                    depth,
                    live,
                    json!({"reason":"pause","threadId":1,"allThreadsStopped":true}),
                );
                continue;
            }
            if matches!(s.prompt, Prompt::Idle) {
                let id = s.seq + 1;
                s.prompt = Prompt::Waiting(id);
                s.event("pszkodInput", json!({"id":id,"type":kind}))?;
            }
            s = self.resume.wait(s).unwrap();
        }
        Err(io::ErrorKind::Interrupted.into())
    }
}
