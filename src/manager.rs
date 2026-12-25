//! `SessionLogger` facade tying store + session tracking together.

use crate::event::{EventFilter, EventKind, LogEvent};
use crate::session::{sessions_from_events, summarize, AuditSummary, SessionInfo};
use crate::store::EventStore;
use crate::SessionLoggerError;
use std::path::PathBuf;

/// The audit logger service.
pub struct SessionLogger {
    store: EventStore,
}

impl SessionLogger {
    /// Open (or create) a logger rooted at `dir`.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self, SessionLoggerError> {
        Ok(Self {
            store: EventStore::open(dir)?,
        })
    }

    /// Open with explicit rotation limits.
    pub fn with_limits(
        dir: impl Into<PathBuf>,
        max_file_bytes: u64,
        keep_files: usize,
    ) -> Result<Self, SessionLoggerError> {
        Ok(Self {
            store: EventStore::with_limits(dir, max_file_bytes, keep_files)?,
        })
    }

    /// Record an event, stamping pid/uid from the environment when unset.
    pub fn log(&mut self, mut event: LogEvent) -> Result<(), SessionLoggerError> {
        if event.ts == 0 {
            event.ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
        }
        if event.pid == 0 {
            event.pid = std::process::id();
        }
        self.store.append(&event)
    }

    /// Convenience: log a `session_start` for `sid`/`user`.
    pub fn open_session(
        &mut self,
        sid: impl Into<String>,
        user: Option<String>,
        tty: Option<String>,
    ) -> Result<(), SessionLoggerError> {
        let mut ev = LogEvent::new(EventKind::SessionStart, "session opened");
        ev.session_id = Some(sid.into());
        ev.user = user;
        if let Some(t) = tty {
            ev.fields.push(("tty".into(), t));
        }
        self.log(ev)
    }

    /// Convenience: log a `session_end`.
    pub fn close_session(
        &mut self,
        sid: impl Into<String>,
        user: Option<String>,
        reason: Option<String>,
    ) -> Result<(), SessionLoggerError> {
        let mut ev = LogEvent::new(EventKind::SessionEnd, "session closed");
        ev.session_id = Some(sid.into());
        ev.user = user;
        if let Some(r) = reason {
            ev.fields.push(("reason".into(), r));
        }
        self.log(ev)
    }

    /// Convenience: log a `command` execution.
    pub fn log_command(
        &mut self,
        sid: Option<String>,
        user: Option<String>,
        argv: &[String],
        exit_code: Option<i32>,
    ) -> Result<(), SessionLoggerError> {
        let mut ev = LogEvent::new(EventKind::Command, argv.join(" "));
        ev.session_id = sid;
        ev.user = user;
        if let Some(c) = exit_code {
            ev.fields.push(("exit".into(), c.to_string()));
        }
        self.log(ev)
    }

    /// Query events matching `filter`.
    pub fn events(&self, filter: &EventFilter) -> Result<Vec<LogEvent>, SessionLoggerError> {
        self.store.query(filter)
    }

    /// All events (no filter).
    pub fn all_events(&self) -> Result<Vec<LogEvent>, SessionLoggerError> {
        self.store.query(&EventFilter::default())
    }

    /// Rebuild session state from all events.
    pub fn sessions(&self) -> Result<Vec<SessionInfo>, SessionLoggerError> {
        Ok(sessions_from_events(&self.all_events()?))
    }

    /// Aggregate summary over all events.
    pub fn summary(&self) -> Result<AuditSummary, SessionLoggerError> {
        Ok(summarize(&self.all_events()?))
    }
}
