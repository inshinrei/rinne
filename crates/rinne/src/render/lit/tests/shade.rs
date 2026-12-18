use super::super::super::{DrawItem, Hemisphere, ModelRows, NO_SKIN, RenderFrame, Sun, model_rows};
use super::super::LitGpu;
use super::pixels::{near, render_pixels};
use super::{headless, srgb_u8};
use crate::assets::MeshData;
use glam::{Quat, Vec2, Vec3};

pub(super) fn cofactor_times(rows: &ModelRows, n: Vec3) -> Vec3 {
    let a00 = rows.rows[0][0];
    let a01 = rows.rows[0][1];
    let a02 = rows.rows[0][2];
    let a10 = rows.rows[1][0];
    let a11 = rows.rows[1][1];
    let a12 = rows.rows[1][2];
    let a20 = rows.rows[2][0];
    let a21 = rows.rows[2][1];
    let a22 = rows.rows[2][2];
    let c00 = a11 * a22 - a12 * a21;
    let c01 = a12 * a20 - a10 * a22;
    let c02 = a10 * a21 - a11 * a20;
    let c10 = a21 * a02 - a22 * a01;
    let c11 = a22 * a00 - a20 * a02;
    let c12 = a20 * a01 - a21 * a00;
    let c20 = a01 * a12 - a02 * a11;
    let c21 = a02 * a10 - a00 * a12;
    let c22 = a00 * a11 - a01 * a10;
    Vec3::new(
        c00 * n.x + c01 * n.y + c02 * n.z,
        c10 * n.x + c11 * n.y + c12 * n.z,
        c20 * n.x + c21 * n.y + c22 * n.z,
    )
}

fn plain_times(rows: &ModelRows, n: Vec3) -> Vec3 {
    Vec3::new(
        rows.rows[0][0] * n.x + rows.rows[0][1] * n.y + rows.rows[0][2] * n.z,
        rows.rows[1][0] * n.x + rows.rows[1][1] * n.y + rows.rows[1][2] * n.z,
        rows.rows[2][0] * n.x + rows.rows[2][1] * n.y + rows.rows[2][2] * n.z,
    )
}

pub(super) fn shade_srgb(n: Vec3, albedo: Vec3, sun: Sun, ambient: Hemisphere) -> [u8; 3] {
    let ndotl = if sun.dir.length() == 0.0 {
        0.0
    } else {
        n.dot((-sun.dir).normalize()).max(0.0)
    };
    let t = n.y.clamp(-1.0, 1.0) * 0.5 + 0.5;
    let hemi = ambient.ground.lerp(ambient.sky, t);
    let rgb = albedo * (hemi + sun.color * sun.intensity * ndotl);
    [srgb_u8(rgb.x), srgb_u8(rgb.y), srgb_u8(rgb.z)]
}

fn tilted_face() -> (MeshData, ModelRows, Vec3) {
    let local_n = Vec3::new(1.0, 1.5, 0.4).normalize();
    let helper = if local_n.z.abs() < 0.9 {
        Vec3::Z
    } else {
        Vec3::X
    };
    let tangent = local_n.cross(helper).normalize();
    let bitangent = local_n.cross(tangent);
    let half = 40.0;
    let center = tangent * 8.0;
    let corners = [
        center - tangent * half - bitangent * half,
        center + tangent * half - bitangent * half,
        center + tangent * half + bitangent * half,
        center - tangent * half + bitangent * half,
    ];
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let uv = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    for (corner, uv) in corners.into_iter().zip(uv) {
        positions.push(corner);
        normals.push(local_n);
        uvs.push(uv);
    }
    let mesh = MeshData {
        positions,
        normals,
        uvs,
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    let rotation =
        Quat::from_rotation_y(-0.5) * Quat::from_rotation_x(0.5) * Quat::from_rotation_z(-0.75);
    let model = model_rows(rotation, Vec3::new(2.5, 0.35, 1.8), Vec3::ZERO);
    (mesh, model, local_n)
}

#[test]
fn tilted_scaled_face_matches_the_cofactor_shade() {
    let (device, queue, mut factory) = headless();
    let mut gpu = LitGpu::new(&mut factory, &device, wgpu::TextureFormat::Rgba8UnormSrgb)
        .unwrap_or_else(|err| panic!("{err}"));
    let (mesh_data, model, local_n) = tilted_face();
    let mesh = gpu
        .upload_mesh(&mut factory, &device, &queue, mesh_data)
        .unwrap_or_else(|err| panic!("{err}"));
    let albedo = Vec3::new(0.5, 0.45, 0.4);
    let material = gpu.add_material(
        &mut factory,
        &device,
        &queue,
        super::super::super::Material {
            base_color: albedo.extend(1.0),
            unlit: false,
            grid: None,
        },
    );
    let mut frame = RenderFrame::with_capacity(1);
    let eye = Vec3::new(0.0, 0.0, 5.0);
    frame.view = super::super::super::CameraView {
        eye,
        rot: super::super::super::camera_rotation(eye, Vec3::ZERO),
        fov_y: 50.0_f32.to_radians(),
        near: 0.1,
        far: 100.0,
    };
    frame.draws.push(DrawItem {
        model,
        mesh,
        material,
        flags: 0,
        palette_base: NO_SKIN,
    });
    let cofactor = shade_srgb(
        cofactor_times(&model, local_n).normalize(),
        albedo,
        frame.sun,
        frame.ambient,
    );
    let plain = shade_srgb(
        plain_times(&model, local_n).normalize(),
        albedo,
        frame.sun,
        frame.ambient,
    );
    assert!(
        cofactor
            .iter()
            .zip(plain)
            .any(|(got, want)| got.abs_diff(want) > 3),
        "fixture cofactor {cofactor:?} plain {plain:?}"
    );
    let size = 64u32;
    let (bytes, stride) = render_pixels(&mut gpu, &device, &queue, &mut factory, &frame, size);
    let x = size / 2;
    let y = size / 2;
    let i = y as usize * stride as usize + x as usize * 4;
    let pixel = [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]];
    eprintln!("face center {pixel:?} cofactor {cofactor:?} plain {plain:?}");
    assert!(
        near(pixel, cofactor),
        "center {pixel:?} expected {cofactor:?}"
    );
}
