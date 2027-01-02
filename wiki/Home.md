# SigmaOS-session-logger

Session and command audit logger — login/logout event journal, last(1)-style session queries, audit trail (systemd-logind-inspired)

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-session-logger`
- **Depends on:** `SigmaOS-system`
- **Test evidence:** `8 tests green (store append/query/rotation/corrupt-tail, event filter, session derivation, summary, facade); CLI e2e verified`
- **Next milestone:** watch/inotify tail mode, wtmp/utmp bridge, remote shipping

## Modules

- `event`
- `manager`
- `session`
- `store`

## Overview

Session and command audit logger for SigmaOS — an append-only JSONL audit
store with session tracking, filtered queries, and size-based rotation.
Inspired by auditd-style session/command logging and `last(1)` queries.

- **Category:** System Services
- **Engine:** session-logger
- **Language:** Rust
- **License:** GPL-3.0-or-later
- **Provides:** `sigmaos-session-logger`

## Features

- Seven event kinds: `session_start`, `session_end`, `command`, `login`,
  `logout`, `config_change`, `admin`
- Append-only JSONL store; every append `fsync`s the file
- Size-based rotation with a global keep-files cap (active + generations)
- Crash-safe reads: truncated/corrupt trailing lines are skipped
- Sessions reconstructed by replaying events (open/closed, counts)
- Filtered queries by kind, user, session, time range, and message text
- Summary aggregation (totals per kind, open sessions)
- CLI with `--json` output throughout

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

## Usage

```sh
export SIGMAOS_AUDIT_DIR=/var/log/sigmaos-audit   # or --log-dir DIR

sigmaos_session_logger open-session s1 --user alice --tty tty1
sigmaos_session_logger log command "ls -la /tmp" --session s1 --user alice --exit 0
sigmaos_session_logger close-session s1 --user alice --reason logout
sigmaos_session_logger sessions
sigmaos_session_logger events --kind command --json
sigmaos_session_logger summary
sigmaos_session_logger kinds
```

## Library

```rust
use sigmaos_session_logger_lib::SessionLogger;

let mut log = SessionLogger::open("/var/log/sigmaos-audit")?;
log.open_session("s1", Some("alice".into()), None)?;
log.log_command(Some("s1".into()), Some("alice".into()),
                &["id".into()], Some(0))?;
let sessions = log.sessions()?;
```

## Honest limits

This is a structured audit *record* store, not a syscall tracer: producers
(PAM hooks, shells, services) feed it events. No daemon/watch mode yet;
see STATUS.md for the roadmap.

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-session-logger)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
