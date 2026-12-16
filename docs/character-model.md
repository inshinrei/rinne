# Character model handoff — player model and clips

Status: 0.21, 2026-12-16 (D38: no hero LOD0 triangle cap; this file describes char-heroine, which is a separate model from char-tsubame). 0.10, 2026-12-15 (D33: triangle cap suspended for authoring; D34: spring-bone hair, joint cap 128). 0.6, 2026-12-15 (D28: hero budget raised to 40k triangles, normal map and alpha-cutout hair cards added). 0.5 2026-12-14. Answers Ivan's question: **on what task do I need to give the character model?** Owner of the model: Ivan (needs.md N-E16). Conventions: meters, Y-up, right-handed, **-Z forward** ([engine.md §0](engine.md#0-conventions-d0)).

## 1. When it is needed

| Moment | Task | Model needed? |
|---|---|---|
| Before P9 | P0–P8, R-050…R-075 | **No.** The player is a capsule with a nose cone; all movement, feel and physics work is independent of the model (S10: presentation never changes sim) |
| Skeletal playback | R-092–R-094 | **No.** Uses the CesiumMan sample ([glTF-Sample-Assets](https://github.com/KhronosGroup/glTF-Sample-Assets)) |
| First plug-in point | **R-095** | **Wanted, not required.** R-095 swaps the capsule for a skinned model. A free CC0 humanoid stand-in covers it (§5) |
| Import check | **R-096** (new) | Any model, including the stand-in, must pass the validator. When Ivan's model arrives it goes through R-096 first |
| Hand/foot IK and lean | **R-129** | **Required for a meaningful result**: IK needs a humanoid rig with the chains and sockets in §2. On a stand-in the IK can be built and tested, but the look is not Ivan's character |
| Feel sign-off | **R-142** | **Required for a full sign-off** of lean, IK, flourishes and clip blending. If it is missing, the sign-off covers movement and camera only |

Summary: **not needed before P9; ideally by R-095; required for R-129 and R-142.** Lead time: R-095 is in P9, which runs after the movement gate, so there is time. R-129 depends on R-095 and R-096, so the model should be in hand before R-129 starts.

**Data-only swap.** The player visual is described by `assets/character.ron`. Replacing the capsule, the stand-in or a previous version of Ivan's model is a change of that file (or of the GLB it names), never of engine code:
~~~rust
#[derive(Deserialize)] pub struct CharacterDesc {
    pub model: String,                       // "characters/player.glb" (relative to assets/)
    pub height_m: f32,                       // 1.80; checked against the bind-pose AABB
    pub yaw_offset_deg: f32,                 // 0 when the model faces -Z; 180 if it faces +Z (the validator reports which)
    pub bones: BoneMap,                      // engine name -> name in the file (identity for a model authored to §2; needed for stand-ins)
    pub clips: ClipMap,                      // engine clip name -> clip name in the file; missing optional clips fall back to the nearest one with a warning
    pub material_override: Option<String>,   // grey-box look can force the grey material
}
~~~
The visual child entity (animation.md "Swap-in rule") is respawned on hot reload of `character.ron` or the GLB; the sim is untouched.

## 2. Model spec

| Item | Requirement | Why / source |
|---|---|---|
| Format | glTF 2.0 binary, `.glb`, one file with model, skin and all clips | assets.md glTF subset |
| Axes and units | Y-up, meters, right-handed, faces **-Z**, feet at the origin, root at the feet, no scale on nodes (unit scale applied) | engine.md §0 (D0) |
| Height | 1.80 m ±5 % in bind pose (capsule r = 0.35 m, hand reach 1.95 m with arms up) | needs.md N-E01, movement.md §1 |
| Bind pose | T-pose or A-pose | N-E02 |
| Joints | **≤ 128 (D34)** (hard limit: `MAX_JOINTS = 128`, GPU joint index stays u8, palette 64 B × 128 joints = 8 KiB; was 64). The heroine uses 58 body joints plus about 40 hair bones | animation.md Part 2, performance.md §2.5 |
| Weights | **≤ 4 influences per vertex**, normalized; unweighted vertices rejected | animation.md, skinned vertex format |
| Triangles | **No LOD0 triangle cap (D38, 2026-12-16).** The current char-heroine model is 88k tris. The validator reports the triangle count and does not fail or warn on it. Was ≤ 40,000 (D28), then suspended for authoring (D33). GPU cost of the hero is measured by R-176 (proposed). 40k tris / ≈ 25k verts ≈ 1.15 MiB vertex (48 B) + 0.23 MiB index (u16) | performance.md §3.3 |
| Materials | **≤ 2**. **Material 1: body, opaque** (`alphaMode` OPAQUE). **Material 2: hair cards, alpha-cutout and two-sided** (`alphaMode` MASK, one `alphaCutoff`, default 0.5; `doubleSided` true), rendered with alpha-to-coverage under MSAA 4× and an alpha-tested shadow caster. No blended transparency (`alphaMode` BLEND is rejected). baseColor factor or texture; metallic/roughness stored but ignored (D6 option A, extended by D28, not overturned) | render.md §Hero character |
| Textures | **base colour + tangent-space normal map**, each **≤ 2048²**, power of two, **PNG** inside the GLB for milestone 2. The normal map is baked from the high-poly sculpt in **MikkTSpace** tangent space (glTF convention: +Y up in tangent space, OpenGL style); it is uploaded as linear RGBA8, not sRGB. ORM not used | performance.md §3.3 (single texture ≤ 2048²) |
| Tangents | **`TANGENT` (vec4, xyz + handedness w = ±1) exported in the GLB** on every primitive whose material has a normal map. The engine does **not** generate tangents at runtime; missing tangents with a normal map are a validator error. Tangents must come from the same MikkTSpace basis as the bake (e.g. bake and export from the same tool) | render.md skinned vertex 48 B |
| Extensions | none required; Draco, `KHR_mesh_quantization`, `EXT_meshopt_compression`, KTX2/Basis and morph targets are rejected by the validator (§6: deferred) | assets.md glTF subset |
| Animation data | no scale keys; rotations as quaternions; sampled keys (LINEAR) at 30 fps | N-E03, N-E08 |

**Bone names (required, snake_case, `_l`/`_r` suffix):**
~~~
root
└─ pelvis
   ├─ spine_01 ─ spine_02 ─ spine_03 ─ neck ─ head
   │             ├─ clavicle_l ─ upperarm_l ─ lowerarm_l ─ hand_l
   │             └─ clavicle_r ─ upperarm_r ─ lowerarm_r ─ hand_r
   ├─ thigh_l ─ calf_l ─ foot_l ─ ball_l
   └─ thigh_r ─ calf_r ─ foot_r ─ ball_r
sockets (child nodes, no skin weight needed): hand_ik_l, hand_ik_r, foot_ik_l, foot_ik_r, head_socket
~~~
- **Spine chain for lean:** `spine_01..03`. Lean (pitch and roll, ≤ 15°) is spread over these three joints, so all three must exist and be a chain.
- **Hand IK chains:** `upperarm → lowerarm → hand` (two-bone solve, root = upperarm, mid = lowerarm, tip = hand); `hand_ik_*` marks the contact point on the palm.
- **Foot IK chains:** `thigh → calf → foot`; `foot_ik_*` marks the sole contact point; `ball_*` is used for the toe direction.
- Optional: fingers, hair, cloth. They count toward the 128-joint limit (D34) and are not animated by clips. Fingers fit easily: e.g. 27 core joints + 30 finger joints = 57. **Hair (D34):** spring-bone chains in the main skeleton, about 10 chains × 4 bones under `head` (§2.1), with 5 collider nodes. Until R-160 the hair bones follow the head rigidly (bind pose); no cloth simulation.
- Stand-ins may use other names: `bones` in `character.ron` maps them (§1).

### 2.1 Hair authoring (D34)
Spring bones: each hair clump is skinned to a short bone chain, and the engine swings the chain per render frame ([modules/hair.md](modules/hair.md), R-160). Authoring:
- **Chains:** about 10 chains × 4 bones, children of `head`, in the main skeleton (no second skin). Names `hair_<region>_<side>_<seg>`, e.g. `hair_back_l_01` … `hair_back_l_04`; `<seg>` counts from the root, 01 at the root. The chain may end in a tip joint or not; the sim treats the last bone's end as the tip.
- **Weights:** ≤ 4 per vertex, as for the body. Each card is weighted along its chain from root to tip.
- **Tunables:** on each chain root node, glTF extras `{"rinne_hair": {"stiffness": 0.6, "damping": 0.3, "gravity": 2.0}}` (example values, tuned in R-160). Missing extras fall back to engine defaults.
- **Colliders:** unskinned empty nodes, not joints: `col_head` (sphere), `col_neck`, `col_shoulder_L`, `col_shoulder_R`, `col_chest` (capsules). Each is a child of the bone it follows and carries extras `{"rinne_collider": {"radius": 0.09, "half_height": 0.05}}`; for a sphere `half_height` is 0. A capsule runs along the node's +Y.
- **No vertex-colour stiffness mask.** Stiffness is per chain, from the extras.
- Build the hair as separate root-to-tip clumps, so chains can be added or re-weighted later.

## 3. Animation clips

Rules for every clip: 30 fps, named exactly as below, root motion policy per row, looping clips must loop seamlessly (first and last pose equal). **In-place vs root motion:** locomotion and all non-traversal clips are **in-place** (the sim owns position; the clip must not translate the root). **Traversal clips** (vault, mantle, ledge climb-up, ladder top exit) keep **root motion**, which the engine warps to the detected target (`RootMotionCurve`, animation.md). No root rotation keys on locomotion clips: facing is set by the sim.

### 3.1 Minimum set for R-095 (7 clips)
| Clip | Loop | Motion | Note |
|---|---|---|---|
| `idle` | yes | in-place | |
| `walk` | yes | in-place | ≈ 3 m/s stride |
| `run` | yes | in-place | 8 m/s target stride (feel.md) |
| `sprint` | yes | in-place | optional in 0.4 (`auto_run`); may equal `run` |
| `jump_start` | no | in-place | take-off, ≈ 0.15 s |
| `fall` | yes | in-place | airborne loop |
| `land` | no | in-place | soft landing; hard landing may reuse it with squash |

### 3.2 Full set for R-142 (adds to 3.1)
| Clip | Loop | Motion | Note |
|---|---|---|---|
| `crouch_idle`, `crouch_walk` | yes | in-place | |
| `slide_start`, `slide_loop`, `slide_end` | loop: yes | in-place | |
| `roll` | no | in-place | landing roll, 0.40 s (feel.md §2.3) |
| `jump_apex` | no | in-place | |
| `land_hard` | no | in-place | |
| `vault` | no | **root motion** | |
| `mantle` | no | **root motion** | ground and airborne share it |
| `ledge_grab`, `ledge_hang`, `shimmy_l`, `shimmy_r`, `ledge_climb_up`, `ledge_drop` | hang/shimmy: yes | climb-up: root motion; rest in-place | |
| `wall_run_l`, `wall_run_r` | yes | in-place | feet are corrected by foot IK |
| `wall_jump` | no | in-place | |
| `wall_climb` | no | in-place | |
| `ladder_up`, `ladder_down`, `ladder_idle`, `ladder_slide` | up/down/idle: yes | in-place | |
| `beam_walk` | yes | in-place | balance |
| `air_dash` | no | in-place | our own move; a stretched pose held for 0.16 s |

**Procedural, no clips needed:** the flourishes `JumpFlip`, `DashTwist`, `VaultFlip`, `WallExitSpin`, `RollIn` are rotations of the visual root (animation.md Part 3); spine lean; hand and foot IK; squash on landing. If authored flourish clips arrive later (N-E08) a slot may name a `ClipId` instead, but none is required.

Missing minimum clips fail the validator; missing full-set clips are warnings and fall back to the nearest clip (e.g. `wall_run_l` → `run`), so R-142 can start with a partial set.

**Reference videos:** Motion reference videos and timing sheets (N-E05, N-E06, N-E07) and the 0.4 air dash and landing roll references (N-E13) help author the clips: contact frames, apex, hand-plant frame and total duration should match movement.md tunables.

## 4. Acceptance: import check (R-096)

Automatic validator, offline, report to stdout and a text file. Errors block the swap; warnings do not.

| Check | Level | Rule |
|---|---|---|
| glb parses as glTF 2.0, one skin | error | |
| Joint count | error | ≤ 128 (D34) |
| Hair chains and colliders | warning | `hair_*` chains under `head` follow §2.1 names; `rinne_hair` extras on chain roots; `col_*` nodes are unskinned and carry `rinne_collider` extras. Missing hair rig is fine (rigid hair) |
| Weights per vertex | error | ≤ 4, sum ≈ 1 |
| Scale | error | all node scales 1 ± 0.001 |
| Height | error | bind-pose AABB height 1.80 m ±5 % |
| Facing | error / info | head/toe direction: -Z expected; +Z reported with the `yaw_offset_deg = 180` fix |
| Bone names and hierarchy | error | every required bone and socket from §2 present (after the `bones` map), spine chain intact, IK chains intact |
| Bind pose | warning | arms roughly horizontal (T) or lowered (A) |
| Triangles | info | reported only; no limit (D38; was > 40,000 = error under D28, a warning under D33) |
| Materials | error | **≤ 2**; a third material fails |
| Textures | error | each ≤ 2048², power of two; only baseColor and normalTexture used; PNG expected for milestone 2 (other image types: warning) |
| Tangents | error | a primitive whose material has a normal map must have `TANGENT`; the engine never generates tangents. `TANGENT` must be vec4 float with w = ±1 |
| Hair material | error | the cutout material must be `alphaMode` MASK and `doubleSided` true, with one `alphaCutoff`; `alphaMode` BLEND on any material fails (no blended transparency) |
| Body material | warning | material 1 should be `alphaMode` OPAQUE |
| Extensions | error | none of Draco, `KHR_mesh_quantization`, `EXT_meshopt_compression`, KTX2, morph targets |
| Clips | error / warning | minimum set §3.1 present; full set §3.2 missing = warning; loop seams and in-place root checked (root translation ≤ 2 cm on in-place clips) |
| Scale keys | warning | none expected |

## 5. Stand-ins until Ivan's model arrives

| Stand-in | License (checked 2026-12-14) | Fit |
|---|---|---|
| CesiumMan | Khronos glTF-Sample-Assets, sample licence in that repo | Already planned for R-092–R-094; not a clean humanoid for IK |
| **Quaternius Universal Base Characters** (https://quaternius.itch.io/universal-base-characters) | CC0 ("Free to use in personal, educational and commercial projects") | **Recommended stand-in:** rigged humanoid, ≈ 13k tris average, compatible with the Universal Animation Library |
| Quaternius Universal Animation Library (https://quaternius.com/packs/universalanimationlibrary.html) | CC0 | 120+ clips incl. locomotion; exports with and without root motion; names differ from §3, so use the `clips` map |
| Kenney Blocky Characters (https://kenney.nl/assets/blocky-characters) | CC0 (all Kenney asset pages are CC0, https://kenney.nl/support) | Blocky, animated, weaker for IK; a "Kenney mannequin" page was not found (404), so it is not relied on |

Stand-ins are for development only and never ship as Ivan's character. They go through R-096 with a `bones`/`clips` map.

## 6. Deferred optimizations (not in milestone 2, D28)

| Item | Why not now | When to revisit |
|---|---|---|
| `KHR_mesh_quantization` | The importer converts every mesh to the engine GPU vertex format (skinned 48 B), so quantized source data only shrinks the file on disk, not GPU or CPU memory | If load time or package size matters |
| `EXT_meshopt_compression` | Same reason: decoded to the engine format at load; adds a decoder dependency for disk size only | If load time or package size matters |
| Skinned LOD1/LOD2 | No skinned LOD system; one hero at close camera does not need it; the hero has no LOD0 triangle cap (D38), and its GPU cost is measured by R-176 (proposed) | When more skinned characters or distant views appear |
| Dropping fingers / hair cards at distance | Same: needs LOD switching per skinned mesh | With skinned LODs |
| GPU strand hair | Separate asset type (guide curves) and renderer; estimated 1–3 ms GPU on M1 vs about 0.4 ms headroom (D34) | R-161 prototype, post-milestone, on its own test asset; perf gate before any shipped character |
| Compressed textures (KTX2/BC7/ASTC) | A8: first memory lever after the milestone; two 2048² textures fit the 48 MiB cap with mips | After the milestone, or if more textured characters appear |

Models keeps the high-poly sculpt and the decimation sources so LODs and rebakes can be made later. GPU skinning is already R-094 and in milestone 2.

## 7. Needs
- **N-E16** (owner: Ivan): character model + clips per this file, with the D28 budget as changed by D38 (no LOD0 triangle cap) and D34 (≤ 128 joints, hair chains and colliders). Draft, not sent.
- **N-E02, N-E03, N-E08** (owner: Models): reference character, rig, clips; updated to D28 and D34 (joint cap 128, hair chains). Draft, not sent. Current heroine work: see needs.md.
