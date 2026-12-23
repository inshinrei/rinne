use super::super::super::{
    Color, DebugDraw, DebugLine, GpuFactory, RenderFrame, block_on, clear_color,
};
use super::super::LitGpu;
use super::grid::{project, texel, view_proj};
use super::pixels::{near, render_pixels};
use super::{depth_of, headless, install_cube, linear_u8, mapped_pixels, srgb_u8};
use crate::diag::NoAllocGuard;
use crate::mem::MemBudgets;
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

#[test]
fn load_lines_of_a_full_list_allocates_nothing() {
    let (device, _queue, mut factory) = headless();
    let budget = MemBudgets::default().max_debug_lines;
    let mut gpu = LitGpu::new(
        &mut factory,
        &device,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        budget,
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let mut lines = Vec::with_capacity(budget as usize);
    for index in 0..budget {
        lines.push(DebugLine {
            a: Vec3::ZERO,
            b: Vec3::new(index as f32, 0.0, 0.0),
            color: 0,
            _pad: 0,
        });
    }
    let guard = NoAllocGuard::new("load lines");
    gpu.load_lines(&lines);
    gpu.load_lines(&lines);
    drop(guard);
}

#[test]
fn a_later_quad_covers_a_line_that_does_not_write_depth() {
    let (device, queue, mut factory) = headless();
    let mut gpu = super::new_gpu(&mut factory, &device);
    let frame = install_cube(&mut gpu, &mut factory, &device, &queue);
    let size = 64u32;
    let (before, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
    let vp = view_proj(&frame.view);
    let center = Vec3::new(0.0, 0.5, 0.0);
    let (cx, cy) = project(vp, center, size as f32);
    let px = cx.floor() as u32;
    let py = cy.floor() as u32;
    let cube = texel(&before, stride, px, py);
    let sky = sky_byte(frame.clear);
    assert!(!near(cube, sky), "cube center {cube:?} is sky at {px},{py}");
    let clip = vp * center.extend(1.0);
    let cube_z = (clip.z / clip.w + 1.0) * 0.5;
    let line_z = cube_z * 0.5;
    assert!(
        line_z < cube_z,
        "line depth {line_z} is not in front of {cube_z}"
    );
    let inv = vp.inverse();
    let y = py as f32 + 0.5;
    let a = unproject(inv, px as f32 + 0.5 - 8.0, y, size as f32, line_z);
    let b = unproject(inv, px as f32 + 0.5 + 8.0, y, size as f32, line_z);
    record(&mut gpu, a, b, Color::rgba(0, 255, 0, 255));
    let slot = gpu.slot;
    let written = gpu
        .write_frame(&queue, slot, 1.0, &frame)
        .unwrap_or_else(|err| panic!("{err}"))
        .unwrap_or(0);
    assert!(written > 0, "the cube was not uploaded");
    let mut cover = Cover {
        gpu: &mut gpu,
        device: &device,
        queue: &queue,
        factory: &mut factory,
        frame: &frame,
        size,
        slot,
    };
    let alone = pass_color(&mut cover, false);
    let on_line = texel(&alone.0, alone.1, px, py);
    assert!(
        near(on_line, [0, 255, 0]),
        "line missed {px},{py}: {on_line:?}"
    );
    record(cover.gpu, a, b, Color::rgba(0, 255, 0, 255));
    let covered = pass_color(&mut cover, true);
    let pixel = texel(&covered.0, covered.1, px, py);
    let cube_rgb = [cube[0], cube[1], cube[2]];
    eprintln!("depth write cube {cube:?} after line {pixel:?}");
    assert!(
        near(pixel, cube_rgb),
        "line kept the pixel {pixel:?}, cube {cube:?}"
    );
}

struct Cover<'a> {
    gpu: &'a mut LitGpu,
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    factory: &'a mut GpuFactory,
    frame: &'a RenderFrame,
    size: u32,
    slot: u32,
}

fn pass_color(job: &mut Cover<'_>, draw_scene: bool) -> (Vec<u8>, u32) {
    let Cover {
        gpu,
        device,
        queue,
        factory,
        frame,
        size,
        slot,
    } = job;
    let size = *size;
    let slot = *slot;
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
    let (_depth_tex, depth) = depth_of(factory, device, size, size);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear_color(frame.clear)),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let bind = gpu.frame_bind[slot as usize].clone();
    let drew = gpu.lines.draw(queue, &mut pass, slot, &bind);
    assert!(drew, "the line was not drawn");
    if draw_scene {
        let draws = frame.draws.as_slice();
        gpu.draw_scene(&mut pass, slot, draws.len(), draws)
            .unwrap_or_else(|err| panic!("{err}"));
    }
    drop(pass);
    drop(view);
    let (bytes, stride) = mapped_pixels(device, queue, factory, &texture, encoder, size, size);
    if let Some(err) = block_on(scope.pop()) {
        panic!("validation {err}");
    }
    (bytes, stride)
}
