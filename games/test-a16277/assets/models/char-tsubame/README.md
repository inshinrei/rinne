# char-tsubame — Tsubame (v2)

Game-ready protagonist 3D character asset (`char-tsubame`, separate character identity from `char-heroine`) plus matching curved reverse-grip short blade prop (`char-tsubame_blade.glb`).

## Files & Checksums

| File | Size (bytes) | MD5 | Format |
|---|---:|---|---|
| `char-tsubame.glb` | 5,748,564 | `930177c566dff49601bf51117ca6a7a9` | glTF 2.0 binary (LFS) |
| `char-tsubame_blade.glb` | 31,488 | `1ffd9f76dfc801f15b42f54c75a69106` | glTF 2.0 binary (LFS) |

## Geometry & Memory Stats

- **`char-tsubame.glb`:**
  - **Triangles:** 125,936 total (`body`: 110,816 · `hair_cards`: 15,120)
  - **Vertices / Indices:** 70,680 vertices · 377,808 indices
  - **Estimated GPU mesh memory:** ~4.677 MiB (48 B skinned vertex + u32 indices (70,680 verts))
  - **Mesh health:** 0 degenerate triangles · 0 welded non-manifold fan edges (>2 faces)
  - **Attributes:** `POSITION`, `NORMAL`, `TANGENT` (vec4), `TEXCOORD_0`, `JOINTS_0`, `WEIGHTS_0`
  - **Extensions:** none (`extensionsUsed` omitted; no Draco, meshopt, quantization, KTX2, or morph targets)
- **`char-tsubame_blade.glb`:**
  - **Triangles:** 708 · **Vertices:** 393 · **Estimated GPU memory:** ~0.016 MiB
  - **Dimensions:** 0.420 m total length (0.295 m curved blade with 0.024 m sagitta, 0.010 m guard, 0.115 m grip), origin at grip centre (+0.068 m from pommel) for reverse-grip mounting on `weapon_l` / `weapon_r`.

## Conventions & Scale

- **Axes & units:** Y-up, right-handed, **−Z forward**, metres.
- **Origin & pivot:** Feet resting flat at `Y = 0.0`, XZ centred at `[0, 0]`, `root` joint translation exact `[0, 0, 0]`, unit scale on all nodes.
- **Bind-pose height:** 1.7016 m (target 1.700 m ±5%, 7.36 heads tall).
- **Bind pose:** Symmetric A-pose (~35.4° from vertical; +9.6° shoulder bend reaches canonical 45°).

## Materials & Textures

| Material | Alpha Mode | Double-Sided | Base Colour Texture | Notes |
|---|---|---|---|---|
| `body` | `OPAQUE` | `false` | 2048×2048 PNG | Flat cel-friendly palette; scarf tails & split waist tabard built as solid closed shells so single-sided rendering has zero culling holes |
| `hair_cards` | `MASK` (`alphaCutoff: 0.48`) | `true` | 1024×1024 PNG | Cropped dark layered hair cap + feathered alpha-cutout clumps |
| `blade` (`char-tsubame_blade.glb`) | `OPAQUE` | `false` | 512×512 PNG | Brushed steel curved blade + rust criss-cross wrapped grip |

## Skeleton, Sockets & Spring-Bone Extras

- **1 skin, 96 joints** (≤ 128 cap), skinned mesh `CharTsubame` at glTF scene root (bound via skin only, no `NODE_SKINNED_MESH_NON_ROOT`), **0 unweighted vertices**, **max 4 influences/vertex**, all vertex weight sums `1.0`.
- **23 core bones (§2):** `root`, `pelvis`, `spine_01`, `spine_02`, `spine_03`, `neck`, `head`, `clavicle_l/r`, `upperarm_l/r`, `lowerarm_l/r`, `hand_l/r`, `thigh_l/r`, `calf_l/r`, `foot_l/r`, `ball_l/r`.
- **7 sockets:** `hand_ik_l`, `hand_ik_r`, `foot_ik_l`, `foot_ik_r`, `head_socket`, `weapon_l`, `weapon_r`.
- **30 finger bones:** `thumb/index/middle/ring/pinky_01..03_l/r`.
- **24 spring-bone hair joints (§2.1):** 8 chains × 3 bones under `head` (`hair_{bang,side,crown,back}_{l,r}_01..03`), with `extras.rinne_hair` (`stiffness`, `damping`, `gravity`) on all 8 chain roots.
- **12 cloth/flap joints:** `cloth_scarf_l/r_01..04` (under `spine_03`) and `tabard_l/r_01..02` (under `pelvis`).
- **5 unskinned collider empty nodes (NOT skin joints):** `col_head` (sphere), `col_neck`, `col_shoulder_L`, `col_shoulder_R`, `col_chest` (capsules), each carrying `extras.rinne_collider`. No `COL_` nodes.

## Validator Summary

- `gltf-validator` on `char-tsubame.glb`: **0 errors, 0 warnings**, 2 info (`UNUSED_MESH_TANGENT` — tangents pre-exported for future normal map).
- `gltf-validator` on `char-tsubame_blade.glb`: **0 errors, 0 warnings**, 1 info (`UNUSED_MESH_TANGENT`).

## Known Issues / Pending Work

- **Animations pending:** Static bind-pose GLB only; locomotion and combat animation clips are authored in subsequent tasks.
- **Normal map pending:** Base colour PNGs are included; tangent-space normal maps are not yet baked (`TANGENT` vec4 attributes are already present on all primitives).
- **Separate weapon prop & socket orientation:** Twin curved reverse-grip short blades are exported in `char-tsubame_blade.glb` and mount onto `weapon_l` / `weapon_r` (positioned at the palms so grips stay seated in the hands). Socket heads stay at the palm grip. Each socket axis is rotated 22° outward from the previous palm-centred reverse-grip axis, so mounting the blade with an identity local transform clears the steel bracer (nearest blade-to-bracer distance 10.7 mm left, 10.4 mm right) while the grips stay in the hands. Equipped and pose previews use that identity mount.
- **Body-only orthographic silhouette IoU (scarf hidden):** `front` **0.7554**, `side` **0.8196**, `back` **0.7762**. `Tabard_L/R` follow the outer hip/thigh contour with about 5–9 mm radial clearance around the thigh bulge, instead of the previous uniform +24 mm outward offset. Side and back views show no thigh poke-through.
- **Minor visual caveats:** The waist hem line and the two lines under the lower lip are softer than in the previous pass, but both are still faintly visible in close-up views. Hair and face remain stylized/lower-detail than the 2D sheet.
