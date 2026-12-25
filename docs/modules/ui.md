# module: ui (debug overlay, tuning; HUD until game_ui lands)

**0.20 (D36, approved 2026-12-16):** egui is debug-only. Game HUD and menus (title, pause, settings, confirm) belong to the new L4 module `game_ui` (proposals/game-ui.md (kept outside the repo) §8 has its types), drawn in pass 4 between `fx_speed` and egui. `hud()` moves to `game_ui`; the debug readouts (speed, mode) stay in an egui F1 panel. Game UI runs after the R-142 feel sign-off (P19). **0.22 (D39):** the game UI font ships as a TTF asset file in the game folder, loaded through the asset system and hot-reloadable (not `include_bytes!`); the ground ring decal under the lock-on target is render's, in pass 2 (render.md).

Layer L4. Depends on: egui, egui-wgpu, everything it inspects. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).

R-031 ships `DebugUi` with `visible`, `panels`, and `overlays`. `draw` takes the world, `Time`, `Diagnostics`, and `FixedStepper`. It does not take `Ctx`. Hidden, it returns before egui and allocates 0. Open, it draws Stats (fps, p99, the last 120 frame times), Character (the first character's horizontal and vertical speed, or "none"), and Time (Pause, Step, Slow, tick rate, scale). Fade-in is off, because the first egui window frame is a sizing pass. Overlay flags are stored and not drawn. `scope!("ui.draw")` runs only while drawing. On this machine the open draw median was 0.034 ms, under the 0.60 ms cap. Desktop `modules/ui.md` differed by a `proposals/` link, which was not copied. Desktop was not edited.

R-032 adds private `tuning_dirty` on `DebugUi`. It starts false. `PanelFlags::TUNING` is on by default. `draw` is generic over `TuneFile` and `TunableFields`, and it still does not take `Ctx`. Hidden, it returns before egui and before the Tuning panel, and it allocates 0. Open, it draws Tuning after Time. `tunables_editor` fills `ArrayVec<TunField, 128>` and adds one slider per field. The slider sets `tuning_dirty` when the `f32` changes. Save writes the file and clears the flag. Revert reloads the file and clears it. Reset sets `Tunables::default()` in memory, sets the flag, and does not write. The panel shows `unsaved` while the flag is set, and it shows `TuneFile::error` when that is set. A failed hot reload does not set that error. It warns once for that mtime. With `parkour` off, the overlay passes `NoTune`. Only the seven ground fields are sliders. Profile editing stays later. Desktop `modules/ui.md` differed by a `proposals/` link, which was not copied. Desktop was not edited.

R-034 draws the Stats rows from `Diagnostics::rows`. The graph is the last 240 frame times. Frame and tick p50 and p99 come from the latch cache, which refreshes at 4 Hz. An absent row prints `n/a` and keeps the normal color. A row over its performance.md §2.2 budget is red. The panel prints `gpu n/a` while `GpuTimings.valid` is false. On this machine an open 600-frame draw stayed at 484 Ui allocs per frame, head equal to tail. `perf/baseline.ron` records that median, and the test caps a later run at that value plus 10 percent. Desktop `modules/ui.md` differed by a `proposals/` link, which was not copied. Desktop was not edited.

## Types
```rust
pub struct DebugUi { pub visible: bool, pub panels: PanelFlags, pub overlays: OverlayFlags, tuning_dirty: bool }
#[derive(Copy, Clone, Eq, PartialEq)] pub struct PanelFlags(pub u32);
impl PanelFlags {
    pub const STATS: Self = Self(1 << 0);
    pub const CHARACTER: Self = Self(1 << 1);
    pub const TUNING: Self = Self(1 << 2);
    pub const TIME: Self = Self(1 << 3);
    pub const LEVEL: Self = Self(1 << 4);
    pub const REPLAY: Self = Self(1 << 5);
}
impl std::ops::BitOr for PanelFlags { type Output = Self; fn bitor(self, rhs: Self) -> Self; }
impl PanelFlags { pub const fn contains(self, f: Self) -> bool; pub const fn with(self, f: Self) -> Self; pub const fn without(self, f: Self) -> Self; }
#[derive(Copy, Clone, Eq, PartialEq)] pub struct OverlayFlags(pub u32);
impl OverlayFlags {
    pub const QUERIES: Self = Self(1 << 0);
    pub const GROUND: Self = Self(1 << 1);
    pub const VELOCITY: Self = Self(1 << 2);
    pub const CAPSULE: Self = Self(1 << 3);
    pub const ZONES: Self = Self(1 << 4);
    pub const TRAIL: Self = Self(1 << 5);
}
impl std::ops::BitOr for OverlayFlags { type Output = Self; fn bitor(self, rhs: Self) -> Self; }
impl OverlayFlags { pub const fn contains(self, f: Self) -> bool; pub const fn with(self, f: Self) -> Self; pub const fn without(self, f: Self) -> Self; }
impl DebugUi {
    pub fn draw(&mut self, egui: &egui::Context, ctx: &mut Ctx);
}
pub fn tunables_editor<T: TunableFields>(ui: &mut egui::Ui, t: &mut T) -> bool;     // returns changed
pub trait TunableFields { fn fields<'a>(&'a mut self, out: &mut ArrayVec<TunField<'a>, 128>); }   // hand-written per group, no reflection, no per-frame Vec
pub struct TunField<'a> { pub name: &'static str, pub unit: &'static str, pub value: &'a mut f32, pub range: RangeInclusive<f32> }
pub fn hud(egui: &egui::Context, pose: &LocomotionPose, time: &Time);                // crosshair, speed, mode
```
The app fills `egui::RawInput` from winit events. This module does not take a dependency on `egui-winit`.

## Panels
| Panel | Contents |
|---|---|
| Stats | fps, frame/tick p50 p99 graph, CPU rows vs budget (performance.md §2.2), GPU pass ms, ticks/frame, queries/tick, draw calls, instances, allocs per tick/frame by tag, arena high-water, ring usage, CPU/GPU asset bytes, RSS, overflow drops |
| Character | mode, stance, speed (h/v), ground info, timers, last 20 events, wall/ledge info |
| Tuning | every Tunables group as sliders, Save (→ tuning.ron), Revert, Reset defaults. **0.4:** Profile editor: a Profile selector (engine defaults / feel.ron), sliders for every profile group incl. camera/anim/fx, shows which fields the profile overrides, Save writes overrides only |
| Feel | 0.4: live readouts for the feel checks (feel.md §6): speed, time to 90 % speed, jump apex, wall-run duration and speed loss, camera lag, FOV, roll; a "record 5 s" button writes a trace CSV |
| Time | pause, step, slow-mo 0.1–2×, tick rate readout |
| Level | zone list → teleport, reload level, toggle zone labels |
| Replay | record/stop/play, file name, scrub tick |
## Left out
In `ui` (egui): game menus, fonts beyond egui default, localization, retained-mode UI. Game menus, game fonts and world-space markers are `game_ui` (D36). Localization (Japanese, shaping, CJK, RTL) is deferred past the milestone.

## Performance & memory
- **Hot path:** DebugUi::draw and hud once per frame, only when visible. When hidden, draw returns immediately and costs nothing (0 allocations).
- **Allocation policy:** UI hidden: zero. UI open: egui allocates (tessellation, label strings); this runs under AllocTag::Ui and is capped at the measured baseline + 10 % (R-034), not zero. Our own code in the panels avoids per-frame Strings: numbers are formatted into ArrayString<N> or the frame arena, tunable fields are collected into a fixed ArrayVec, history graphs read the Ring buffers in place. hud() draws crosshair/speed/mode with no heap use.
- **Data layout:** panels read Diagnostics arrays and counters (flat); TunField is {&'static str, &'static str, &mut f32, range}.
- **Budget share:** F7 = 0.55 ms per frame with panels open, 0 hidden; GPU G5 0.25 ms.
- **Measured by:** scope ui.draw, Counter::FrameAllocsUi, a test that draws the UI headless (egui Context only) for 600 frames and checks the alloc count is stable (no growth).
