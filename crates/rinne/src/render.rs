use std::fmt;
use std::future::Future;
use std::mem::size_of;
use std::task::{Context, Poll, Wake, Waker};

use glam::{Quat, Vec3, Vec4};

use crate::assets::MeshData;
use crate::config::EngineConfig;
use crate::diag::{AllocTag, alloc_scope};
use crate::mem::Handle;
use crate::platform::Window;

pub mod primitives;

const _: () = assert!(size_of::<ModelRows>() == 48);
const _: () = assert!(size_of::<DrawItem>() == 72);
const _: () = assert!(size_of::<MeshRenderer>() == 20);
const _: () = assert!(size_of::<glam::Affine3A>() == 64);

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ModelRows {
    pub rows: [[f32; 4]; 3],
}

// Exactly 72 bytes. Affine3A is 64, so the model is three rows. A stored sort key would make this 80.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DrawItem {
    pub model: ModelRows,
    pub mesh: Handle<MeshData>,
    pub material: Handle<Material>,
    pub flags: u32,
    pub palette_base: u32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MeshRenderer {
    pub mesh: Handle<MeshData>,
    pub material: Handle<Material>,
    pub cast_shadow: bool,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Material {
    pub base_color: Vec4,
    pub unlit: bool,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CameraView {
    pub eye: Vec3,
    pub rot: Quat,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

pub fn model_rows(rotation: Quat, scale: Vec3, translation: Vec3) -> ModelRows {
    let matrix = glam::Mat4::from_scale_rotation_translation(scale, rotation, translation);
    let cols = matrix.to_cols_array_2d();
    ModelRows {
        rows: [
            [cols[0][0], cols[1][0], cols[2][0], cols[3][0]],
            [cols[0][1], cols[1][1], cols[2][1], cols[3][1]],
            [cols[0][2], cols[1][2], cols[2][2], cols[3][2]],
        ],
    }
}

const SKY_FLAT: wgpu::Color = wgpu::Color {
    r: 0.397,
    g: 0.552,
    b: 0.730,
    a: 1.0,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Present {
    Shown,
    Timeout,
    Occluded,
    Outdated,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    size: (u32, u32),
    draws: u32,
    drawn: (u32, u32),
    factory: GpuFactory,
}

impl Renderer {
    pub fn new(window: &Window, cfg: &EngineConfig) -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let mut factory = GpuFactory { creations: 0 };
        let surface = factory.create_surface(&instance, window)?;
        let adapter = factory.request_adapter(&instance, Some(&surface))?;
        let (device, queue) = factory.request_device(&adapter)?;
        let size = window.physical_size();
        let config = surface_config(&surface, &adapter, size, cfg.window.vsync)?;
        if size.0 != 0 && size.1 != 0 {
            factory.configure(&surface, &device, &config);
        }
        factory.creations = 0;
        Ok(Self {
            device,
            queue,
            surface,
            config,
            size,
            draws: 0,
            drawn: (0, 0),
            factory,
        })
    }

    pub fn resize(&mut self, physical: (u32, u32)) {
        // A zero side is a minimized window. `Surface::configure` panics on it.
        self.size = physical;
        if physical.0 == 0 || physical.1 == 0 {
            return;
        }
        if self.config.width == physical.0 && self.config.height == physical.1 {
            return;
        }
        self.config.width = physical.0;
        self.config.height = physical.1;
        self.factory
            .configure(&self.surface, &self.device, &self.config);
    }

    // `resize` skips a repeated size. An outdated surface still has to be configured.
    pub(crate) fn reconfigure(&mut self, physical: (u32, u32)) {
        self.size = physical;
        if physical.0 == 0 || physical.1 == 0 {
            return;
        }
        self.config.width = physical.0;
        self.config.height = physical.1;
        self.factory
            .configure(&self.surface, &self.device, &self.config);
    }

    pub fn draw(&mut self) -> Result<Present, RenderError> {
        if self.size.0 == 0 || self.size.1 == 0 {
            return Ok(Present::Shown);
        }
        self.draws = self.draws.saturating_add(1);
        self.drawn = (self.config.width, self.config.height);
        let mut lost_retried = false;
        loop {
            match self.draw_once()? {
                FrameStep::Presented => return Ok(Present::Shown),
                FrameStep::Timeout => return Ok(Present::Timeout),
                FrameStep::Occluded => return Ok(Present::Occluded),
                FrameStep::Outdated => return Ok(Present::Outdated),
                FrameStep::Lost => {
                    if lost_retried {
                        return Err(RenderError::Status(wgpu::SurfaceStatus::Lost));
                    }
                    lost_retried = true;
                    self.factory
                        .configure(&self.surface, &self.device, &self.config);
                }
            }
        }
    }

    pub fn frame_creations(&self) -> u32 {
        self.factory.creations
    }

    pub fn take_creations(&mut self) -> u32 {
        let creations = self.factory.creations;
        self.factory.creations = 0;
        creations
    }

    pub fn configured_size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn draws(&self) -> u32 {
        self.draws
    }

    pub fn drawn_size(&self) -> (u32, u32) {
        self.drawn
    }

    pub fn present_mode_name(&self) -> &'static str {
        match self.config.present_mode {
            wgpu::PresentMode::AutoVsync => "AutoVsync",
            wgpu::PresentMode::AutoNoVsync => "AutoNoVsync",
            wgpu::PresentMode::Fifo => "Fifo",
            wgpu::PresentMode::FifoRelaxed => "FifoRelaxed",
            wgpu::PresentMode::Immediate => "Immediate",
            wgpu::PresentMode::Mailbox => "Mailbox",
        }
    }

    fn draw_once(&mut self) -> Result<FrameStep, RenderError> {
        let scope = alloc_scope(AllocTag::Wgpu, || {
            self.device.push_error_scope(wgpu::ErrorFilter::Validation)
        });
        let step = match alloc_scope(AllocTag::Wgpu, || self.surface.get_current_texture()) {
            // Suboptimal still owns a texture. Configuring while it is alive panics.
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.clear_frame(&frame);
                Held::Frame(frame)
            }
            wgpu::CurrentSurfaceTexture::Timeout => Held::Timeout,
            wgpu::CurrentSurfaceTexture::Occluded => Held::Occluded,
            wgpu::CurrentSurfaceTexture::Outdated => Held::Outdated,
            wgpu::CurrentSurfaceTexture::Lost => Held::Lost,
            wgpu::CurrentSurfaceTexture::Validation => Held::Validation,
        };
        if let Some(err) = alloc_scope(AllocTag::Wgpu, || block_on(scope.pop())) {
            return Err(RenderError::Validation(err));
        }
        match step {
            Held::Frame(frame) => {
                alloc_scope(AllocTag::Wgpu, || self.queue.present(frame));
                Ok(FrameStep::Presented)
            }
            Held::Timeout => Ok(FrameStep::Timeout),
            Held::Occluded => Ok(FrameStep::Occluded),
            Held::Outdated => Ok(FrameStep::Outdated),
            Held::Lost => Ok(FrameStep::Lost),
            Held::Validation => Err(RenderError::Status(wgpu::SurfaceStatus::Validation)),
        }
    }

    fn clear_frame(&self, frame: &wgpu::SurfaceTexture) {
        let view = alloc_scope(AllocTag::Wgpu, || {
            frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default())
        });
        let mut encoder = alloc_scope(AllocTag::Wgpu, || {
            self.device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default())
        });
        alloc_scope(AllocTag::Wgpu, || encode_clear(&mut encoder, &view));
        alloc_scope(AllocTag::Wgpu, || drop(view));
        let command = alloc_scope(AllocTag::Wgpu, || encoder.finish());
        let _ = alloc_scope(AllocTag::Wgpu, || self.queue.submit([command]));
    }
}

enum Held {
    Frame(wgpu::SurfaceTexture),
    Timeout,
    Occluded,
    Outdated,
    Lost,
    Validation,
}

enum FrameStep {
    Presented,
    Timeout,
    Occluded,
    Outdated,
    Lost,
}

#[derive(Debug)]
pub enum RenderError {
    Surface(wgpu::CreateSurfaceError),
    Adapter(wgpu::RequestAdapterError),
    Device(wgpu::RequestDeviceError),
    Capabilities,
    Status(wgpu::SurfaceStatus),
    Validation(wgpu::Error),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(err) => write!(f, "{err}"),
            Self::Adapter(err) => write!(f, "{err}"),
            Self::Device(err) => write!(f, "{err}"),
            Self::Capabilities => write!(f, "surface capabilities list no sRGB format"),
            Self::Status(status) => write!(f, "{status:?}"),
            Self::Validation(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for RenderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Surface(err) => Some(err),
            Self::Adapter(err) => Some(err),
            Self::Device(err) => Some(err),
            Self::Validation(err) => Some(err),
            Self::Capabilities | Self::Status(_) => None,
        }
    }
}

struct GpuFactory {
    creations: u32,
}

impl GpuFactory {
    fn bump(&mut self) {
        self.creations = self.creations.saturating_add(1);
    }

    fn create_surface(
        &mut self,
        instance: &wgpu::Instance,
        window: &Window,
    ) -> Result<wgpu::Surface<'static>, RenderError> {
        self.bump();
        instance
            .create_surface(window.raw())
            .map_err(RenderError::Surface)
    }

    fn request_adapter(
        &self,
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<wgpu::Adapter, RenderError> {
        block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: surface,
            ..Default::default()
        }))
        .map_err(RenderError::Adapter)
    }

    fn request_device(
        &mut self,
        adapter: &wgpu::Adapter,
    ) -> Result<(wgpu::Device, wgpu::Queue), RenderError> {
        self.bump();
        block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::default(),
            ..Default::default()
        }))
        .map_err(RenderError::Device)
    }

    fn configure(
        &mut self,
        surface: &wgpu::Surface<'_>,
        device: &wgpu::Device,
        config: &wgpu::SurfaceConfiguration,
    ) {
        self.bump();
        alloc_scope(AllocTag::Wgpu, || surface.configure(device, config));
    }
}

#[cfg(test)]
impl GpuFactory {
    fn create_texture(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::TextureDescriptor<'_>,
    ) -> wgpu::Texture {
        self.bump();
        device.create_texture(desc)
    }

    fn create_buffer(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::BufferDescriptor<'_>,
    ) -> wgpu::Buffer {
        self.bump();
        device.create_buffer(desc)
    }
}

fn surface_config(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
    size: (u32, u32),
    vsync: bool,
) -> Result<wgpu::SurfaceConfiguration, RenderError> {
    let caps = surface.get_capabilities(adapter);
    let format = srgb_format(&caps.formats)?;
    Ok(wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        // `Auto` keeps the historical standard-dynamic-range output.
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: size.0,
        height: size.1,
        present_mode: present_mode(vsync),
        desired_maximum_frame_latency: 2,
        alpha_mode: wgpu::CompositeAlphaMode::Auto,
        view_formats: Vec::new(),
    })
}

fn srgb_format(formats: &[wgpu::TextureFormat]) -> Result<wgpu::TextureFormat, RenderError> {
    formats
        .iter()
        .copied()
        .find(wgpu::TextureFormat::is_srgb)
        .ok_or(RenderError::Capabilities)
}

fn present_mode(vsync: bool) -> wgpu::PresentMode {
    // `Immediate` panics when the surface does not list it.
    if vsync {
        wgpu::PresentMode::Fifo
    } else {
        wgpu::PresentMode::AutoNoVsync
    }
}

fn encode_clear(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
    let attachment = wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(SKY_FLAT),
            store: wgpu::StoreOp::Store,
        },
    };
    let colors = [Some(attachment)];
    let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &colors,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    if let Poll::Ready(value) = future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        return value;
    }
    let waker = Waker::from(std::sync::Arc::new(ThreadPark(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}

struct ThreadPark(std::thread::Thread);

impl Wake for ThreadPark {
    fn wake(self: std::sync::Arc<Self>) {
        self.0.unpark();
    }
}

#[cfg(test)]
mod tests {
    use std::mem::size_of;

    use glam::{Quat, Vec3};

    use super::{
        DrawItem, GpuFactory, MeshRenderer, ModelRows, model_rows, present_mode, srgb_format,
    };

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
}
