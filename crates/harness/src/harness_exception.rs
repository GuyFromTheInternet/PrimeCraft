//! A command that cannot run as written (Java: `HarnessException`).

/// A command could not run as written: bad arguments, unknown names, nothing loaded. Reported to the caller as an
/// error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct HarnessException(pub String);

impl HarnessException {
    pub fn new(message: impl Into<String>) -> Self {
        HarnessException(message.into())
    }
}

/// What a harness call returns: a value, or why the command cannot run.
pub type HResult<T> = Result<T, HarnessException>;

/// Returns early with a [`HarnessException`] made from a format string.
#[macro_export]
macro_rules! harness_bail {
    ($($arg:tt)*) => {
        return Err($crate::harness_exception::HarnessException(format!($($arg)*)))
    };
}
