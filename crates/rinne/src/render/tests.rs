use std::mem::size_of;

use glam::{Quat, Vec3, Vec4};

use super::{
    DrawItem, GpuFactory, Material, MeshRenderer, ModelRows, NO_SKIN, camera_rotation, cube_scene,
    mesh_fault, model_rows, present_mode, srgb_format,
};
use crate::assets::MeshData;
use crate::mem::Pool;

#[test]
fn hot_types_match_the_layout_table() {
    assert_eq!(size_of::<DrawItem>(), 72);
    assert_eq!(size_of::<MeshRenderer>(), 20);
    assert_eq!(size_of::<ModelRows>(), 48);
    assert_eq!(size_of::<glam::Affine3A>(), 64);
}

#[test]
fn translation_row_moves_a_point() {
    let rows = model_rows(Quat::IDENTITY, Vec3::ONE, Vec3::new(1.0, 2.0, 3.0));
    let moved = apply_rows(rows, Vec3::new(4.0, 5.0, 6.0));
    assert_eq!(moved, Vec3::new(5.0, 7.0, 9.0));
}

fn apply_rows(rows: ModelRows, point: Vec3) -> Vec3 {
    let p = [point.x, point.y, point.z, 1.0];
    Vec3::new(
        dot4(rows.rows[0], p),
        dot4(rows.rows[1], p),
        dot4(rows.rows[2], p),
    )
}

fn dot4(row: [f32; 4], point: [f32; 4]) -> f32 {
    row[0] * point[0] + row[1] * point[1] + row[2] * point[2] + row[3] * point[3]
}

#[test]
fn cube_scene_shares_one_mesh_and_looks_at_the_target() {
    let mut meshes = Pool::with_capacity(1);
    let mesh = meshes.insert(MeshData {
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
    });
    let mut materials = Pool::with_capacity(2);
    let floor = materials.insert(Material {
        base_color: Vec4::ZERO,
        unlit: true,
        grid: None,
    });
    let cube = materials.insert(Material {
        base_color: Vec4::ONE,
        unlit: true,
        grid: None,
    });
    let (camera, draws) = cube_scene(mesh, floor, cube);
    assert_eq!(draws[0].mesh, draws[1].mesh);
    assert_ne!(draws[0].material, draws[1].material);
    assert_eq!(draws[0].flags, 0);
    assert_eq!(draws[0].palette_base, NO_SKIN);
    assert_eq!(draws[1].palette_base, NO_SKIN);
    let forward = camera.rot * Vec3::NEG_Z;
    let want = (Vec3::new(0.0, 0.4, 0.0) - camera.eye).normalize();
    assert!((forward - want).length() < 1.0e-4, "{forward:?} {want:?}");
}

#[test]
fn camera_rotation_is_the_world_rotation() {
    let eye = Vec3::new(4.0, 3.0, 4.0);
    let target = Vec3::new(0.0, 0.4, 0.0);
    let rot = camera_rotation(eye, target);
    let view = glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
    let (_, view_rot, _) = view.to_scale_rotation_translation();
    let composed = rot * view_rot;
    assert!(composed.abs_diff_eq(Quat::IDENTITY, 1.0e-4), "{composed:?}");
}

#[test]
fn mesh_fault_rejects_empty_mismatched_and_out_of_range() {
    let empty = MeshData {
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
    };
    assert_eq!(mesh_fault(&empty), Some("mesh is empty"));
    let mismatch = MeshData {
        positions: vec![Vec3::ZERO],
        normals: Vec::new(),
        uvs: vec![glam::Vec2::ZERO],
        indices: vec![0],
    };
    assert_eq!(mesh_fault(&mismatch), Some("mesh attribute lengths differ"));
    let out = MeshData {
        positions: vec![Vec3::ZERO],
        normals: vec![Vec3::Y],
        uvs: vec![glam::Vec2::ZERO],
        indices: vec![1, 0, 0],
    };
    assert_eq!(mesh_fault(&out), Some("mesh index is out of range"));
    let partial = MeshData {
        positions: vec![Vec3::ZERO],
        normals: vec![Vec3::Y],
        uvs: vec![glam::Vec2::ZERO],
        indices: vec![0, 0],
    };
    assert_eq!(
        mesh_fault(&partial),
        Some("mesh indices are not a triangle list")
    );
    let ok = MeshData {
        indices: vec![0, 0, 0],
        ..partial
    };
    assert_eq!(mesh_fault(&ok), None);
}

#[test]
fn render_frame_uses_the_design_light_and_sky() {
    let frame = super::RenderFrame::with_capacity(4);
    let sun = super::Sun::default();
    let travel = Vec3::new(-0.35, -0.80, -0.50).normalize();
    assert!(sun.dir.abs_diff_eq(travel, 1.0e-5), "{:?}", sun.dir);
    assert_eq!(sun.color, Vec3::new(0.55, 0.52, 0.47));
    assert_eq!(sun.intensity, 1.0);
    assert!(!sun.shadows);
    assert_eq!(frame.sun, sun);
    assert_eq!(frame.ambient.sky, Vec3::new(0.55, 0.60, 0.68));
    assert_eq!(frame.ambient.ground, Vec3::new(0.30, 0.30, 0.32));
    assert_eq!(frame.clear, Vec3::new(0.397, 0.552, 0.730));
    assert!(frame.draws.as_slice().is_empty());
    assert_eq!(frame.view.eye, Vec3::new(4.0, 3.0, 4.0));
}

#[test]
fn present_mode_is_fifo_or_auto_no_vsync() {
    assert_eq!(present_mode(true), wgpu::PresentMode::Fifo);
    assert_eq!(present_mode(false), wgpu::PresentMode::AutoNoVsync);
}

#[test]
fn srgb_format_picks_the_srgb_swapchain() {
    let format = srgb_format(&[
        wgpu::TextureFormat::Bgra8Unorm,
        wgpu::TextureFormat::Bgra8UnormSrgb,
    ])
    .expect("srgb");
    assert_eq!(format, wgpu::TextureFormat::Bgra8UnormSrgb);
}

#[test]
fn srgb_format_rejects_a_linear_list() {
    let err = srgb_format(&[wgpu::TextureFormat::Rgba8Unorm]).expect_err("linear");
    assert!(matches!(err, super::RenderError::Capabilities));
    let err = srgb_format(&[]).expect_err("empty");
    assert!(matches!(err, super::RenderError::Capabilities));
}

#[test]
fn clear_colour_readback_is_near_srgb_sky() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let mut factory = GpuFactory { creations: 0 };
    let adapter = factory
        .request_adapter(&instance, None)
        .unwrap_or_else(|err| panic!("{err}"));
    let (device, queue) = factory
        .request_device(&adapter)
        .unwrap_or_else(|err| panic!("{err}"));
    let first = read_sky(&device, &queue, &mut factory);
    let second = read_sky(&device, &queue, &mut factory);
    eprintln!("clear readback {first:?} {second:?}");
    assert_sky(first);
    assert_sky(second);
}

fn read_sky(device: &wgpu::Device, queue: &wgpu::Queue, factory: &mut GpuFactory) -> [u8; 4] {
    let texture = factory.create_texture(
        device,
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
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    super::encode_clear(&mut encoder, &view);
    drop(view);
    let padded = u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = factory.create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: None,
            size: padded,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        },
    );
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let _ = queue.submit([encoder.finish()]);
    let (send, recv) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    recv.recv_timeout(std::time::Duration::from_secs(5))
        .expect("map timed out")
        .expect("map");
    let bytes = {
        let mapped = buffer.get_mapped_range(..).expect("mapped range");
        [mapped[0], mapped[1], mapped[2], mapped[3]]
    };
    buffer.unmap();
    bytes
}

fn assert_sky(bytes: [u8; 4]) {
    let expected = [169, 196, 222];
    for (got, want) in bytes[..3].iter().zip(expected) {
        assert!(
            got.abs_diff(want) <= 3,
            "readback {bytes:?} near {expected:?}"
        );
    }
    assert_eq!(bytes[3], 255, "readback {bytes:?}");
}
