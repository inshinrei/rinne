# char-heroine

`char-heroine.glb` is the rigged char-heroine model for the test game, rebuilt from scratch with the reproducible Baku (headless Blender 5.3.0) pipeline. char-heroine is a separate model from char-tsubame, the playable protagonist (see `docs/character-model.md`). It is not the player model: `games/test-a16277/assets/characters/player.glb` (path from the repo root) waits for char-tsubame.

Textures are embedded in the GLB, so there are no separate texture files.

## Specs

- Format: glTF 2.0 binary (`.glb`), no extensions (`extensionsUsed: []`, no meshopt or Draco).
- Axes and units: Y-up, faces −Z, metres. The feet centre is at the origin (`[0.0, 0.0]`, lowest Y `0.0`).
- Height: `1.8000 m` in bind pose.
- Triangles: `166,272` (`133,264` `body` + `33,008` `hair_cards`; no LOD0 triangle cap, D38).
- File size: `8,176,420` bytes (md5 `38b29a5dbfc9c48324e0428bb4551220`).
- Materials: 2.
  - `body`: opaque (`alphaMode` OPAQUE), with an embedded `2048×2048` PNG base-colour atlas.
  - `hair_cards`: alpha-cutout (`alphaMode` MASK, `alphaCutoff` 0.48), two-sided, with an embedded `1024×1024` RGBA PNG texture.
- `TANGENT` and `TEXCOORD_0` are present on all 2 primitives.
- Normal map: none yet. `normalTexture` is absent on both materials (`body` and `hair_cards`). `TANGENT` is exported on all 2 primitives, ready for a future tangent-space normal map baked in MikkTSpace, PNG, at most 2048², per `docs/character-model.md` §2 (N-E02). The normal map is deferred to visual polish.
- Skin: 1 skin with 58 joints (`root`, `hips`, `spine`, `spine1`, `chest`, `neck`, `head`, `eye.L/R`, `hair_back`, `hair_side.L/R`, L/R arms + 5×3 fingers, L/R legs + feet + toes).
- Weights: at most 4 per vertex, normalised (`sum = 1.0`); 0 unweighted vertices.
- Mesh health: 0 degenerate triangles, 0 non-manifold fan edges (>2 faces after weld), 0 `gltf-validator` errors.
- Animations: none in this file.

## Known issues

- Normal map is not baked yet (`normalTexture` absent; `TANGENT` ready).
- Hair has 3 helper bones (`hair_back`, `hair_side.L/R`), but no spring-bone physics chains or collider nodes yet (`docs/character-model.md` §2.1).
- Fine close-up organic polish (skin micro-shading, ear/hand sculpt detail) is deferred to a future polish pass.
