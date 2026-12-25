//! Event model for the session/command audit logger.

use serde::{Deserialize, Serialize};

/// Kind of audit event recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// A login session was opened.
    SessionStart,
    /// A login session was closed.
    SessionEnd,
    /// A command was executed within a session.
    Command,
    /// A user authenticated successfully.
    Login,
    /// A user logged out.
    Logout,
    /// A configuration or policy change was applied.
    ConfigChange,
    /// An administrative action was performed.
    Admin,
}

impl EventKind {
    /// All event kinds, in declaration order.
    pub const ALL: [EventKind; 7] = [
        EventKind::SessionStart,
        EventKind::SessionEnd,
        EventKind::Command,
        EventKind::Login,
        EventKind::Logout,
        EventKind::ConfigChange,
        EventKind::Admin,
    ];

    /// Stable lowercase name used in storage and CLI output.
    pub fn as_str(&self) -> &'static str {
        match self {
            EventKind::SessionStart => "session_start",
            EventKind::SessionEnd => "session_end",
            EventKind::Command => "command",
            EventKind::Login => "login",
            EventKind::Logout => "logout",
            EventKind::ConfigChange => "config_change",
            EventKind::Admin => "admin",
        }
    }

    /// Parse a kind name; `None` for unknown names.
    pub fn parse(s: &str) -> Option<Self> {
        EventKind::ALL.iter().copied().find(|k| k.as_str() == s)
    }
}

/// One audit event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEvent {
    /// Unix timestamp (seconds since epoch).
    pub ts: u64,
    /// Process id of the actor.
    pub pid: u32,
    /// Effective user id of the actor.
    pub uid: u32,
    /// Login/user name when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// Session identifier this event belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Event kind.
    pub kind: EventKind,
    /// Human-readable message.
    pub message: String,
    /// Optional structured key/value fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<(String, String)>,
}

impl LogEvent {
    /// Create a bare event with the given kind and message.
    pub fn new(kind: EventKind, message: impl Into<String>) -> Self {
        Self {
            ts: 0,
            pid: 0,
            uid: 0,
            user: None,
            session_id: None,
            kind,
            message: message.into(),
            fields: Vec::new(),
        }
    }
}

/// Filter for querying events.
#[derive(Debug, Default, Clone)]
pub struct EventFilter {
    /// Only events of this kind.
    pub kind: Option<EventKind>,
    /// Only events by this user name.
    pub user: Option<String>,
    /// Only events at or after this unix timestamp.
    pub since: Option<u64>,
    /// Only events at or before this unix timestamp.
    pub until: Option<u64>,
    /// Only events containing this substring in the message.
    pub contains: Option<String>,
    /// Only events belonging to this session.
    pub session_id: Option<String>,
}

impl EventFilter {
    /// True when no constraints are set (matches everything).
    pub fn is_empty(&self) -> bool {
        self.kind.is_none()
            && self.user.is_none()
            && self.since.is_none()
            && self.until.is_none()
            && self.contains.is_none()
            && self.session_id.is_none()
    }

    /// Whether `e` satisfies the filter.
    pub fn matches(&self, e: &LogEvent) -> bool {
        if let Some(k) = self.kind {
            if e.kind != k {
                return false;
            }
        }
        if let Some(u) = &self.user {
            if e.user.as_deref() != Some(u.as_str()) {
                return false;
            }
        }
        if let Some(s) = self.since {
            if e.ts < s {
                return false;
            }
        }
        if let Some(u) = self.until {
            if e.ts > u {
                return false;
            }
        }
        if let Some(c) = &self.contains {
            if !e.message.contains(c.as_str()) {
                return false;
            }
        }
        if let Some(sid) = &self.session_id {
            if e.session_id.as_deref() != Some(sid.as_str()) {
                return false;
            }
        }
        true
    }
}
