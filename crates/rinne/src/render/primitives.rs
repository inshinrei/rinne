use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use crate::assets::MeshData;

pub fn cuboid(size: Vec3) -> MeshData {
    let h = size * 0.5;
    let (x, y, z) = (h.x, h.y, h.z);
    let mut mesh = MeshData::empty();
    push_quad(
        &mut mesh,
        [
            Vec3::new(x, -y, z),
            Vec3::new(x, -y, -z),
            Vec3::new(x, y, -z),
            Vec3::new(x, y, z),
        ],
    );
    push_quad(
        &mut mesh,
        [
            Vec3::new(-x, -y, -z),
            Vec3::new(-x, -y, z),
            Vec3::new(-x, y, z),
            Vec3::new(-x, y, -z),
        ],
    );
    push_quad(
        &mut mesh,
        [
            Vec3::new(-x, y, z),
            Vec3::new(x, y, z),
            Vec3::new(x, y, -z),
            Vec3::new(-x, y, -z),
        ],
    );
    push_quad(
        &mut mesh,
        [
            Vec3::new(-x, -y, -z),
            Vec3::new(x, -y, -z),
            Vec3::new(x, -y, z),
            Vec3::new(-x, -y, z),
        ],
    );
    push_quad(
        &mut mesh,
        [
            Vec3::new(-x, -y, z),
            Vec3::new(x, -y, z),
            Vec3::new(x, y, z),
            Vec3::new(-x, y, z),
        ],
    );
    push_quad(
        &mut mesh,
        [
            Vec3::new(x, -y, -z),
            Vec3::new(-x, -y, -z),
            Vec3::new(-x, y, -z),
            Vec3::new(x, y, -z),
        ],
    );
    mesh
}

pub fn plane(size: Vec2) -> MeshData {
    let h = size * 0.5;
    let mut mesh = MeshData::empty();
    push_quad(
        &mut mesh,
        [
            Vec3::new(-h.x, 0.0, h.y),
            Vec3::new(h.x, 0.0, h.y),
            Vec3::new(h.x, 0.0, -h.y),
            Vec3::new(-h.x, 0.0, -h.y),
        ],
    );
    mesh
}

pub fn wedge(size: Vec3) -> MeshData {
    let h = size * 0.5;
    let (x, y, z) = (h.x, h.y, h.z);
    let mut mesh = MeshData::empty();
    push_tri(
        &mut mesh,
        [
            Vec3::new(x, -y, -z),
            Vec3::new(x, y, -z),
            Vec3::new(x, -y, z),
        ],
    );
    push_tri(
        &mut mesh,
        [
            Vec3::new(-x, -y, -z),
            Vec3::new(-x, -y, z),
            Vec3::new(-x, y, -z),
        ],
    );
    push_quad(
        &mut mesh,
        [
            Vec3::new(-x, -y, -z),
            Vec3::new(x, -y, -z),
            Vec3::new(x, -y, z),
            Vec3::new(-x, -y, z),
        ],
    );
    push_quad(
        &mut mesh,
        [
            Vec3::new(x, -y, -z),
            Vec3::new(-x, -y, -z),
            Vec3::new(-x, y, -z),
            Vec3::new(x, y, -z),
        ],
    );
    push_quad(
        &mut mesh,
        [
            Vec3::new(-x, y, -z),
            Vec3::new(-x, -y, z),
            Vec3::new(x, -y, z),
            Vec3::new(x, y, -z),
        ],
    );
    mesh
}

/// Each side quad has one normal, so the wall shades faceted.
pub fn cylinder(radius: f32, height: f32, segments: u32) -> MeshData {
    let segments = segments.max(3);
    let mut mesh = MeshData::empty();
    side_wall(&mut mesh, radius, -height * 0.5, height * 0.5, segments);
    cap(&mut mesh, radius, height * 0.5, segments, true);
    cap(&mut mesh, radius, -height * 0.5, segments, false);
    mesh
}

/// `height` is the cylinder between the hemispheres, so the mesh is `height + 2 * radius` tall.
/// Each quad has one normal, so the mesh shades faceted.
pub fn capsule(radius: f32, height: f32, segments: u32) -> MeshData {
    let segments = segments.max(3);
    let half = height.max(0.0) * 0.5;
    let mut mesh = MeshData::empty();
    if half > 0.0 {
        side_wall(&mut mesh, radius, -half, half, segments);
    }
    hemisphere(&mut mesh, radius, half, segments, true);
    hemisphere(&mut mesh, radius, -half, segments, false);
    mesh
}

pub fn stairs(steps: u32, size: Vec3) -> MeshData {
    let steps = steps.max(1);
    let rise = size.y / steps as f32;
    let run = size.z / steps as f32;
    let mut mesh = MeshData::empty();
    let half = size * 0.5;
    for step in 0..steps {
        let height = (step + 1) as f32 * rise;
        let mut box_mesh = cuboid(Vec3::new(size.x, height, run));
        let shift = Vec3::new(
            0.0,
            -half.y + height * 0.5,
            -half.z + run * 0.5 + step as f32 * run,
        );
        let base = mesh.positions.len() as u32;
        for position in &mut box_mesh.positions {
            *position += shift;
        }
        mesh.positions.append(&mut box_mesh.positions);
        mesh.normals.append(&mut box_mesh.normals);
        mesh.uvs.append(&mut box_mesh.uvs);
        mesh.indices
            .extend(box_mesh.indices.iter().map(|index| index + base));
    }
    mesh
}

impl MeshData {
    fn empty() -> Self {
        Self {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
        }
    }
}

fn push_quad(mesh: &mut MeshData, corners: [Vec3; 4]) {
    let normal = face_normal(corners[0], corners[1], corners[2]);
    let base = mesh.positions.len() as u32;
    let uvs = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    for (corner, uv) in corners.into_iter().zip(uvs) {
        mesh.positions.push(corner);
        mesh.normals.push(normal);
        mesh.uvs.push(uv);
    }
    mesh.indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn push_tri(mesh: &mut MeshData, corners: [Vec3; 3]) {
    let normal = face_normal(corners[0], corners[1], corners[2]);
    let base = mesh.positions.len() as u32;
    let uvs = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 1.0),
    ];
    for (corner, uv) in corners.into_iter().zip(uvs) {
        mesh.positions.push(corner);
        mesh.normals.push(normal);
        mesh.uvs.push(uv);
    }
    mesh.indices.extend([base, base + 1, base + 2]);
}

fn face_normal(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    (b - a).cross(c - a).normalize_or_zero()
}

fn side_wall(mesh: &mut MeshData, radius: f32, y0: f32, y1: f32, segments: u32) {
    for index in 0..segments {
        let a0 = angle(index, segments);
        let a1 = angle(index + 1, segments);
        push_quad(
            mesh,
            [
                ring_point(radius, y0, a0),
                ring_point(radius, y0, a1),
                ring_point(radius, y1, a1),
                ring_point(radius, y1, a0),
            ],
        );
    }
}

fn cap(mesh: &mut MeshData, radius: f32, y: f32, segments: u32, up: bool) {
    let center = Vec3::new(0.0, y, 0.0);
    for index in 0..segments {
        let a0 = ring_point(radius, y, angle(index, segments));
        let a1 = ring_point(radius, y, angle(index + 1, segments));
        if up {
            push_tri(mesh, [center, a0, a1]);
        } else {
            push_tri(mesh, [center, a1, a0]);
        }
    }
}

fn hemisphere(mesh: &mut MeshData, radius: f32, center_y: f32, segments: u32, up: bool) {
    let stacks = segments;
    for stack in 0..stacks {
        let phi0 = stack as f32 / stacks as f32 * std::f32::consts::FRAC_PI_2;
        let phi1 = (stack + 1) as f32 / stacks as f32 * std::f32::consts::FRAC_PI_2;
        if stack == 0 {
            let pole = cap_point(center_y, radius, phi0, 0.0, up);
            for index in 0..segments {
                let a0 = cap_point(center_y, radius, phi1, angle(index, segments), up);
                let a1 = cap_point(center_y, radius, phi1, angle(index + 1, segments), up);
                if up {
                    push_tri(mesh, [pole, a0, a1]);
                } else {
                    push_tri(mesh, [pole, a1, a0]);
                }
            }
            continue;
        }
        for index in 0..segments {
            let a0 = angle(index, segments);
            let a1 = angle(index + 1, segments);
            let p00 = cap_point(center_y, radius, phi0, a0, up);
            let p01 = cap_point(center_y, radius, phi0, a1, up);
            let p10 = cap_point(center_y, radius, phi1, a0, up);
            let p11 = cap_point(center_y, radius, phi1, a1, up);
            if up {
                push_quad(mesh, [p10, p11, p01, p00]);
            } else {
                push_quad(mesh, [p00, p01, p11, p10]);
            }
        }
    }
}

fn cap_point(center_y: f32, radius: f32, phi: f32, theta: f32, up: bool) -> Vec3 {
    let horizontal = radius * phi.sin();
    let y = if up {
        center_y + radius * phi.cos()
    } else {
        center_y - radius * phi.cos()
    };
    Vec3::new(horizontal * theta.sin(), y, horizontal * theta.cos())
}

fn ring_point(radius: f32, y: f32, theta: f32) -> Vec3 {
    Vec3::new(radius * theta.sin(), y, radius * theta.cos())
}

fn angle(index: u32, segments: u32) -> f32 {
    index as f32 / segments as f32 * TAU
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};

    use super::{capsule, cuboid, cylinder, plane, stairs, wedge};

    const EPS: f32 = 1e-4;

    #[test]
    fn cuboid_is_24_verts_and_each_face_points_out() {
        let size = Vec3::new(2.0, 4.0, 6.0);
        let mesh = cuboid(size);
        assert_eq!(mesh.positions.len(), 24);
        assert_eq!(mesh.indices.len(), 36);
        assert_eq!(mesh.normals.len(), 24);
        assert_eq!(mesh.uvs.len(), 24);
        assert_inside(&mesh, size);
        let center = vertex_center(&mesh);
        for face in 0..6 {
            let normal = triangle_normal(&mesh, face * 6);
            let sample = mesh.positions[mesh.indices[face * 6] as usize];
            let stored = mesh.normals[mesh.indices[face * 6] as usize];
            assert!(
                normal.dot(sample - center) > 0.0,
                "face {face} normal {normal} stored {stored}"
            );
            assert!(normal.dot(stored) > 0.99, "face {face} stored {stored}");
        }
    }

    #[test]
    fn plane_is_an_xz_quad_with_up_normal() {
        let mesh = plane(Vec2::new(4.0, 6.0));
        assert_eq!(mesh.positions.len(), 4);
        assert_eq!(mesh.indices.len(), 6);
        for normal in &mesh.normals {
            assert_eq!(*normal, Vec3::Y);
        }
        for position in &mesh.positions {
            assert_eq!(position.y, 0.0);
            assert!(position.x.abs() <= 2.0 + EPS);
            assert!(position.z.abs() <= 3.0 + EPS);
        }
        let normal = triangle_normal(&mesh, 0);
        assert!(normal.dot(Vec3::Y) > 0.99, "{normal}");
        assert_indices(&mesh);
    }

    #[test]
    fn other_primitives_stay_inside_their_bounds() {
        let wedge_size = Vec3::new(2.0, 1.0, 3.0);
        let wedge_mesh = wedge(wedge_size);
        assert_inside(&wedge_mesh, wedge_size);
        assert_outward(&wedge_mesh);

        let cylinder_mesh = cylinder(0.5, 2.0, 0);
        let cylinder_3 = cylinder(0.5, 2.0, 3);
        assert_eq!(cylinder_mesh.indices.len(), cylinder_3.indices.len());
        assert_inside_box(
            &cylinder_mesh,
            Vec3::new(-0.5, -1.0, -0.5),
            Vec3::new(0.5, 1.0, 0.5),
        );
        assert_outward(&cylinder_mesh);

        let capsule_mesh = capsule(0.4, 1.2, 1);
        let capsule_3 = capsule(0.4, 1.2, 3);
        assert_eq!(capsule_mesh.indices.len(), capsule_3.indices.len());
        assert_inside_box(
            &capsule_mesh,
            Vec3::new(-0.4, -1.0, -0.4),
            Vec3::new(0.4, 1.0, 0.4),
        );
        assert_outward(&capsule_mesh);

        let stair_size = Vec3::new(2.0, 1.5, 3.0);
        let stair_mesh = stairs(0, stair_size);
        let stair_one = stairs(1, stair_size);
        assert_eq!(stair_mesh.indices.len(), stair_one.indices.len());
        assert_inside(&stair_mesh, stair_size);
        let solid = stairs(4, stair_size);
        assert_inside(&solid, stair_size);
        let half = stair_size * 0.5;
        assert!(
            solid.positions.iter().any(|position| {
                (position.y + half.y).abs() <= EPS && (position.z - half.z).abs() <= EPS
            }),
            "top step does not reach the base"
        );
    }

    fn assert_inside(mesh: &crate::assets::MeshData, size: Vec3) {
        let half = size * 0.5;
        assert_inside_box(mesh, -half, half);
    }

    fn assert_inside_box(mesh: &crate::assets::MeshData, min: Vec3, max: Vec3) {
        assert_indices(mesh);
        for position in &mesh.positions {
            assert!(
                position.x >= min.x - EPS && position.x <= max.x + EPS,
                "{position}"
            );
            assert!(
                position.y >= min.y - EPS && position.y <= max.y + EPS,
                "{position}"
            );
            assert!(
                position.z >= min.z - EPS && position.z <= max.z + EPS,
                "{position}"
            );
        }
    }

    fn assert_indices(mesh: &crate::assets::MeshData) {
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert_eq!(mesh.positions.len(), mesh.uvs.len());
        for index in &mesh.indices {
            assert!(
                (*index as usize) < mesh.positions.len(),
                "index {index} len {}",
                mesh.positions.len()
            );
        }
    }

    fn assert_outward(mesh: &crate::assets::MeshData) {
        let center = vertex_center(mesh);
        let mut index = 0;
        while index + 2 < mesh.indices.len() {
            let normal = triangle_normal(mesh, index);
            let a = mesh.positions[mesh.indices[index] as usize];
            let b = mesh.positions[mesh.indices[index + 1] as usize];
            let c = mesh.positions[mesh.indices[index + 2] as usize];
            let centroid = (a + b + c) / 3.0;
            assert!(
                normal.dot(centroid - center) > 0.0,
                "normal {normal} centroid {centroid} center {center}"
            );
            index += 3;
        }
    }

    fn vertex_center(mesh: &crate::assets::MeshData) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for position in &mesh.positions {
            sum += *position;
        }
        sum / mesh.positions.len() as f32
    }

    fn triangle_normal(mesh: &crate::assets::MeshData, index: usize) -> Vec3 {
        let a = mesh.positions[mesh.indices[index] as usize];
        let b = mesh.positions[mesh.indices[index + 1] as usize];
        let c = mesh.positions[mesh.indices[index + 2] as usize];
        (b - a).cross(c - a).normalize()
    }
}
