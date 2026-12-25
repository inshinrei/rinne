# enemy-tate

Colossal shield-bearer enemy model (Tate, v1) for `games/test-a16277`, with separate slab shield and studded club props.

## Files
- `games/test-a16277/assets/models/enemy-tate/enemy-tate.glb` (Git LFS, `331,828` bytes, MD5 `0d152728792f4bc782c1148f031ed20a`) — body + flat-top iron helmet, rigged.
- `games/test-a16277/assets/models/enemy-tate/enemy-tate_shield.glb` (Git LFS, `83,096` bytes, MD5 `e34835d1a2f1d49e56e2e9157f3dabd3`) — slab shield, attach to `shield_l`.
- `games/test-a16277/assets/models/enemy-tate/enemy-tate_club.glb` (Git LFS, `167,728` bytes, MD5 `d7cccf5373e46e6d306779980618d297`) — studded club, attach to `weapon_r`.

## Technical Specs (`docs/character-model.md` §2 / §4)
- **Format:** glTF 2.0 binary (`.glb`), Y-up, metres, facing `-Z`. `extensionsUsed` is omitted (no meshopt or Draco compression). No `COL_` nodes.
- **Scale & Origin:** Height `2.4000 m` to the helmet crown, soles at `lowest_y = 0.0`, feet centred on `(0, 0)`, `root` joint translation `[0, 0, 0]`, no node scales.
- **Geometry:** `6,284` triangles combined (budget ≤ 15,000): `4,500` body + helmet (`3,758` vertices), `416` shield (`780` vertices), `1,368` club (`2,424` vertices). `0` degenerate faces, `0` non-manifold welded edges, all shells closed. All primitives carry `POSITION`, `NORMAL`, `TANGENT`, `TEXCOORD_0` (body also `JOINTS_0`, `WEIGHTS_0`).
- **Winding:** every closed welded shell is wound outward (signed volume > 0, both origin-relative and centroid-relative): body `38/38` shells, shield `22/22`, club `24/24`. `0` triangles have stored normals opposite their winding. Safe for the single-sided material with backface culling.
- **Material (1 per GLB, byte-identical atlas):** `enemy_tate_mat`, `OPAQUE`, single-sided (`doubleSided: false`), `1024×1024` PNG `baseColorTexture` (`enemy_tate_albedo`), `roughness = 0.80`, `metallic = 0.0`. All three GLBs embed a byte-identical PNG (`41,605` bytes, MD5 `51f2bb7c3e21fe6abc73a4eda8a8b5bf`); sharing textures by content hash at runtime avoids duplicate RGBA8 copies (`~5.33 MiB` each with mipmaps). No hair cards.
- **Skeleton & Skinning:** 1 skin, **25 joints**:
  - **23 core bones:** `root`, `pelvis`, `spine_01`, `spine_02`, `spine_03`, `neck`, `head`, `clavicle_l/r`, `upperarm_l/r`, `lowerarm_l/r`, `hand_l/r`, `thigh_l/r`, `calf_l/r`, `foot_l/r`, `ball_l/r`.
  - **2 sockets:** `shield_l` (child of `lowerarm_l`, left arm), `weapon_r` (child of `hand_r`, right hand).
  - No hair or finger chains. `0` unweighted vertices, max 4 influences per vertex, normalized weight sum `1.0`. Skinned mesh is not parented to the armature node. Max `|world × inverseBind − I|` = `6.7e-7`.
- **A-pose:** arms at `36.1°` from vertical as on the model sheet; `+8.9°` shoulder bend reaches `45°`.
- **Shield:** slab `1.700 × 0.655 m`, `0.135 m` thick; overall bounding box `0.677 × 1.722 × 0.280 m` (X × Y × Z) including corner brackets and rear grip. Authored upright in world axes: long axis on `+Y`, rear grip toward the bearer on `+Z`, front face (iron corner brackets) on `-Z`, matching character forward `-Z`. Origin at the rear grip centre (`0.861 m` above the bottom of the brackets).
- **Shield socket:** `shield_l` world translation `[-0.6596, 1.5560, -0.2350]`, world rotation identity, so an identity local transform mounts the shield upright. Identity-mounted world bounding box `[-0.9981, 0.6950, -0.3245]` to `[-0.3211, 2.4170, -0.0445]`. In the bind pose the mounted shield has `0` triangle intersections with the body and `0` body vertices inside it. `shield_l` sits `75 mm` forward of the forearm line so the upright shield clears the left thigh, clavicle and forearm.
- **Club:** `1.150 m` long, origin at the grip (`0.190 m` from the butt), exported in the `weapon_r` bone frame, so an identity local transform attaches it correctly.
- **UVs / tangents:** `0` zero-UV-area triangles in all three files. Max `|T·N|`: body `0.000133`, shield `0.000071`, club `0.000059` (`0` vertices above `0.5`).
- **Validation (`gltf-validator`):** **0 errors, 0 warnings, 1 info** per file (`UNUSED_MESH_TANGENT`, no `normalTexture` bound).

## Known Issues
- Animations pending (static bind pose only).
- Normal map pending; UVs and tangents are clean, so a baked normal map (`≤ 1024²`) can be added without re-unwrapping.
- Shield and club are exported as separate files and attach to `shield_l` / `weapon_r`.
- Orthographic silhouette IoU against the model sheet: front `0.833`, side `0.825`, back `0.815` (remaining mismatch is mostly the outward foot splay and the gap between the legs).
- The eight highest distinct points of the ragged mantle hem (24 vertex records in 4 inner/outer pairs) were lowered to `1.596 m` (from `1.609–1.630 m`) so the hem quads no longer fold into bowties.
- Animation note: `shield_l` inherits forearm roll, so guard/sweep poses need a counter-rotation on `shield_l` to keep the slab upright and facing forward (the bind/equipped pose is upright with an identity local transform).
