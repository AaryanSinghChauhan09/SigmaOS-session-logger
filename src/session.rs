//! Session tracking derived from logged events.

use crate::event::{EventKind, LogEvent};
use serde::Serialize;
use std::collections::BTreeMap;

/// A tracked session, derived by replaying events.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionInfo {
    /// Session identifier.
    pub id: String,
    /// User name, when known.
    pub user: Option<String>,
    /// Unix timestamp of the first event seen for this session.
    pub started_ts: u64,
    /// Unix timestamp of the last event seen.
    pub last_ts: u64,
    /// Whether a `session_end` (or logout) has been recorded.
    pub closed: bool,
    /// Number of events attributed to this session.
    pub event_count: u64,
    /// Number of `command` events.
    pub command_count: u64,
}

/// Rebuild session state by folding events in order.
pub fn sessions_from_events(events: &[LogEvent]) -> Vec<SessionInfo> {
    let mut map: BTreeMap<String, SessionInfo> = BTreeMap::new();
    for ev in events {
        let sid = match &ev.session_id {
            Some(s) => s.clone(),
            None => continue,
        };
        let entry = map.entry(sid.clone()).or_insert_with(|| SessionInfo {
            id: sid,
            user: ev.user.clone(),
            started_ts: ev.ts,
            last_ts: ev.ts,
            closed: false,
            event_count: 0,
            command_count: 0,
        });
        if entry.user.is_none() {
            entry.user = ev.user.clone();
        }
        entry.started_ts = entry.started_ts.min(ev.ts);
        entry.last_ts = entry.last_ts.max(ev.ts);
        entry.event_count += 1;
        if ev.kind == EventKind::Command {
            entry.command_count += 1;
        }
        if matches!(ev.kind, EventKind::SessionEnd | EventKind::Logout) {
            entry.closed = true;
        }
    }
    let mut v: Vec<SessionInfo> = map.into_values().collect();
    v.sort_by_key(|s| s.started_ts);
    v
}

/// Summary counts over an event slice.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AuditSummary {
    /// Total events examined.
    pub total_events: u64,
    /// Count per event kind (only non-zero kinds listed).
    pub by_kind: Vec<(String, u64)>,
    /// Number of distinct sessions.
    pub sessions: u64,
    /// Number of open (not closed) sessions.
    pub open_sessions: u64,
}

/// Aggregate an event slice into a summary.
pub fn summarize(events: &[LogEvent]) -> AuditSummary {
    let mut by_kind: BTreeMap<&'static str, u64> = BTreeMap::new();
    for ev in events {
        *by_kind.entry(ev.kind.as_str()).or_insert(0) += 1;
    }
    let sessions = sessions_from_events(events);
    AuditSummary {
        total_events: events.len() as u64,
        by_kind: by_kind
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        sessions: sessions.len() as u64,
        open_sessions: sessions.iter().filter(|s| !s.closed).count() as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{EventFilter, EventKind, LogEvent};
    use crate::SessionLogger;

    fn ev(kind: EventKind, ts: u64, user: Option<&str>, sid: Option<&str>, msg: &str) -> LogEvent {
        LogEvent {
            ts,
            pid: 100,
            uid: 1000,
            user: user.map(String::from),
            session_id: sid.map(String::from),
            kind,
            message: msg.into(),
            fields: vec![],
        }
    }

    #[test]
    fn filter_matches_all_dimensions() {
        let e = ev(EventKind::Command, 100, Some("alice"), Some("s1"), "ls -la");
        assert!(EventFilter::default().matches(&e));
        assert!(EventFilter {
            kind: Some(EventKind::Command),
            ..Default::default()
        }
        .matches(&e));
        assert!(!EventFilter {
            kind: Some(EventKind::Login),
            ..Default::default()
        }
        .matches(&e));
        assert!(EventFilter {
            user: Some("alice".into()),
            ..Default::default()
        }
        .matches(&e));
        assert!(!EventFilter {
            user: Some("bob".into()),
            ..Default::default()
        }
        .matches(&e));
        assert!(EventFilter {
            since: Some(50),
            until: Some(150),
            ..Default::default()
        }
        .matches(&e));
        assert!(!EventFilter {
            since: Some(101),
            ..Default::default()
        }
        .matches(&e));
        assert!(EventFilter {
            contains: Some("-la".into()),
            ..Default::default()
        }
        .matches(&e));
        assert!(!EventFilter {
            contains: Some("rm".into()),
            ..Default::default()
        }
        .matches(&e));
        assert!(EventFilter {
            session_id: Some("s1".into()),
            ..Default::default()
        }
        .matches(&e));
        assert!(!EventFilter {
            session_id: Some("s2".into()),
            ..Default::default()
        }
        .matches(&e));
    }

    #[test]
    fn sessions_derived_from_events() {
        let events = vec![
            ev(
                EventKind::SessionStart,
                10,
                Some("alice"),
                Some("s1"),
                "open",
            ),
            ev(EventKind::Command, 11, Some("alice"), Some("s1"), "ls"),
            ev(EventKind::Command, 12, Some("alice"), Some("s1"), "pwd"),
            ev(
                EventKind::SessionEnd,
                20,
                Some("alice"),
                Some("s1"),
                "close",
            ),
            ev(EventKind::SessionStart, 30, Some("bob"), Some("s2"), "open"),
        ];
        let sessions = sessions_from_events(&events);
        assert_eq!(sessions.len(), 2);
        let s1 = &sessions[0];
        assert_eq!(s1.id, "s1");
        assert!(s1.closed);
        assert_eq!(s1.event_count, 4);
        assert_eq!(s1.command_count, 2);
        let s2 = &sessions[1];
        assert!(!s2.closed);
        assert_eq!(s2.user.as_deref(), Some("bob"));
    }

    #[test]
    fn summary_counts() {
        let events = vec![
            ev(EventKind::SessionStart, 1, Some("a"), Some("s"), ""),
            ev(EventKind::Command, 2, Some("a"), Some("s"), "x"),
            ev(EventKind::Logout, 3, None, None, "bye"),
        ];
        let s = summarize(&events);
        assert_eq!(s.total_events, 3);
        assert_eq!(s.sessions, 1);
        assert_eq!(s.open_sessions, 1);
        let kinds: std::collections::HashMap<_, _> = s.by_kind.iter().cloned().collect();
        assert_eq!(kinds["session_start"], 1);
        assert_eq!(kinds["command"], 1);
        assert_eq!(kinds["logout"], 1);
    }

    #[test]
    fn event_kind_roundtrip() {
        for k in EventKind::ALL {
            assert_eq!(EventKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(EventKind::parse("bogus"), None);
    }

    #[test]
    fn logger_facade_logs_and_queries() {
        let dir = tempfile::tempdir().unwrap();
        let mut logger = SessionLogger::open(dir.path()).unwrap();
        logger
            .open_session("s1", Some("alice".into()), Some("tty1".into()))
            .unwrap();
        logger
            .log_command(
                Some("s1".into()),
                Some("alice".into()),
                &["ls".into(), "-la".into()],
                Some(0),
            )
            .unwrap();
        logger
            .close_session("s1", Some("alice".into()), None)
            .unwrap();
        let events = logger.all_events().unwrap();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].kind, EventKind::SessionStart);
        assert_eq!(events[1].kind, EventKind::Command);
        let sessions = logger.sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert!(sessions[0].closed);
        let summary = logger.summary().unwrap();
        assert_eq!(summary.total_events, 3);
    }
}
