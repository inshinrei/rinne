# Rinne

Rinne is a game engine in Rust.

This repository is a Cargo workspace. `crates/rinne` is the engine library. `games/test-a16277` is a small test game that exists to exercise the engine. `test-a16277` is a placeholder name. Both crates are placeholders that compile. Approved decisions are in `docs/decisions.md`. The dependency allowlist is in `AGENTS.md`.

Primary development is on macOS (Apple Silicon). The workspace also builds on Linux and Windows. Console targets are out of scope.

## Layout

| Path | Package | Role |
| --- | --- | --- |
| `crates/rinne` | `rinne` | Engine library |
| `games/test-a16277` | `test-a16277` | Test game binary |

Shared package metadata, dependencies, and lints are in the root `Cargo.toml`.

## Requirements

Rust 1.100.1, with rustfmt and clippy. `rust-toolchain.toml` pins that toolchain. With rustup, the first Cargo command in this directory installs it.

## Build and run

On macOS, from the repository root:

```bash
cargo run -p test-a16277
```

The same command works on Linux and Windows.

## Checks

From the repository root:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

On Linux, opening a window needs a display: `xvfb-run -a cargo test --workspace`. The close test also needs `wmctrl` and a window manager.

CI runs those checks, a workspace build, and `cargo run -p test-a16277` on macOS and Linux.
