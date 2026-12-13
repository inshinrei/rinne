# Rinne

Rinne is a game engine in Rust. The old codename was Engine-Y. The workspace also contains one test game, which exists to exercise the engine.

Architecture is not chosen. Design docs live outside this repository. The repo owner approves architecture decisions. Do not add engine dependencies. Do not choose an ECS, a renderer, a windowing crate, or any other engine architecture unless that decision is already approved.

## Layout

- `crates/rinne` is the engine library. It is a placeholder.
- `games/test-a16277` is the test game binary. `test-a16277` is a placeholder name. It depends on `rinne`.
- The root `Cargo.toml` is a virtual workspace. Shared package metadata, lints, and dependencies live there.

## Commands

Run these from the repository root. The primary development machine is macOS on Apple Silicon. The same commands work on Linux and Windows. Console targets are out of scope.

```bash
cargo run -p test-a16277
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Toolchain

Rust is pinned to 1.100.1 in `rust-toolchain.toml` and in `rust-version` on the workspace package. The pin includes rustfmt and clippy. The edition is 2024, which is the latest stable edition on 1.100.1. The workspace resolver is 3.

Do not bump the toolchain or the edition unless the repo owner approves it.

## Code style

`rustfmt.toml` is the formatter. Clippy settings are in `clippy.toml`. Lint levels are `[workspace.lints]` in the root `Cargo.toml`. CI denies clippy warnings.

Keep each change small. Remove unused code before adding new code. Prefer a structure that makes the behavior obvious. Do not add comments that restate the code.

For non-trivial work, use pstack. Start with poteto-mode. Use architect before a change that crosses a function boundary. Use foundational-thinking before choosing core types or data structures. Use subtract-before-you-add before adding surface area.

## License

This repository has no license file. Do not add one unless the repo owner asks.
