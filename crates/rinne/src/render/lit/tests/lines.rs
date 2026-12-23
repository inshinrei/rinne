use super::super::super::{Color, DebugDraw};
use super::super::LitGpu;
use super::grid::{project, texel, view_proj};
use super::pixels::{near, render_pixels};
use super::{headless, install_cube, linear_u8, srgb_u8};
use glam::{Mat4, Vec3, Vec4};

fn unproject(inv: Mat4, x: f32, y: f32, size: f32, ndc_z: f32) -> Vec3 {
    let ndc_x = x / size * 2.0 - 1.0;
    let ndc_y = 1.0 - y / size * 2.0;
    let hit = inv * Vec4::new(ndc_x, ndc_y, ndc_z, 1.0);
    hit.truncate() / hit.w
}

fn record(gpu: &mut LitGpu, a: Vec3, b: Vec3, color: Color) {
    let mut debug = DebugDraw::with_capacity(2);
    debug.line(a, b, color);
    assert_eq!(debug.lines().len(), 1, "the sample line was dropped");
    gpu.load_lines(debug.lines());
}

fn sky_byte(clear: Vec3) -> [u8; 3] {
    [srgb_u8(clear.x), srgb_u8(clear.y), srgb_u8(clear.z)]
}

fn xray(dst: [u8; 4], src: [u8; 3]) -> [u8; 3] {
    let mut out = [0; 3];
    for channel in 0..3 {
        let mixed = 0.3 * f32::from(src[channel]) / 255.0 + 0.7 * linear_u8(dst[channel]);
        out[channel] = srgb_u8(mixed);
    }
    out
}

fn pixel_on_sky(bytes: &[u8], stride: u32, size: u32, sky: [u8; 3]) -> Option<(u32, u32)> {
    for y in 0..size / 3 {
        for x in 0..size {
            if near(texel(bytes, stride, x, y), sky) {
                return Some((x, y));
            }
        }
    }
    None
}

#[test]
fn a_line_in_front_of_the_camera_reads_its_color() {
    let (device, queue, mut factory) = headless();
    let mut gpu = super::new_gpu(&mut factory, &device);
    let mut frame = install_cube(&mut gpu, &mut factory, &device, &queue);
    frame.draws.clear();
    let size = 64.0;
    let inv = view_proj(&frame.view).inverse();
    let a = unproject(inv, 8.5, 8.5, size, 0.5);
    let b = unproject(inv, 24.5, 8.5, size, 0.5);
    record(&mut gpu, a, b, Color::rgba(0, 255, 0, 255));
    let (bytes, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, 64);
    let on = texel(&bytes, stride, 16, 8);
    let beside = texel(&bytes, stride, 8, 12);
    let sky = sky_byte(frame.clear);
    eprintln!("front line {on:?} beside {beside:?} sky {sky:?}");
    assert!(near(on, [0, 255, 0]), "line pixel {on:?}");
    assert!(near(beside, sky), "sky pixel {beside:?} expected {sky:?}");
}

#[test]
fn a_line_behind_the_cube_is_tinted_and_full_where_clear() {
    let (device, queue, mut factory) = headless();
    let mut gpu = super::new_gpu(&mut factory, &device);
    let frame = install_cube(&mut gpu, &mut factory, &device, &queue);
    let size = 64u32;
    let (before, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
    let sky = sky_byte(frame.clear);
    let (sx, sy) = pixel_on_sky(&before, stride, size, sky).expect("a sky pixel");
    let vp = view_proj(&frame.view);
    let center = Vec3::new(0.0, 0.5, 0.0);
    let (cx, cy) = project(vp, center, size as f32);
    let px = cx.floor() as u32;
    let py = cy.floor() as u32;
    assert!(
        px < size && py < size,
        "cube pixel {cx},{cy} left the target"
    );
    let cube = texel(&before, stride, px, py);
    assert!(!near(cube, sky), "cube center {cube:?} is sky at {px},{py}");
    let clip = vp * center.extend(1.0);
    let behind = (clip.z / clip.w + 1.0) * 0.5;
    let inv = vp.inverse();
    let from = (px as f32 + 0.5, py as f32 + 0.5);
    let to = (sx as f32 + 0.5, sy as f32 + 0.5);
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let pad_x = dx / len * 4.0;
    let pad_y = dy / len * 4.0;
    let a = unproject(inv, from.0 - pad_x, from.1 - pad_y, size as f32, behind);
    let b = unproject(inv, to.0 + pad_x, to.1 + pad_y, size as f32, behind);
    record(&mut gpu, a, b, Color::rgba(255, 0, 0, 255));
    let (after, after_stride) =
        render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
    assert_eq!(stride, after_stride);
    let covered = texel(&after, after_stride, px, py);
    let open = texel(&after, after_stride, sx, sy);
    let tinted = xray(cube, [255, 0, 0]);
    eprintln!("behind cube {cube:?} -> {covered:?} want {tinted:?} open {open:?} z {behind}");
    assert!(
        near(covered, tinted),
        "occluded {covered:?} want {tinted:?}"
    );
    assert!(near(open, [255, 0, 0]), "clear line {open:?}");
}
