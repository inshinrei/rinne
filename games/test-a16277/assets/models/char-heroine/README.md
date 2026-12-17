# char-heroine

`char-heroine.glb` is the rigged char-heroine model for the test game. char-heroine is a separate model from char-tsubame, the playable protagonist (see `docs/character-model.md`). It is not the player model: `games/test-a16277/assets/characters/player.glb` (path from the repo root) waits for char-tsubame.

Textures are embedded in the GLB, so there are no separate texture files.

## Specs

- Format: glTF 2.0 binary (`.glb`), no extensions.
- Axes and units: Y-up, faces −Z, metres. The feet centre is at the origin.
- Height: 1.8009 m in bind pose.
- Triangles: 164,346 (no LOD0 triangle cap, D38).
- Materials: 2.
  - `body`: opaque, with a 2048² PNG base-colour atlas.
  - `hair_cards`: alpha-cutout (`alphaMode` MASK, default cutoff 0.5), two-sided.
- `TANGENT` and `TEXCOORD_0` are present on all 8 primitives.
- Normal map: none yet. `normalTexture` is absent on both materials (`body` and `hair_cards`). `TANGENT` is exported on all 8 primitives, ready for a future tangent-space normal map baked in MikkTSpace, PNG, at most 2048², per `docs/character-model.md` §2 (N-E02). The normal map is deferred to the visual polish.
- Skin: 1 skin with 58 joints, named per `docs/character-model.md` §2 (required bones, the sockets `hand_ik_l/r`, `foot_ik_l/r` and `head_socket`, and finger joints).
- Weights: at most 4 per vertex, normalised; no unweighted vertices.
- Hair: rigid on `head`. There are no hair spring-bone chains or collider nodes yet (`docs/character-model.md` §2.1).
- Animations: none in this file.

## Known issues

- In the 3/4 view, the fringe corner still has a small step, and the hair touches the outer corner of the near eye.
- A slight crease at the shoulder and armpit, which is in the mesh shape.
- The fist looks a bit claw-like: a hard facet at the thumb root and low-resolution fingers.
- In profile, the eye is a little small (about 9 mm against about 13 mm on the art sheet).
- The crown is slightly flat.
- The side tier has a visible break.
