use super::super::super::{
    CameraView, DrawItem, GpuFactory, GridParams, Material, NO_SKIN, RenderFrame, camera_rotation,
    model_rows,
};
use super::super::LitGpu;
use crate::assets::MeshData;
use crate::mem::Handle;
use glam::{Mat4, Quat, Vec3, Vec4};

pub(super) fn metre_grid(fade_start: f32) -> GridParams {
    GridParams {
        minor: 1.0,
        major: 100.0,
        minor_strength: 1.0,
        major_strength: 0.0,
        fade_start,
    }
}

pub(super) fn look(eye: Vec3, target: Vec3) -> CameraView {
    CameraView {
        eye,
        rot: camera_rotation(eye, target),
        fov_y: 50.0_f32.to_radians(),
        near: 0.1,
        far: 100.0,
    }
}

pub(super) fn view_proj(view: &CameraView) -> Mat4 {
    let forward = view.rot * Vec3::NEG_Z;
    let look_at = glam::camera::rh::view::look_at_mat4(view.eye, view.eye + forward, Vec3::Y);
    let proj = glam::camera::rh::proj::directx::perspective(view.fov_y, 1.0, view.near, view.far);
    proj * look_at
}

pub(super) fn project(vp: Mat4, point: Vec3, size: f32) -> (f32, f32) {
    let clip = vp * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    ((ndc.x + 1.0) * 0.5 * size, (1.0 - ndc.y) * 0.5 * size)
}

pub(super) fn plane_hit(inv: Mat4, x: f32, y: f32, size: f32, plane_y: f32) -> Vec3 {
    let ndc_x = x / size * 2.0 - 1.0;
    let ndc_y = 1.0 - y / size * 2.0;
    let near_h = inv * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
    let far_h = inv * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
    let near = near_h.truncate() / near_h.w;
    let far = far_h.truncate() / far_h.w;
    let t = (plane_y - near.y) / (far.y - near.y);
    near + (far - near) * t
}

pub(super) fn texel(bytes: &[u8], stride: u32, x: u32, y: u32) -> [u8; 4] {
    let i = y as usize * stride as usize + x as usize * 4;
    [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]
}

pub(super) fn channel_sum(pixel: [u8; 4]) -> u32 {
    u32::from(pixel[0]) + u32::from(pixel[1]) + u32::from(pixel[2])
}

pub(super) fn contains_pixel(size: u32, x: f32, y: f32) -> bool {
    x >= 0.0 && y >= 0.0 && x < size as f32 && y < size as f32
}

pub(super) fn at_point(bytes: &[u8], stride: u32, size: u32, x: f32, y: f32) -> [u8; 4] {
    let xi = x.floor().clamp(0.0, (size - 1) as f32) as u32;
    let yi = y.floor().clamp(0.0, (size - 1) as f32) as u32;
    texel(bytes, stride, xi, yi)
}

pub(super) fn near_white(pixel: [u8; 4]) -> bool {
    pixel[3] == 255 && pixel[..3].iter().all(|channel| channel.abs_diff(255) <= 8)
}

pub(super) fn darkest_within(
    bytes: &[u8],
    stride: u32,
    size: u32,
    x: f32,
    y: f32,
) -> (u32, [u8; 4]) {
    darkest_where(bytes, stride, size, x, y, |_| true).unwrap_or((u32::MAX, [0; 4]))
}

pub(super) fn darkest_where(
    bytes: &[u8],
    stride: u32,
    size: u32,
    x: f32,
    y: f32,
    keep: impl Fn([u8; 4]) -> bool,
) -> Option<(u32, [u8; 4])> {
    let cx = x.round() as i32;
    let cy = y.round() as i32;
    let mut best_sum = u32::MAX;
    let mut best = None;
    for dy in -3..=3 {
        for dx in -3..=3 {
            let px = cx + dx;
            let py = cy + dy;
            if px < 0 || py < 0 || px >= size as i32 || py >= size as i32 {
                continue;
            }
            let pixel = texel(bytes, stride, px as u32, py as u32);
            if !keep(pixel) {
                continue;
            }
            let sum = channel_sum(pixel);
            if sum < best_sum {
                best_sum = sum;
                best = Some(pixel);
            }
        }
    }
    best.map(|pixel| (best_sum, pixel))
}

type RidgeSample = (u32, u32, f32, f32);

pub(super) fn x_ridges(
    bytes: &[u8],
    stride: u32,
    size: u32,
    inv: Mat4,
    row: u32,
    plane_y: f32,
) -> (Vec<f32>, Vec<RidgeSample>) {
    let mut ridges = Vec::new();
    let mut valleys = Vec::new();
    let mut run = false;
    let mut run_sum = u32::MAX;
    let mut run_x = 0u32;
    let y = row as f32 + 0.5;
    let span = size as f32;
    let close = |px: u32| plane_hit(inv, px as f32 + 0.5, y, span, plane_y).x;
    for x in 0..size {
        let hit = plane_hit(inv, x as f32 + 0.5, y, span, plane_y);
        if (hit.z - 0.5).abs() > 0.15 {
            if run {
                ridges.push(close(run_x));
                run = false;
            }
            continue;
        }
        let sum = channel_sum(texel(bytes, stride, x, row));
        if x > 0 && x + 1 < size {
            let left = channel_sum(texel(bytes, stride, x - 1, row));
            let right = channel_sum(texel(bytes, stride, x + 1, row));
            if sum <= left && sum <= right && sum < 600 {
                valleys.push((x, sum, hit.x, hit.z));
            }
        }
        if sum < 80 {
            if !run || sum < run_sum {
                run_sum = sum;
                run_x = x;
            }
            run = true;
        } else if run {
            ridges.push(close(run_x));
            run = false;
            run_sum = u32::MAX;
        }
    }
    if run {
        ridges.push(close(run_x));
    }
    (ridges, valleys)
}

pub(super) fn white_material(
    gpu: &mut LitGpu,
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    grid: GridParams,
) -> Handle<Material> {
    gpu.add_material(
        factory,
        device,
        queue,
        Material {
            base_color: Vec4::ONE,
            unlit: true,
            grid: Some(grid),
        },
    )
}

pub(super) fn push_box(
    frame: &mut RenderFrame,
    mesh: Handle<MeshData>,
    material: Handle<Material>,
    scale: Vec3,
    translation: Vec3,
) {
    frame.draws.push(DrawItem {
        model: model_rows(Quat::IDENTITY, scale, translation),
        mesh,
        material,
        flags: 0,
        palette_base: NO_SKIN,
    });
}

#[test]
fn default_grid_darkens_minor_and_major_lines() {
    let (device, queue, mut factory) = super::headless();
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
    let material = white_material(
        &mut gpu,
        &mut factory,
        &device,
        &queue,
        GridParams::default(),
    );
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
    let (bytes, stride) =
        super::pixels::render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
    let vp = view_proj(&frame.view);
    let span = size as f32;
    let samples = [
        (0.5, [255, 255, 255], false),
        (-0.5, [255, 255, 255], false),
        (-3.0, [248, 248, 248], true),
        (-2.0, [248, 248, 248], true),
        (-1.0, [248, 248, 248], true),
        (1.0, [248, 248, 248], true),
        (2.0, [248, 248, 248], true),
        (3.0, [248, 248, 248], true),
        (-4.0, [231, 231, 231], true),
        (0.0, [231, 231, 231], true),
        (4.0, [231, 231, 231], true),
    ];
    for (x, expected, line) in samples {
        let point = Vec3::new(x, 0.0, 0.5);
        let (px, py) = project(vp, point, span);
        assert!(contains_pixel(size, px, py), "x {x} at ({px:.1},{py:.1})");
        let pixel = if line {
            darkest_within(&bytes, stride, size, px, py).1
        } else {
            at_point(&bytes, stride, size, px, py)
        };
        eprintln!("default x {x} {pixel:?} expected {expected:?} at ({px:.1},{py:.1})");
        assert!(
            super::pixels::near(pixel, expected),
            "x {x} {pixel:?} expected {expected:?}"
        );
    }
}
