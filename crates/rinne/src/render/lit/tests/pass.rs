use super::super::super::{ModelRows, RenderFrame};
use super::super::LitGpu;
use super::super::gpu::FrameUniform;
use super::pixels::near;
use super::{depth_of, headless, install_cube, srgb_u8};
use crate::diag::{AllocTag, alloc_scope, thread_stats};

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
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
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
    let mut factory = super::super::GpuFactory { creations: 0 };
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
    let (device, queue) = super::super::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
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
    gpu.encode_pass(super::super::FrameEncode {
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
    if let Some(err) = super::super::block_on(scope.pop()) {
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
