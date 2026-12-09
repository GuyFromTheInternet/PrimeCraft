//! The output of one command: text lines and a final status (Java: `Reply`).

/// How a command ended.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// A check failed.
    Fail,
    /// The command could not run.
    Error,
}

/// Receives each line as it is written, for streaming to a socket or the console.
pub type Sink = Box<dyn FnMut(&str)>;

/// The output of one command. Written on the game thread only.
pub struct Reply {
    lines: Vec<String>,
    sink: Option<Sink>,
    status: Status,
    message: Option<String>,
}

impl Reply {
    pub fn new(sink: Option<Sink>) -> Self {
        Reply { lines: Vec::new(), sink, status: Status::Ok, message: None }
    }

    /// A reply that only keeps its lines.
    pub fn buffered() -> Self {
        Self::new(None)
    }

    /// Adds a line; a line with `\n` in it becomes several.
    pub fn line(&mut self, line: impl AsRef<str>) {
        for part in line.as_ref().split('\n') {
            self.lines.push(part.to_string());
            if let Some(sink) = &mut self.sink {
                sink(part);
            }
        }
    }

    /// Marks the command as a failed check. An error already recorded wins.
    pub fn fail(&mut self, message: impl Into<String>) {
        if self.status != Status::Error {
            self.status = Status::Fail;
            self.message = Some(message.into());
        }
    }

    /// Marks the command as unable to run.
    pub fn error(&mut self, message: impl Into<String>) {
        self.status = Status::Error;
        self.message = Some(message.into());
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn is_ok(&self) -> bool {
        self.status == Status::Ok
    }

    /// Why the command failed or could not run; Java's `null` reads "null".
    pub fn message(&self) -> &str {
        self.message.as_deref().unwrap_or("null")
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// The terminator line of the socket protocol: `<<< ok`, `<<< fail: ...` or `<<< error: ...`.
    pub fn terminator(&self) -> String {
        terminator(self.status, self.message())
    }

    /// The status, message and lines, without the sink.
    pub fn summary(&self) -> ReplySummary {
        ReplySummary { status: self.status, message: self.message.clone(), lines: self.lines.clone() }
    }
}

/// A finished reply, as it goes back to the thread that asked for the command.
#[derive(Clone, Debug)]
pub struct ReplySummary {
    pub status: Status,
    pub message: Option<String>,
    pub lines: Vec<String>,
}

impl ReplySummary {
    /// A reply that never ran: the harness has stopped.
    pub fn error(message: impl Into<String>) -> Self {
        ReplySummary { status: Status::Error, message: Some(message.into()), lines: Vec::new() }
    }

    pub fn is_ok(&self) -> bool {
        self.status == Status::Ok
    }

    pub fn message(&self) -> &str {
        self.message.as_deref().unwrap_or("null")
    }

    pub fn terminator(&self) -> String {
        terminator(self.status, self.message())
    }
}

fn terminator(status: Status, message: &str) -> String {
    match status {
        Status::Fail => format!("<<< fail: {message}"),
        Status::Error => format!("<<< error: {message}"),
        Status::Ok => "<<< ok".to_string(),
    }
}

/// Java's `printf` into a reply: `out!(out, "frames {}", n)`.
#[macro_export]
macro_rules! out {
    ($reply:expr, $($arg:tt)*) => {
        $reply.line(format!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn lines_split_and_stream() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let s = seen.clone();
        let mut r = Reply::new(Some(Box::new(move |l: &str| s.borrow_mut().push(l.to_string()))));
        r.line("a\nb");
        r.line("");
        assert_eq!(r.lines(), ["a", "b", ""]);
        assert_eq!(*seen.borrow(), ["a", "b", ""]);
        assert_eq!(r.terminator(), "<<< ok");
    }

    #[test]
    fn an_error_wins_over_a_failure() {
        let mut r = Reply::buffered();
        r.fail("first");
        assert_eq!(r.terminator(), "<<< fail: first");
        r.error("broken");
        r.fail("later");
        assert_eq!(r.status(), Status::Error);
        assert_eq!(r.terminator(), "<<< error: broken");
    }
}
