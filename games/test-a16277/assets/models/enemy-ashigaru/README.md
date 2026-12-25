# enemy-ashigaru

Ashigaru (foot soldier) enemy character model, variant v1, for `games/test-a16277` (Rinne, N-E17 enemy budget).

## Files
- `games/test-a16277/assets/models/enemy-ashigaru/enemy-ashigaru.glb` (Git LFS, `473,296` bytes, MD5 `806ff9846d18f8ef9f3bba64b154dac2`) — body with the conical `jingasa` hat on.
- `games/test-a16277/assets/models/enemy-ashigaru/enemy-ashigaru_spear.glb` (Git LFS, `47,228` bytes, MD5 `fd0cbad0e6c334b40609e601b00ca078`) — separate `yari` spear prop, attached at runtime to the `weapon_r` socket.

## Technical Specs (N-E17 & `docs/character-model.md` §2 / §4)
- **Format:** glTF 2.0 binary (`.glb`), Y-up, right-handed, facing `-Z`, metres. `extensionsUsed` is omitted (no Draco, meshopt, quantization, KTX2 or morph targets). No `COL_` nodes. No animation clips.
- **Scale & Origin:** Height `1.7500 m` to the `jingasa` apex (head crown about `1.703 m` under the hat), soles at `lowest_y = 0.0`, feet centred on XZ `(0, 0)`, `root` joint node translation `[0, 0, 0]`, no node scales.
- **Geometry:** `6,288` triangles (body + hat), `328` triangles (spear), `6,616` combined, within the `≤ 12,000` LOD0 budget. `0` degenerate triangles, `0` edges with more than 2 faces after weld. All primitives carry `POSITION`, `NORMAL`, `TANGENT` (vec4), `TEXCOORD_0`.
- **Jingasa hat:** `0.53 m` wide, double-walled closed cone with a solid `8 mm` rim, brim sides drooping slightly to match the sheet; weighted rigidly to `head`. No culling holes are visible from underneath with single-sided rendering.
- **Material (1 per GLB, byte-identical atlas):** `enemy_ashigaru_mat`: `OPAQUE`, single-sided (`doubleSided: false`), `1024×1024` PNG `baseColorTexture` (`enemy_ashigaru_albedo`, flat cel-friendly palette atlas), `roughness = 0.78`, `metallic = 0.0`. Both GLBs embed a byte-identical copy of the `1024×1024` PNG (`28,172` bytes, MD5 `54a9cd60e9672624089ca4c2cb738024`); sharing textures by content hash at runtime avoids loading a second RGBA8 copy (`~5.33 MiB` with mipmaps). No hair cards.
  - *Normals:* no `normalTexture` is bound; `TANGENT` is exported so a MikkTSpace normal map can be added later without re-exporting geometry.
- **Skeleton & Skinning (`docs/character-model.md` §2):**
  - 1 skin, **24 joints** (≤ 64 budget), snake_case `_l`/`_r` naming:
    - **23 core bones:** `root`, `pelvis`, `spine_01`, `spine_02`, `spine_03`, `neck`, `head`, `clavicle_l/r`, `upperarm_l/r`, `lowerarm_l/r`, `hand_l/r`, `thigh_l/r`, `calf_l/r`, `foot_l/r`, `ball_l/r`.
    - **1 required socket:** `weapon_r` (child of `hand_r`, at the right palm grip, world `[0.630, 0.958, -0.001]`).
    - No hair or finger chains; mitten hands.
  - The skinned mesh node is a scene root (not parented to `Armature`), bound through an armature modifier.
  - `0` unweighted vertices, max 4 influences per vertex, normalized weight sum `1.0–1.0`.
- **Bind pose:** A-pose matching the sheet front view (arms about `47.9°` from vertical).
- **Spear:** `2.250 m` long, shaft `38 mm` diameter, leaf blade `0.156 m × 0.096 m` (`Y = 0.844–1.000 m`; `0.182 m` including the ferrule collar starting at `Y = 0.818 m`), iron ferrule collar and butt cap. Origin at the grip: butt at `Y = -1.250 m`, tip at `Y = +1.000 m`, shaft along `+Y`. Not skinned; place it with its origin at `weapon_r`, aligned to the socket axes (`weapon_r` world rotation is `diag(-1, 1, -1)` — a `180°` yaw about Y, so `+Y` stays up while `+X`/`+Z` flip). In bind pose, attaching the spear at `weapon_r` (`[0.6301, 0.9578, -0.0007]`) places the butt at `Y = -0.292 m` (below ground) and the tip at `Y = +1.958 m`.
- **Validation (`gltf-validator`):** both GLBs **0 errors, 0 warnings, 1 info** each (`UNUSED_MESH_TANGENT`, because no normal texture is bound).

## Known Issues
- Animation clips are pending (static bind-pose GLBs only).
- Normal map pending.
- Orthographic silhouette IoU against the approved sheet: front `0.8759`, side `0.8626`, back `0.8763`. Main differences: the sheet's side hair under the hat is wider, the model's torso/hip masses are slightly deeper in side view, the sheet's straw sandals splay wider, and the sheet shows a gap between the legs higher at the crotch.
- The sash knot is centred on the front and back views (as on the sheet's front/back); the sheet's 3/4 view and pose sheet draw the knot off-centre.
- The spear shaft is `38 mm` thick instead of the sheet prop's stylized `47 mm` (above the `30–35 mm` slender target range; `38 mm` keeps a crisp silhouette at ~80 px).
- Rendered colours read slightly lighter than the painted sheet under the review lighting; the texture itself uses the approved palette swatches.
