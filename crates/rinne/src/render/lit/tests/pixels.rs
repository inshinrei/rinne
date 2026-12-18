use super::super::super::{DrawItem, GpuFactory, NO_SKIN, RenderFrame, block_on, model_rows};
use super::super::LitGpu;
use super::grid::{
    at_point, contains_pixel, darkest_where, darkest_within, look, metre_grid, near_white,
    plane_hit, project, push_box, view_proj, white_material, x_ridges,
};
use super::{depth_of, headless, mapped_pixels, srgb_u8};
use glam::{Quat, Vec3, Vec4};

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
            grid: None,
        },
    );
    let far = gpu.add_material(
        &mut factory,
        &device,
        &queue,
        super::super::super::Material {
            base_color: glam::Vec4::new(0.0, 0.0, 1.0, 1.0),
            unlit: true,
            grid: None,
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
            grid: None,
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
            grid: None,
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

#[test]
fn grid_lines_are_one_metre_apart() {
    let (device, queue, mut factory) = headless();
    let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
        .unwrap_or_else(|err| panic!("{err}"));
    let mesh = gpu
        .upload_mesh(
            &mut factory,
            &device,
            &queue,
            super::super::super::primitives::cuboid(Vec3::ONE),
        )
        .unwrap_or_else(|err| panic!("{err}"));
    let material = white_material(&mut gpu, &mut factory, &device, &queue, metre_grid(1000.0));
    let mut frame = RenderFrame::with_capacity(1);
    frame.view = look(Vec3::new(0.25, 6.0, 7.0), Vec3::ZERO);
    push_box(
        &mut frame,
        mesh,
        material,
        Vec3::new(16.0, 0.02, 16.0),
        Vec3::new(0.0, -0.01, 0.0),
    );
    let size = 256u32;
    let (bytes, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
    let vp = view_proj(&frame.view);
    let inv = vp.inverse();
    let cell = Vec3::new(0.5, 0.0, 0.5);
    let line = Vec3::new(1.0, 0.0, 0.5);
    let (cx, cy) = project(vp, cell, size as f32);
    let (lx, ly) = project(vp, line, size as f32);
    let cell_px = at_point(&bytes, stride, size, cx, cy);
    let (line_sum, line_px) = darkest_within(&bytes, stride, size, lx, ly);
    let back = plane_hit(inv, cx, cy, size as f32, 0.0);
    let mut row = 0u32;
    let mut z_err = f32::MAX;
    let mut ridges = Vec::new();
    let mut valleys = Vec::new();
    for y in 0..size {
        let mid = plane_hit(inv, size as f32 * 0.5, y as f32 + 0.5, size as f32, 0.0);
        let err = (mid.z - 0.5).abs();
        if err > 0.2 {
            continue;
        }
        let (found, samples) = x_ridges(&bytes, stride, size, inv, y, 0.0);
        if found.len() > ridges.len() {
            ridges = found;
            valleys = samples;
            row = y;
            z_err = err;
        }
    }
    let mut spaced = ridges.len() >= 3;
    for pair in ridges.windows(2) {
        if (pair[1] - pair[0] - 1.0).abs() > 0.08 {
            spaced = false;
        }
    }
    eprintln!(
        "metre cell {cell_px:?} at ({cx:.1},{cy:.1}) back {back:?} line {line_px:?} sum {line_sum} at ({lx:.1},{ly:.1}) row {row} z_err {z_err:.4} ridges {ridges:?} valleys {valleys:?}"
    );
    assert!(
        (back - cell).length() < 0.02,
        "projection roundtrip {back:?}"
    );
    assert!(
        contains_pixel(size, cx, cy) && near_white(cell_px),
        "cell {cell_px:?}"
    );
    assert!(
        contains_pixel(size, lx, ly) && line_sum < 80,
        "line {line_px:?} sum {line_sum}"
    );
    assert!(spaced, "ridges {ridges:?} valleys {valleys:?}");
}

#[test]
fn grid_is_continuous_across_adjacent_boxes() {
    let (device, queue, mut factory) = headless();
    let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
        .unwrap_or_else(|err| panic!("{err}"));
    let mesh = gpu
        .upload_mesh(
            &mut factory,
            &device,
            &queue,
            super::super::super::primitives::cuboid(Vec3::ONE),
        )
        .unwrap_or_else(|err| panic!("{err}"));
    let material = white_material(&mut gpu, &mut factory, &device, &queue, metre_grid(1000.0));
    let mut frame = RenderFrame::with_capacity(2);
    let eye = Vec3::new(1.6, 6.0, 4.0);
    frame.view = look(eye, Vec3::new(2.0, 0.5, 1.0));
    let scale = Vec3::new(2.0, 1.0, 2.0);
    push_box(&mut frame, mesh, material, scale, Vec3::new(1.0, 0.5, 1.0));
    push_box(&mut frame, mesh, material, scale, Vec3::new(3.0, 0.5, 1.0));
    let size = 256u32;
    let (bytes, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
    let vp = view_proj(&frame.view);
    let cell = Vec3::new(0.5, 1.0, 0.5);
    let seam_a = Vec3::new(1.98, 1.0, 0.5);
    let seam_b = Vec3::new(2.02, 1.0, 0.5);
    let (cx, cy) = project(vp, cell, size as f32);
    let (ax, ay) = project(vp, seam_a, size as f32);
    let (bx, by) = project(vp, seam_b, size as f32);
    let cell_px = at_point(&bytes, stride, size, cx, cy);
    let (sum_a, px_a) = darkest_within(&bytes, stride, size, ax, ay);
    let (sum_b, px_b) = darkest_within(&bytes, stride, size, bx, by);
    eprintln!(
        "seam A {px_a:?} sum {sum_a} at ({ax:.1},{ay:.1}) B {px_b:?} sum {sum_b} at ({bx:.1},{by:.1}) cell {cell_px:?} at ({cx:.1},{cy:.1})"
    );
    assert!(
        contains_pixel(size, ax, ay) && sum_a < 80,
        "box A seam {px_a:?} sum {sum_a}"
    );
    assert!(
        contains_pixel(size, bx, by) && sum_b < 80,
        "box B seam {px_b:?} sum {sum_b}"
    );
    assert!(
        contains_pixel(size, cx, cy) && near_white(cell_px),
        "cell {cell_px:?}"
    );
}

#[test]
fn minor_grid_fades_past_twice_fade_start() {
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
    let material = white_material(&mut gpu, &mut factory, &device, &queue, metre_grid(5.0));
    let mut frame = RenderFrame::with_capacity(2);
    let eye = Vec3::new(-0.4, 0.6, 0.0);
    frame.view = look(eye, Vec3::new(0.0, 0.0, 3.5));
    push_box(
        &mut frame,
        mesh,
        material,
        Vec3::new(4.0, 1.0, 4.0),
        Vec3::new(0.0, 0.0, 2.0),
    );
    push_box(
        &mut frame,
        mesh,
        material,
        Vec3::new(6.0, 1.0, 6.0),
        Vec3::new(0.0, 0.0, 20.0),
    );
    let size = 256u32;
    let (bytes, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
    let vp = view_proj(&frame.view);
    let near_line = Vec3::new(0.0, 0.0, 1.5);
    let far_line = Vec3::new(0.0, 0.0, 20.0);
    let (nx, ny) = project(vp, near_line, size as f32);
    let (fx, fy) = project(vp, far_line, size as f32);
    let sky = [
        srgb_u8(frame.clear.x),
        srgb_u8(frame.clear.y),
        srgb_u8(frame.clear.z),
    ];
    let (near_sum, near_px) = darkest_within(&bytes, stride, size, nx, ny);
    let (far_sum, far_px) = darkest_where(&bytes, stride, size, fx, fy, |pixel| !near(pixel, sky))
        .unwrap_or_else(|| panic!("far band at ({fx:.1},{fy:.1})"));
    eprintln!(
        "fade near {near_px:?} sum {near_sum} at ({nx:.1},{ny:.1}) dist {} far {far_px:?} sum {far_sum} at ({fx:.1},{fy:.1}) dist {}",
        (near_line - eye).length(),
        (far_line - eye).length()
    );
    assert!(
        contains_pixel(size, nx, ny) && near_sum < 80,
        "near line {near_px:?} sum {near_sum}"
    );
    assert!(
        contains_pixel(size, fx, fy) && near_white(far_px),
        "far line {far_px:?} sum {far_sum}"
    );
}
