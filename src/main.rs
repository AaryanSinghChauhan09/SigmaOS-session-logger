#![forbid(unsafe_code)]

//! `sigmaos-session-logger` — audit log CLI.

use sigmaos_session_logger_lib::{EventFilter, EventKind, LogEvent, SessionLogger};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
sigmaos-session-logger — session & command audit logger

USAGE:
    sigmaos-session-logger [OPTIONS] <COMMAND>

COMMANDS:
    open-session <SID> [--user U] [--tty TTY]
    close-session <SID> [--user U] [--reason R]
    log <KIND> <MESSAGE> [--user U] [--session SID] [--exit N]
    events [--kind K] [--user U] [--session SID] [--since TS] [--until TS]
           [--contains TEXT] [--json]
    sessions [--json]
    summary [--json]
    kinds

OPTIONS:
    --log-dir DIR    Audit log directory (default: /var/log/sigmaos-audit,
                     or $SIGMAOS_AUDIT_DIR)
    --json           Machine-readable output where supported
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sigmaos-session-logger: {e}");
            ExitCode::FAILURE
        }
    }
}

fn log_dir(args: &[String]) -> PathBuf {
    if let Some(i) = args.iter().position(|a| a == "--log-dir") {
        if let Some(v) = args.get(i + 1) {
            return PathBuf::from(v);
        }
    }
    std::env::var("SIGMAOS_AUDIT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/var/log/sigmaos-audit"))
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn opt_value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn positional(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with("--") {
            // skip flag and its value when the flag takes one
            let takes_val = matches!(
                a.as_str(),
                "--log-dir"
                    | "--user"
                    | "--tty"
                    | "--reason"
                    | "--session"
                    | "--kind"
                    | "--since"
                    | "--until"
                    | "--contains"
                    | "--exit"
            );
            i += if takes_val { 2 } else { 1 };
            continue;
        }
        out.push(a.clone());
        i += 1;
    }
    out
}

fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() || has_flag(args, "--help") || has_flag(args, "-h") {
        print!("{USAGE}");
        return Ok(());
    }
    let pos = positional(args);
    let cmd = pos.first().map(String::as_str).unwrap_or("");
    let rest = &pos[1..];
    let json = has_flag(args, "--json");
    let dir = log_dir(args);
    let mut logger = SessionLogger::open(&dir).map_err(|e| e.to_string())?;

    match cmd {
        "open-session" => {
            let sid = rest.first().ok_or("open-session needs <SID>")?;
            logger
                .open_session(
                    sid.clone(),
                    opt_value(args, "--user"),
                    opt_value(args, "--tty"),
                )
                .map_err(|e| e.to_string())?;
            println!("session {sid} opened");
        }
        "close-session" => {
            let sid = rest.first().ok_or("close-session needs <SID>")?;
            logger
                .close_session(
                    sid.clone(),
                    opt_value(args, "--user"),
                    opt_value(args, "--reason"),
                )
                .map_err(|e| e.to_string())?;
            println!("session {sid} closed");
        }
        "log" => {
            let kind_s = rest.first().ok_or("log needs <KIND> <MESSAGE>")?;
            let kind = EventKind::parse(kind_s)
                .ok_or_else(|| format!("unknown kind '{kind_s}' (see 'kinds')"))?;
            if rest.len() < 2 {
                return Err("log needs <MESSAGE>".into());
            }
            let msg = rest[1..].join(" ");
            let mut ev = LogEvent::new(kind, msg);
            ev.user = opt_value(args, "--user");
            ev.session_id = opt_value(args, "--session");
            if let Some(c) = opt_value(args, "--exit") {
                if let Ok(code) = c.parse::<i32>() {
                    ev.fields.push(("exit".into(), code.to_string()));
                }
            }
            logger.log(ev).map_err(|e| e.to_string())?;
            println!("logged {kind_s}");
        }
        "events" => {
            let mut filter = EventFilter::default();
            if let Some(k) = opt_value(args, "--kind") {
                filter.kind =
                    Some(EventKind::parse(&k).ok_or_else(|| format!("unknown kind '{k}'"))?);
            }
            filter.user = opt_value(args, "--user");
            filter.session_id = opt_value(args, "--session");
            filter.since = opt_value(args, "--since").and_then(|v| v.parse().ok());
            filter.until = opt_value(args, "--until").and_then(|v| v.parse().ok());
            filter.contains = opt_value(args, "--contains");
            let events = logger.events(&filter).map_err(|e| e.to_string())?;
            if json {
                println!("{}", serde_json::to_string_pretty(&events).unwrap());
            } else {
                for e in &events {
                    println!(
                        "{} {:>5} {:>5} {:<14} {}",
                        e.ts,
                        e.pid,
                        e.uid,
                        e.kind.as_str(),
                        e.message
                    );
                }
                println!("-- {} event(s)", events.len());
            }
        }
        "sessions" => {
            let sessions = logger.sessions().map_err(|e| e.to_string())?;
            if json {
                println!("{}", serde_json::to_string_pretty(&sessions).unwrap());
            } else {
                for s in &sessions {
                    let state = if s.closed { "closed" } else { "open" };
                    println!(
                        "{:<12} {:<10} {:<6} {} events ({} cmds) since {}",
                        s.id,
                        s.user.as_deref().unwrap_or("-"),
                        state,
                        s.event_count,
                        s.command_count,
                        s.started_ts
                    );
                }
                println!("-- {} session(s)", sessions.len());
            }
        }
        "summary" => {
            let s = logger.summary().map_err(|e| e.to_string())?;
            if json {
                println!("{}", serde_json::to_string_pretty(&s).unwrap());
            } else {
                println!("total events: {}", s.total_events);
                for (k, v) in &s.by_kind {
                    println!("  {k}: {v}");
                }
                println!("sessions: {} ({} open)", s.sessions, s.open_sessions);
            }
        }
        "kinds" => {
            for k in EventKind::ALL {
                println!("{}", k.as_str());
            }
        }
        _ => {
            print!("{USAGE}");
            return Err(format!("unknown command '{cmd}'"));
        }
    }
    Ok(())
}
