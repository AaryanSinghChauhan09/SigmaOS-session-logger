# SigmaOS-session-logger

Session and command audit logger — login/logout event journal, last(1)-style session queries, audit trail (systemd-logind-inspired)

- **Category:** System Services
- **Engine:** session-logger
- **Tier:** 2
- **Language:** Rust
- **Provides:** `sigmaos-session-logger`

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## Build & Test

```sh
cargo build
cargo test
```

## Contract

This component declares its interface in `COMPONENT.toml`:

- `provides` — capabilities other components may depend on
- `depends_on` — component names this component requires

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).
