use std::future::Future;
use std::task::{Context, Poll, Wake, Waker};

use crate::diag::{AllocTag, alloc_scope};
use crate::platform::Window;

use super::RenderError;

pub(super) struct GpuFactory {
    pub(super) creations: u32,
}

impl GpuFactory {
    fn bump(&mut self) {
        self.creations = self.creations.saturating_add(1);
    }

    pub(super) fn create_surface(
        &mut self,
        instance: &wgpu::Instance,
        window: &Window,
    ) -> Result<wgpu::Surface<'static>, RenderError> {
        self.bump();
        instance
            .create_surface(window.raw())
            .map_err(RenderError::Surface)
    }

    pub(super) fn request_adapter(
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

    pub(super) fn request_device(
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

    pub(super) fn configure(
        &mut self,
        surface: &wgpu::Surface<'_>,
        device: &wgpu::Device,
        config: &wgpu::SurfaceConfiguration,
    ) {
        self.bump();
        alloc_scope(AllocTag::Wgpu, || surface.configure(device, config));
    }

    pub(super) fn create_buffer(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::BufferDescriptor<'_>,
    ) -> wgpu::Buffer {
        self.bump();
        device.create_buffer(desc)
    }

    pub(super) fn create_shader(
        &mut self,
        device: &wgpu::Device,
        source: wgpu::ShaderSource<'_>,
    ) -> wgpu::ShaderModule {
        self.bump();
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source,
        })
    }

    pub(super) fn create_bind_group_layout(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::BindGroupLayoutDescriptor<'_>,
    ) -> wgpu::BindGroupLayout {
        self.bump();
        device.create_bind_group_layout(desc)
    }

    pub(super) fn create_pipeline_layout(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::PipelineLayoutDescriptor<'_>,
    ) -> wgpu::PipelineLayout {
        self.bump();
        device.create_pipeline_layout(desc)
    }

    pub(super) fn create_bind_group(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::BindGroupDescriptor<'_>,
    ) -> wgpu::BindGroup {
        self.bump();
        device.create_bind_group(desc)
    }

    pub(super) fn create_render_pipeline(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> wgpu::RenderPipeline {
        self.bump();
        device.create_render_pipeline(desc)
    }

    pub(super) fn create_texture(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::TextureDescriptor<'_>,
    ) -> wgpu::Texture {
        self.bump();
        device.create_texture(desc)
    }
}

pub(super) fn create_depth(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = factory.create_texture(
        device,
        &wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

pub(super) fn surface_config(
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

pub(super) fn srgb_format(
    formats: &[wgpu::TextureFormat],
) -> Result<wgpu::TextureFormat, RenderError> {
    formats
        .iter()
        .copied()
        .find(wgpu::TextureFormat::is_srgb)
        .ok_or(RenderError::Capabilities)
}

pub(super) fn present_mode(vsync: bool) -> wgpu::PresentMode {
    // `Immediate` panics when the surface does not list it.
    if vsync {
        wgpu::PresentMode::Fifo
    } else {
        wgpu::PresentMode::AutoNoVsync
    }
}

pub(super) fn block_on<F: Future>(future: F) -> F::Output {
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
