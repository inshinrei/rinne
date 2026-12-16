# Open questions — ranked (decide top-down)

Status 2026-12-14: all 11 questions are **resolved**. Ivan approved the recommended option for D0–D20 ("lets go with yours"). Kept for the record.

Each blocks the tasks listed. Recommendation first.

### Q1. Character controller approach (D9) — blocks R-025, P4–P6 — **RESOLVED 2026-12-14**: approved as recommended (D9, see [decisions.md](decisions.md))
- **Recommend B: custom kinematic collide-and-slide on Rapier queries + explicit state machine.** One owner of motion, exact control, deterministic, debuggable.
- A: Rapier KinematicCharacterController + states: fastest start, two owners of motion, fewer hooks.
- C: dynamic floating body (tnua-style): natural with props, fights precise timings.

### Q2. Physics/collision library (D8) — blocks R-040 — **RESOLVED 2026-12-14**: approved as recommended (D8, see [decisions.md](decisions.md))
- **Recommend Rapier3D as collision world + queries only.** BVH, casts, contacts; dynamics later in the same world.
- parry3d only: same math, we build the broadphase. Custom: dies at the first mesh collider.

### Q3. World model (D3) — blocks R-021 — **RESOLVED 2026-12-14**: approved as recommended (D3, see [decisions.md](decisions.md))
- **Recommend hecs + plain-fn systems.** Tiny, explicit order.
- bevy_ecs: richer, heavier, regrows Bevy. No ECS (typed structs): smallest now, no generic hierarchy for glTF later.

### Q4. Crate layout (D1) — blocks R-002 — **RESOLVED 2026-12-14**: approved as recommended (D1, see [decisions.md](decisions.md))
- **Recommend one `rinne` crate with layered modules + features.** Least ceremony; split to `rinne_sim` + `rinne` later if needed.
- Crate per subsystem: hard boundaries, lots of Cargo churn now.

### Q5. Tick rate (D2) — blocks R-020 — **RESOLVED 2026-12-14**: approved as recommended (D2, see [decisions.md](decisions.md))
- **Recommend fixed 120 Hz.** Lower input latency, matches ProMotion; cost is negligible for one character.
- 60 Hz: half the sim work, +8 ms latency. Either way tests run at both.

### Q6. Level format (D14) — blocks R-041 — **RESOLVED 2026-12-14**: approved as recommended (D14, see [decisions.md](decisions.md))
- **Recommend RON primitives + hot reload.** Edit-save-see < 1 s; render and collider from the same numbers.
- Rust code: compile-checked, rebuild per tweak. Blender→glTF: real pipeline, slow for grey-boxing (later as an entry type).

### Q7. Shading for the milestone (D6) — blocks R-013 — **RESOLVED 2026-12-14**: approved as recommended (D6, see [decisions.md](decisions.md))
- **Recommend Lambert + hemisphere + world grid + one shadow map.** Readable, small.
- PBR-lite (GGX metallic/roughness): right for the future character; do it when the model lands.

### Q8. Default camera (D12) — blocks R-024 — **RESOLVED 2026-12-14**: approved as recommended (D12, see [decisions.md](decisions.md))
- **Recommend third-person default, FP + Fly toggles.** TP shows body vs ledge geometry; FP for feel.
- FP only: simpler, hides the body.

### Q9. Rendering/windowing stack (D4, D5) — blocks R-010 — **RESOLVED 2026-12-14**: approved as recommended (D4, D5, see [decisions.md](decisions.md))
- **Recommend winit + wgpu + egui.** Standard Rust stack, Metal on Mac.
- SDL3: one C dep for window+pad+audio. GL/miniquad: deprecated on macOS.

### Q10. Audio and animation in this milestone (D18, D19) — blocks P9 only — **RESOLVED 2026-12-14**: approved as recommended (D18, D19, see [decisions.md](decisions.md))
- **Recommend seam now, kira one-shots + skeletal basics after the movement gate (P9).**
- Skip both until the real character: smaller milestone, retrofit risk on the seam is low since it's specified.

### Q11. Scripting (D20) — **RESOLVED 2026-12-14**: approved as recommended (D20, see [decisions.md](decisions.md))
- **Recommend Rust only.** Revisit Lua/Rhai when a real game needs designer scripting.

---

## 0.4 reference feel pass questions — **RESOLVED 2026-12-14**: Ivan approved the recommendations ("lets go with yours proposals"); logged as D24–D27 in [decisions.md](decisions.md)

### Q12. Which STRETCH interactables to build (P16) — **RESOLVED (D24)**
- **Approved: build core through R-142 first, then STRETCH swing bar + zipline** (the clearest in the footage: 01 0:12, 03 0:40–0:43, 01 0:37–0:39). They share one rail framework (R-150, L); each extra kind is one M/S task.
- Pole and pipe slide stay deferred (optional, not scheduled); pipe slide has the most camera risk (tight tube).
- Approved stretch: R-150, R-151, R-153, R-155 (run after R-142). Deferred: R-152, R-154.

### Q13. Wall-run camera roll direction — **RESOLVED (D25)**
- **Approved: roll so the head tilts away from the wall (`roll_sign = +1`)**, then verify side by side with 02 0:05–0:08 in R-126 and R-142. Frames are low-res, so the sign is the one value that could not be read with confidence; a flip there is a data change of one field.

### Q14. Optional extras seen in the footage — **RESOLVED (D26)**
- Ghost-run overlay (translucent replay character on the course): **approved, only after R-142 sign-off** (task R-144; replays already exist, so it is one extra draw).
- Sliding edge grab: **skipped** (press only, never isolated in a frame).

### Q15. Air dash vertical behaviour — **RESOLVED (D27)**
- **Approved: flat horizontal dash by default** (predictable for gaps, safest for walls) with a `CameraPitch` variant behind the tunable `dash.vertical` (`Flat` | `CameraPitch { max_deg }`). Alternative not taken: always follow the camera pitch (more freedom, harder to chain with wall runs).

## 2026-12-16 questions — **RESOLVED 2026-12-16**: Ivan approved the recommendations ("all recommended; You could shuffle the not yet done tasks and update docs if needed")

- Game UI (proposals/game-ui.md (kept outside the repo)): **D36**, option B. Q1 budget from the slack (D21 amendment); Q6 Japanese localization deferred past the milestone. Settled from the docs: Q2 target = R-163 static target dummy; Q3 menus in scope with B. **D39:** Q4 ground ring decal under lock-on targets approved; Q5 font ships as a TTF asset file in the game folder, hot-reloadable.
- Combat (proposals/combat.md (kept outside the repo)): **D37**, all 12 recommendations. **D38:** char-heroine and char-tsubame are separate models; char-tsubame gets its own model later (N-E26). No hero LOD0 triangle cap. **D39:** N-E19 clips owned by Models (from N-E20); char-tsubame is 1.70 m and keeps the D28/D34 hair-card spec. Combat data (proposals/combat-data.md): sector sweep, guard 140°, deflect rule and enemy timings approved. Still open elsewhere, not part of D39: Art's N-E22 look details (telegraph diamond, lock-on dot size and colour, ordinary-attack telegraph), if Ivan has not reviewed them.
