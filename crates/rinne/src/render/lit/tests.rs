mod pass;
mod pixels;

use super::super::{DrawItem, GpuFactory, ModelRows, NO_SKIN, RenderFrame, model_rows};
use super::{FrameRing, LitGpu};
use crate::mem::Handle;
use glam::{Quat, Vec3};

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
