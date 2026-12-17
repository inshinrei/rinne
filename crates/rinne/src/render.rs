use std::fmt;
use std::future::Future;
use std::mem::size_of;
use std::task::{Context, Poll, Wake, Waker};

use glam::{Quat, Vec3, Vec4};

use crate::assets::MeshData;
use crate::config::EngineConfig;
use crate::diag::{AllocTag, alloc_scope};
use crate::mem::{Handle, Scratch};
use crate::platform::Window;

pub mod primitives;

const _: () = assert!(size_of::<ModelRows>() == 48);
const _: () = assert!(size_of::<DrawItem>() == 72);
const _: () = assert!(size_of::<MeshRenderer>() == 20);
const _: () = assert!(size_of::<glam::Affine3A>() == 64);

// SAFETY: repr(C), f32 only, no padding.
unsafe impl bytemuck::Zeroable for ModelRows {}
// SAFETY: repr(C), f32 only, no padding.
unsafe impl bytemuck::Pod for ModelRows {}

mod lit;

pub const NO_SKIN: u32 = u32::MAX;

const SKY_FLAT: Vec3 = Vec3::new(0.397, 0.552, 0.730);

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ModelRows {
    pub rows: [[f32; 4]; 3],
}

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

impl Default for CameraView {
    fn default() -> Self {
        let eye = Vec3::new(4.0, 3.0, 4.0);
        let target = Vec3::new(0.0, 0.4, 0.0);
        Self {
            eye,
            rot: camera_rotation(eye, target),
            fov_y: 50.0_f32.to_radians(),
            near: 0.1,
            far: 100.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Sun {
    pub dir: Vec3,
    pub color: Vec3,
    pub intensity: f32,
    pub shadows: bool,
}

impl Default for Sun {
    fn default() -> Self {
        Self {
            dir: Vec3::new(-0.35, -0.80, -0.50).normalize(),
            color: Vec3::new(0.55, 0.52, 0.47),
            intensity: 1.0,
            shadows: false,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Hemisphere {
    pub sky: Vec3,
    pub ground: Vec3,
}

impl Default for Hemisphere {
    fn default() -> Self {
        Self {
            sky: Vec3::new(0.55, 0.60, 0.68),
            ground: Vec3::new(0.30, 0.30, 0.32),
        }
    }
}

pub struct RenderFrame {
    pub view: CameraView,
    pub sun: Sun,
    pub ambient: Hemisphere,
    pub clear: Vec3,
    pub draws: Scratch<DrawItem>,
}

impl RenderFrame {
    pub fn with_capacity(draws: usize) -> Self {
        Self {
            view: CameraView::default(),
            sun: Sun::default(),
            ambient: Hemisphere::default(),
            clear: SKY_FLAT,
            draws: Scratch::with_capacity(draws),
        }
    }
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

pub(crate) fn clear_color(linear: Vec3) -> wgpu::Color {
    wgpu::Color {
        r: f64::from(linear.x),
        g: f64::from(linear.y),
        b: f64::from(linear.z),
        a: 1.0,
    }
}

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
    lit: lit::LitGpu,
    depth: Option<wgpu::Texture>,
    depth_view: Option<wgpu::TextureView>,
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
        let mut depth = None;
        let mut depth_view = None;
        if size.0 != 0 && size.1 != 0 {
            factory.configure(&surface, &device, &config);
            let (texture, view) = create_depth(&mut factory, &device, size.0, size.1);
            depth = Some(texture);
            depth_view = Some(view);
        }
        let lit = lit::LitGpu::new(&mut factory, &device, config.format)?;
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
            lit,
            depth,
            depth_view,
        })
    }

    pub fn resize(&mut self, physical: (u32, u32)) {
        // A zero side is a minimized window. `Surface::configure` panics on it.
        self.size = physical;
        if physical.0 == 0 || physical.1 == 0 {
            self.depth_view = None;
            self.depth = None;
            return;
        }
        let same = self.config.width == physical.0 && self.config.height == physical.1;
        if same && self.depth.is_some() {
            return;
        }
        if !same {
            self.config.width = physical.0;
            self.config.height = physical.1;
            self.factory
                .configure(&self.surface, &self.device, &self.config);
        }
        self.store_depth();
    }

    // `resize` skips a repeated size. An outdated surface still has to be configured.
    pub(crate) fn reconfigure(&mut self, physical: (u32, u32)) {
        self.size = physical;
        if physical.0 == 0 || physical.1 == 0 {
            self.depth_view = None;
            self.depth = None;
            return;
        }
        let changed = self.config.width != physical.0 || self.config.height != physical.1;
        self.config.width = physical.0;
        self.config.height = physical.1;
        self.factory
            .configure(&self.surface, &self.device, &self.config);
        if changed {
            self.store_depth();
        }
    }

    fn store_depth(&mut self) {
        let (texture, view) = create_depth(
            &mut self.factory,
            &self.device,
            self.config.width,
            self.config.height,
        );
        self.depth = Some(texture);
        self.depth_view = Some(view);
    }

    pub fn draw(&mut self, frame: &RenderFrame) -> Result<Present, RenderError> {
        if self.size.0 == 0 || self.size.1 == 0 {
            return Ok(Present::Shown);
        }
        self.draws = self.draws.saturating_add(1);
        self.drawn = (self.config.width, self.config.height);
        let mut lost_retried = false;
        loop {
            match self.draw_once(frame)? {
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

    pub(crate) fn take_overflow_drops(&mut self) -> u32 {
        self.lit.take_overflow_drops()
    }

    /// The test game installs the R-012 scene. `sync_assets` and `extract` replace it.
    #[doc(hidden)]
    pub fn show_cube_on_plane(&mut self, frame: &mut RenderFrame) -> Result<(), RenderError> {
        self.lit
            .show_cube_on_plane(&mut self.factory, &self.device, &self.queue, frame)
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

    fn draw_once(&mut self, scene: &RenderFrame) -> Result<FrameStep, RenderError> {
        let scope = alloc_scope(AllocTag::Wgpu, || {
            self.device.push_error_scope(wgpu::ErrorFilter::Validation)
        });
        let step = match alloc_scope(AllocTag::Wgpu, || self.surface.get_current_texture()) {
            // Suboptimal still owns a texture. Configuring while it is alive panics.
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                match self.clear_frame(&frame, scene) {
                    Ok(()) => Held::Frame(frame),
                    Err(err) => Held::Failed(err),
                }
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
            Held::Failed(err) => Err(err),
            Held::Timeout => Ok(FrameStep::Timeout),
            Held::Occluded => Ok(FrameStep::Occluded),
            Held::Outdated => Ok(FrameStep::Outdated),
            Held::Lost => Ok(FrameStep::Lost),
            Held::Validation => Err(RenderError::Status(wgpu::SurfaceStatus::Validation)),
        }
    }

    fn clear_frame(
        &mut self,
        frame: &wgpu::SurfaceTexture,
        scene: &RenderFrame,
    ) -> Result<(), RenderError> {
        let view = alloc_scope(AllocTag::Wgpu, || {
            frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default())
        });
        let mut encoder = alloc_scope(AllocTag::Wgpu, || {
            self.device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default())
        });
        let aspect = self.config.width as f32 / self.config.height as f32;
        let encoded = lit::LitGpu::encode(
            &mut self.lit,
            &self.queue,
            &mut encoder,
            &view,
            self.depth_view
                .as_ref()
                .ok_or(RenderError::Scene("depth target is missing"))?,
            scene,
            aspect,
        );
        alloc_scope(AllocTag::Wgpu, || drop(view));
        encoded?;
        let command = alloc_scope(AllocTag::Wgpu, || encoder.finish());
        let _ = alloc_scope(AllocTag::Wgpu, || self.queue.submit([command]));
        Ok(())
    }
}

enum Held {
    Frame(wgpu::SurfaceTexture),
    Failed(RenderError),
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
    Scene(&'static str),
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
            Self::Scene(fault) => write!(f, "{fault}"),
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
            Self::Capabilities | Self::Status(_) | Self::Scene(_) => None,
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

    fn create_buffer(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::BufferDescriptor<'_>,
    ) -> wgpu::Buffer {
        self.bump();
        device.create_buffer(desc)
    }

    fn create_shader(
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

    fn create_bind_group_layout(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::BindGroupLayoutDescriptor<'_>,
    ) -> wgpu::BindGroupLayout {
        self.bump();
        device.create_bind_group_layout(desc)
    }

    fn create_pipeline_layout(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::PipelineLayoutDescriptor<'_>,
    ) -> wgpu::PipelineLayout {
        self.bump();
        device.create_pipeline_layout(desc)
    }

    fn create_bind_group(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::BindGroupDescriptor<'_>,
    ) -> wgpu::BindGroup {
        self.bump();
        device.create_bind_group(desc)
    }

    fn create_render_pipeline(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> wgpu::RenderPipeline {
        self.bump();
        device.create_render_pipeline(desc)
    }

    fn create_texture(
        &mut self,
        device: &wgpu::Device,
        desc: &wgpu::TextureDescriptor<'_>,
    ) -> wgpu::Texture {
        self.bump();
        device.create_texture(desc)
    }
}

fn create_depth(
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

#[cfg(test)]
fn encode_clear(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
    let attachment = wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(clear_color(SKY_FLAT)),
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

pub(crate) fn camera_rotation(eye: Vec3, target: Vec3) -> Quat {
    glam::camera::rh::view::look_at_quat(eye, target, Vec3::Y).inverse()
}

pub(crate) fn cube_scene(
    mesh: Handle<MeshData>,
    plane: Handle<Material>,
    cube: Handle<Material>,
) -> (CameraView, [DrawItem; 2]) {
    let camera = CameraView::default();
    let floor = scene_draw(
        mesh,
        plane,
        model_rows(
            Quat::IDENTITY,
            Vec3::new(8.0, 0.05, 8.0),
            Vec3::new(0.0, -0.025, 0.0),
        ),
    );
    let box_draw = scene_draw(
        mesh,
        cube,
        model_rows(Quat::IDENTITY, Vec3::ONE, Vec3::new(0.0, 0.5, 0.0)),
    );
    (camera, [floor, box_draw])
}

fn scene_draw(mesh: Handle<MeshData>, material: Handle<Material>, model: ModelRows) -> DrawItem {
    let renderer = MeshRenderer {
        mesh,
        material,
        cast_shadow: false,
    };
    DrawItem {
        model,
        mesh: renderer.mesh,
        material: renderer.material,
        flags: u32::from(renderer.cast_shadow),
        palette_base: NO_SKIN,
    }
}

pub(crate) fn mesh_fault(mesh: &MeshData) -> Option<&'static str> {
    if mesh.positions.is_empty() || mesh.indices.is_empty() {
        return Some("mesh is empty");
    }
    if mesh.normals.len() != mesh.positions.len() || mesh.uvs.len() != mesh.positions.len() {
        return Some("mesh attribute lengths differ");
    }
    if !mesh.indices.len().is_multiple_of(3) {
        return Some("mesh indices are not a triangle list");
    }
    let count = u32::try_from(mesh.positions.len()).unwrap_or(u32::MAX);
    if mesh.indices.iter().any(|index| *index >= count) {
        return Some("mesh index is out of range");
    }
    None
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

    use glam::{Quat, Vec3, Vec4};

    use super::{
        DrawItem, GpuFactory, Material, MeshRenderer, ModelRows, NO_SKIN, camera_rotation,
        cube_scene, mesh_fault, model_rows, present_mode, srgb_format,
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
        });
        let cube = materials.insert(Material {
            base_color: Vec4::ONE,
            unlit: true,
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
}
