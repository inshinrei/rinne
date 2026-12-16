//! The window and the winit events this crate translates.

use std::sync::Arc;

use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;

use crate::config::WindowConfig;

/// One OS window.
pub struct Window {
    inner: Arc<winit::window::Window>,
}

impl Window {
    pub(crate) fn open(
        event_loop: &ActiveEventLoop,
        config: &WindowConfig,
    ) -> Result<Self, winit::error::OsError> {
        // R-011 applies `vsync` and `fullscreen` with the surface.
        let attributes = winit::window::Window::default_attributes()
            .with_title(config.title.clone())
            .with_inner_size(PhysicalSize::new(config.size.0, config.size.1));
        let inner = event_loop.create_window(attributes)?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    pub fn physical_size(&self) -> (u32, u32) {
        let size = self.inner.inner_size();
        (size.width, size.height)
    }

    pub fn scale_factor(&self) -> f64 {
        self.inner.scale_factor()
    }

    pub fn request_physical_size(&self, size: (u32, u32)) {
        let _ = self
            .inner
            .request_inner_size(PhysicalSize::new(size.0, size.1));
    }

    pub fn request_redraw(&self) {
        self.inner.request_redraw();
    }

    pub fn raw(&self) -> Arc<winit::window::Window> {
        Arc::clone(&self.inner)
    }
}

/// A window event. No input variant yet (R-022).
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum PlatformEvent {
    Resized((u32, u32)),
    ScaleChanged(f64),
    Focus(bool),
    CloseRequested,
}

const _: () = assert!(std::mem::size_of::<PlatformEvent>() <= 24);

/// No `String`, `Vec`, or format. `ScaleFactorChanged` is matched by reference.
pub(crate) fn translate(event: &WindowEvent) -> Option<PlatformEvent> {
    match event {
        WindowEvent::Resized(size) => Some(PlatformEvent::Resized((size.width, size.height))),
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            Some(PlatformEvent::ScaleChanged(*scale_factor))
        }
        WindowEvent::Focused(focused) => Some(PlatformEvent::Focus(*focused)),
        WindowEvent::CloseRequested => Some(PlatformEvent::CloseRequested),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{PlatformEvent, translate};
    use crate::diag::{AllocTag, NoAllocGuard, thread_stats};
    use winit::dpi::PhysicalSize;
    use winit::event::WindowEvent;

    #[test]
    fn translate_resized_focused_and_close_allocates_nothing() {
        let before = thread_stats(AllocTag::Ours);
        let _probe = Vec::<u8>::with_capacity(8);
        let after = thread_stats(AllocTag::Ours);
        assert!(
            after.allocs > before.allocs,
            "CountingAlloc is not installed for this test"
        );

        let resized = WindowEvent::Resized(PhysicalSize::new(800, 600));
        let focused = WindowEvent::Focused(false);
        let close = WindowEvent::CloseRequested;
        let _guard = NoAllocGuard::new("translate");
        assert_eq!(
            translate(&resized),
            Some(PlatformEvent::Resized((800, 600)))
        );
        assert_eq!(translate(&focused), Some(PlatformEvent::Focus(false)));
        assert_eq!(translate(&close), Some(PlatformEvent::CloseRequested));
    }
}
