use std::num::NonZeroU64;

use glam::Vec3;

use super::{GpuFactory, GpuMaterial, GpuMesh, Material, RenderError, RenderFrame};
use crate::assets::MeshData;

#[repr(C)]
#[derive(Copy, Clone)]
struct StaticVertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    uv: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub(super) struct FrameUniform {
    pub(super) view_proj: [[f32; 4]; 4],
    pub(super) eye: [f32; 3],
    pub(super) _eye_pad: f32,
    pub(super) sun_dir: [f32; 3],
    pub(super) _sun_dir_pad: f32,
    pub(super) sun_radiance: [f32; 3],
    pub(super) _sun_radiance_pad: f32,
    pub(super) hemi_sky: [f32; 3],
    pub(super) _hemi_sky_pad: f32,
    pub(super) hemi_ground: [f32; 3],
    pub(super) _hemi_ground_pad: f32,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct MaterialUniform {
    base_color: [f32; 4],
    unlit: u32,
    grid_on: u32,
    minor: f32,
    major: f32,
    minor_strength: f32,
    major_strength: f32,
    fade_start: f32,
    _pad: f32,
}

pub(super) const MATERIAL_UNIFORM_BYTES: u64 = std::mem::size_of::<MaterialUniform>() as u64;

const _: () = assert!(std::mem::size_of::<StaticVertex>() == 32);
const _: () = assert!(std::mem::size_of::<FrameUniform>() == 144);
const _: () = assert!(MATERIAL_UNIFORM_BYTES == 48);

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

pub(super) fn ring(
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

pub(super) fn uniform_layout(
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

pub(super) fn storage_layout(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
) -> wgpu::BindGroupLayout {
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

pub(super) fn slot_bind(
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

pub(super) fn create_pipeline(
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

pub(super) fn upload_mesh_buffers(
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

pub(super) fn frame_uniform(frame: &RenderFrame, aspect: f32) -> FrameUniform {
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

pub(super) fn upload_material(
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
            size: MATERIAL_UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    );
    let (grid_on, minor, major, minor_strength, major_strength, fade_start) = match material.grid {
        Some(grid) => (
            1u32,
            grid.minor,
            grid.major,
            grid.minor_strength,
            grid.major_strength,
            grid.fade_start,
        ),
        None => (0, 0.0, 0.0, 0.0, 0.0, 0.0),
    };
    let bytes = [MaterialUniform {
        base_color: material.base_color.to_array(),
        unlit: u32::from(material.unlit),
        grid_on,
        minor,
        major,
        minor_strength,
        major_strength,
        fade_start,
        _pad: 0.0,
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
