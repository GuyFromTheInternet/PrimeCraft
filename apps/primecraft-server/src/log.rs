//! `ServerLogger` and `LogFormatter`: the dedicated server's log. b1.7.3 wrote each record to the console and,
//! appending, to `server.log`, both as `yyyy-MM-dd HH:mm:ss [LEVEL] message`. Here the records come from `tracing`,
//! and this writes them the same way to both. (`LogAreaHandler`, the log pane of the server's window, went with the
//! window.)

use std::fmt;
use std::fs::OpenOptions;
use std::path::Path;
use std::sync::Mutex;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::FmtContext;
use tracing_subscriber::fmt::format::{FormatEvent, FormatFields, Writer};
use tracing_subscriber::prelude::*;
use tracing_subscriber::registry::LookupSpan;

/// `LogFormatter`: b1.7.3's line. java.util.logging's levels stand in for tracing's: SEVERE for an error, WARNING
/// for a warning, and FINE and FINEST below INFO.
pub struct LogFormatter;

impl<S, N> FormatEvent<S, N> for LogFormatter
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(&self, ctx: &FmtContext<'_, S, N>, mut writer: Writer<'_>, event: &Event<'_>) -> fmt::Result {
        let level = match *event.metadata().level() {
            Level::ERROR => "SEVERE",
            Level::WARN => "WARNING",
            Level::INFO => "INFO",
            Level::DEBUG => "FINE",
            Level::TRACE => "FINEST",
        };
        write!(writer, "{} [{level}] ", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"))?;
        ctx.field_format().format_fields(writer.by_ref(), event)?;
        writeln!(writer)
    }
}

/// `ServerLogger.init()`: the console (standard error, as Java's `ConsoleHandler`), and `server.log` in `dir`,
/// appended to. If the file cannot be opened the console logs alone, after a warning, as in b1.7.3. `RUST_LOG`
/// chooses what is logged (INFO and up by default).
pub fn init(dir: &Path) {
    let filter = || EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    let console =
        tracing_subscriber::fmt::layer().event_format(LogFormatter).with_writer(std::io::stderr).with_filter(filter());
    match OpenOptions::new().create(true).append(true).open(dir.join("server.log")) {
        Ok(file) => {
            let file = tracing_subscriber::fmt::layer()
                .event_format(LogFormatter)
                .with_ansi(false)
                .with_writer(Mutex::new(file))
                .with_filter(filter());
            tracing_subscriber::registry().with(console).with(file).init();
        }
        Err(e) => {
            tracing_subscriber::registry().with(console).init();
            tracing::warn!("Failed to log to server.log: {e}");
        }
    }
}
