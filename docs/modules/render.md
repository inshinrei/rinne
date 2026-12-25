# module: render

Layer L2. Depends on: wgpu, egui-wgpu, world, assets, platform. Status: APPROVED 2026-12-14 (see decisions.md); **0.4 extends D6 (not overturns): grey-box look, neon accents, fog, flat sky, crease AO, and a small FX set (speed lines, trails, dust), scoped by D23. 0.6 extends D6 again (not overturns): normal-mapped skinned meshes and alpha-cutout two-sided hair, scoped by D28 (§Hero character below).** Signatures are sketches (no bodies).

R-011 (main `64824d1`, PR #15) ships the surface and the sky clear. R-012 adds the mesh path. R-013 adds a `Depth32Float` target and `lit.wgsl`. R-014 multiplies albedo by a triplanar world grid. `Renderer` holds `device`, `queue`, `surface: Surface<'static>`, the surface `config`, `size`, `draws`, `drawn`, `factory: GpuFactory`, `lit: LitGpu`, and the depth texture plus its view. There is no MSAA target and no shadow map. `Renderer::new(window, cfg)` creates the surface, adapter and device through `GpuFactory`. The device asks for `Limits::default()`. The surface takes the first sRGB format the adapter lists, or fails with `RenderError::Capabilities` when there is none. `vsync` on is `PresentMode::Fifo`, off is `AutoNoVsync`. `resize(physical)` drops the depth texture on a zero side and does not configure. It returns without creating when the size is unchanged and a depth texture already exists. A new size configures the surface and creates the depth texture. `reconfigure` (crate-private) configures an outdated surface again and rebuilds depth only when the size changed. `new` builds the lit pipeline, a transform ring (2 slots × 4096 × 48 bytes) and a uniform ring (2 slots × 16 KiB), creates the depth texture when the window has a size, and resets the factory count. The app owns one `RenderFrame`, sized from `MemBudgets.max_draw_items` and frozen before `Game::init`. The test game calls `show_cube_on_plane` in `init`, which uploads one shared unit cuboid and installs the floor slab and the cube into that frame, then `take_creations` so those uploads are not frame creations. A second install returns a scene error. `draw(&mut self, frame: &RenderFrame)` returns `Result<Present, RenderError>`. It clears the swapchain to `frame.clear` (the cube scene uses linear `sky_flat` 0.397, 0.552, 0.730) and clears depth to 1.0 with compare `Less` and sample count 1. Group 0 is the 144-byte frame uniform, visible to the vertex and fragment stages. Group 1 is the 48-byte material uniform (base colour, unlit, and the grid), visible to the fragment stage. Group 2 is the read-only storage buffer of model rows, visible to the vertex stage. The shipped frame uniform is view-projection, eye, sun direction, sun radiance, hemisphere sky, and hemisphere ground. It has no `light_view_proj` and no shadow texture. The vertex shader multiplies the normal by the cofactor of the 3×3. The fragment shader multiplies albedo by the grid when `grid` is set, then applies Lambert plus a hemisphere. `unlit` replaces that product with the gridded albedo. `Sun.shadows` is stored and unread. `Present` is `Shown`, `Timeout`, `Occluded` or `Outdated`. A `Lost` surface is configured again and retried once, without rebuilding depth. A second `Lost`, or `Validation`, is an error. `Suboptimal` is drawn and presented like `Success`. `draw` returns `Shown` without presenting while a side is 0. An encode error is not presented. Every wgpu call in `draw` and `configure` runs inside `alloc_scope(AllocTag::Wgpu, ..)`. `RenderError` is `Surface`, `Adapter`, `Device`, `Capabilities`, `Status`, `Validation`, or `Scene`. `GpuFactory` counts the surface, the device, `configure`, and the buffers, shaders, layouts, bind groups, pipelines, and textures created at init and on resize. The depth view is not counted. Per-frame creation stays 0. A new window size counts 2. `DrawItem` is 72 bytes. `ModelRows` is 48. `Affine3A` is 64, so the model is three rows and there is no stored sort key. `palette_base` of `u32::MAX` means no skin. Rings are filled with `queue.write_buffer`. One frame writes every model row in one call. A push writes every whole item that fits and counts the items that do not in `OverflowDrops`. The frame draws that prefix. On Metal (Apple M1 Pro) a 100-iteration count was 1700 wgpu allocs and 24.1 ms for `write_buffer`, and 2603 allocs and 19.2 ms for `StagingBelt`. On lavapipe the same count was 2100 allocs against 2703. The comparison is an ignored test and prints the backend. The opaque pass at 2560×1440, one sample, two draws, measured a cube-pass median of 0.195 ms. The wider of three 100-sample runs had p99 0.251 ms. One sample in the third run reached 0.838 ms and did not move that p99. That is not row G2. G2 is 2.10 ms for the full greybox at MSAA 4×. Cylinder and capsule quads use one normal per face, so they shade faceted. `capsule` takes the cylinder length, and the mesh is that length plus two radii. `stairs` builds each step up from the base. Diagnostics: `frame_creations`, `take_creations`, `configured_size`, and `present_mode_name`. `draws` and `drawn_size` count draw attempts, not presented frames, and exist for the test game (PR #15 review N8). The `ui` argument, MSAA, and the shadow map stay with later tasks. wgpu is pinned at `=30.0.1` with `std`, `metal`, `dx12`, `vulkan`, and `wgsl`. `glam` is `=0.34.3` with `std`. `bytemuck` is `=1.25.2` with defaults.

R-030 puts `DebugDraw` on `RenderApi`. `DebugLine` is 32 bytes and the GPU vertex is 16. `lines` is a `Scratch` frozen at `max_debug_lines`. A push past that cap is dropped and counted. `lines.wgsl` draws in the scene pass, depth `Less`, then an occluded pass at 30% alpha. Neither pass writes depth. The line ring is created at init. An empty list skips the draw.

R-031 adds an egui pass on the same `wgpu` 30. `Renderer` holds that pass and builds it with the surface format before the creation count resets. Encode runs after the lit pass and before the view is dropped. It returns before the Wgpu alloc scope when no paint is pending. Texture uploads and the egui render run inside that scope. `egui` and `egui-wgpu` are pinned at `=0.38.1`. `egui-wgpu` defaults stay off, and the enabled feature is `macos-window-resize-jitter-fix`. Desktop `modules/render.md` differed by one `proposals/` link, which was not copied. Desktop was not edited.

R-034 counts each `draw_indexed` batch, plus one draw when the line pass draws. The ring percent is the fuller of the transform ring and the line ring, and the line ring counts only after it was filled. Desktop `modules/render.md` differed by one `proposals/` link, which was not copied. Desktop was not edited.

## Types
```rust
pub struct Renderer { device: wgpu::Device, queue: wgpu::Queue, surface: wgpu::Surface<'static>,
                      depth: Texture, msaa: Option<Texture>, shadow: ShadowMap, pipelines: Pipelines,
                      gpu_meshes: HandleMap<MeshData, GpuMesh>, gpu_textures: HandleMap<TextureData, GpuTexture>,
                      rings: GpuRings, factory: GpuFactory /* counts every GPU resource creation */ }
impl Renderer {
    pub fn new(window: &Window, cfg: &EngineConfig) -> Result<Self, RenderError>;
    pub fn resize(&mut self, physical: (u32, u32));
    pub fn sync_assets(&mut self, assets: &Assets, reloaded: &[Reloaded]);   // upload new, re-upload changed, rebuild pipelines on shader reload
    pub fn draw(&mut self, frame: &RenderFrame, ui: Option<EguiFrame>) -> Result<(), RenderError>;
}

/// Gameplay-facing state (field of Ctx). No wgpu types.
pub struct RenderApi { pub camera: CameraView, pub sun: Sun, pub ambient: Hemisphere, pub clear: Vec3, pub fog: Fog, pub debug: DebugDraw, pub fx: FxApi }
pub struct CameraView { pub eye: Vec3, pub rot: Quat, pub fov_y: f32, pub near: f32, pub far: f32 }
pub struct Sun { pub dir: Vec3, pub color: Vec3, pub intensity: f32, pub shadows: bool }
pub struct Hemisphere { pub sky: Vec3, pub ground: Vec3 }

pub struct MeshRenderer { pub mesh: Handle<MeshData>, pub material: Handle<Material>, pub cast_shadow: bool }  // component
#[derive(Clone)] pub struct Material { pub base_color: Vec4, pub base_color_tex: Option<Handle<TextureData>>,
    pub roughness: f32, pub metallic: f32, pub grid: Option<GridParams>, pub accent: AccentKind, pub unlit: bool,   // roughness/metallic still ignored (D6 A)
    pub normal_tex: Option<Handle<TextureData>>, pub alpha: AlphaMode, pub double_sided: bool }   // 0.6 (D28): skinned meshes only for normal_tex and Mask
#[derive(Copy, Clone, PartialEq)] pub enum AlphaMode { Opaque, Mask { cutoff: f32 } }   // from glTF alphaMode/alphaCutoff; BLEND is rejected at load (no blended transparency)
pub struct GridParams { pub minor: f32 /*1.0 m*/, pub major: f32 /*4.0 m*/, pub minor_strength: f32 /*0.06*/, pub major_strength: f32 /*0.14*/, pub fade_start: f32 /*40 m: minor lines fade out*/ }   // 0.4: was major 1 m / minor 0.25 m
#[derive(Copy, Clone, Eq, PartialEq, Serialize, Deserialize)] pub enum AccentKind { None, BoostPad, WallRun, Rail, Ledge, Ladder, Beam, Hazard }   // 4 bits in DrawItem.flags; colour from the palette table (below)
pub struct Fog { pub color: Vec3, pub density: f32 /*exp2; 0 = off; default 0.004*/ , pub start: f32 /*40 m*/ }

pub struct DebugDraw { pub enabled: bool, lines: Scratch<DebugLine> /* capacity = max_debug_lines; overflow dropped and counted */ }
impl DebugDraw {
    pub fn line(&mut self, a: Vec3, b: Vec3, c: Color);
    pub fn ray(&mut self, o: Vec3, dir: Vec3, len: f32, c: Color);
    pub fn sphere(&mut self, c: Vec3, r: f32, col: Color);
    pub fn capsule(&mut self, feet: Vec3, h: f32, r: f32, col: Color);
    pub fn aabb(&mut self, a: Aabb, c: Color);
    pub fn axes(&mut self, t: Affine3A, len: f32);
    pub fn text3d(&mut self, at: Vec3, s: &'static str);   // drawn by ui via egui painter projection; formatted labels: text3d_fmt(at, &Arenas.frame, format_args!(..)), only while the overlay is visible
    pub fn persist(&mut self, seconds: f32);            // next shapes live N sec (inspect a past query)
}

// Extraction (Godot "server" boundary): plain data, interpolated.
pub struct RenderFrame { pub view: CameraView, pub sun: Sun, pub ambient: Hemisphere, pub clear: Vec3,
                         pub draws: Scratch<DrawItem>, pub lines: Scratch<DebugLine> }   // owned by the app, reused every frame (clear, not drop)
#[repr(C)] pub struct ModelRows { pub rows: [[f32; 4]; 3] }   // 48 B: the three rows of the model's affine transform (glam `Affine3A` is 64 B); built by `model_rows(rotation, scale, translation)` in R-012
#[repr(C)] pub struct DrawItem { pub model: ModelRows, pub mesh: Handle<MeshData>, pub material: Handle<Material>,
                      pub flags: u32 /* bit 0 cast_shadow; bits 8..13 ao_mask (6 faces); bits 16..19 AccentKind override */, pub palette_base: u32 }   // NO_SKIN (u32::MAX) until the animation phase; 72 B = 48 + 16 + 8, locked by D41; no stored sort_key
// GPU: one extra u32 per instance (flags) in a parallel ring (4,096 x 4 B per frame slot) so the 48 B transform row layout is unchanged.
pub fn extract(world: &World, api: &RenderApi, alpha: f32, arena: &FrameArena, out: &mut RenderFrame);   // clears and refills out; D41: R-021 builds a (u64 key, u32 index) array in the frame arena, sorts it, and indexes into draws; adjacent equal (mesh, material) form one instanced run

// GPU-side per-frame data lives in persistent rings (performance.md G-2, G-3). Nothing is created per frame.
pub struct FrameRing { buffer: wgpu::Buffer, slot_size: u64, slots: u32 /* frames in flight, 2 */, cursor: u64 }
impl FrameRing { pub fn begin_frame(&mut self, slot: u32); pub fn push<T: bytemuck::Pod>(&mut self, items: &[T]) -> Option<Range<u64>>; /* None = overflow, counted */ }
pub struct GpuRings { pub transforms: FrameRing /* 4,096 x 48 B */, pub lines: FrameRing /* 16,384 x 2 x 16 B */, pub palettes: FrameRing /* 8 x 128 x 64 B, D34 (was 8 x 64 x 64 B) */, pub uniforms: FrameRing /* 16 KiB */ }
pub struct GpuFactory { creations: u32 }   // all create_buffer/texture/bind_group/pipeline calls go through it; Counter::GpuCreations must be 0 per frame in steady state
pub struct GpuTimers { /* QuerySet + resolve buffer + 3-slot readback ring; feature TIMESTAMP_QUERY */ }

// ---- 0.4 FX (presentation only; fixed capacities; never feeds sim) ----
pub struct FxApi { pub speed_lines: SpeedLines, pub trails: [TrailEmitter; 4], pub dust: DustPool }
pub struct SpeedLines { pub intensity: f32 /*0..1, from speed and kicks*/, pub tint: Vec3, pub count: u32 /*48*/ }         // procedural radial streaks in a fullscreen draw, no texture
pub struct TrailEmitter { pub points: [TrailPoint; 24], pub head: u8, pub len: u8, pub life: f32 /*0.35 s*/, pub color: Vec3, pub emitting: bool }   // ring of ribbon points
#[derive(Copy, Clone)] pub struct TrailPoint { pub p: Vec3, pub age: f32, pub w: f32 }                                    // 20 B
pub struct DustPool { p: [Dust; 192], head: u16 }                                                                          // ring: oldest overwritten, never allocates
#[derive(Copy, Clone)] pub struct Dust { pub pos: Vec3, pub vel: Vec3, pub age: f32, pub life: f32, pub size: f32, pub alpha0: f32 }   // 40 B
pub fn fx_step(fx: &mut FxApi, pose: &LocomotionPose, events: &[MovementEvent], tun: &FxTun, dt: f32);                   // CPU sim, once per frame
// GPU: the FX draws read one FxRing (ribbon quads 4 x 24 x 2 verts x 32 B, dust 192 x 32 B instance data per frame slot, about 14 KiB); no per-frame creation (G-1).

pub mod primitives { pub fn cuboid(size: Vec3) -> MeshData; pub fn wedge(size: Vec3) -> MeshData; pub fn cylinder(r: f32, h: f32, seg: u32) -> MeshData;
                     pub fn capsule(r: f32, h: f32, seg: u32) -> MeshData; pub fn plane(size: Vec2) -> MeshData; pub fn stairs(steps: u32, size: Vec3) -> MeshData; }
```

## Passes (fixed, no graph)
| # | Pass | Target | Notes |
|---|---|---|---|
| 1 | Shadow | 2048² Depth32Float | sun ortho, 60 m box snapped to texels around camera; front-face culling + slope bias. **0.6:** skinned casters use `shadow_skinned`; cutout hair uses `shadow_skinned_cutout` (samples base-colour alpha, discards below the cutoff, no culling) |
| 2 | Opaque | MSAA 4× color (sRGB) + Depth32Float | **0.6:** skinned draws first among the opaque draws: `lit_skinned` / `lit_skinned_normal` (body), then `lit_skinned_cutout` (hair: alpha test + alpha-to-coverage, two-sided, depth write on). `lit.wgsl`: Lambert + hemisphere ambient + 3×3 PCF; triplanar world grid when `grid` set; emissive accent; crease AO from the instance mask; exp2 fog. **0.4:** after the opaque draws, in the same pass: `fx_trail.wgsl` (additive ribbons) and `fx_dust.wgsl` (alpha billboards), depth-tested, no depth write, 2 draw calls; then the AO contact decals (1 instanced draw, multiply) |
| 3 | Debug lines | same | `lines.wgsl`, depth-tested, then x-ray pass at 30 % alpha |
| 4 | egui | swapchain | egui-wgpu. **0.4:** `fx_speed.wgsl`, a fullscreen alpha-blended triangle with procedural radial streaks, is drawn first in the same swapchain pass (1 draw call). **0.20 (D36):** pass 4 order is `fx_speed` → `ui.wgsl` (game UI: 1 instanced draw of 32 B `UiInstance`, 2048² R8 glyph atlas at group 1, no MSAA, analytic AA) → egui |

No new render pass and no render graph: the FX are extra pipelines inside passes 2 and 4 (D6 stays option A).

Bind groups: 0 frame (view_proj, eye, sun, hemisphere, light_view_proj, shadow tex + comparison sampler) · 1 material · 2 per-draw transforms (one storage buffer, `instance_index` → model).

## Invariants
- Gameplay never touches wgpu; render never touches sim state except through `RenderFrame`.
- Shader reload failure keeps the old pipeline (log error).
- Linear lighting, sRGB swapchain, no tonemapping (values stay ≤ 1 by design).

## Look for the range: grey-box polygon (0.4, D23)
Goal: readable speed and distance, flat light, one shadow, neon accents on interactables. Everything below extends D6 option A; it adds no pass, no graph, no PBR. We do not copy any reference-game asset; only the idea of grey blocks plus a subtle grid plus neon signposting (feel.md §4).

**Palette** (albedo, sRGB hex and linear; the shader works in linear):
| Name | sRGB | Linear | Use |
|---|---|---|---|
| `grey_floor` | #8E9196 | 0.270, 0.283, 0.305 | ground slab |
| `grey_wall_light` | #B4B7BC | 0.456, 0.474, 0.503 | walls facing the sun |
| `grey_wall_mid` | #7A7D83 | 0.195, 0.205, 0.227 | default walls and blocks |
| `grey_dark` | #4C4F55 | 0.072, 0.078, 0.091 | pits, undersides, tunnels |
| `white_top` | #E6E8EB | 0.791, 0.807, 0.831 | roof and ledge tops (reads as "stand here") |
| `sky_flat` / `fog` | #A9C4DE | 0.397, 0.552, 0.730 | clear colour and fog colour |

**Neon accents** (emissive, unlit, linear values stay ≤ 1; one colour per interactable type, never reused):
| `AccentKind` | Used on | sRGB | Linear |
|---|---|---|---|
| `BoostPad` | pad surface + chevrons | #FF3DCB pink | 1.000, 0.047, 0.597 |
| `WallRun` | edge strips on wall-run faces, curved wall rims | #2F9BFF blue | 0.028, 0.328, 1.000 |
| `Rail` (STRETCH) | bars, poles, zip lines, pipe rims | #3DFF8A green | 0.047, 1.000, 0.254 |
| `Ledge` | ledge edge strip | #FFA630 amber | 1.000, 0.381, 0.030 |
| `Ladder` | ladder rails | #F2E14B yellow | 0.888, 0.753, 0.070 |
| `Beam` | beam edge | #25D9C0 teal | 0.019, 0.694, 0.527 |
| `Hazard` | kill volume, pit rim | #FF4040 red | 1.000, 0.051, 0.051 |
(Replaces the 0.3 accent tints in this section; N-E09's palette sheet should follow these colours. Bloom is out: the accent reads by being brighter than any grey, not by glow. An optional pulse of ±10 % over 1.2 s is a shader constant.)

**Grid.** Triplanar world-space grid in `lit.wgsl`: **minor lines every 1 m, major every 4 m**. Albedo is multiplied by `1 − minor_strength·L_minor − major_strength·L_major` (0.06 and 0.14: subtle). Use the dominant axis plane when `max|n| > 0.9` (all level boxes), blend three planes otherwise (ramps). Line width is 1.2 px via `fwidth` so it antialiases; minor lines fade out between `fade_start` and 2×`fade_start` (no moiré at distance). Cost ≈ 20 ALU.

**Light.** One sun, `dir` (−0.35, −0.80, −0.50) normalized, color (0.55, 0.52, 0.47). Hemisphere ambient sky (0.55, 0.60, 0.68), ground (0.30, 0.30, 0.32). Max lit value for `white_top` ≈ 0.79 × (0.68 + 0.55) = 0.97 (≤ 1, no tonemap). One 2048² shadow map as D6. Shadowed areas ≈ 55 % of lit: "flat light, one shadow".

**AO.** Decision (cost in brackets):
1. A. **Crease AO from a per-instance face mask (chosen)** [≈ 0.05 ms GPU, 0 new passes]. At level load, per static box, 6 overlap tests find which faces rest against other geometry (≤ 12,000 tests for 2,000 boxes ≈ 40 ms, load only). The 6-bit mask rides in `DrawItem.flags` bits 8–13. `lit.wgsl` darkens the box's own surface near a masked face (smoothstep over 0.6 m in box-local space, floor 0.55). Walls near floors and under overhangs read right. Floors next to walls are handled by contact decals: for boxes taller than 1 m, level load adds one soft quad decal (multiply blend, 1 instanced draw, ≤ 128 instances) around the base. The stress field disables both (flag) so the instance cap holds.
2. B. SSAO / GTAO half-res [≈ 0.4–0.6 ms GPU on M1 at 1440p + a depth/normal pre-pass + ≈ 15–30 MiB, and MSAA depth resolve complexity]. Rejected for the budget (GPU total would reach ≈ 3.9 ms of a 4.0 cap). Revisit if A looks wrong in R-135.
3. C. Baked per-vertex AO on subdivided boxes [0 GPU, but meshes grow ×10+ and levels hot-reload]. Rejected.

**Fog.** Optional exp2 fog (`density` 0.004 ≈ 40 % at 150 m), colour = sky. Off for the stress field. **Sky:** flat `sky_flat` clear colour, no skybox, no clouds.

**Interactable signposting.** Level entries with an interactable role (wall-run face, pad, rail, ledge) get `AccentKind` automatically (R-136): the accent is an *edge strip* (a thin emissive box or an emissive stripe in the shader via box-local coordinates), never a full recolour, so the grey grid still reads.

**Budget (performance.md §2.3, G2 inside 2.0 ms, new rows G6–G8):** grid + AO + fog + emissive ≈ +0.10 ms inside the opaque pass; FX draws (trail + dust) ≈ 0.10 ms; speed lines ≈ 0.08 ms; AO decals ≈ 0.05 ms. No other change to the passes. 1440p MSAA 4× targets are unchanged (≈ 150 MiB).


## Hero character: normal maps and cutout hair (0.6, D28)
Extends D6 option A; does not overturn it. Same passes, same Lambert + hemisphere + 3×3 PCF, one shadow map, MSAA 4×. Only skinned meshes use these variants; the level stays untextured grey-box.

**Skinned vertex, 48 B** (was 40 B):
| Attribute | Format | Bytes | Offset |
|---|---|---|---|
| position | Float32x3 | 12 | 0 |
| normal | Float32x3 | 12 | 12 |
| uv | Float32x2 | 8 | 24 |
| tangent | Snorm16x4 (xyz + handedness w = ±1) | 8 | 32 |
| joints | Uint8x4 | 4 | 40 |
| weights | Unorm8x4 | 4 | 44 |
One skinned format for all skinned meshes: a mesh without a normal map stores tangent (1, 0, 0, 1) and the plain `lit_skinned` variant ignores it. Two formats would save 8 B per vertex on untextured stand-ins (≈ 88 KiB for CesiumMan) and cost a second buffer set and pipeline layout; not worth it. 48 B keeps 4-byte alignment. Tangents are read from the GLB, never generated (assets.md).

**Normal mapping.** Tangent-space MikkTSpace normal, linear RGBA8. The vertex shader skins position, normal and tangent with the same 4-joint blend (tangent as a direction, w passthrough). The fragment builds the TBN (`B = w · cross(N, T)`), transforms the sampled normal, and feeds it to the existing Lambert + hemisphere terms. No specular change, no ORM. Cost: one extra texture sample and ≈ 25 ALU per shaded sample.

**Cutout hair.** Alpha test `if (a < cutoff) { discard; }` on the base-colour alpha, then `alpha-to-coverage` turns the MSAA sample mask into edge coverage, so card edges are antialiased without blending and without sorting. Two-sided (`cull_mode: None`); back faces flip N and T so both sides light correctly. Depth write stays on, so cards occlude each other correctly in any order. MSAA off (`EngineConfig.msaa = 1`): alpha-to-coverage is disabled and the plain alpha test remains (hard edges); accepted, MSAA 4× is the default.

**Shadow.** The cutout shadow pipeline samples the same alpha and discards below the same cutoff, so hair casts a hair-shaped shadow instead of solid quads; no culling, so thin cards cast from both sides. Depth bias as the opaque casters.

~~~rust
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub enum PipelineKey { Lit, LitSkinned, LitSkinnedNormal, LitSkinnedCutout,
                       Shadow, ShadowSkinned, ShadowSkinnedCutout,
                       Lines, LinesXray, FxTrail, FxDust, FxSpeed, AoDecal }   // closed set; pipelines built at init (G-1)

pub struct Pipelines { map: [(PipelineKey, wgpu::RenderPipeline); 13] }   // fixed array, linear lookup by key; rebuilt on shader reload

/// Picked in extract from (mesh format, material). Encoded into the R-021 sort key bits (D41: scratch (u64, u32) array) so equal pipelines are adjacent.
pub fn pick_pipeline(skinned: bool, m: &Material, shadow: bool) -> PipelineKey {
    match (shadow, skinned, m.alpha, m.normal_tex.is_some()) {
        (true,  false, _, _)                  => PipelineKey::Shadow,
        (true,  true,  AlphaMode::Opaque, _)  => PipelineKey::ShadowSkinned,
        (true,  true,  AlphaMode::Mask{..}, _)=> PipelineKey::ShadowSkinnedCutout,
        (false, false, _, _)                  => PipelineKey::Lit,
        (false, true,  AlphaMode::Mask{..}, _)=> PipelineKey::LitSkinnedCutout,
        (false, true,  AlphaMode::Opaque, true)  => PipelineKey::LitSkinnedNormal,
        (false, true,  AlphaMode::Opaque, false) => PipelineKey::LitSkinned,
    }
}
// Material bind group 1 (skinned): base colour tex + sampler, normal tex + sampler (1x1 flat normal (128,128,255) when none), uniform { base_color, cutoff, flags }.
// Cutout pipelines: primitive.cull_mode = None; fragment alpha_to_coverage_enabled = sample_count > 1; depth write on.
// Draw order inside pass 2: opaque skinned (body), cutout skinned (hair), then level opaques. Sort key puts cutout after opaque skinned; no back-to-front sort needed.
~~~
- Material flags come from glTF: `alphaMode: MASK` → `AlphaMode::Mask { cutoff }`, `doubleSided` → `double_sided`; `BLEND` fails the load with a named error (assets.md).
- Draw calls: hero = body + hair in pass 2 and in pass 1 = 4 (was 1–2 for the capsule). The ≤ 150 cap holds.
- Ghost (R-144) uses dithered alpha-to-coverage on the skinned pipelines; the cutout variant multiplies its coverage by the hair alpha, so the ghost keeps hair holes.

**Budget (estimates, performance.md §2.3):** G9 hero body (skinning ≈ 25k verts + normal-mapped shading) 0.08 ms; G10 hair (cutout, two-sided, ≈ 3× overdraw) 0.05 ms; G1 shadow +0.03 ms for the alpha-tested hair caster. GPU total 3.43 → 3.59 ms of 4.0.

## Game UI draw (0.20, D36)
One pipeline `ui.wgsl`, one draw call, painter order. Instances come from `game_ui::UiDrawList` into a `FrameRing<UiInstance>` (capacity 4,096 × 32 B = 128 KiB per frame slot); the atlas is uploaded at init, resize and scale change only (`GpuCreations` stays 0 per frame). Budget G11 ≤ 0.10 ms GPU; memory GPU atlas 4 MiB + instance ring 3 × 128 KiB. **0.22 (D39):** a ground ring decal under the lock-on target is drawn in pass 2, depth-tested, next to the AO contact decals (1 instanced draw, ≤ 1 ring), only while a target is locked; look from N-E22. Budget G12 ≤ 0.02 ms GPU, from the slack. The game UI font is a TTF asset file in the game folder, hot-reloadable (D39). Types: proposals/game-ui.md (kept outside the repo) §8.

## Left out
PBR (D6 option B later), IBL, point/spot lights, cascades, bloom and general post-FX (the speed-lines draw is the only screen-space effect), a general particle system (the dust ring and the 4 trails are fixed pools), generic transparency sorting (FX are additive or order-independent), GPU-driven/indirect instancing (merged runs only), frustum culling (add when >2k instances; about 0.02 ms on CPU), render thread.

## Performance & memory
- **Hot path:** extract (query, interpolate, build sort key into a scratch (u64, u32) key-and-index array, D41), sort that array, instance-run merge, ring writes, encode of 3 passes, submit/present. Debug line recording is a branch on DebugDraw.enabled first.
- **Allocation policy:** zero in our code. RenderFrame/DebugDraw are Scratch buffers sized from MemBudgets and reused; the sort is in place; all GPU resources are created at init, asset upload, resize or shader reload through GpuFactory (Counter::GpuCreations = 0 per frame in steady state); per-frame GPU data goes into FrameRings (2 frames in flight); bind groups over the rings are built once per slot. Allocations inside wgpu calls run under AllocTag::Wgpu (target <= 150 per frame, measured baseline ratcheted down in R-006/R-034).
- **Data layout:** DrawItem <= 72 B; instance data is 48 B (three vec4 rows, not mat4); the vertex shader derives the normal matrix from the 3x3 (cofactor) because boxes use non-uniform scale on one shared unit mesh. GPU vertices: static 32 B (pos f32x3, normal f32x3, uv f32x2), skinned 48 B (+ tangent Snorm16x4, joints Uint8x4, weights Unorm8x4; 0.6, was 40 B). Meshes share one vertex and one index buffer per format, addressed by (offset, count) (G-6). DebugLine 32 B CPU, 16 B per GPU vertex.
- **Budget share (0.4 re-plan, performance.md §2.2/§2.3):** F5 extract+sort+merge 0.18 ms, F6 encode+submit 0.77 ms, F7 lines+egui part of 0.55 ms, F9 FX sim 0.05 ms; GPU G1-G8 = 3.43 ms of a 4.0 ms cap; 0.6 adds G9 0.08 + G10 0.05 + shadow +0.03 = 3.59 ms (D28). Draw calls <= 150 (stress 300) after merging (FX add 4: trail, dust, speed lines, AO decals; the hero adds up to 4: body + hair in opaque and shadow). Render targets at 1440p about 150 MiB (MSAA 4x).
- **FX memory:** DustPool 192 × 40 B = 7.5 KiB, 4 trails × 24 × 20 B = 2 KiB, FxRing ≈ 14 KiB per frame slot, instance-flags ring 16 KiB per slot. All fixed at init; overflow = drop oldest, counted (`OverflowDrops`).
- **Measured by:** benches extract_600 / extract_2000 and fx_step, scopes render.extract, render.encode and frame.fx, counters DrawCalls, Instances, GpuCreations, RingUsedPct, per-pass timestamps (R-085), headless extract test on the stress level (tier-1 gate on instance and draw-call counts).
