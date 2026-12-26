mod grid;
mod lines;
mod pass;
mod pixels;
mod shade;

use super::super::{DrawItem, GpuFactory, ModelRows, NO_SKIN, RenderFrame, model_rows};
use super::{FrameRing, LitGpu};
use crate::mem::Handle;
use glam::{Quat, Vec3, Vec4};
use pixels::{near, render_pixels};
use shade::{cofactor_times, shade_srgb};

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

fn new_gpu(factory: &mut GpuFactory, device: &wgpu::Device) -> LitGpu {
    LitGpu::new(factory, device, wgpu::TextureFormat::Rgba8UnormSrgb, 64)
        .unwrap_or_else(|err| panic!("{err}"))
}

#[test]
fn drop_mesh_and_material_forget_the_uploaded_slots() {
    let (device, queue, mut factory) = headless();
    let mut gpu = new_gpu(&mut factory, &device);
    let mesh = crate::render::primitives::cuboid(Vec3::ONE);
    let mesh_handle = gpu
        .upload_mesh(&mut factory, &device, &queue, mesh)
        .expect("mesh");
    let material = crate::render::Material {
        base_color: Vec4::ONE,
        unlit: false,
        grid: None,
    };
    let material_handle = gpu.add_material(&mut factory, &device, &queue, material);
    gpu.drop_mesh(mesh_handle);
    gpu.drop_material(material_handle);
    assert!(gpu.meshes.get(mesh_handle).is_none());
    assert!(gpu.gpu_meshes.get(mesh_handle).is_none());
    assert!(gpu.materials.get(material_handle).is_none());
    assert!(gpu.gpu_materials.get(material_handle).is_none());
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

fn linear_u8(byte: u8) -> f32 {
    let encoded = f32::from(byte) / 255.0;
    if encoded <= 0.04045 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

fn shade_residual(pixel: [u8; 4], face: [u8; 3]) -> Option<f32> {
    if pixel[3] != 255 {
        return None;
    }
    let mut num = 0.0;
    let mut den = 0.0;
    let mut got = [0.0; 3];
    let mut want = [0.0; 3];
    for channel in 0..3 {
        got[channel] = linear_u8(pixel[channel]);
        want[channel] = linear_u8(face[channel]);
        num += got[channel] * want[channel];
        den += want[channel] * want[channel];
    }
    if den <= 1.0e-6 {
        return None;
    }
    let factor = num / den;
    if !(0.78..=1.02).contains(&factor) {
        return None;
    }
    let mut err = 0.0;
    for channel in 0..3 {
        err += (got[channel] - want[channel] * factor).abs();
    }
    (err <= 0.04).then_some(err)
}

fn best_shade(colors: &[[u8; 3]; 6], pixel: [u8; 4]) -> Option<(usize, f32)> {
    let mut best = None;
    for (slot, color) in colors.iter().enumerate() {
        let Some(err) = shade_residual(pixel, *color) else {
            continue;
        };
        if best.is_none_or(|(_, best_err)| err < best_err) {
            best = Some((slot, err));
        }
    }
    best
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
    let mut gpu = new_gpu(&mut factory, &device);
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
    let mut gpu = new_gpu(&mut factory, &device);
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
    let mut gpu = new_gpu(&mut factory, &device);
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
    let mut gpu = new_gpu(&mut factory, &device);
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

#[test]
fn cube_on_plane_readback_shows_sky_floor_and_cube() {
    let (device, queue, mut factory) = headless();
    let mut gpu = new_gpu(&mut factory, &device);
    let frame = install_cube(&mut gpu, &mut factory, &device, &queue);
    let sun = frame.sun;
    let ambient = frame.ambient;
    let sky = [
        srgb_u8(frame.clear.x),
        srgb_u8(frame.clear.y),
        srgb_u8(frame.clear.z),
    ];
    let size = 64u32;
    let (bytes, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
    let draws = frame.draws.as_slice();
    let axes = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
    let face_colors = |model: &ModelRows, albedo: Vec3| {
        axes.map(|axis| {
            shade_srgb(
                cofactor_times(model, axis).normalize(),
                albedo,
                sun,
                ambient,
            )
        })
    };
    let floor = face_colors(&draws[0].model, Vec3::new(0.270, 0.283, 0.305));
    let cube = face_colors(&draws[1].model, Vec3::new(0.791, 0.807, 0.831));
    let apart =
        |left: [u8; 3], right: [u8; 3]| left.iter().zip(right).any(|(a, b)| a.abs_diff(b) > 3);
    for color in floor.iter().chain(cube.iter()) {
        assert!(apart(*color, sky), "class {color:?} meets sky {sky:?}");
    }
    for floor_color in floor {
        for cube_color in cube {
            assert!(
                apart(floor_color, cube_color),
                "floor {floor_color:?} meets cube {cube_color:?}"
            );
        }
    }
    assert!(
        cube.iter()
            .enumerate()
            .any(|(index, color)| cube[index + 1..].iter().any(|other| apart(*color, *other))),
        "cube faces share one shade {cube:?}"
    );
    let mut sky_count = 0u32;
    let mut floor_count = 0u32;
    let mut cube_count = 0u32;
    let mut other = 0u32;
    let mut seen = [false; 6];
    for y in 0..size {
        for x in 0..size {
            let i = y as usize * stride as usize + x as usize * 4;
            let pixel = [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]];
            if near(pixel, sky) {
                sky_count += 1;
                continue;
            }
            let floor_fit = best_shade(&floor, pixel);
            let cube_fit = best_shade(&cube, pixel);
            if let Some((slot, cube_err)) = cube_fit
                && floor_fit.is_none_or(|(_, floor_err)| cube_err < floor_err)
            {
                cube_count += 1;
                seen[slot] = true;
                continue;
            }
            if floor_fit.is_some() {
                floor_count += 1;
            } else {
                other += 1;
            }
        }
    }
    let faces = seen.iter().filter(|hit| **hit).count();
    eprintln!(
        "cube on plane sky {sky_count} floor {floor_count} cube {cube_count} faces {faces} other {other} seen {seen:?}"
    );
    assert!(sky_count >= 32, "sky {sky_count}");
    assert!(floor_count >= 32, "floor {floor_count}");
    assert!(cube_count >= 32, "cube {cube_count}");
    assert_eq!(other, 0);
    assert_eq!(seen, [true, false, true, false, true, false], "+X +Y +Z");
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
