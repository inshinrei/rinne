# char-heroine

Production heroine character model for `games/test-a16277` (Rinne 0.5, D34 high-detail target).

## File
- `games/test-a16277/assets/models/char-heroine/char-heroine.glb` (Git LFS, `8,176,300` bytes / `7.80 MiB`, MD5 `d7347cd20b123d3d68149bd072f0b5f1`)

## Technical Specs (N-E02 & `docs/character-model.md` §2 / §4)
- **Format:** glTF 2.0 binary (`.glb`), Y-up, metres, facing `-Z`. `extensionsUsed` is omitted (no meshopt or Draco compression).
- **Scale & Origin:** Height `1.8000 m`, soles centred on `(0, 0, 0)` (`lowest_y = 0.0`), `root` joint node translation at `[0, 0, 0]`.
- **Geometry:** `166,272` triangles total (`133,264` `body` + `33,008` `hair_cards`), `0` degenerate faces, `0` non-manifold welded fan edges. All primitives carry `POSITION`, `NORMAL`, `TANGENT`, `TEXCOORD_0`, `JOINTS_0`, `WEIGHTS_0`.
- **Materials (2):**
  - `body`: `OPAQUE`, single-sided (`doubleSided: false` / omitted), `2048×2048` PNG `baseColorTexture`, `roughness = 0.65`, `metallic = 0.0`.
  - `hair_cards`: `MASK` (`alphaCutoff = 0.48`), `doubleSided: true`, `1024×1024` PNG `baseColorTexture` with alpha cutout, `roughness = 0.46`, `metallic = 0.0`.
  - *Note on normals:* No `normalTexture` is bound in this pass; `TANGENT` attributes are exported on both primitives so a MikkTSpace normal map (≤ 2048²) can be added without re-exporting geometry.
- **Skeleton & Skinning (`docs/character-model.md` §2):**
  - 1 skin, **58 joints** (≤ 128 budget), snake_case `_l`/`_r` naming:
    - **23 core bones:** `root`, `pelvis`, `spine_01`, `spine_02`, `spine_03`, `neck`, `head`, `clavicle_l/r`, `upperarm_l/r`, `lowerarm_l/r`, `hand_l/r`, `thigh_l/r`, `calf_l/r`, `foot_l/r`, `ball_l/r`.
    - **5 required sockets:** `hand_ik_l`, `hand_ik_r`, `foot_ik_l`, `foot_ik_r`, `head_socket`.
    - **30 finger bones:** `thumb/index/middle/ring/pinky_01..03_l/r`.
  - Hair cards and eyes are weighted rigidly to `head` per §2 until R-160 spring-bone chains are authored.
  - `0` unweighted vertices, max 4 influences per vertex, normalized weight sum `1.0–1.0`.
- **Validation (`gltf-validator`):** **0 errors, 0 warnings, 2 infos** (`UNUSED_MESH_TANGENT` on the 2 primitives without `normalTexture`).
