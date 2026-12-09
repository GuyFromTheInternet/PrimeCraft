//! Runs the lines of a script one by one on the game thread, each waiting for the previous to finish (Java:
//! `ScriptPending`).

use crate::command_registry::execute;
use crate::harness_command::Pending;
use crate::harness_exception::HResult;
use crate::reply::{Reply, Status};
use crate::test_harness::{TestHarness, run_guarded};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// One line of a script, with where it came from.
#[derive(Clone, Debug)]
pub struct Line {
    pub file: PathBuf,
    pub number: usize,
    pub text: String,
}

impl Line {
    fn where_(&self) -> String {
        format!("{}:{}", file_name(&self.file), self.number)
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub struct ScriptPending {
    script: PathBuf,
    lines: Vec<Line>,
    fail_fast: bool,
    index: usize,
    line: Option<Line>,
    /// The running line's reply, and how many of its lines have gone on to the script's.
    line_reply: Reply,
    forwarded: usize,
    sub: Option<Box<dyn Pending>>,
    passed: usize,
    failed: usize,
    started_at: Instant,
}

impl ScriptPending {
    pub fn new(script: PathBuf, lines: Vec<Line>, fail_fast: bool) -> Self {
        ScriptPending {
            script,
            lines,
            fail_fast,
            index: 0,
            line: None,
            line_reply: Reply::buffered(),
            forwarded: 0,
            sub: None,
            passed: 0,
            failed: 0,
            started_at: Instant::now(),
        }
    }

    /// The running line's new output, indented, into the script's.
    fn forward(&mut self, out: &mut Reply) {
        let lines = self.line_reply.lines();
        for text in &lines[self.forwarded..] {
            out.line(format!("  {text}"));
        }
        self.forwarded = lines.len();
    }

    /// Runs `f` with the running line's script folder as the one nested `run` commands resolve against.
    fn with_script_dir<T>(&self, h: &mut TestHarness, f: impl FnOnce(&mut TestHarness) -> HResult<T>) -> HResult<T> {
        let dir = self.line.as_ref().and_then(|l| l.file.parent().map(PathBuf::from));
        let previous = std::mem::replace(&mut h.current_script_dir, dir);
        let result = f(h);
        h.current_script_dir = previous;
        result
    }

    fn finish_line(&mut self, out: &mut Reply) {
        self.forward(out);
        if self.line_reply.is_ok() {
            self.passed += 1;
            return;
        }
        self.failed += 1;
        let kind = if self.line_reply.status() == Status::Fail { "FAILED" } else { "ERROR" };
        let where_ = self.line.as_ref().map(Line::where_).unwrap_or_default();
        out.line(format!("  {kind} ({where_}): {}", self.line_reply.message()));
        if self.fail_fast {
            self.index = self.lines.len();
        }
    }
}

impl Pending for ScriptPending {
    fn poll(&mut self, h: &mut TestHarness, out: &mut Reply) -> HResult<bool> {
        let deadline = Instant::now() + Duration::from_millis(20);
        let mut polled = false;
        loop {
            if let Some(mut sub) = self.sub.take() {
                if polled {
                    self.sub = Some(sub);
                    return Ok(false);
                }
                polled = true;
                let mut reply = std::mem::replace(&mut self.line_reply, Reply::buffered());
                let done = match self.with_script_dir(h, |h| run_guarded(|| sub.poll(h, &mut reply))) {
                    Ok(done) => done,
                    Err(e) => {
                        reply.error(e.0);
                        true
                    }
                };
                self.line_reply = reply;
                self.forward(out);
                if !done {
                    self.sub = Some(sub);
                    return Ok(false);
                }
                self.finish_line(out);
            }
            if self.index >= self.lines.len() {
                let seconds = self.started_at.elapsed().as_secs();
                let name = file_name(&self.script);
                out.line(format!("{name}: {} passed, {} failed ({seconds}s)", self.passed, self.failed));
                if self.failed > 0 {
                    out.fail(format!("{} of {} commands failed in {name}", self.failed, self.passed + self.failed));
                }
                return Ok(true);
            }
            if Instant::now() > deadline {
                return Ok(false);
            }
            let line = self.lines[self.index].clone();
            self.index += 1;
            out.line(format!("> {}", line.text));
            self.line = Some(line.clone());
            self.line_reply = Reply::buffered();
            self.forwarded = 0;
            let mut reply = std::mem::replace(&mut self.line_reply, Reply::buffered());
            let sub = match self.with_script_dir(h, |h| run_guarded(|| execute(h, &line.text, &mut reply))) {
                Ok(sub) => sub,
                Err(e) => {
                    reply.error(e.0);
                    None
                }
            };
            self.line_reply = reply;
            match sub {
                None => self.finish_line(out),
                Some(sub) => {
                    self.forward(out);
                    self.sub = Some(sub);
                    // Like top-level commands, a waiting line is first polled after the next frame.
                    return Ok(false);
                }
            }
        }
    }

    fn busy(&self) -> bool {
        self.sub.as_ref().is_none_or(|s| s.busy())
    }
}
