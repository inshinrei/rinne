use std::num::NonZeroU64;
use std::ops::Range;

use glam::{Vec3, Vec4};

use super::{
    DrawItem, GpuFactory, Material, ModelRows, RenderError, RenderFrame, block_on, clear_color,
    cube_scene, mesh_fault,
};
use crate::assets::MeshData;
use crate::diag::{AllocTag, alloc_scope};
use crate::mem::{Handle, HandleMap, Pool};

const SLOTS: u32 = 2;
const TRANSFORM_SLOT: u64 = 4_096 * 48;
const UNIFORM_SLOT: u64 = 16 * 1024;

const _: () = assert!(TRANSFORM_SLOT.is_multiple_of(256));
const _: () = assert!(UNIFORM_SLOT.is_multiple_of(256));
const _: () = assert!(std::mem::size_of::<StaticVertex>() == 32);
const _: () = assert!(std::mem::size_of::<FrameUniform>() == 144);
const _: () = assert!(std::mem::size_of::<MaterialUniform>() == 32);

// SAFETY: repr(C), f32 only, no padding.
unsafe impl bytemuck::Zeroable for StaticVertex {}
// SAFETY: repr(C), f32 only, no padding.
unsafe impl bytemuck::Pod for StaticVertex {}
// SAFETY: repr(C), f32 only, no padding.
unsafe impl bytemuck::Zeroable for FrameUniform {}
// SAFETY: repr(C), f32 only, no padding.
unsafe impl bytemuck::Pod for FrameUniform {}
// SAFETY: repr(C), f32 and u32 only, no implicit padding.
unsafe impl bytemuck::Zeroable for MaterialUniform {}
// SAFETY: repr(C), f32 and u32 only, no implicit padding.
unsafe impl bytemuck::Pod for MaterialUniform {}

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

#[repr(C)]
#[derive(Copy, Clone)]
struct StaticVertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    uv: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 3],
    _eye_pad: f32,
    sun_dir: [f32; 3],
    _sun_dir_pad: f32,
    sun_radiance: [f32; 3],
    _sun_radiance_pad: f32,
    hemi_sky: [f32; 3],
    _hemi_sky_pad: f32,
    hemi_ground: [f32; 3],
    _hemi_ground_pad: f32,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct MaterialUniform {
    base_color: [f32; 4],
    unlit: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

pub struct FrameRing {
    buffer: wgpu::Buffer,
    slot_size: u64,
    slots: u32,
    cursor: u64,
    slot: u32,
    drops: u32,
}

impl FrameRing {
    pub fn begin_frame(&mut self, slot: u32) {
        self.slot = slot;
        self.cursor = 0;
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
    slot: u32,
    installed: bool,
}

impl LitGpu {
    pub fn new(
        factory: &mut GpuFactory,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Result<Self, RenderError> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let built = build(factory, device, format);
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
            },
        );
        let cube = self.add_material(
            factory,
            device,
            queue,
            Material {
                base_color: Vec4::new(0.791, 0.807, 0.831, 1.0),
                unlit: false,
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

    fn encode_pass(&mut self, job: FrameEncode<'_>) -> Result<(), RenderError> {
        let FrameEncode {
            queue,
            encoder,
            view,
            depth,
            frame,
            aspect,
            timestamps,
        } = job;
        let slot = self.slot;
        let instances = if frame.draws.as_slice().is_empty() {
            0
        } else {
            self.write_frame(queue, slot, aspect, frame)?
        };
        let timestamp_writes = timestamps.map(|query_set| wgpu::RenderPassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        });
        let mut pass = wgpu_call(|| {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color(frame.clear)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes,
                occlusion_query_set: None,
                multiview_mask: None,
            })
        });
        if instances > 0 {
            self.draw_scene(&mut pass, slot, instances, frame.draws.as_slice())?;
        }
        wgpu_call(|| drop(pass));
        if instances > 0 {
            self.slot = (self.slot + 1) % SLOTS;
        }
        Ok(())
    }

    fn write_frame(
        &mut self,
        queue: &wgpu::Queue,
        slot: u32,
        aspect: f32,
        frame: &RenderFrame,
    ) -> Result<usize, RenderError> {
        self.rings.uniforms.begin_frame(slot);
        self.rings.transforms.begin_frame(slot);
        let uniform = frame_uniform(frame, aspect);
        if self.rings.uniforms.push(queue, &[uniform]).is_none() {
            return Ok(0);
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
        Ok(written)
    }

    fn draw_scene(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        slot: u32,
        instances: usize,
        draws: &[DrawItem],
    ) -> Result<(), RenderError> {
        wgpu_call(|| pass.set_pipeline(&self.pipeline));
        wgpu_call(|| pass.set_bind_group(0, &self.frame_bind[slot as usize], &[]));
        wgpu_call(|| pass.set_bind_group(2, &self.transform_bind[slot as usize], &[]));
        for (index, draw) in draws.iter().take(instances).enumerate() {
            let mesh = self
                .gpu_meshes
                .get(draw.mesh)
                .ok_or(RenderError::Scene("mesh handle is stale"))?;
            let material = self
                .gpu_materials
                .get(draw.material)
                .ok_or(RenderError::Scene("material handle is stale"))?;
            let instance =
                u32::try_from(index).map_err(|_| RenderError::Scene("draw index does not fit"))?;
            wgpu_call(|| pass.set_bind_group(1, &material.bind, &[]));
            wgpu_call(|| pass.set_vertex_buffer(0, mesh.vertex.slice(..)));
            wgpu_call(|| pass.set_index_buffer(mesh.index.slice(..), wgpu::IndexFormat::Uint32));
            wgpu_call(|| pass.draw_indexed(0..mesh.index_count, 0, instance..instance + 1));
        }
        Ok(())
    }
}

fn build(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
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
    let material_layout = uniform_layout(factory, device, wgpu::ShaderStages::FRAGMENT, 32);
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
        slot: 0,
        installed: false,
    })
}

fn ring(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    factory.create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        },
    )
}

fn uniform_layout(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    visibility: wgpu::ShaderStages,
    min_size: u64,
) -> wgpu::BindGroupLayout {
    factory.create_bind_group_layout(
        device,
        &wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(min_size),
                },
                count: None,
            }],
        },
    )
}

fn storage_layout(factory: &mut GpuFactory, device: &wgpu::Device) -> wgpu::BindGroupLayout {
    factory.create_bind_group_layout(
        device,
        &wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        },
    )
}

fn slot_bind(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    slot: u32,
    slot_size: u64,
) -> wgpu::BindGroup {
    factory.create_bind_group(
        device,
        &wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer,
                    offset: u64::from(slot) * slot_size,
                    size: NonZeroU64::new(slot_size),
                }),
            }],
        },
    )
}

fn create_pipeline(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: 32,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 12,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x2,
                offset: 24,
                shader_location: 2,
            },
        ],
    })];
    let targets = [Some(wgpu::ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    factory.create_render_pipeline(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        },
    )
}

fn upload_mesh_buffers(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mesh: &MeshData,
) -> Result<GpuMesh, RenderError> {
    let vertices: Vec<StaticVertex> = mesh
        .positions
        .iter()
        .zip(&mesh.normals)
        .zip(&mesh.uvs)
        .map(|((position, normal), uv)| StaticVertex {
            pos: position.to_array(),
            nrm: normal.to_array(),
            uv: uv.to_array(),
        })
        .collect();
    let index_count = u32::try_from(mesh.indices.len())
        .map_err(|_| RenderError::Scene("mesh index count does not fit"))?;
    let vertex = factory.create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of_val(vertices.as_slice()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    );
    let index = factory.create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of_val(mesh.indices.as_slice()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    );
    queue.write_buffer(&vertex, 0, bytemuck::cast_slice(&vertices));
    queue.write_buffer(&index, 0, bytemuck::cast_slice(&mesh.indices));
    Ok(GpuMesh {
        vertex,
        index,
        index_count,
    })
}

fn frame_uniform(frame: &RenderFrame, aspect: f32) -> FrameUniform {
    let camera = &frame.view;
    let forward = camera.rot * Vec3::NEG_Z;
    let view = glam::camera::rh::view::look_at_mat4(camera.eye, camera.eye + forward, Vec3::Y);
    let proj =
        glam::camera::rh::proj::directx::perspective(camera.fov_y, aspect, camera.near, camera.far);
    let radiance = frame.sun.color * frame.sun.intensity;
    FrameUniform {
        view_proj: (proj * view).to_cols_array_2d(),
        eye: camera.eye.to_array(),
        _eye_pad: 0.0,
        sun_dir: frame.sun.dir.to_array(),
        _sun_dir_pad: 0.0,
        sun_radiance: radiance.to_array(),
        _sun_radiance_pad: 0.0,
        hemi_sky: frame.ambient.sky.to_array(),
        _hemi_sky_pad: 0.0,
        hemi_ground: frame.ambient.ground.to_array(),
        _hemi_ground_pad: 0.0,
    }
}

fn upload_material(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    material: Material,
) -> GpuMaterial {
    let color = factory.create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: None,
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    );
    let bytes = [MaterialUniform {
        base_color: material.base_color.to_array(),
        unlit: u32::from(material.unlit),
        _pad0: 0,
        _pad1: 0,
        _pad2: 0,
    }];
    queue.write_buffer(&color, 0, bytemuck::cast_slice(&bytes));
    let bind = factory.create_bind_group(
        device,
        &wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: color.as_entire_binding(),
            }],
        },
    );
    GpuMaterial {
        _color: color,
        bind,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        DrawItem, GpuFactory, Hemisphere, ModelRows, NO_SKIN, RenderFrame, Sun, block_on,
        model_rows,
    };
    use super::{FrameRing, FrameUniform, LitGpu};
    use crate::assets::MeshData;
    use crate::diag::{AllocTag, alloc_scope, thread_stats};
    use crate::mem::Handle;
    use glam::{Quat, Vec2, Vec3, Vec4};

    fn headless() -> (wgpu::Device, wgpu::Queue, GpuFactory) {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let mut factory = GpuFactory { creations: 0 };
        let adapter = factory
            .request_adapter(&instance, None)
            .unwrap_or_else(|err| panic!("{err}"));
        let (device, queue) = factory
            .request_device(&adapter)
            .unwrap_or_else(|err| panic!("{err}"));
        (device, queue, factory)
    }

    fn install_cube(
        gpu: &mut LitGpu,
        factory: &mut GpuFactory,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> RenderFrame {
        let mut frame = RenderFrame::with_capacity(2);
        gpu.show_cube_on_plane(factory, device, queue, &mut frame)
            .unwrap_or_else(|err| panic!("{err}"));
        frame
    }

    fn srgb_u8(linear: f32) -> u8 {
        let encoded = if linear <= 0.0031308 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        (encoded * 255.0).round().clamp(0.0, 255.0) as u8
    }

    fn depth_of(
        factory: &mut GpuFactory,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        super::super::create_depth(factory, device, width, height)
    }

    #[test]
    fn frame_ring_overflow_does_not_spill() {
        let (device, queue, mut factory) = headless();
        let slot = 96;
        let buffer = factory.create_buffer(
            &device,
            &wgpu::BufferDescriptor {
                label: None,
                size: slot * 2,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut ring = FrameRing::new(buffer, slot, 2);
        let row = ModelRows {
            rows: [[1.0; 4]; 3],
        };
        ring.begin_frame(0);
        let first = ring.push(&queue, &[row]).expect("one");
        assert_eq!(first.end - first.start, 48);
        let partial = ring.push(&queue, &[row, row]).expect("prefix");
        assert_eq!(partial.end - partial.start, 48);
        assert!(ring.push(&queue, &[row]).is_none());
        assert!(ring.push(&queue, &[row]).is_none());
        assert_eq!(ring.drops, 3);
        ring.begin_frame(1);
        let range = ring.push(&queue, &[row]).expect("second slot");
        assert_eq!(range.start, slot);
    }

    #[test]
    fn uniform_ring_overflow_still_encodes() {
        let (device, queue, mut factory) = headless();
        let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or_else(|err| panic!("{err}"));
        let frame = install_cube(&mut gpu, &mut factory, &device, &queue);
        let buffer = factory.create_buffer(
            &device,
            &wgpu::BufferDescriptor {
                label: None,
                size: 64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        gpu.rings.uniforms = FrameRing::new(buffer, 32, 2);
        let texture = factory.create_texture(
            &device,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let (_depth, depth) = depth_of(&mut factory, &device, 1, 1);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        gpu.encode(&queue, &mut encoder, &view, &depth, &frame, 1.0)
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(gpu.take_overflow_drops(), 1);
        assert_eq!(gpu.slot, 0);
    }

    #[test]
    fn transform_overflow_draws_the_prefix() {
        let (device, queue, mut factory) = headless();
        let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or_else(|err| panic!("{err}"));
        let frame = install_cube(&mut gpu, &mut factory, &device, &queue);
        let buffer = factory.create_buffer(
            &device,
            &wgpu::BufferDescriptor {
                label: None,
                size: 96,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        gpu.rings.transforms = FrameRing::new(buffer, 48, 2);
        let texture = factory.create_texture(
            &device,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let (_depth, depth) = depth_of(&mut factory, &device, 1, 1);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        gpu.encode(&queue, &mut encoder, &view, &depth, &frame, 1.0)
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(gpu.take_overflow_drops(), 1);
        assert_eq!(gpu.slot, 1);
    }

    #[test]
    fn cube_on_plane_shares_one_mesh() {
        let (device, queue, mut factory) = headless();
        let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or_else(|err| panic!("{err}"));
        let mut frame = install_cube(&mut gpu, &mut factory, &device, &queue);
        let draws = frame.draws.as_slice();
        assert_eq!(draws.len(), 2);
        assert_eq!(draws[0].mesh, draws[1].mesh);
        assert_ne!(draws[0].material, draws[1].material);
        let mesh = draws[0].mesh;
        let floor = draws[0].material;
        let cube = draws[1].material;
        let err = gpu
            .show_cube_on_plane(&mut factory, &device, &queue, &mut frame)
            .expect_err("second install");
        assert_eq!(err.to_string(), "cube scene is already installed");
        let draws = frame.draws.as_slice();
        assert_eq!(draws.len(), 2);
        assert_eq!(draws[0].mesh, mesh);
        assert_eq!(draws[0].material, floor);
        assert_eq!(draws[1].material, cube);
    }

    #[test]
    fn stale_mesh_is_a_scene_error() {
        let (device, queue, mut factory) = headless();
        let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or_else(|err| panic!("{err}"));
        let mut frame = RenderFrame::with_capacity(1);
        frame.draws.push(DrawItem {
            model: model_rows(Quat::IDENTITY, Vec3::ONE, Vec3::ZERO),
            mesh: Handle::NONE,
            material: Handle::NONE,
            flags: 0,
            palette_base: NO_SKIN,
        });
        let texture = factory.create_texture(
            &device,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let (_depth, depth) = depth_of(&mut factory, &device, 1, 1);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let err = gpu
            .encode(&queue, &mut encoder, &view, &depth, &frame, 1.0)
            .expect_err("stale");
        assert_eq!(err.to_string(), "mesh handle is stale");
    }

    fn mapped_pixels(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        factory: &mut GpuFactory,
        texture: &wgpu::Texture,
        mut encoder: wgpu::CommandEncoder,
        width: u32,
        height: u32,
    ) -> (Vec<u8>, u32) {
        let stride = width
            .saturating_mul(4)
            .div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = factory.create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: None,
                size: u64::from(stride) * u64::from(height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            },
        );
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let _ = queue.submit([encoder.finish()]);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let (send, recv) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = send.send(result);
            });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("map poll");
        recv.recv_timeout(std::time::Duration::from_secs(5))
            .expect("map timed out")
            .expect("map");
        let bytes = buffer.get_mapped_range(..).expect("mapped range").to_vec();
        buffer.unmap();
        (bytes, stride)
    }

    #[test]
    fn nearer_quad_occludes_the_farther_quad() {
        let (device, queue, mut factory) = headless();
        let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or_else(|err| panic!("{err}"));
        let mesh = gpu
            .upload_mesh(
                &mut factory,
                &device,
                &queue,
                super::super::primitives::plane(glam::Vec2::ONE),
            )
            .unwrap_or_else(|err| panic!("{err}"));
        let near_mat = gpu.add_material(
            &mut factory,
            &device,
            &queue,
            super::super::Material {
                base_color: glam::Vec4::new(1.0, 0.0, 0.0, 1.0),
                unlit: true,
            },
        );
        let far = gpu.add_material(
            &mut factory,
            &device,
            &queue,
            super::super::Material {
                base_color: glam::Vec4::new(0.0, 0.0, 1.0, 1.0),
                unlit: true,
            },
        );
        let mut frame = RenderFrame::with_capacity(2);
        let eye = Vec3::new(0.0, 0.0, 4.0);
        frame.view = super::super::CameraView {
            eye,
            rot: super::super::camera_rotation(eye, Vec3::ZERO),
            fov_y: 50.0_f32.to_radians(),
            near: 0.1,
            far: 100.0,
        };
        let facing = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let cover = Vec3::splat(8.0);
        frame.draws.push(DrawItem {
            model: model_rows(facing, cover, Vec3::ZERO),
            mesh,
            material: near_mat,
            flags: 0,
            palette_base: NO_SKIN,
        });
        frame.draws.push(DrawItem {
            model: model_rows(facing, cover, Vec3::new(0.0, 0.0, -2.0)),
            mesh,
            material: far,
            flags: 0,
            palette_base: NO_SKIN,
        });
        let size = 8u32;
        let texture = factory.create_texture(
            &device,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let (_depth, depth) = depth_of(&mut factory, &device, size, size);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        gpu.encode(&queue, &mut encoder, &view, &depth, &frame, 1.0)
            .unwrap_or_else(|err| panic!("{err}"));
        drop(view);
        let (bytes, stride) =
            mapped_pixels(&device, &queue, &mut factory, &texture, encoder, size, size);
        if let Some(err) = block_on(scope.pop()) {
            panic!("validation {err}");
        }
        let x = size / 2;
        let y = size / 2;
        let i = y as usize * stride as usize + x as usize * 4;
        let pixel = [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]];
        eprintln!("occlusion center {pixel:?}");
        assert!(
            near(pixel, [255, 0, 0]),
            "center {pixel:?} is not the nearer quad"
        );
    }

    fn render_pixels(
        gpu: &mut LitGpu,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        factory: &mut GpuFactory,
        frame: &RenderFrame,
        size: u32,
    ) -> (Vec<u8>, u32) {
        let texture = factory.create_texture(
            device,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let (_depth, depth) = depth_of(factory, device, size, size);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        gpu.encode(queue, &mut encoder, &view, &depth, frame, 1.0)
            .unwrap_or_else(|err| panic!("{err}"));
        drop(view);
        let (bytes, stride) = mapped_pixels(device, queue, factory, &texture, encoder, size, size);
        if let Some(err) = block_on(scope.pop()) {
            panic!("validation {err}");
        }
        (bytes, stride)
    }

    fn lit_white_cube(
        gpu: &mut LitGpu,
        factory: &mut GpuFactory,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> RenderFrame {
        let mesh = gpu
            .upload_mesh(
                factory,
                device,
                queue,
                super::super::primitives::cuboid(Vec3::ONE),
            )
            .unwrap_or_else(|err| panic!("{err}"));
        let material = gpu.add_material(
            factory,
            device,
            queue,
            super::super::Material {
                base_color: Vec4::new(0.791, 0.807, 0.831, 1.0),
                unlit: false,
            },
        );
        let mut frame = RenderFrame::with_capacity(1);
        frame.draws.push(DrawItem {
            model: model_rows(Quat::IDENTITY, Vec3::ONE, Vec3::new(0.0, 0.5, 0.0)),
            mesh,
            material,
            flags: 0,
            palette_base: NO_SKIN,
        });
        frame
    }

    fn face_gap(bytes: &[u8], stride: u32, size: u32) -> (u32, u32) {
        let sky = [srgb_u8(0.397), srgb_u8(0.552), srgb_u8(0.730)];
        let mut count = 0u32;
        let mut min_sum = u32::MAX;
        let mut max_sum = 0u32;
        for y in 0..size {
            for x in 0..size {
                let i = y as usize * stride as usize + x as usize * 4;
                let pixel = [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]];
                if near(pixel, sky) {
                    continue;
                }
                count += 1;
                let sum = u32::from(pixel[0]) + u32::from(pixel[1]) + u32::from(pixel[2]);
                min_sum = min_sum.min(sum);
                max_sum = max_sum.max(sum);
            }
        }
        let gap = max_sum.saturating_sub(min_sum);
        (count, gap)
    }

    fn rgb_abs_diff(a: &[u8], b: &[u8], stride: u32, size: u32) -> u32 {
        let mut diff = 0u32;
        for y in 0..size {
            for x in 0..size {
                let i = y as usize * stride as usize + x as usize * 4;
                diff += u32::from(a[i].abs_diff(b[i]));
                diff += u32::from(a[i + 1].abs_diff(b[i + 1]));
                diff += u32::from(a[i + 2].abs_diff(b[i + 2]));
            }
        }
        diff
    }

    #[test]
    fn lit_cube_faces_differ_and_a_flipped_sun_changes_them() {
        let (device, queue, mut factory) = headless();
        let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or_else(|err| panic!("{err}"));
        let mut frame = lit_white_cube(&mut gpu, &mut factory, &device, &queue);
        let size = 64u32;
        let (bytes, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
        let (count, gap) = face_gap(&bytes, stride, size);
        frame.sun.dir = -frame.sun.dir;
        let (flipped, flipped_stride) =
            render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
        assert_eq!(stride, flipped_stride);
        let (flipped_count, flipped_gap) = face_gap(&flipped, stride, size);
        let diff = rgb_abs_diff(&bytes, &flipped, stride, size);
        eprintln!(
            "lit cube non-sky {count} gap {gap} flipped non-sky {flipped_count} gap {flipped_gap} abs {diff}"
        );
        assert!(count >= 32, "non-sky {count}");
        assert!(gap >= 24, "gap {gap}");
        assert!(flipped_count >= 32, "flipped non-sky {flipped_count}");
        assert!(flipped_gap >= 24, "flipped gap {flipped_gap}");
        assert!(diff > 1000, "abs {diff}");
    }

    fn cofactor_times(rows: &ModelRows, n: Vec3) -> Vec3 {
        let a00 = rows.rows[0][0];
        let a01 = rows.rows[0][1];
        let a02 = rows.rows[0][2];
        let a10 = rows.rows[1][0];
        let a11 = rows.rows[1][1];
        let a12 = rows.rows[1][2];
        let a20 = rows.rows[2][0];
        let a21 = rows.rows[2][1];
        let a22 = rows.rows[2][2];
        let c00 = a11 * a22 - a12 * a21;
        let c01 = a12 * a20 - a10 * a22;
        let c02 = a10 * a21 - a11 * a20;
        let c10 = a21 * a02 - a22 * a01;
        let c11 = a22 * a00 - a20 * a02;
        let c12 = a20 * a01 - a21 * a00;
        let c20 = a01 * a12 - a02 * a11;
        let c21 = a02 * a10 - a00 * a12;
        let c22 = a00 * a11 - a01 * a10;
        Vec3::new(
            c00 * n.x + c01 * n.y + c02 * n.z,
            c10 * n.x + c11 * n.y + c12 * n.z,
            c20 * n.x + c21 * n.y + c22 * n.z,
        )
    }

    fn plain_times(rows: &ModelRows, n: Vec3) -> Vec3 {
        Vec3::new(
            rows.rows[0][0] * n.x + rows.rows[0][1] * n.y + rows.rows[0][2] * n.z,
            rows.rows[1][0] * n.x + rows.rows[1][1] * n.y + rows.rows[1][2] * n.z,
            rows.rows[2][0] * n.x + rows.rows[2][1] * n.y + rows.rows[2][2] * n.z,
        )
    }

    fn shade_srgb(n: Vec3, albedo: Vec3, sun: Sun, ambient: Hemisphere) -> [u8; 3] {
        let ndotl = if sun.dir.length() == 0.0 {
            0.0
        } else {
            n.dot((-sun.dir).normalize()).max(0.0)
        };
        let t = n.y.clamp(-1.0, 1.0) * 0.5 + 0.5;
        let hemi = ambient.ground.lerp(ambient.sky, t);
        let rgb = albedo * (hemi + sun.color * sun.intensity * ndotl);
        [srgb_u8(rgb.x), srgb_u8(rgb.y), srgb_u8(rgb.z)]
    }

    fn tilted_face() -> (MeshData, ModelRows, Vec3) {
        let local_n = Vec3::new(1.0, 1.5, 0.4).normalize();
        let helper = if local_n.z.abs() < 0.9 {
            Vec3::Z
        } else {
            Vec3::X
        };
        let tangent = local_n.cross(helper).normalize();
        let bitangent = local_n.cross(tangent);
        let half = 40.0;
        let center = tangent * 8.0;
        let corners = [
            center - tangent * half - bitangent * half,
            center + tangent * half - bitangent * half,
            center + tangent * half + bitangent * half,
            center - tangent * half + bitangent * half,
        ];
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut uvs = Vec::new();
        let uv = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        for (corner, uv) in corners.into_iter().zip(uv) {
            positions.push(corner);
            normals.push(local_n);
            uvs.push(uv);
        }
        let mesh = MeshData {
            positions,
            normals,
            uvs,
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let rotation =
            Quat::from_rotation_y(-0.5) * Quat::from_rotation_x(0.5) * Quat::from_rotation_z(-0.75);
        let model = model_rows(rotation, Vec3::new(2.5, 0.35, 1.8), Vec3::ZERO);
        (mesh, model, local_n)
    }

    #[test]
    fn tilted_scaled_face_matches_the_cofactor_shade() {
        let (device, queue, mut factory) = headless();
        let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or_else(|err| panic!("{err}"));
        let (mesh_data, model, local_n) = tilted_face();
        let mesh = gpu
            .upload_mesh(&mut factory, &device, &queue, mesh_data)
            .unwrap_or_else(|err| panic!("{err}"));
        let albedo = Vec3::new(0.5, 0.45, 0.4);
        let material = gpu.add_material(
            &mut factory,
            &device,
            &queue,
            super::super::Material {
                base_color: albedo.extend(1.0),
                unlit: false,
            },
        );
        let mut frame = RenderFrame::with_capacity(1);
        let eye = Vec3::new(0.0, 0.0, 5.0);
        frame.view = super::super::CameraView {
            eye,
            rot: super::super::camera_rotation(eye, Vec3::ZERO),
            fov_y: 50.0_f32.to_radians(),
            near: 0.1,
            far: 100.0,
        };
        frame.draws.push(DrawItem {
            model,
            mesh,
            material,
            flags: 0,
            palette_base: NO_SKIN,
        });
        let cofactor = shade_srgb(
            cofactor_times(&model, local_n).normalize(),
            albedo,
            frame.sun,
            frame.ambient,
        );
        let plain = shade_srgb(
            plain_times(&model, local_n).normalize(),
            albedo,
            frame.sun,
            frame.ambient,
        );
        assert!(
            cofactor
                .iter()
                .zip(plain)
                .any(|(got, want)| got.abs_diff(want) > 3),
            "fixture cofactor {cofactor:?} plain {plain:?}"
        );
        let size = 64u32;
        let (bytes, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
        let x = size / 2;
        let y = size / 2;
        let i = y as usize * stride as usize + x as usize * 4;
        let pixel = [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]];
        eprintln!("face center {pixel:?} cofactor {cofactor:?} plain {plain:?}");
        assert!(
            near(pixel, cofactor),
            "center {pixel:?} expected {cofactor:?}"
        );
    }

    #[test]
    fn unlit_quad_reads_back_as_its_base_color() {
        let (device, queue, mut factory) = headless();
        let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or_else(|err| panic!("{err}"));
        let mesh = gpu
            .upload_mesh(
                &mut factory,
                &device,
                &queue,
                super::super::primitives::plane(glam::Vec2::ONE),
            )
            .unwrap_or_else(|err| panic!("{err}"));
        let albedo = Vec4::new(0.2, 0.4, 0.8, 1.0);
        let material = gpu.add_material(
            &mut factory,
            &device,
            &queue,
            super::super::Material {
                base_color: albedo,
                unlit: true,
            },
        );
        let mut frame = RenderFrame::with_capacity(1);
        let eye = Vec3::new(0.0, 0.0, 4.0);
        frame.view = super::super::CameraView {
            eye,
            rot: super::super::camera_rotation(eye, Vec3::ZERO),
            fov_y: 50.0_f32.to_radians(),
            near: 0.1,
            far: 100.0,
        };
        frame.draws.push(DrawItem {
            model: model_rows(
                Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                Vec3::splat(8.0),
                Vec3::ZERO,
            ),
            mesh,
            material,
            flags: 0,
            palette_base: NO_SKIN,
        });
        let size = 8u32;
        let (bytes, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
        let x = size / 2;
        let y = size / 2;
        let i = y as usize * stride as usize + x as usize * 4;
        let pixel = [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]];
        let expected = [srgb_u8(albedo.x), srgb_u8(albedo.y), srgb_u8(albedo.z)];
        eprintln!("unlit center {pixel:?} expected {expected:?}");
        assert!(
            near(pixel, expected),
            "center {pixel:?} expected {expected:?}"
        );
    }

    fn near(pixel: [u8; 4], expected: [u8; 3]) -> bool {
        pixel[3] == 255
            && pixel[..3]
                .iter()
                .zip(expected)
                .all(|(got, want)| got.abs_diff(want) <= 3)
    }

    #[test]
    #[ignore = "backend upload cost, not a behavior gate"]
    fn write_buffer_and_staging_belt_upload_cost() {
        let (device, queue, mut factory) = headless();
        let buffer = factory.create_buffer(
            &device,
            &wgpu::BufferDescriptor {
                label: None,
                size: 256,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let rows = [ModelRows {
            rows: [[1.0; 4]; 3],
        }; 2];
        let uniform = [FrameUniform {
            view_proj: [[0.25; 4]; 4],
            eye: [0.0; 3],
            _eye_pad: 0.0,
            sun_dir: [0.0; 3],
            _sun_dir_pad: 0.0,
            sun_radiance: [0.0; 3],
            _sun_radiance_pad: 0.0,
            hemi_sky: [0.0; 3],
            _hemi_sky_pad: 0.0,
            hemi_ground: [0.0; 3],
            _hemi_ground_pad: 0.0,
        }];
        let (write_allocs, write_ns) = measure(|| {
            queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&uniform));
            queue.write_buffer(&buffer, 144, bytemuck::cast_slice(&rows));
            let _ = queue.submit([]);
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
        });
        let mut belt = wgpu::util::StagingBelt::new(device.clone(), 4096);
        let (belt_allocs, belt_ns) = measure(|| {
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut view = belt.write_buffer(
                    &mut encoder,
                    &buffer,
                    0,
                    std::num::NonZeroU64::new(144).expect("size"),
                );
                view.copy_from_slice(bytemuck::cast_slice(&uniform));
            }
            {
                let mut view = belt.write_buffer(
                    &mut encoder,
                    &buffer,
                    144,
                    std::num::NonZeroU64::new(96).expect("size"),
                );
                view.copy_from_slice(bytemuck::cast_slice(&rows));
            }
            belt.finish();
            let _ = queue.submit([encoder.finish()]);
            belt.recall();
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
        });
        let info = device.adapter_info();
        eprintln!(
            "upload backend {:?} name {} write_buffer allocs {write_allocs} ns {write_ns}",
            info.backend, info.name
        );
        eprintln!("upload staging_belt allocs {belt_allocs} ns {belt_ns}");
    }

    #[test]
    #[ignore = "opaque-pass GPU time at 2560x1440, recorded in the R-013 task note"]
    fn opaque_pass_time_at_1440p() {
        const WIDTH: u32 = 2560;
        const HEIGHT: u32 = 1440;
        const WARMUP: usize = 3;
        const SAMPLES: usize = 100;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let mut factory = super::GpuFactory { creations: 0 };
        let adapter = factory
            .request_adapter(&instance, None)
            .unwrap_or_else(|err| panic!("{err}"));
        let info = adapter.get_info();
        eprintln!("timing backend {:?} name {}", info.backend, info.name);
        assert!(
            adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY),
            "TIMESTAMP_QUERY is not supported on {}",
            info.name
        );
        let (device, queue) = super::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TIMESTAMP_QUERY,
            required_limits: wgpu::Limits::default(),
            ..Default::default()
        }))
        .unwrap_or_else(|err| panic!("{err}"));
        let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or_else(|err| panic!("{err}"));
        let frame = install_cube(&mut gpu, &mut factory, &device, &queue);
        let mut empty = RenderFrame::with_capacity(0);
        empty.view = frame.view;
        empty.sun = frame.sun;
        empty.ambient = frame.ambient;
        empty.clear = frame.clear;
        let color = factory.create_texture(
            &device,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: WIDTH,
                    height: HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            },
        );
        let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let (_depth, depth_view) = depth_of(&mut factory, &device, WIDTH, HEIGHT);
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: None,
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let aspect = WIDTH as f32 / HEIGHT as f32;
        let period = f64::from(queue.get_timestamp_period());
        let mut cube_ms = Vec::with_capacity(SAMPLES);
        let mut empty_ms = Vec::with_capacity(SAMPLES);
        let mut cube_reversed_count = 0u32;
        let mut clear_reversed_count = 0u32;
        let timed = TimedPass {
            device: &device,
            queue: &queue,
            color: &color_view,
            depth: &depth_view,
            queries: &queries,
            resolve: &resolve,
            readback: &readback,
            aspect,
            period,
        };
        for index in 0..WARMUP + SAMPLES {
            let (cube, cube_reversed) = pass_ms(&mut gpu, &frame, &timed);
            let (clear, clear_reversed) = pass_ms(&mut gpu, &empty, &timed);
            if cube_reversed {
                cube_reversed_count += 1;
            }
            if clear_reversed {
                clear_reversed_count += 1;
            }
            if index >= WARMUP {
                cube_ms.push(cube);
                empty_ms.push(clear);
            }
        }
        let bytes_per_row = WIDTH * 4;
        let pixels = factory.create_buffer(
            &device,
            &wgpu::BufferDescriptor {
                label: None,
                size: u64::from(bytes_per_row) * u64::from(HEIGHT),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            },
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        gpu.encode(
            &queue,
            &mut encoder,
            &color_view,
            &depth_view,
            &frame,
            aspect,
        )
        .unwrap_or_else(|err| panic!("{err}"));
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &pixels,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
        );
        let _ = queue.submit([encoder.finish()]);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let (send, recv) = std::sync::mpsc::channel();
        pixels
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = send.send(result);
            });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("map poll");
        recv.recv_timeout(std::time::Duration::from_secs(5))
            .expect("map timed out")
            .expect("map");
        let bytes = pixels.get_mapped_range(..).expect("mapped range").to_vec();
        pixels.unmap();
        let x = (WIDTH / 2) as usize;
        let y = (HEIGHT / 2) as usize;
        let i = y * bytes_per_row as usize + x * 4;
        let center = [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]];
        let sky = [srgb_u8(0.397), srgb_u8(0.552), srgb_u8(0.730)];
        assert!(
            !near(center, sky),
            "center pixel {center:?} is the clear colour, so the timed pass did not draw"
        );
        cube_ms.sort_by(|a, b| a.partial_cmp(b).expect("time"));
        empty_ms.sort_by(|a, b| a.partial_cmp(b).expect("time"));
        eprintln!(
            "opaque 2560x1440 samples {SAMPLES} period {period} cube_reversed {cube_reversed_count} clear_reversed {clear_reversed_count} cube_ms min {:.4} median {:.4} p99 {:.4} max {:.4} empty_ms min {:.4} median {:.4} p99 {:.4} max {:.4} center {center:?}",
            cube_ms[0],
            percentile(&cube_ms, 0.5),
            percentile(&cube_ms, 0.99),
            cube_ms[cube_ms.len() - 1],
            empty_ms[0],
            percentile(&empty_ms, 0.5),
            percentile(&empty_ms, 0.99),
            empty_ms[empty_ms.len() - 1],
        );
    }

    struct TimedPass<'a> {
        device: &'a wgpu::Device,
        queue: &'a wgpu::Queue,
        color: &'a wgpu::TextureView,
        depth: &'a wgpu::TextureView,
        queries: &'a wgpu::QuerySet,
        resolve: &'a wgpu::Buffer,
        readback: &'a wgpu::Buffer,
        aspect: f32,
        period: f64,
    }

    fn pass_ms(gpu: &mut LitGpu, frame: &RenderFrame, timed: &TimedPass<'_>) -> (f64, bool) {
        let scope = timed.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = timed
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        gpu.encode_pass(super::FrameEncode {
            queue: timed.queue,
            encoder: &mut encoder,
            view: timed.color,
            depth: timed.depth,
            frame,
            aspect: timed.aspect,
            timestamps: Some(timed.queries),
        })
        .unwrap_or_else(|err| panic!("{err}"));
        encoder.resolve_query_set(timed.queries, 0..2, timed.resolve, 0);
        encoder.copy_buffer_to_buffer(timed.resolve, 0, timed.readback, 0, 16);
        let _ = timed.queue.submit([encoder.finish()]);
        timed
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        if let Some(err) = super::block_on(scope.pop()) {
            panic!("validation {err}");
        }
        let (send, recv) = std::sync::mpsc::channel();
        timed
            .readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = send.send(result);
            });
        timed
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("map poll");
        recv.recv_timeout(std::time::Duration::from_secs(5))
            .expect("map timed out")
            .expect("map");
        let bytes = timed
            .readback
            .get_mapped_range(..)
            .expect("mapped range")
            .to_vec();
        timed.readback.unmap();
        let start = u64::from_le_bytes(bytes[0..8].try_into().expect("start"));
        let end = u64::from_le_bytes(bytes[8..16].try_into().expect("end"));
        assert!(
            start != 0 && end != 0,
            "timestamp query wrote {start} then {end}"
        );
        let reversed = end < start;
        let delta = end.abs_diff(start);
        (delta as f64 * timed.period / 1_000_000.0, reversed)
    }

    fn percentile(sorted: &[f64], p: f64) -> f64 {
        let index = ((sorted.len() - 1) as f64 * p).round() as usize;
        sorted[index]
    }

    fn measure(mut body: impl FnMut()) -> (u64, u128) {
        for _ in 0..3 {
            body();
        }
        let before = thread_stats(AllocTag::Wgpu);
        let started = std::time::Instant::now();
        for _ in 0..100 {
            alloc_scope(AllocTag::Wgpu, &mut body);
        }
        let allocs = thread_stats(AllocTag::Wgpu)
            .allocs
            .saturating_sub(before.allocs);
        (allocs, started.elapsed().as_nanos())
    }
}
