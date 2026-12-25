# enemy-karasu

Agile crow-masked shinobi enemy model (`Karasu 烏`, v3) and standalone hero kunai prop for `games/test-a16277` (N-E17 enemy budget).

## Files
- `games/test-a16277/assets/models/enemy-karasu/enemy-karasu.glb` (Git LFS, `1,067,708` bytes / `1.02 MiB`, MD5 `8ee70ef61959970ae434199f22c3ae9d`)
- `games/test-a16277/assets/models/enemy-karasu/enemy-karasu_kunai.glb` (Git LFS, `32,312` bytes / `31.6 KiB`, MD5 `5522dde86043d392e4f723cbf8639daa`)

## Technical Specs (N-E17 & `docs/character-model.md` §2 / §4)
- **Format:** glTF 2.0 binary (`.glb`), Y-up, right-handed, metres, facing `-Z`. `extensionsUsed` is omitted (no Draco, meshopt, quantization, KTX2, or morph targets). No `COL_` collider nodes.
- **Scale & Origin:**
  - Character: Height `1.6000 m` to top of spiked feather head crest (`~1.505 m` anatomical skull crown inside crest), soles centred on `(0, 0, 0)` (`lowest_y = 0.0`), `root` joint translation at exact `[0, 0, 0]`, unit scale.
  - Kunai prop: Total length `0.2400 m` (`0.136 m` 4-plane leaf blade × `0.044 m` wide × `0.020 m` thick, `0.068 m` wrapped grip, `0.036 m` octagonal ring pommel), origin at grip (`+0.067 m` from pommel along `+Y`, Y bounds `[-0.067, +0.173]`).
- **Geometry (≤ 12,000 tris hard cap):**
  - `EnemyKarasu_Mesh`: `10,432` triangles, `0` degenerate faces, `0` non-manifold welded fan edges (>2 faces).
  - `EnemyKarasuKunai_Mesh`: `208` triangles, `0` degenerate faces, `0` non-manifold welded fan edges.
  - **Combined:** `10,640` triangles (`11,264` with 3 instanced kunai fanned on `throw_r`).
  - All primitives carry `POSITION`, `NORMAL`, `TANGENT` (vec4 MikkTSpace), and `TEXCOORD_0` (plus `JOINTS_0` and `WEIGHTS_0` on `EnemyKarasu_Mesh`).
  - Head crest, 3-tier spiked shoulder ruff, high flared collar, and both ragged wing-tails are built as closed solid tapered shells (zero alpha feather/hair cards) so single-sided rendering shows both sides with zero backface culling holes.
- **Material (1 per GLB, byte-identical atlas):**
  - `enemy_karasu_mat`: `OPAQUE`, single-sided (`doubleSided: false` / omitted), `1024×1024` PNG `baseColorTexture` (`enemy_karasu_albedo`), `roughness = 0.78`, `metallic = 0.0`. Both GLBs embed a byte-identical copy of the `1024×1024` PNG (`10,012` bytes, MD5 `3a94ff239f47bb49271d9256fb199547`); sharing textures by content hash at runtime avoids loading a second RGBA8 copy (`~5.33 MiB` with mipmaps).
  - Flat cel-friendly blue-black value-grouped palette (base S ≤ 30.2%): ink `#23252B`, suit `#262A33`, leather `#33363E`, feather `#3C4456`, wrap `#686E7A`, steel `#6E7480`, pale crow-skull beak mask `#CFC8BA`.
- **Skeleton & Skinning (`docs/character-model.md` §2):**
  - 1 skin, **31 joints** (≤ 64 budget), snake_case `_l`/`_r` naming, skinned mesh unparented from `Armature` (at glTF root):
    - **23 core bones:** `root`, `pelvis`, `spine_01`, `spine_02`, `spine_03`, `neck`, `head`, `clavicle_l/r`, `upperarm_l/r`, `lowerarm_l/r`, `hand_l/r`, `thigh_l/r`, `calf_l/r`, `foot_l/r`, `ball_l/r`.
    - **2 required sockets (children of `hand_r`):** `weapon_r`, `throw_r`.
    - **6 wing-tail bones (children of `spine_03`):** `wing_tail_01_l`, `wing_tail_02_l`, `wing_tail_03_l`, `wing_tail_01_r`, `wing_tail_02_r`, `wing_tail_03_r` (supports folding on perch and wide upward flare on retreat).
  - No hair chains or finger bone chains (clawed gauntlets move with `hand_l/r`, boot toe claws with `ball_l/r`, beak mask and spiked crest rigidly weighted to `head`).
  - `0` unweighted vertices, max 4 influences per vertex, normalized weight sum `1.0–1.0`.
- **Validation (`gltf-validator`):**
  - `enemy-karasu.glb`: **0 errors, 0 warnings, 1 info** (`UNUSED_MESH_TANGENT`).
  - `enemy-karasu_kunai.glb`: **0 errors, 0 warnings, 1 info** (`UNUSED_MESH_TANGENT`).

## Known Issues / Pending Follow-Ups
- **Animations pending:** Static bind-pose GLBs only (A-pose arms at `37.6°` from vertical; `+7.4°` rig bend reaches `45.0°`). Locomotion/combat clips are tracked separately.
- **Normal map pending:** No `normalTexture` is bound in this pass; MikkTSpace `TANGENT` attributes are exported on all primitives however, some regions still have zero UV area (`2,024 / 10,432` body tris = `8.3%` surface area; `24 / 208` kunai tris = `4.2%` surface area) and non-orthogonal tangents (`|T·N| > 0.5` on `1,745` body verts, `39` near-parallel; `12` kunai verts). Unwrap those islands and re-export tangents before binding a baked normal map (`≤ 1024²`).
- **Kunai prop & `throw_r` handedness:** The hero kunai is exported separately (`enemy-karasu_kunai.glb`) for ×3 instancing (±12° fan) on `throw_r`. Note that concept pose panel 2 visually depicts a left-arm throw while the socket contract places `throw_r` and `weapon_r` strictly on `hand_r`; animation clips should bind throws to `throw_r` or mirror the throw clip.

- **Orthographic silhouette IoU vs sheet:** front `0.8055`, side `0.7613`, back `0.8101`.
