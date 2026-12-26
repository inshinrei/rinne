mod faults;
mod keep;
mod load;
mod shape;
mod show;

use glam::{Quat, Vec3};

use super::{LevelErrorKind, LevelPlan, parse_level, plan_level};
use crate::mem::MemBudgets;

pub(super) fn budgets(entities: u32, colliders: u32) -> MemBudgets {
    MemBudgets {
        max_entities: entities,
        max_colliders: colliders,
        ..MemBudgets::default()
    }
}

pub(super) fn document(spawn: &str, extra: &str, entries: &str) -> String {
    format!(
        r#"(
            version: 1,
            name: "range",
            spawn: (pos: {spawn}, yaw_deg: 15.0),
            sun: (dir: (0.0, -1.0, 0.0), color: (0.2, 0.3, 0.4), intensity: 2.0),
            {extra}
            materials: {{
                "grey": (base_color: (0.5, 0.5, 0.5, 1.0)),
                "red": (base_color: (1.0, 0.0, 0.0, 1.0), grid: true),
            }},
            entries: [{entries}],
        )"#
    )
}

pub(super) fn plan(entries: &str) -> LevelPlan {
    let desc = parse_level(&document("(0.0, 8.0, 0.0)", "", entries)).expect("parse");
    plan_level(&desc, &MemBudgets::default()).expect("plan")
}

pub(super) fn plan_at(spawn: &str, entries: &str) -> Result<LevelPlan, super::LevelError> {
    let desc = parse_level(&document(spawn, "", entries)).expect("parse");
    plan_level(&desc, &MemBudgets::default())
}

pub(super) fn expect_kind(
    result: Result<LevelPlan, super::LevelError>,
    kind: LevelErrorKind,
    path: &str,
) {
    let err = result.expect_err("error");
    assert_eq!(err.kind, kind);
    assert_eq!(err.path, path);
    assert!(err.to_string().starts_with(path), "{}", err);
}

pub(super) fn box_at(at: &str, size: &str, rot: &str, mat: &str) -> String {
    format!(r#"Box(at: {at}, size: {size}, rot_deg: {rot}, mat: "{mat}")"#)
}

pub(super) fn near(a: Vec3, b: Vec3) {
    assert!((a - b).length_squared() < 1.0e-8, "{a} vs {b}");
}

pub(super) fn same_rot(a: Quat, b: Quat) {
    assert!(a.dot(b).abs() > 1.0 - 1.0e-5, "{a} vs {b}");
}

pub(super) fn unique_len(points: &[Vec3]) -> usize {
    let mut count = 0;
    for (index, point) in points.iter().enumerate() {
        let seen = points[..index]
            .iter()
            .any(|have| (*have - *point).length_squared() <= 1.0e-12);
        if !seen {
            count += 1;
        }
    }
    count
}

pub(super) fn chunk_bounds(chunk: &[Vec3]) -> (Vec3, Vec3) {
    let mut min = chunk[0];
    let mut max = chunk[0];
    for point in &chunk[1..] {
        min = min.min(*point);
        max = max.max(*point);
    }
    (min, max)
}
