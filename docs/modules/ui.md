# module: ui (debug overlay, tuning, HUD)

Layer L4. Depends on: egui, egui-wgpu, everything it inspects. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).


## Types
```rust
pub struct DebugUi { pub visible: bool, pub panels: PanelFlags, pub overlays: OverlayFlags, tuning_dirty: bool }
bitflags! { pub struct PanelFlags: u32 { const STATS; const CHARACTER; const TUNING; const TIME; const LEVEL; const REPLAY; } }
bitflags! { pub struct OverlayFlags: u32 { const QUERIES; const GROUND; const VELOCITY; const CAPSULE; const ZONES; const TRAIL; } }
impl DebugUi {
    pub fn draw(&mut self, egui: &egui::Context, ctx: &mut Ctx);
}
pub fn tunables_editor<T: TunableFields>(ui: &mut egui::Ui, t: &mut T) -> bool;     // returns changed
pub trait TunableFields { fn fields<'a>(&'a mut self, out: &mut ArrayVec<TunField<'a>, 128>); }   // hand-written per group, no reflection, no per-frame Vec
pub struct TunField<'a> { pub name: &'static str, pub unit: &'static str, pub value: &'a mut f32, pub range: RangeInclusive<f32> }
pub fn hud(egui: &egui::Context, pose: &LocomotionPose, time: &Time);                // crosshair, speed, mode
```
## Panels
| Panel | Contents |
|---|---|
| Stats | fps, frame/tick p50 p99 graph, CPU rows vs budget (performance.md §2.2), GPU pass ms, ticks/frame, queries/tick, draw calls, instances, allocs per tick/frame by tag, arena high-water, ring usage, CPU/GPU asset bytes, RSS, overflow drops |
| Character | mode, stance, speed (h/v), ground info, timers, last 20 events, wall/ledge info |
| Tuning | every Tunables group as sliders, Save (→ tuning.ron), Revert, Reset defaults. **v4:** Profile editor: a Profile selector (engine defaults / tachyon.ron), sliders for every profile group incl. camera/anim/fx, shows which fields the profile overrides, Save writes overrides only |
| Feel | v4: live readouts for the feel checks (feel.md §6): speed, time to 90 % speed, jump apex, wall-run duration and speed loss, camera lag, FOV, roll; a "record 5 s" button writes a trace CSV |
| Time | pause, step, slow-mo 0.1–2×, tick rate readout |
| Level | zone list → teleport, reload level, toggle zone labels |
| Replay | record/stop/play, file name, scrub tick |
## Left out
Game menus, fonts beyond egui default, localization, retained-mode UI.

## Performance & memory
- **Hot path:** DebugUi::draw and hud once per frame, only when visible. When hidden, draw returns immediately and costs nothing (0 allocations).
- **Allocation policy:** UI hidden: zero. UI open: egui allocates (tessellation, label strings); this runs under AllocTag::Ui and is capped at the measured baseline + 10 % (R-034), not zero. Our own code in the panels avoids per-frame Strings: numbers are formatted into ArrayString<N> or the frame arena, tunable fields are collected into a fixed ArrayVec, history graphs read the Ring buffers in place. hud() draws crosshair/speed/mode with no heap use.
- **Data layout:** panels read Diagnostics arrays and counters (flat); TunField is {&'static str, &'static str, &mut f32, range}.
- **Budget share:** F7 = 0.55 ms per frame with panels open, 0 hidden; GPU G5 0.25 ms.
- **Measured by:** scope ui.draw, Counter::FrameAllocsUi, a test that draws the UI headless (egui Context only) for 600 frames and checks the alloc count is stable (no growth).
