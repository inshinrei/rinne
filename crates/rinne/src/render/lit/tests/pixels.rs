use super::super::super::{
    DrawItem, GpuFactory, Hemisphere, ModelRows, NO_SKIN, RenderFrame, Sun, block_on, model_rows,
};
use super::super::LitGpu;
use super::{depth_of, headless, mapped_pixels, srgb_u8};
use crate::assets::MeshData;
use glam::{Quat, Vec2, Vec3, Vec4};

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
            super::super::super::primitives::plane(glam::Vec2::ONE),
        )
        .unwrap_or_else(|err| panic!("{err}"));
    let near_mat = gpu.add_material(
        &mut factory,
        &device,
        &queue,
        super::super::super::Material {
            base_color: glam::Vec4::new(1.0, 0.0, 0.0, 1.0),
            unlit: true,
        },
    );
    let far = gpu.add_material(
        &mut factory,
        &device,
        &queue,
        super::super::super::Material {
            base_color: glam::Vec4::new(0.0, 0.0, 1.0, 1.0),
            unlit: true,
        },
    );
    let mut frame = RenderFrame::with_capacity(2);
    let eye = Vec3::new(0.0, 0.0, 4.0);
    frame.view = super::super::super::CameraView {
        eye,
        rot: super::super::super::camera_rotation(eye, Vec3::ZERO),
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

pub(super) fn render_pixels(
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
            super::super::super::primitives::cuboid(Vec3::ONE),
        )
        .unwrap_or_else(|err| panic!("{err}"));
    let material = gpu.add_material(
        factory,
        device,
        queue,
        super::super::super::Material {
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

pub(super) fn cofactor_times(rows: &ModelRows, n: Vec3) -> Vec3 {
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

pub(super) fn shade_srgb(n: Vec3, albedo: Vec3, sun: Sun, ambient: Hemisphere) -> [u8; 3] {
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
        super::super::super::Material {
            base_color: albedo.extend(1.0),
            unlit: false,
        },
    );
    let mut frame = RenderFrame::with_capacity(1);
    let eye = Vec3::new(0.0, 0.0, 5.0);
    frame.view = super::super::super::CameraView {
        eye,
        rot: super::super::super::camera_rotation(eye, Vec3::ZERO),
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
            super::super::super::primitives::plane(glam::Vec2::ONE),
        )
        .unwrap_or_else(|err| panic!("{err}"));
    let albedo = Vec4::new(0.2, 0.4, 0.8, 1.0);
    let material = gpu.add_material(
        &mut factory,
        &device,
        &queue,
        super::super::super::Material {
            base_color: albedo,
            unlit: true,
        },
    );
    let mut frame = RenderFrame::with_capacity(1);
    let eye = Vec3::new(0.0, 0.0, 4.0);
    frame.view = super::super::super::CameraView {
        eye,
        rot: super::super::super::camera_rotation(eye, Vec3::ZERO),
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

pub(super) fn near(pixel: [u8; 4], expected: [u8; 3]) -> bool {
    pixel[3] == 255
        && pixel[..3]
            .iter()
            .zip(expected)
            .all(|(got, want)| got.abs_diff(want) <= 3)
}
