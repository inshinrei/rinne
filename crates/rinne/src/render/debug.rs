use std::mem::size_of;

use glam::{Affine3A, Vec3};

use crate::mem::Scratch;

const _: () = assert!(size_of::<DebugLine>() == 32);
const _: () = assert!(size_of::<LineVert>() == 16);

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DebugLine {
    pub a: Vec3,
    pub b: Vec3,
    pub color: u32,
    pub _pad: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LineVert {
    pub pos: [f32; 3],
    pub color: u32,
}

// SAFETY: repr(C), f32 and u32, no padding.
unsafe impl bytemuck::Zeroable for LineVert {}
// SAFETY: repr(C), f32 and u32, no padding.
unsafe impl bytemuck::Pod for LineVert {}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Color(u32);

impl Color {
    pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(u32::from_le_bytes([r, g, b, a]))
    }
}

#[derive(Copy, Clone, Debug)]
struct Kept {
    line: DebugLine,
    until: f32,
}

#[derive(Debug)]
pub struct DebugDraw {
    pub enabled: bool,
    lines: Scratch<DebugLine>,
    kept: Vec<Kept>,
    hold: f32,
    now: f32,
    drops: u32,
}

impl DebugDraw {
    pub fn with_capacity(n: usize) -> Self {
        let mut lines = Scratch::with_capacity(n);
        lines.freeze();
        Self {
            enabled: true,
            lines,
            kept: Vec::with_capacity(n),
            hold: 0.0,
            now: 0.0,
            drops: 0,
        }
    }

    pub fn line(&mut self, a: Vec3, b: Vec3, color: Color) {
        if !self.enabled {
            return;
        }
        if !a.is_finite() || !b.is_finite() {
            return;
        }
        let line = DebugLine {
            a,
            b,
            color: color.0,
            _pad: 0,
        };
        if !self.lines.try_push(line) {
            self.drops = self.drops.saturating_add(1);
            return;
        }
        if self.hold <= 0.0 {
            return;
        }
        if self.kept.len() >= self.kept.capacity() {
            self.drops = self.drops.saturating_add(1);
            return;
        }
        self.kept.push(Kept {
            line,
            until: self.now + self.hold,
        });
    }

    pub fn ray(&mut self, origin: Vec3, dir: Vec3, len: f32, color: Color) {
        if !self.enabled {
            return;
        }
        if !dir.is_finite() || !len.is_finite() || len <= 0.0 {
            return;
        }
        let scale = dir.length();
        if scale == 0.0 {
            return;
        }
        self.line(origin, origin + dir / scale * len, color);
    }

    pub fn sphere(&mut self, center: Vec3, radius: f32, color: Color) {
        if !self.enabled {
            return;
        }
        if !center.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return;
        }
        self.circle(
            arc(center, radius, Vec3::X, Vec3::Y, 16, std::f32::consts::TAU),
            color,
        );
        self.circle(
            arc(center, radius, Vec3::X, Vec3::Z, 16, std::f32::consts::TAU),
            color,
        );
        self.circle(
            arc(center, radius, Vec3::Y, Vec3::Z, 16, std::f32::consts::TAU),
            color,
        );
    }

    pub fn capsule(&mut self, feet: Vec3, height: f32, radius: f32, color: Color) {
        if !self.enabled {
            return;
        }
        if !feet.is_finite()
            || !height.is_finite()
            || !radius.is_finite()
            || height < 0.0
            || radius <= 0.0
        {
            return;
        }
        let bottom = feet + Vec3::Y * radius;
        let top = feet + Vec3::Y * (radius + height);
        let full = std::f32::consts::TAU;
        let sweep = std::f32::consts::PI;
        self.circle(arc(bottom, radius, Vec3::X, Vec3::Z, 16, full), color);
        self.circle(arc(top, radius, Vec3::X, Vec3::Z, 16, full), color);
        for step in 0..4 {
            let angle = step as f32 * std::f32::consts::FRAC_PI_2;
            let offset = Vec3::new(angle.cos(), 0.0, angle.sin()) * radius;
            self.line(bottom + offset, top + offset, color);
        }
        self.circle(arc(bottom, radius, Vec3::X, -Vec3::Y, 8, sweep), color);
        self.circle(arc(bottom, radius, Vec3::Z, -Vec3::Y, 8, sweep), color);
        self.circle(arc(top, radius, Vec3::X, Vec3::Y, 8, sweep), color);
        self.circle(arc(top, radius, Vec3::Z, Vec3::Y, 8, sweep), color);
    }

    pub fn axes(&mut self, transform: Affine3A, len: f32) {
        if !self.enabled {
            return;
        }
        let origin = Vec3::from(transform.translation);
        let dirs = [
            Vec3::from(transform.matrix3.x_axis),
            Vec3::from(transform.matrix3.y_axis),
            Vec3::from(transform.matrix3.z_axis),
        ];
        if !len.is_finite()
            || len <= 0.0
            || !origin.is_finite()
            || dirs.iter().any(|dir| !dir.is_finite())
        {
            return;
        }
        let colors = [
            Color::rgba(255, 0, 0, 255),
            Color::rgba(0, 255, 0, 255),
            Color::rgba(0, 0, 255, 255),
        ];
        for (dir, color) in dirs.into_iter().zip(colors) {
            let scale = dir.length();
            if scale == 0.0 {
                continue;
            }
            self.line(origin, origin + dir / scale * len, color);
        }
    }

    pub fn persist(&mut self, seconds: f32) {
        if !self.enabled {
            return;
        }
        if !seconds.is_finite() || seconds <= 0.0 {
            self.hold = 0.0;
            return;
        }
        self.hold = seconds;
    }

    pub fn begin_frame(&mut self, dt: f32) {
        let dt = if dt.is_finite() && dt >= 0.0 { dt } else { 0.0 };
        self.now += dt;
        self.kept.retain(|kept| kept.until > self.now);
        self.lines.clear();
        if self.enabled {
            for kept in &self.kept {
                let _fit = self.lines.try_push(kept.line);
            }
        }
        self.hold = 0.0;
    }

    pub fn lines(&self) -> &[DebugLine] {
        self.lines.as_slice()
    }

    pub fn drops(&self) -> u32 {
        self.drops
    }

    pub fn take_drops(&mut self) -> u32 {
        let drops = self.drops;
        self.drops = 0;
        drops
    }

    fn circle(&mut self, arc: Arc, color: Color) {
        let mut previous = arc.center + arc.u * arc.radius;
        for step in 1..=arc.segments {
            let angle = arc.sweep * (step as f32) / (arc.segments as f32);
            let point = arc.center + (arc.u * angle.cos() + arc.v * angle.sin()) * arc.radius;
            self.line(previous, point, color);
            previous = point;
        }
    }
}

struct Arc {
    center: Vec3,
    radius: f32,
    u: Vec3,
    v: Vec3,
    segments: u32,
    sweep: f32,
}

fn arc(center: Vec3, radius: f32, u: Vec3, v: Vec3, segments: u32, sweep: f32) -> Arc {
    Arc {
        center,
        radius,
        u,
        v,
        segments,
        sweep,
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec3};

    use super::{Color, DebugDraw, DebugLine, LineVert};
    use crate::diag::NoAllocGuard;
    use crate::mem::Scratch;

    const WHITE: Color = Color(u32::from_le_bytes([255, 255, 255, 255]));

    fn has_point(lines: &[DebugLine], point: Vec3) -> bool {
        lines
            .iter()
            .any(|line| (line.a - point).length() <= 1.0e-4 || (line.b - point).length() <= 1.0e-4)
    }

    #[test]
    fn line_and_vertex_sizes() {
        assert_eq!(std::mem::size_of::<DebugLine>(), 32);
        assert_eq!(std::mem::size_of::<LineVert>(), 16);
    }

    #[test]
    fn ray_normalizes_and_shapes_hit_their_axes() {
        let mut draw = DebugDraw::with_capacity(128);
        let origin = Vec3::new(1.0, 2.0, 3.0);
        draw.ray(origin, Vec3::new(2.0, 0.0, 0.0), 3.0, WHITE);
        assert_eq!(draw.lines().len(), 1);
        assert_eq!(draw.lines()[0].a, origin);
        assert_eq!(draw.lines()[0].b, origin + Vec3::new(3.0, 0.0, 0.0));
        assert_eq!(
            draw.lines()[0].color,
            u32::from_le_bytes([255, 255, 255, 255])
        );

        draw.begin_frame(0.0);
        let center = Vec3::new(4.0, 5.0, 6.0);
        let radius = 2.0;
        draw.sphere(center, radius, WHITE);
        assert_eq!(draw.lines().len(), 48);
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            assert!(has_point(draw.lines(), center + axis * radius));
            assert!(has_point(draw.lines(), center - axis * radius));
        }

        draw.begin_frame(0.0);
        let feet = Vec3::new(1.0, 0.0, 2.0);
        let height = 1.1;
        let cap_radius = 0.35;
        draw.capsule(feet, height, cap_radius, WHITE);
        assert_eq!(draw.lines().len(), 68);
        let top = feet + Vec3::Y * (height + 2.0 * cap_radius);
        let ring = feet + Vec3::Y * cap_radius + Vec3::X * cap_radius;
        assert!(has_point(draw.lines(), feet));
        assert!(has_point(draw.lines(), top));
        assert!(has_point(draw.lines(), ring));
    }

    #[test]
    fn persist_keeps_a_line_until_its_deadline() {
        let mut draw = DebugDraw::with_capacity(8);
        draw.persist(1.0);
        draw.line(Vec3::ZERO, Vec3::X, WHITE);
        draw.begin_frame(0.5);
        assert_eq!(draw.lines().len(), 1);
        draw.begin_frame(0.6);
        assert!(draw.lines().is_empty());

        draw.line(Vec3::ZERO, Vec3::Y, WHITE);
        draw.begin_frame(0.0);
        assert!(draw.lines().is_empty());
    }

    #[test]
    fn overflow_drops_the_line_and_does_not_allocate() {
        let mut draw = DebugDraw::with_capacity(4);
        for index in 0..4 {
            draw.line(Vec3::ZERO, Vec3::new(index as f32, 0.0, 0.0), WHITE);
        }
        let guard = NoAllocGuard::new("fifth line");
        draw.line(Vec3::ZERO, Vec3::Y, WHITE);
        drop(guard);
        assert_eq!(draw.lines().len(), 4);
        assert_eq!(draw.drops(), 1);

        let mut persisted = DebugDraw::with_capacity(4);
        persisted.persist(10.0);
        for index in 0..4 {
            persisted.line(Vec3::ZERO, Vec3::new(index as f32, 0.0, 0.0), WHITE);
        }
        let guard = NoAllocGuard::new("persisted begin");
        persisted.begin_frame(0.1);
        drop(guard);
        assert_eq!(persisted.lines().len(), 4);
        assert_eq!(persisted.drops(), 0);
    }

    #[test]
    fn a_persisted_line_that_does_not_fit_still_shows_this_frame() {
        let mut draw = DebugDraw::with_capacity(1);
        draw.persist(10.0);
        draw.line(Vec3::ZERO, Vec3::X, WHITE);
        draw.enabled = false;
        draw.begin_frame(0.0);
        draw.enabled = true;
        draw.persist(10.0);
        draw.line(Vec3::ZERO, Vec3::Y, WHITE);
        assert_eq!(draw.lines().len(), 1);
        assert_eq!(draw.lines()[0].b, Vec3::Y);
        assert_eq!(draw.drops(), 1);
        draw.begin_frame(0.0);
        assert_eq!(draw.lines().len(), 1);
        assert_eq!(draw.lines()[0].b, Vec3::X);
    }

    #[test]
    fn disabled_draw_allocates_nothing_and_drops_nothing() {
        let mut draw = DebugDraw::with_capacity(4);
        draw.enabled = false;
        let guard = NoAllocGuard::new("disabled");
        draw.line(Vec3::ZERO, Vec3::X, WHITE);
        assert!(draw.lines().is_empty());
        assert_eq!(draw.drops(), 0);
        draw.ray(Vec3::ZERO, Vec3::X, 1.0, WHITE);
        draw.sphere(Vec3::ZERO, 1.0, WHITE);
        draw.capsule(Vec3::ZERO, 1.0, 0.5, WHITE);
        draw.axes(Affine3A::IDENTITY, 1.0);
        draw.persist(10.0);
        assert!(draw.lines().is_empty());
        assert_eq!(draw.drops(), 0);
        drop(guard);
        draw.enabled = true;
        draw.line(Vec3::ZERO, Vec3::Y, WHITE);
        draw.begin_frame(0.0);
        assert!(draw.lines().is_empty());
        assert_eq!(draw.drops(), 0);
    }

    #[test]
    fn a_non_finite_endpoint_is_not_a_drop() {
        let mut draw = DebugDraw::with_capacity(4);
        draw.line(Vec3::new(f32::NAN, 0.0, 0.0), Vec3::X, WHITE);
        assert!(draw.lines().is_empty());
        assert_eq!(draw.drops(), 0);
    }

    #[test]
    fn try_push_on_a_frozen_scratch_rejects_the_third() {
        let mut scratch = Scratch::with_capacity(2);
        scratch.freeze();
        assert!(scratch.try_push(1));
        assert!(scratch.try_push(2));
        let guard = NoAllocGuard::new("try_push");
        assert!(!scratch.try_push(3));
        drop(guard);
        assert_eq!(scratch.as_slice().len(), 2);
        assert_eq!(scratch.as_slice(), &[1, 2]);
    }

    #[test]
    fn axes_follow_the_transform() {
        let mut draw = DebugDraw::with_capacity(8);
        let transform = Affine3A::from_translation(Vec3::new(1.0, 2.0, 3.0));
        draw.axes(transform, 2.0);
        assert_eq!(draw.lines().len(), 3);
        assert!(has_point(draw.lines(), Vec3::new(3.0, 2.0, 3.0)));
        assert!(has_point(draw.lines(), Vec3::new(1.0, 4.0, 3.0)));
        assert!(has_point(draw.lines(), Vec3::new(1.0, 2.0, 5.0)));
        assert_eq!(draw.lines()[0].color, u32::from_le_bytes([255, 0, 0, 255]));
        assert_eq!(draw.lines()[1].color, u32::from_le_bytes([0, 255, 0, 255]));
        assert_eq!(draw.lines()[2].color, u32::from_le_bytes([0, 0, 255, 255]));
    }
}
