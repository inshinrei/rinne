use super::{FrameEncode, LitGpu, SLOTS, clear_color, wgpu_call};

impl LitGpu {
    pub(super) fn encode_pass(&mut self, job: FrameEncode<'_>) -> Result<(), super::RenderError> {
        let FrameEncode {
            queue,
            encoder,
            view,
            depth,
            frame,
            aspect,
            timestamps,
        } = job;
        self.draw_calls = 0;
        self.instances = 0;
        self.rings.transforms.clear_begun();
        self.lines.clear_fill();
        let slot = self.slot;
        let has_lines = self.lines.ready();
        let prepared = if frame.draws.as_slice().is_empty() && !has_lines {
            None
        } else {
            self.write_frame(queue, slot, aspect, frame)?
        };
        let instances = prepared.unwrap_or(0);
        let timestamp_writes = timestamps.map(|query_set| wgpu::RenderPassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        });
        let mut pass = wgpu_call(|| {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color(frame.clear)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes,
                occlusion_query_set: None,
                multiview_mask: None,
            })
        });
        if instances > 0 {
            self.draw_scene(&mut pass, slot, instances, frame.draws.as_slice())?;
        }
        let drew_lines = if prepared.is_some() && has_lines {
            let bind = self.frame_bind[slot as usize].clone();
            self.lines.draw(queue, &mut pass, slot, &bind)
        } else {
            false
        };
        if drew_lines {
            self.draw_calls = self.draw_calls.saturating_add(1);
        }
        let transform = self.rings.transforms.fill_pct().unwrap_or(0.0);
        self.ring_pct = match self.lines.fill_pct() {
            Some(lines) => transform.max(lines),
            None => transform,
        }
        .clamp(0.0, 100.0);
        wgpu_call(|| drop(pass));
        if instances > 0 || drew_lines {
            self.slot = (self.slot + 1) % SLOTS;
        }
        Ok(())
    }
}
