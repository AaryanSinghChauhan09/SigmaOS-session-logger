# SigmaOS-session-logger — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-session-logger` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Session and command audit logger — login/logout event journal, session tracking, filtered event queries (auditd-inspired)
- **Working State**: Working — CLI verified end-to-end
- **Declared Maturity**: Beta
- **Test Evidence**: 8 tests green (JSONL append/query, size rotation with global prune, crash-truncated tail recovery, event filter dimensions, session derivation, summary aggregation, facade); CLI smoke-tested (open-session/log/close-session/sessions/summary/events/--json)
- **Next Milestone**: inotify watch/tail mode, wtmp/utmp-compatible records, log shipping, per-kind rate limiting
- **CI Workflows**: scaffold workflows present; candidate for `cargo test` matrix
- **Git State**: Local commit; GitHub repo creation pending (rate limit)

## 2. What's implemented

7-kind event model (`session_start`/`session_end`/`command`/`login`/`logout`/`config_change`/`admin`) · append-only JSONL store with size-based rotation and cross-generation prune · crash-safe recovery (corrupt tail lines skipped) · session state derived by event replay (open/closed, event+command counts) · filtered queries (kind/user/session/since/until/contains) · summary aggregation · `SessionLogger` facade stamping pid/ts · full `--json` CLI (`open-session`, `close-session`, `log`, `events`, `sessions`, `summary`, `kinds`).

## 3. Architecture

`event` (model+filter) / `store` (JSONL+rotation) / `session` (replay+summary) / `manager` (facade) modules; no unsafe; chrono-free date derivation.

## 4. Honest limits

Log directory defaults to `/var/log/sigmaos-audit` (or `--log-dir`/`SIGMAOS_AUDIT_DIR`); no daemon/watch mode yet — callers invoke the CLI or library per event. Not a syscall-level auditd replacement.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** watch/inotify tail mode, wtmp/utmp bridge, remote shipping
- **Test evidence:** 8 tests green (store append/query/rotation/corrupt-tail, event filter, session derivation, summary, facade); CLI e2e verified
- Declared next milestone: watch/inotify tail mode, wtmp/utmp bridge, remote shipping
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
