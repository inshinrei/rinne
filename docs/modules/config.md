# module: config (serialization)

Layer L0. Depends on: serde, ron. Status: APPROVED 2026-12-14 (see decisions.md); **0.4: adds the character `Profile` (D22) and the camera/anim/FX groups (D23).** Signatures are sketches (no bodies).


## Types
```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct EngineConfig { pub version: u32, pub window: WindowConfig, pub tick_hz: u32, pub max_ticks_per_frame: u32,
                          pub msaa: u32, pub shadow_map_size: u32, pub asset_root: PathBuf, pub hot_reload: bool,
                          pub log_filter: String, pub budgets: MemBudgets /* mem.md: arena sizes, pool/ring capacities, asset caps */ }
pub fn load<T: DeserializeOwned>(path: &Path) -> Result<T, ConfigError>;
pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), ConfigError>;   // pretty RON, atomic write: unique tmp file beside `path` (`.{pid}.{n}.tmp`), then rename; the tmp file is removed if the write or rename fails
pub struct ConfigError { pub path: PathBuf, pub line: Option<usize>, pub col: Option<usize>, pub kind: ConfigErrorKind, pub msg: String }
pub enum ConfigErrorKind { NotFound, Parse, Io, Version, Range }   // Display: `path:line:col: msg` for Parse, `path: msg` otherwise. Range has no line or column. `msg` is `{field}: {value} out of range`.
pub struct LoadedConfig { pub config: EngineConfig, pub warning: Option<ConfigError> }
impl EngineConfig { pub fn load_or_create(path: &Path) -> Result<LoadedConfig, ConfigError>; }   // missing file: write defaults; permission or read-only failure: defaults plus warning, file untouched; missing directory, a parent that is a file, a bad file, or a budget `check` failure: error, file untouched
// R-004 (main 019e7c7): EngineConfig is `version` + `log_filter` with `#[serde(default, deny_unknown_fields)]`; `budgets` landed with R-005. A missing `version` defaults to VERSION = 1. A leading UTF-8 BOM is stripped on read. `load` is generic over any DeserializeOwned type.
// R-010: `window: WindowConfig` is defined here so `config` stays headless and does not import `platform`. Shipped fields: `title: String` (default `rinne`), `size: (u32, u32)` physical pixels (default `(1280, 720)`). Each side must be in `1..=16_384`. `load_or_create` and `run` reject any other side with `path: size: {value} out of range` and do not open a window. `load` does not check it. A missing `window` uses the default, so an older `rinne.ron` still loads. `vsync` and `fullscreen` arrive in R-011 with the surface. `load_or_create` runs `MemBudgets::check` after a version match and on the missing-file path. `load` does not.

// 0.4 (D22): overrides-only profile. Layering: Tun::default() (engine) <- profile (RON, only the fields it names) -> compiled once into Tun + MomentumTable.
pub fn load_profile<M: MoveSet>(path: &Path) -> Result<Profile<M::Tun>, ConfigError>;   // serde(default) per group; unknown field = error with line
pub fn apply_profile<M: MoveSet>(ctrl: &mut Controller<M>, p: Profile<M::Tun>);          // between ticks only; no allocation (fixed ArrayVec tables)
```
Profile groups (one RON struct per module group, each `#[serde(default)]`): `ground`, `air`, `jump`, `landing`, `wallrun`, `dash`, `slide`, `traversal`, `pad`, `momentum` (rule table), `camera` (CameraFeel), `anim` (AnimTun), `fx` (FxTun), plus game-defined extra groups for custom moves (`#[serde(flatten)] extra: M::Extra`). The exact keys and reference values are in feel.md §2 and the profile example in modules/character.md.
No `Box<dyn>` and no maps: `Profile<T>` is a plain struct (≈ 2 KiB) plus the 64-rule momentum table.

## Files (game-side, under `games/test-a16277/assets/`)
| File | Type | Hot reload |
|---|---|---|
| `rinne.ron` | `EngineConfig`; beside the executable (`target/debug/` under `cargo run`); `RINNE_CONFIG` names another file | no (restart) |
| `input.ron` | `input::Bindings` | yes |
| `tuning.ron` | `parkour::Tunables` (engine defaults + local edits) | yes + saved from UI |
| `profiles/feel.ron` | `Profile<ParkourTun>` (overrides only; reference feel, feel.md) | yes (watcher → `apply_profile` at the next tick boundary; parse error keeps the old profile and shows the error in the UI) |
| `levels/range.ron` | `level::LevelDesc` | yes |

## Invariants
- Every file has `version`; a mismatch is an error with the path (a version error has no line). `EngineConfig` reads the version before reporting an unknown field, so a newer file says "found 2".
- Missing file → write defaults and continue (first run works with no assets edited). If the directory refuses the write with a permission or read-only error, `warning` is set, the file stays missing, and the run continues with the defaults. A missing directory, or a parent that is a file, is an error. Other create failures are errors too. A missing profile means engine defaults, not an error.
- A parse error prints `path:line:col: msg` with `eprintln!` (loading runs before the subscriber exists) and the game exits 1.
- Profile compile validates: rule table ≤ 64, every referenced move name exists in the `MoveSet`, every tunable in its range (e.g. `dash.time > 0`, `wallrun.entry_angle_min < max`); errors carry the RON path and line.

## Left out
Save games, user settings UI, migrations beyond a version check.

## Performance & memory
- **Hot path:** none. load/save run at startup, hot reload and Save in the UI.
- **Allocation policy:** cold path, allocation allowed. Loaded structs are moved into their owners (Tunables is assigned between ticks, not cloned per tick). EngineConfig.budgets is the single source of capacities for every pre-sized buffer, so changing a budget never needs a code change.
- **Data layout:** Tunables is one flat struct of f32/bool groups (about 450 B) read by reference in the tick; no maps, no strings after parsing.
- **Budget share:** 0 per frame; tuning.ron hot reload applies within 1 s (S6) and costs one parse (< 1 ms) off the tick.
- **0.4:** profile apply is a struct move + one `ArrayVec` copy (< 2 KiB) at a tick boundary; parse ≤ 1 ms; the S6 1-second reload gate covers profiles. The profile editor panel (tooling.md) writes only the fields that differ from the defaults.
- **Measured by:** unit tests; a reload test asserts the tick after a profile reload still allocates 0 and the replay hash of an input recording changes only when the profile changes.
