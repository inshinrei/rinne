# Rinne

Rinne is a game engine in Rust. The workspace also contains one test game, which exists to exercise the engine.

Decisions D0 through D28 are approved. The log is `docs/decisions.md`. The design docs live in `docs/`.

## Dependencies

Add a crate only when this list names it. Shared dependencies belong in the workspace `Cargo.toml`. The task that first uses a crate pins its version, runs `cargo tree -e features -i <crate>`, and does not widen the Features cell.

A cell that lists feature names means `default-features = false` and exactly those features. `defaults` means the crate's own defaults and no further features.

| Crate | Gate | Features | Decision |
| --- | --- | --- | --- |
| arrayvec | always | defaults | D21 |
| bumpalo | always | `collections` | D21 |
| bytemuck | always, render only | defaults | render.md `FrameRing::push` |
| criterion | dev-dependency | `cargo_bench_support` | D21 |
| dhat | feature `dhat-heap` | defaults | D21, performance.md section 7.1 |
| egui | always | defaults | D15 |
| egui-wgpu | always | `macos-window-resize-jitter-fix` | D15 |
| gilrs | always | defaults | D4 |
| glam | always | `std` | D7 |
| gltf | always | defaults | D13 |
| hecs | always | defaults | D3 |
| image | always | `png` | D13 |
| kira | feature `audio` | `cpal`, `ogg`, `vorbis` | D18 |
| notify | feature `dev` | defaults | D13 |
| rapier3d | always | `dim3`, `f32`, `std` | D8 |
| ron | always | defaults | D16 |
| rustc-hash | always | defaults | D21 |
| serde | always | `std`, `derive` | D16 |
| serde_json | feature `audio` | defaults | D21 |
| smallvec | always | defaults | D21, performance.md section 10 |
| tracy-client | feature `tracy` | defaults | D17 |
| tracing | always | defaults | D17 |
| tracing-subscriber | game binary | `std`, `fmt`, `ansi`, `env-filter` | D17 |
| wgpu | always | `std`, `metal`, `dx12`, `vulkan`, `wgsl` | D5 |
| winit | always | defaults | D4 |

`serde_json` parses `bank.json` only. Human-edited files stay RON.

`smallvec` is for cold lists that rarely spill. `Children` is the example in the design.

`tracing` is for logs. Tick and frame code does not open tracing spans. The engine crate does not depend on `tracing-subscriber`. The game binary installs that subscriber before `run`.

`image` itself enables `png` only. gltf's default import also enables `image/jpeg`. Authored assets stay PNG, and the validator warns on other formats. `kira` decodes OGG Vorbis and plays through `cpal`. `criterion` does not enable `plotters` or `rayon`. It pulls `clap`, `serde_json`, `tinytemplate`, `ciborium`, and `criterion-plot`, among others, into the dev tree. Those are dev-only transitive crates, not direct dependencies, and `serde_json` stays allowlisted only for `bank.json`. `glam` is the f32 types in `std`; `all-types` stays off. `rapier3d` does not enable `parallel`. Its `std` feature turns on `thiserror` transitively, which is not a direct dependency. `ron`'s default features pull `bitflags`, `typeid`, `serde_derive`, and `serde_core` transitively, which are not direct dependencies. `hecs`'s default features pull `foldhash`, `hashbrown`, and `spin` transitively, which are not direct dependencies. `wgpu` is the native backends for macOS, Linux, and Windows. `gles` stays off because it pulls `glow`. `webgpu` stays off because it pulls wasm. `egui-wgpu` defaults turn `wgpu/default` and `wgpu/webgl` back on, so its defaults are off too. R-031 pins `egui` and `egui-wgpu` at `=0.38.1` with that feature set. `macos-window-resize-jitter-fix` still enables wgpu features `std`, `wgsl`, and `web`. R-011 pins `wgpu` 30, the major `egui-wgpu` 0.38 depends on, so the build has one `wgpu`. Move to 31 when an `egui-wgpu` release depends on it. Do not enable `egui`'s `rayon` feature. `tracy-client` keeps its defaults; they are compiled only with the `tracy` feature.

`rapier3d` is the collision world and the query pipeline. The milestone does not simulate dynamic bodies. Physics uses rapier3d's re-exported `parry` and `na` modules.

`bytemuck` is for `Pod` casts when render writes GPU rings. Other modules do not use it.

The app builds `egui::RawInput` from winit events. `Game::init` and `run` return `RinneError`. `PanelFlags` and `OverlayFlags` are `u32` newtypes.

`tracy-client` is the crates.io name of the `rust_tracy_client` repository named in D17.

Do not add a direct dependency on `anyhow`, `assert_no_alloc`, `ash`, `avian`, `bevy_ecs`, `bitflags`, `egui-winit`, `env_logger`, `glow`, `hot-lib-reloader`, `mlua`, `nalgebra`, `parry3d`, `puffin`, `rhai`, `rodio`, `thiserror`, or `ultraviolet`. Do not add an SDL or glfw binding.

Feature flags `audio`, `dev`, `tracy`, `dhat-heap`, `alloc-count`, and `parkour` are gates on this list. `audio` and `parkour` are on by default. R-002 creates `audio`, `dev`, `tracy`, `alloc-count`, and `parkour`. The task that first needs `dhat-heap` creates it.

## Performance

Every PR answers the checklist in `docs/performance.md` section 8. `n/a` is an answer.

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
cargo bench -p rinne
scripts/perf.sh <base-ref>   # A/B against a base ref; add --ci for the hosted-runner threshold
```

On Linux, opening a window needs a display: `xvfb-run -a cargo test --workspace`.

## Toolchain

Rust is pinned to 1.100.1 in `rust-toolchain.toml` and in `rust-version` on the workspace package. The pin includes rustfmt and clippy. The edition is 2024, which is the latest stable edition on 1.100.1. The workspace resolver is 3.

Do not bump the toolchain or the edition unless the repo owner approves it.

## Code style

`rustfmt.toml` is the formatter. Clippy settings are in `clippy.toml`. Lint levels are `[workspace.lints]` in the root `Cargo.toml`. CI denies clippy warnings.

Keep each change small. Remove unused code before adding new code. Prefer a structure that makes the behavior obvious. Do not add comments that restate the code.

For non-trivial work, use pstack. Start with poteto-mode. Use architect before a change that crosses a function boundary. Use foundational-thinking before choosing core types or data structures. Use subtract-before-you-add before adding surface area.

## License

This repository has no license file. Do not add one unless the repo owner asks.
