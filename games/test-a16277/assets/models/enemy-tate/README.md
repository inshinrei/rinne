# enemy-tate

Colossal shield-bearer enemy model (Tate, v1) for `games/test-a16277`, with separate slab shield and studded club props.

## Files
- `games/test-a16277/assets/models/enemy-tate/enemy-tate.glb` (Git LFS, `331,828` bytes, MD5 `a69a61b2728ead648f0fb1ffc92d74c3`) — body + flat-top iron helmet, rigged.
- `games/test-a16277/assets/models/enemy-tate/enemy-tate_shield.glb` (Git LFS, `83,864` bytes, MD5 `5daafaf09ffa610d60212dfaebb0cffe`) — slab shield, attach to `shield_l`.
- `games/test-a16277/assets/models/enemy-tate/enemy-tate_club.glb` (Git LFS, `167,728` bytes, MD5 `4edcb00d940390957149bdea5bda7414`) — studded club, attach to `weapon_r`.

## Technical Specs (`docs/character-model.md` §2 / §4)
- **Format:** glTF 2.0 binary (`.glb`), Y-up, metres, facing `-Z`. `extensionsUsed` is omitted (no meshopt or Draco compression). No `COL_` nodes.
- **Scale & Origin:** Height `2.4000 m` to the helmet crown, soles at `lowest_y = 0.0`, feet centred on `(0, 0)`, `root` joint translation `[0, 0, 0]`, no node scales.
- **Geometry:** `6,284` triangles combined (budget ≤ 15,000): `4,500` body + helmet, `416` shield, `1,368` club. `0` degenerate faces, `0` non-manifold welded edges. All primitives carry `POSITION`, `NORMAL`, `TANGENT`, `TEXCOORD_0` (body also `JOINTS_0`, `WEIGHTS_0`).
- **Material (1 per GLB, byte-identical atlas):** `enemy_tate_mat`, `OPAQUE`, single-sided (`doubleSided: false`), `1024×1024` PNG `baseColorTexture` (`enemy_tate_albedo`), `roughness = 0.80`, `metallic = 0.0`. All three GLBs embed a byte-identical PNG (`41,605` bytes, MD5 `51f2bb7c3e21fe6abc73a4eda8a8b5bf`); sharing textures by content hash at runtime avoids duplicate RGBA8 copies (`~5.33 MiB` each with mipmaps). No hair cards.
- **Skeleton & Skinning:** 1 skin, **25 joints**:
  - **23 core bones:** `root`, `pelvis`, `spine_01`, `spine_02`, `spine_03`, `neck`, `head`, `clavicle_l/r`, `upperarm_l/r`, `lowerarm_l/r`, `hand_l/r`, `thigh_l/r`, `calf_l/r`, `foot_l/r`, `ball_l/r`.
  - **2 sockets:** `shield_l` (child of `lowerarm_l`, left arm), `weapon_r` (child of `hand_r`, right hand).
  - No hair or finger chains. `0` unweighted vertices, max 4 influences per vertex, normalized weight sum `1.0–1.0`. Skinned mesh is not parented to the armature node.
- **A-pose:** arms at `36.1°` from vertical as on the model sheet; `+8.9°` shoulder bend reaches `45°`.
- **Props:** shield slab `1.700 × 0.655 m`, `0.135 m` thick (`1.722 × 0.677 × 0.280 m` overall bounding box including corner brackets and rear grip), flat front face, origin at the rear grip (`0.861 m` from bottom of brackets). Club `1.150 m` long, origin at the grip (`0.190 m` from the butt). Both are exported in their socket bone frames, so identity local transforms attach them correctly.
- **Validation (`gltf-validator`):** **0 errors, 0 warnings, 1 info** per file (`UNUSED_MESH_TANGENT`, no `normalTexture` bound).

## Known Issues
- Animations pending (static bind pose only).
- Normal map pending; `TANGENT` is exported so a baked normal map can be added without re-exporting geometry.
- Shield and club are exported as separate files and attach to `shield_l` / `weapon_r`.
- Orthographic silhouette IoU against the model sheet: front `0.833`, side `0.825`, back `0.815` (improved from `0.815` / `0.797` / `0.799`; remaining mismatch is mostly the outward foot splay and the gap between the legs).
- Animation note: `shield_l` inherits forearm roll, so guard/sweep poses need a counter-rotation on `shield_l` to keep the slab upright and facing forward (bind/equipped pose is upright with identity transform).
