use crate::diag::{AllocTag, alloc_scope};

pub(crate) struct UiPaint {
    primitives: Vec<egui::ClippedPrimitive>,
    textures: egui::TexturesDelta,
    pixels_per_point: f32,
    size_px: [u32; 2],
}

impl Drop for UiPaint {
    fn drop(&mut self) {
        self.textures.clear();
    }
}

impl UiPaint {
    pub(crate) fn new(
        primitives: Vec<egui::ClippedPrimitive>,
        textures: egui::TexturesDelta,
        pixels_per_point: f32,
        size_px: [u32; 2],
    ) -> Self {
        Self {
            primitives,
            textures,
            pixels_per_point,
            size_px,
        }
    }
}

pub(super) struct Pass {
    gpu: egui_wgpu::Renderer,
    pending: Option<UiPaint>,
}

impl Pass {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let gpu = egui_wgpu::Renderer::new(
            device,
            format,
            egui_wgpu::RendererOptions {
                msaa_samples: 1,
                depth_stencil_format: None,
                dithering: true,
                predictable_texture_filtering: false,
            },
        );
        Self { gpu, pending: None }
    }
}

pub(crate) fn set_ui(renderer: &mut super::Renderer, paint: Option<UiPaint>) {
    renderer.egui.pending = paint;
}

pub(super) fn encode(
    renderer: &mut super::Renderer,
    scene_ok: bool,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) {
    if !scene_ok {
        return;
    }
    let super::Renderer {
        device,
        queue,
        egui,
        ..
    } = renderer;
    encode_gpu(egui, device, queue, encoder, view);
}

fn encode_gpu(
    pass: &mut Pass,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) {
    if pass.pending.is_none() {
        return;
    }
    alloc_scope(AllocTag::Wgpu, || {
        let Pass { gpu, pending } = pass;
        let Some(paint) = pending.as_ref() else {
            return;
        };
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: paint.size_px,
            pixels_per_point: paint.pixels_per_point,
        };
        for (id, images) in &paint.textures.set {
            for image in images {
                gpu.update_texture(device, queue, *id, image);
            }
        }
        for id in &paint.textures.free {
            gpu.free_texture(id);
        }
        tracing::debug!("overlay_encode");
        let _callbacks = gpu.update_buffers(device, queue, encoder, &paint.primitives, &screen);
        let mut render_pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        gpu.render(&mut render_pass, &paint.primitives, &screen);
        drop(render_pass);
    });
}

#[cfg(test)]
mod tests {
    use super::{Pass, UiPaint, encode_gpu};
    use crate::render::factory::{GpuFactory, block_on};

    #[test]
    fn a_label_encodes_onto_a_texture() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let mut factory = GpuFactory { creations: 0 };
        let adapter = factory
            .request_adapter(&instance, None)
            .unwrap_or_else(|err| panic!("{err}"));
        let (device, queue) = factory
            .request_device(&adapter)
            .unwrap_or_else(|err| panic!("{err}"));
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut pass = Pass::new(&device, format);
        let err = block_on(scope.pop());
        assert!(err.is_none(), "{err:?}");
        let ctx = egui::Context::default();
        let probe = |ctx: &egui::Context| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(64.0, 64.0),
                )),
                ..Default::default()
            };
            ctx.run_pass(raw, |ui| {
                egui::Window::new("Probe").fade_in(false).show(ui, |panel| {
                    panel.label("overlay");
                });
            })
        };
        let mut first = probe(&ctx);
        let second = probe(&ctx);
        first.textures_delta.append(second.textures_delta);
        let primitives = ctx.tessellate(second.shapes, 1.0);
        assert!(!primitives.is_empty());
        pass.pending = Some(UiPaint::new(
            primitives,
            first.textures_delta,
            1.0,
            [64, 64],
        ));
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        super::super::scene::encode_clear(&mut encoder, &view);
        encode_gpu(&mut pass, &device, &queue, &mut encoder, &view);
        let bytes = copy_rgba(&device, &mut encoder, &texture);
        let _ = queue.submit([encoder.finish()]);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let err = block_on(scope.pop());
        assert!(err.is_none(), "{err:?}");
        let pixels = map_rgba(&device, &bytes);
        let first = [pixels[0], pixels[1], pixels[2], pixels[3]];
        assert!(
            pixels.chunks(4).any(|pixel| pixel != first),
            "encode left a flat target {first:?}"
        );
    }

    #[test]
    fn dropping_an_unencoded_paint_clears_its_textures() {
        let mut textures = egui::TexturesDelta::default();
        textures.push(
            egui::TextureId::Managed(0),
            egui::epaint::ImageDelta::full(
                egui::ColorImage::filled([1, 1], egui::Color32::WHITE),
                egui::TextureOptions::LINEAR,
            ),
        );
        drop(UiPaint::new(Vec::new(), textures, 1.0, [1, 1]));
    }

    fn copy_rgba(
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
    ) -> wgpu::Buffer {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * 64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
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
                    bytes_per_row: Some(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
        );
        buffer
    }

    fn map_rgba(device: &wgpu::Device, buffer: &wgpu::Buffer) -> Vec<u8> {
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
        let bytes = buffer.get_mapped_range(..).expect("mapped range").to_vec();
        buffer.unmap();
        bytes
    }
}
