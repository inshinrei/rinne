use super::super::debug::{DebugLine, LineVert};
use super::gpu::ring;
use super::{FrameRing, GpuFactory, SLOTS, wgpu_call};

const VERT_BYTES: u64 = 16;

struct LinePipe {
    compare: wgpu::CompareFunction,
    blend: Option<wgpu::BlendState>,
}

pub(super) struct DebugLines {
    ring: FrameRing,
    visible: wgpu::RenderPipeline,
    xray: wgpu::RenderPipeline,
    verts: Vec<LineVert>,
}

impl DebugLines {
    pub(super) fn new(
        factory: &mut GpuFactory,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
        max_debug_lines: u32,
    ) -> Self {
        let slot = u64::from(max_debug_lines) * 2 * VERT_BYTES;
        let buffer = ring(
            factory,
            device,
            slot * u64::from(SLOTS),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        );
        let layout = factory.create_pipeline_layout(
            device,
            &wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(frame_layout)],
                immediate_size: 0,
            },
        );
        let shader = factory.create_shader(
            device,
            wgpu::ShaderSource::Wgsl(include_str!("../lines.wgsl").into()),
        );
        let visible = pipeline(
            factory,
            device,
            &shader,
            &layout,
            format,
            LinePipe {
                compare: wgpu::CompareFunction::Less,
                blend: None,
            },
        );
        let xray = pipeline(
            factory,
            device,
            &shader,
            &layout,
            format,
            LinePipe {
                compare: wgpu::CompareFunction::Greater,
                blend: Some(xray_blend()),
            },
        );
        Self {
            ring: FrameRing::new(buffer, slot, SLOTS),
            visible,
            xray,
            verts: Vec::with_capacity(max_debug_lines as usize * 2),
        }
    }

    pub(super) fn load(&mut self, lines: &[DebugLine]) {
        self.verts.clear();
        let room = self.verts.capacity();
        for line in lines {
            if self.verts.len() + 2 > room {
                break;
            }
            self.verts.push(LineVert {
                pos: line.a.to_array(),
                color: line.color,
            });
            self.verts.push(LineVert {
                pos: line.b.to_array(),
                color: line.color,
            });
        }
    }

    pub(super) fn ready(&self) -> bool {
        !self.verts.is_empty()
    }

    pub(super) fn clear_fill(&mut self) {
        self.ring.clear_begun();
    }

    pub(super) fn fill_pct(&self) -> Option<f64> {
        self.ring.fill_pct()
    }

    pub(super) fn copied(&self) -> u32 {
        u32::try_from(self.verts.len() / 2).unwrap_or(0)
    }

    pub(super) fn take_drops(&mut self) -> u32 {
        self.ring.take_drops()
    }

    pub(super) fn draw(
        &mut self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        slot: u32,
        bind: &wgpu::BindGroup,
    ) -> bool {
        if self.verts.is_empty() {
            return false;
        }
        self.ring.begin_frame(slot);
        let Some(range) = self.ring.push(queue, self.verts.as_slice()) else {
            return false;
        };
        let bytes = range.end.saturating_sub(range.start);
        let count = u32::try_from(bytes / VERT_BYTES).unwrap_or(0);
        if count == 0 {
            return false;
        }
        let visible = &self.visible;
        let xray = &self.xray;
        let buffer = &self.ring.buffer;
        wgpu_call(|| {
            pass.set_pipeline(visible);
            pass.set_bind_group(0, bind, &[]);
            pass.set_vertex_buffer(0, buffer.slice(range));
            pass.draw(0..count, 0..1);
            pass.set_pipeline(xray);
            pass.set_blend_constant(wgpu::Color {
                r: 0.3,
                g: 0.3,
                b: 0.3,
                a: 0.3,
            });
            pass.draw(0..count, 0..1);
        });
        true
    }
}

fn xray_blend() -> wgpu::BlendState {
    let component = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Constant,
        dst_factor: wgpu::BlendFactor::OneMinusConstant,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState {
        color: component,
        alpha: component,
    }
}

fn pipeline(
    factory: &mut GpuFactory,
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    kind: LinePipe,
) -> wgpu::RenderPipeline {
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: VERT_BYTES,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Uint32,
                offset: 12,
                shader_location: 1,
            },
        ],
    })];
    let targets = [Some(wgpu::ColorTargetState {
        format,
        blend: kind.blend,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    factory.create_render_pipeline(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(kind.compare),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        },
    )
}

impl super::LitGpu {
    pub(super) fn load_lines(&mut self, lines: &[DebugLine]) {
        self.lines.load(lines);
    }

    pub(super) fn copied_lines(&self) -> u32 {
        self.lines.copied()
    }
}

impl super::super::Renderer {
    pub fn load_lines(&mut self, lines: &[DebugLine]) {
        self.lit.load_lines(lines);
    }

    pub(crate) fn debug_line_count(&self) -> u32 {
        self.lit.copied_lines()
    }

    pub(crate) fn draw_calls(&self) -> u32 {
        self.lit.draw_calls
    }

    pub(crate) fn instances(&self) -> u32 {
        self.lit.instances
    }

    pub(crate) fn ring_used_pct(&self) -> f64 {
        self.lit.ring_pct
    }
}
