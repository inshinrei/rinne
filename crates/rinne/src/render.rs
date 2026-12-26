use std::fmt;
use std::mem::size_of;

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
mod meshes;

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
pub struct GridParams {
    pub minor: f32,
    pub major: f32,
    pub minor_strength: f32,
    pub major_strength: f32,
    pub fade_start: f32,
}

impl Default for GridParams {
    fn default() -> Self {
        Self {
            minor: 1.0,
            major: 4.0,
            minor_strength: 0.06,
            major_strength: 0.14,
            fade_start: 40.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Material {
    pub base_color: Vec4,
    pub unlit: bool,
    pub grid: Option<GridParams>,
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
    egui: egui_pass::Pass,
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
        let (mut depth, mut depth_view) = (None, None);
        if size.0 != 0 && size.1 != 0 {
            factory.configure(&surface, &device, &config);
            let (texture, view) = create_depth(&mut factory, &device, size.0, size.1);
            depth = Some(texture);
            depth_view = Some(view);
        }
        let line_budget = cfg.budgets.max_debug_lines;
        let lit = lit::LitGpu::new(&mut factory, &device, config.format, line_budget)?;
        let egui = egui_pass::Pass::new(&device, config.format);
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
            egui,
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

    #[doc(hidden)]
    pub fn show_cube_on_plane(&mut self, frame: &mut RenderFrame) -> Result<(), RenderError> {
        self.lit
            .show_cube_on_plane(&mut self.factory, &self.device, &self.queue, frame)
    }

    pub fn upload_mesh(&mut self, mesh: MeshData) -> Result<Handle<MeshData>, RenderError> {
        self.lit
            .upload_mesh(&mut self.factory, &self.device, &self.queue, mesh)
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
        egui_pass::encode(self, encoded.is_ok(), &mut encoder, &view);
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

pub mod debug;
mod egui_pass;
mod extract;
mod factory;
mod scene;

pub use debug::{Color, DebugDraw, DebugLine};
pub(crate) use egui_pass::{UiPaint, set_ui};
pub use extract::{RenderApi, extract};
pub(crate) use scene::clear_color;

use factory::{GpuFactory, block_on, create_depth, surface_config};

#[cfg(test)]
use factory::{present_mode, srgb_format};
pub(crate) use scene::{camera_rotation, cube_scene, mesh_fault};

#[cfg(test)]
use scene::encode_clear;

#[cfg(test)]
mod tests;
