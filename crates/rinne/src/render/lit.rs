use std::ops::Range;

use glam::Vec4;

use super::{
    DrawItem, GpuFactory, GridParams, Material, ModelRows, RenderError, RenderFrame, block_on,
    clear_color, cube_scene, mesh_fault,
};
use crate::assets::MeshData;
use crate::diag::{AllocTag, alloc_scope};
use crate::mem::{Handle, HandleMap, Pool};

mod encode;
mod gpu;
mod lines;

use gpu::{
    MATERIAL_UNIFORM_BYTES, create_pipeline, frame_uniform, ring, slot_bind, storage_layout,
    uniform_layout, upload_material, upload_mesh_buffers,
};

#[cfg(test)]
mod tests;

const SLOTS: u32 = 2;
const TRANSFORM_SLOT: u64 = 4_096 * 48;
const UNIFORM_SLOT: u64 = 16 * 1024;

const _: () = assert!(TRANSFORM_SLOT.is_multiple_of(256));
const _: () = assert!(UNIFORM_SLOT.is_multiple_of(256));

fn wgpu_call<R>(body: impl FnOnce() -> R) -> R {
    alloc_scope(AllocTag::Wgpu, body)
}

struct FrameEncode<'a> {
    queue: &'a wgpu::Queue,
    encoder: &'a mut wgpu::CommandEncoder,
    view: &'a wgpu::TextureView,
    depth: &'a wgpu::TextureView,
    frame: &'a RenderFrame,
    aspect: f32,
    timestamps: Option<&'a wgpu::QuerySet>,
}

pub struct FrameRing {
    buffer: wgpu::Buffer,
    slot_size: u64,
    slots: u32,
    cursor: u64,
    slot: u32,
    drops: u32,
    begun: bool,
}

impl FrameRing {
    pub fn begin_frame(&mut self, slot: u32) {
        self.slot = slot;
        self.cursor = 0;
        self.begun = true;
    }

    fn clear_begun(&mut self) {
        self.begun = false;
    }

    fn fill_pct(&self) -> Option<f64> {
        if !self.begun || self.slot_size == 0 {
            return None;
        }
        Some(self.cursor as f64 / self.slot_size as f64 * 100.0)
    }

    pub fn push<T: bytemuck::Pod>(
        &mut self,
        queue: &wgpu::Queue,
        items: &[T],
    ) -> Option<Range<u64>> {
        if items.is_empty() {
            if self.slot >= self.slots {
                return None;
            }
            let start = self.slot as u64 * self.slot_size + self.cursor;
            return Some(start..start);
        }
        let item_size = std::mem::size_of::<T>() as u64;
        if self.slot >= self.slots || item_size == 0 {
            self.note_drops(items.len());
            return None;
        }
        let room = self.slot_size.saturating_sub(self.cursor);
        let fit = usize::try_from(room / item_size).unwrap_or(usize::MAX);
        let take = fit.min(items.len());
        let skipped = items.len() - take;
        if skipped > 0 {
            self.note_drops(skipped);
        }
        if take == 0 {
            return None;
        }
        let bytes = item_size * u64::try_from(take).unwrap_or(u64::MAX);
        let start = self.slot as u64 * self.slot_size + self.cursor;
        wgpu_call(|| {
            queue.write_buffer(&self.buffer, start, bytemuck::cast_slice(&items[..take]));
        });
        self.cursor += bytes;
        Some(start..start + bytes)
    }

    fn note_drops(&mut self, count: usize) {
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        self.drops = self.drops.saturating_add(count);
    }

    fn take_drops(&mut self) -> u32 {
        let drops = self.drops;
        self.drops = 0;
        drops
    }

    fn new(buffer: wgpu::Buffer, slot_size: u64, slots: u32) -> Self {
        Self {
            buffer,
            slot_size,
            slots,
            cursor: 0,
            slot: 0,
            drops: 0,
            begun: false,
        }
    }
}

pub struct GpuRings {
    pub transforms: FrameRing,
    pub uniforms: FrameRing,
}

struct GpuMesh {
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    index_count: u32,
}

struct GpuMaterial {
    _color: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

pub struct LitGpu {
    rings: GpuRings,
    frame_bind: [wgpu::BindGroup; 2],
    transform_bind: [wgpu::BindGroup; 2],
    material_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    meshes: Pool<MeshData>,
    gpu_meshes: HandleMap<MeshData, GpuMesh>,
    materials: Pool<Material>,
    gpu_materials: HandleMap<Material, GpuMaterial>,
    rows: Vec<ModelRows>,
    lines: lines::DebugLines,
    slot: u32,
    installed: bool,
    draw_calls: u32,
    instances: u32,
    ring_pct: f64,
}

impl LitGpu {
    pub fn new(
        factory: &mut GpuFactory,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        max_debug_lines: u32,
    ) -> Result<Self, RenderError> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let built = build(factory, device, format, max_debug_lines);
        let poll = device.poll(wgpu::PollType::wait_indefinitely());
        if let Some(err) = block_on(scope.pop()) {
            return Err(RenderError::Validation(err));
        }
        poll.map_err(|_| RenderError::Scene("device poll failed"))?;
        built
    }

    pub fn show_cube_on_plane(
        &mut self,
        factory: &mut GpuFactory,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &mut RenderFrame,
    ) -> Result<(), RenderError> {
        if self.installed {
            return Err(RenderError::Scene("cube scene is already installed"));
        }
        let mesh = self.upload_mesh(
            factory,
            device,
            queue,
            super::primitives::cuboid(glam::Vec3::ONE),
        )?;
        let plane = self.add_material(
            factory,
            device,
            queue,
            Material {
                base_color: Vec4::new(0.270, 0.283, 0.305, 1.0),
                unlit: false,
                grid: Some(GridParams::default()),
            },
        );
        let cube = self.add_material(
            factory,
            device,
            queue,
            Material {
                base_color: Vec4::new(0.791, 0.807, 0.831, 1.0),
                unlit: false,
                grid: Some(GridParams::default()),
            },
        );
        let (view, draws) = cube_scene(mesh, plane, cube);
        frame.view = view;
        frame.sun = super::Sun::default();
        frame.ambient = super::Hemisphere::default();
        frame.clear = super::SKY_FLAT;
        frame.draws.clear();
        frame.draws.push(draws[0]);
        frame.draws.push(draws[1]);
        self.installed = true;
        Ok(())
    }

    pub fn take_overflow_drops(&mut self) -> u32 {
        self.rings
            .uniforms
            .take_drops()
            .saturating_add(self.rings.transforms.take_drops())
            .saturating_add(self.lines.take_drops())
    }

    pub fn upload_mesh(
        &mut self,
        factory: &mut GpuFactory,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: MeshData,
    ) -> Result<Handle<MeshData>, RenderError> {
        if let Some(fault) = mesh_fault(&mesh) {
            return Err(RenderError::Scene(fault));
        }
        let gpu = upload_mesh_buffers(factory, device, queue, &mesh)?;
        let handle = self.meshes.insert(MeshData {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
        });
        self.gpu_meshes.insert(handle, gpu);
        Ok(handle)
    }

    pub fn add_material(
        &mut self,
        factory: &mut GpuFactory,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material: Material,
    ) -> Handle<Material> {
        let gpu = upload_material(factory, device, queue, &self.material_layout, material);
        let handle = self.materials.insert(material);
        self.gpu_materials.insert(handle, gpu);
        handle
    }

    pub fn encode(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &RenderFrame,
        aspect: f32,
    ) -> Result<(), RenderError> {
        self.encode_pass(FrameEncode {
            queue,
            encoder,
            view,
            depth,
            frame,
            aspect,
            timestamps: None,
        })
    }

    fn write_frame(
        &mut self,
        queue: &wgpu::Queue,
        slot: u32,
        aspect: f32,
        frame: &RenderFrame,
    ) -> Result<Option<usize>, RenderError> {
        self.rings.uniforms.begin_frame(slot);
        self.rings.transforms.begin_frame(slot);
        let uniform = frame_uniform(frame, aspect);
        if self.rings.uniforms.push(queue, &[uniform]).is_none() {
            return Ok(None);
        }
        self.rows.clear();
        self.rows
            .extend(frame.draws.as_slice().iter().map(|draw| draw.model));
        let written = self
            .rings
            .transforms
            .push(queue, &self.rows)
            .map(|range| {
                let bytes = usize::try_from(range.end - range.start).unwrap_or(0);
                bytes / std::mem::size_of::<ModelRows>()
            })
            .unwrap_or(0);
        Ok(Some(written))
    }

    fn draw_scene(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        slot: u32,
        instances: usize,
        draws: &[DrawItem],
    ) -> Result<(), RenderError> {
        wgpu_call(|| pass.set_pipeline(&self.pipeline));
        wgpu_call(|| pass.set_bind_group(0, &self.frame_bind[slot as usize], &[]));
        wgpu_call(|| pass.set_bind_group(2, &self.transform_bind[slot as usize], &[]));
        let mut cursor = 0;
        let mut bound_mesh = None;
        let mut bound_material = None;
        while cursor < instances {
            let draw = draws[cursor];
            let run = super::extract::run_len(draws, cursor, instances);
            if run == 0 {
                break;
            }
            let index_count = {
                let mesh = self
                    .gpu_meshes
                    .get(draw.mesh)
                    .ok_or(RenderError::Scene("mesh handle is stale"))?;
                if bound_mesh != Some(draw.mesh) {
                    wgpu_call(|| pass.set_vertex_buffer(0, mesh.vertex.slice(..)));
                    wgpu_call(|| {
                        pass.set_index_buffer(mesh.index.slice(..), wgpu::IndexFormat::Uint32)
                    });
                    bound_mesh = Some(draw.mesh);
                }
                mesh.index_count
            };
            if bound_material != Some(draw.material) {
                let material = self
                    .gpu_materials
                    .get(draw.material)
                    .ok_or(RenderError::Scene("material handle is stale"))?;
                wgpu_call(|| pass.set_bind_group(1, &material.bind, &[]));
                bound_material = Some(draw.material);
            }
            let start =
                u32::try_from(cursor).map_err(|_| RenderError::Scene("draw index does not fit"))?;
            let end = u32::try_from(cursor + run)
                .map_err(|_| RenderError::Scene("draw index does not fit"))?;
            wgpu_call(|| pass.draw_indexed(0..index_count, 0, start..end));
            self.draw_calls = self.draw_calls.saturating_add(1);
            self.instances = self
                .instances
                .saturating_add(u32::try_from(run).unwrap_or(u32::MAX));
            cursor += run;
        }
        Ok(())
    }
}

fn build(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    max_debug_lines: u32,
) -> Result<LitGpu, RenderError> {
    let transforms = ring(
        factory,
        device,
        TRANSFORM_SLOT * u64::from(SLOTS),
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    );
    let uniforms = ring(
        factory,
        device,
        UNIFORM_SLOT * u64::from(SLOTS),
        wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    );
    let frame_layout = uniform_layout(
        factory,
        device,
        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
        144,
    );
    let material_layout = uniform_layout(
        factory,
        device,
        wgpu::ShaderStages::FRAGMENT,
        MATERIAL_UNIFORM_BYTES,
    );
    let transform_layout = storage_layout(factory, device);
    let pipeline_layout = factory.create_pipeline_layout(
        device,
        &wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[
                Some(&frame_layout),
                Some(&material_layout),
                Some(&transform_layout),
            ],
            immediate_size: 0,
        },
    );
    let shader = factory.create_shader(
        device,
        wgpu::ShaderSource::Wgsl(include_str!("lit.wgsl").into()),
    );
    let pipeline = create_pipeline(factory, device, &shader, &pipeline_layout, format);
    let frame_bind = [
        slot_bind(factory, device, &frame_layout, &uniforms, 0, UNIFORM_SLOT),
        slot_bind(factory, device, &frame_layout, &uniforms, 1, UNIFORM_SLOT),
    ];
    let transform_bind = [
        slot_bind(
            factory,
            device,
            &transform_layout,
            &transforms,
            0,
            TRANSFORM_SLOT,
        ),
        slot_bind(
            factory,
            device,
            &transform_layout,
            &transforms,
            1,
            TRANSFORM_SLOT,
        ),
    ];
    Ok(LitGpu {
        rings: GpuRings {
            transforms: FrameRing::new(transforms, TRANSFORM_SLOT, SLOTS),
            uniforms: FrameRing::new(uniforms, UNIFORM_SLOT, SLOTS),
        },
        frame_bind,
        transform_bind,
        material_layout,
        pipeline,
        meshes: Pool::with_capacity(8),
        gpu_meshes: HandleMap::with_capacity(8),
        materials: Pool::with_capacity(8),
        gpu_materials: HandleMap::with_capacity(8),
        rows: Vec::with_capacity((TRANSFORM_SLOT / 48) as usize),
        lines: lines::DebugLines::new(factory, device, &frame_layout, format, max_debug_lines),
        slot: 0,
        installed: false,
        draw_calls: 0,
        instances: 0,
        ring_pct: 0.0,
    })
}

impl LitGpu {
    pub(crate) fn drop_mesh(&mut self, handle: Handle<MeshData>) {
        self.gpu_meshes.remove(handle);
        let _ = self.meshes.remove(handle);
    }

    pub(crate) fn drop_material(&mut self, handle: Handle<Material>) {
        self.gpu_materials.remove(handle);
        let _ = self.materials.remove(handle);
    }
}
