# module: hair (spring-bone hair, D34)

Layer L3. Depends on: assets (glTF nodes and extras), animation (skin, palette). Status: APPROVED 2026-12-15 (D34). Lands in R-160, after the R-142 feel sign-off. GPU strand hair (R-161) is deferred and not specified here. Signatures are sketches (no bodies).

The hair clumps are skinned to bone chains in the main skeleton (character-model.md §2.1). Each chain is simulated as a small Verlet chain that swings with the head, pulls back to its rest pose, and is pushed out of the body colliders. The result is written into the hair joints' local rotations before the global and palette pass. Cosmetic only: it runs once per render frame, never per fixed tick, and never feeds sim (S10).

## Types
```rust
pub const MAX_HAIR_CHAINS: usize = 16;      // hero uses about 10
pub const MAX_HAIR_BONES: usize = 64;       // simulated bones over all chains, tips included
pub const MAX_HAIR_COLLIDERS: usize = 8;    // hero uses 5: head, neck, shoulders, chest

#[derive(Copy, Clone, Debug, Default)]
pub struct HairParams { pub stiffness: f32, pub damping: f32 /* 0..1 */, pub gravity: f32 /* m/s², along -Y */ }

/// One chain: `joints[start..start + len]` from root to tip, in bone order.
#[derive(Copy, Clone, Debug)]
pub struct HairChain { pub start: u16, pub len: u8, pub root_parent: JointId /* head */, pub params: HairParams }

#[derive(Copy, Clone, Debug)]
pub enum ColliderShape { Sphere, Capsule /* axis = node +Y, segment half_height either side of the centre */ }
#[derive(Copy, Clone, Debug)]
pub struct Collider { pub joint: JointId /* the joint it follows: parent bone of the col_* node */, pub local: Transform /* col_* node transform */, pub shape: ColliderShape, pub radius: f32, pub half_height: f32 }

/// Fixed-capacity SoA, sized once at load (counts from the GLB), never resized.
pub struct HairSim {
    chains: Vec<HairChain>,                                   // len <= MAX_HAIR_CHAINS
    joints: Vec<JointId>,                                     // per bone: its joint in Skin
    rest_dir: Vec<Vec3>, rest_rot: Vec<Quat>, rest_len: Vec<f32>, radius: Vec<f32>,   // bind-pose data, per bone
    pos: Vec<Vec3>, prev: Vec<Vec3>,                          // Verlet state in model space, per bone (tip included)
    colliders: Vec<Collider>,                                 // len <= MAX_HAIR_COLLIDERS
    world: [Mat4; MAX_HAIR_COLLIDERS],                        // collider world transforms this frame, reused
    enabled: bool,                                            // false = bind pose (before R-160, or toggled off)
}
impl HairSim {
    /// At load: find `hair_*` chains under `head` and `col_*` nodes, read `rinne_hair` / `rinne_collider` extras, size the arrays.
    pub fn from_gltf(skin: &Skin, nodes: &[GltfNode]) -> Result<Option<HairSim>, AssetError>;
    pub fn reset(&mut self, global: &[Mat4]);                 // teleport or spawn: state = current bind-driven pose, no swing
    /// Per render frame, after sampling/IK and before the global pass. Writes hair joint local rotations into `local`.
    pub fn step(&mut self, dt: f32, head: &Mat4, colliders: &[Collider]);
}
```

## Step (per frame)
1. Clamp `dt` to 1/240…1/30 s, so 30–240 fps stays stable; longer stalls count as 1/30 s.
2. For each bone: `v = (pos − prev) · (1 − damping)`, `next = pos + v + gravity + stiffness pull toward the rest direction from the parent's current position`. Keep the rest length (distance constraint), 2 iterations.
3. Move each bone out of every collider: sphere by radius + bone radius; capsule by distance to its segment.
4. Rotate each hair joint so its rest direction points at the new child position; write the local rotation.
5. Teleport or first frame after load: `reset`, so the hair does not snap across the level.

## Performance & memory
- **Allocation:** all arrays sized at load, zero allocations per frame. Fixed-capacity `Vec`s, no `Box<dyn>`.
- **Layout:** SoA, one contiguous pass per chain; about 40 bones × (2 × 12 B state + rest data ≈ 40 B) + chains and colliders ≈ 3 KiB per hero.
- **Cost:** a few µs (estimate) for 40 bones and 5 colliders; target ≤ 20 µs on M1. Counted in F3 (animation) inside the CPU frame budget; bench `hair_step_40`, scope `frame.hair`.
- **GPU:** unchanged. Same skinned draw; the palette grows to 128 × 64 B = 8 KiB per character (D34).
- **Determinism:** presentation only, so replay hashes ignore it.
