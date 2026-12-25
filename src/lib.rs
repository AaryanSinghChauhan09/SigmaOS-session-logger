//! SigmaOS-session-logger — session & command audit logging.
//!
//! Append-only JSONL audit store inspired by auditd-style session and
//! command logging: sessions can be opened/closed, commands recorded with
//! exit status, and the log queried by kind/user/time/session with
//! size-based rotation and crash-safe recovery of truncated tails.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod event;
pub mod manager;
pub mod session;
pub mod store;

pub use event::{EventFilter, EventKind, LogEvent};
pub use manager::SessionLogger;
pub use session::{sessions_from_events, summarize, AuditSummary, SessionInfo};
pub use store::EventStore;

/// Errors raised by this component.
#[derive(Debug, thiserror::Error)]
pub enum SessionLoggerError {
    /// Underlying I/O failure.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON serialization/deserialization failure.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Result alias for logger operations.
pub type SessionLoggerResult<T> = Result<T, SessionLoggerError>;
