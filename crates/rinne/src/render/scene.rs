use glam::{Quat, Vec3};

use crate::assets::MeshData;
use crate::mem::Handle;

use super::{CameraView, DrawItem, Material, MeshRenderer, ModelRows, NO_SKIN, model_rows};

pub(crate) fn clear_color(linear: Vec3) -> wgpu::Color {
    wgpu::Color {
        r: f64::from(linear.x),
        g: f64::from(linear.y),
        b: f64::from(linear.z),
        a: 1.0,
    }
}

#[cfg(test)]
use super::SKY_FLAT;

#[cfg(test)]
pub(super) fn encode_clear(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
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
