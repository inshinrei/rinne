use glam::Vec3;

use super::{box_at, budgets, document, expect_kind, near, plan, plan_at};
use crate::level::{FogDesc, LevelErrorKind, MaterialDesc, parse_level, plan_level};
use crate::mem::MemBudgets;
use crate::physics::SurfaceTag;

#[test]
fn unknown_material_and_bad_sizes_name_the_entry_path() {
    expect_kind(
        plan_at(
            "(0.0, 8.0, 0.0)",
            &box_at(
                "(0.0, 0.0, 0.0)",
                "(1.0, 1.0, 1.0)",
                "(0.0, 0.0, 0.0)",
                "nope",
            ),
        ),
        LevelErrorKind::Material,
        "entries[0]",
    );
    expect_kind(
        plan_at(
            "(0.0, 8.0, 0.0)",
            &box_at(
                "(0.0, 0.0, 0.0)",
                "(0.0, 1.0, 1.0)",
                "(0.0, 0.0, 0.0)",
                "grey",
            ),
        ),
        LevelErrorKind::Range,
        "entries[0]",
    );
    expect_kind(
        plan_at(
            "(0.0, 8.0, 0.0)",
            r#"Stairs(at: (0.0, 0.0, 0.0), steps: 0, step_h: 0.2, step_d: 0.3, width: 1.0, yaw_deg: 0.0, mat: "grey", smooth_collider: false)"#,
        ),
        LevelErrorKind::Range,
        "entries[0]",
    );
    let mut boxes = String::new();
    for _ in 0..12 {
        boxes.push_str(&box_at(
            "(0.0, 0.0, 0.0)",
            "(1.0, 1.0, 1.0)",
            "(0.0, 0.0, 0.0)",
            "grey",
        ));
        boxes.push(',');
    }
    boxes.push_str(
        r#"Group(name: "g", offset: (0.0, 0.0, 0.0), entries: [
            Box(at: (0.0, 0.0, 0.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey"),
            Box(at: (0.0, 0.0, 0.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey"),
            Box(at: (0.0, 0.0, 0.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey"),
            Box(at: (0.0, 0.0, 0.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "missing"),
        ])"#,
    );
    expect_kind(
        plan_at("(0.0, 8.0, 0.0)", &boxes),
        LevelErrorKind::Material,
        "entries[12].Group.entries[3]",
    );
    expect_kind(
        plan_at(
            "(0.0, 8.0, 0.0)",
            r#"Repeat(count: 2, step: (1.0, 0.0, 0.0), entry: Box(at: (0.0, 0.0, 0.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "missing"))"#,
        ),
        LevelErrorKind::Material,
        "entries[0].Repeat.entry",
    );
}

#[test]
fn spawn_on_a_box_face_is_allowed_and_the_interior_is_not() {
    let box_entry = box_at(
        "(1.0, 2.0, 3.0)",
        "(2.0, 4.0, 6.0)",
        "(0.0, 0.0, 0.0)",
        "grey",
    );
    assert!(plan_at("(1.0, 4.0, 3.0)", &box_entry).is_ok());
    expect_kind(
        plan_at("(1.0, 3.9, 3.0)", &box_entry),
        LevelErrorKind::Spawn,
        "spawn",
    );
    let turned = box_at(
        "(0.0, 0.0, 0.0)",
        "(4.0, 2.0, 2.0)",
        "(0.0, 90.0, 0.0)",
        "grey",
    );
    expect_kind(
        plan_at("(0.0, 0.0, 1.5)", &turned),
        LevelErrorKind::Spawn,
        "spawn",
    );
    assert!(plan_at("(0.0, 1.0, 0.0)", &turned).is_ok());
    let ramp = r#"Ramp(at: (0.0, 0.0, 0.0), size: (2.0, 2.0, 2.0), yaw_deg: 0.0, mat: "grey")"#;
    assert!(plan_at("(0.0, 0.0, 0.0)", ramp).is_ok());
    expect_kind(
        plan_at("(0.0, -0.5, 0.0)", ramp),
        LevelErrorKind::Spawn,
        "spawn",
    );
    let cylinder = r#"Cylinder(at: (0.0, 1.0, 0.0), r: 1.0, h: 2.0, mat: "grey")"#;
    assert!(plan_at("(0.0, 2.0, 0.0)", cylinder).is_ok());
    expect_kind(
        plan_at("(0.0, 1.0, 0.0)", cylinder),
        LevelErrorKind::Spawn,
        "spawn",
    );
    let stairs = r#"Stairs(at: (0.0, 0.0, 0.0), steps: 4, step_h: 0.25, step_d: 0.5, width: 2.0, yaw_deg: 0.0, mat: "grey", smooth_collider: false)"#;
    assert!(plan_at("(0.0, -0.25, -0.75)", stairs).is_ok());
    expect_kind(
        plan_at("(0.0, -0.375, -0.75)", stairs),
        LevelErrorKind::Spawn,
        "spawn",
    );
}

#[test]
fn a_non_finite_spawn_is_an_error_before_any_solid_is_returned() {
    let mut desc = parse_level(&document(
        "(0.0, 8.0, 0.0)",
        "",
        &box_at(
            "(0.0, 0.0, 0.0)",
            "(1.0, 1.0, 1.0)",
            "(0.0, 0.0, 0.0)",
            "grey",
        ),
    ))
    .unwrap();
    desc.spawn.pos = [f32::NAN, 0.0, 0.0];
    expect_kind(
        plan_level(&desc, &MemBudgets::default()),
        LevelErrorKind::Spawn,
        "spawn",
    );
}

#[test]
fn budgets_count_the_root_and_stop_before_expand_grows_past_the_cap() {
    let one = box_at(
        "(0.0, 0.0, 0.0)",
        "(1.0, 1.0, 1.0)",
        "(0.0, 0.0, 0.0)",
        "grey",
    );
    let two = format!("{one}, {one}");
    let tight = budgets(2, 4096);
    let desc = parse_level(&document("(0.0, 8.0, 0.0)", "", &one)).unwrap();
    assert!(plan_level(&desc, &tight).is_ok());
    let desc = parse_level(&document("(0.0, 8.0, 0.0)", "", &two)).unwrap();
    expect_kind(
        plan_level(&desc, &tight),
        LevelErrorKind::Budget,
        "entries[1]",
    );
    let stairs = r#"Stairs(at: (0.0, 0.0, 0.0), steps: 4, step_h: 0.2, step_d: 0.3, width: 1.0, yaw_deg: 0.0, mat: "grey", smooth_collider: false)"#;
    let desc = parse_level(&document("(0.0, 8.0, 0.0)", "", stairs)).unwrap();
    expect_kind(
        plan_level(&desc, &budgets(16, 3)),
        LevelErrorKind::Budget,
        "entries[0]",
    );
    let wide = format!(
        r#"Repeat(count: 4097, step: (1.0, 0.0, 0.0), entry: {})"#,
        box_at(
            "(0.0, 0.0, 0.0)",
            "(1.0, 1.0, 1.0)",
            "(0.0, 0.0, 0.0)",
            "grey"
        )
    );
    expect_kind(
        plan_at("(0.0, 8.0, 0.0)", &wide),
        LevelErrorKind::Budget,
        "entries[0]",
    );
}

#[test]
fn version_mismatch_is_not_a_parse_error() {
    let bad = document("(0.0, 8.0, 0.0)", "", "").replace("version: 1", "version: 2");
    let err = parse_level(&bad).expect_err("version");
    assert_eq!(err.kind, LevelErrorKind::Version);
    assert_eq!(err.path, "version");
    assert!(err.to_string().contains("version"));
    let err = parse_level("this is not a level").expect_err("parse");
    assert_eq!(err.kind, LevelErrorKind::Parse);
    assert_eq!(err.path, "level");
    assert!(err.to_string().starts_with("level"));
    let leftover = document("(0.0, 8.0, 0.0)", "nope: 1,", "");
    let err = parse_level(&leftover).expect_err("parse");
    assert_eq!(err.kind, LevelErrorKind::Parse);
    let only_version = "(version: 9, nope: true)";
    let err = parse_level(only_version).expect_err("version");
    assert_eq!(err.kind, LevelErrorKind::Version);
    let extra_field = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"Box(at: (0.0, 0.0, 0.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey", nope: 1)"#,
    );
    let err = parse_level(&extra_field).expect_err("field");
    assert_eq!(err.kind, LevelErrorKind::Parse);
}

#[test]
fn fog_and_zones_are_stored_and_add_no_solid() {
    let extra = r#"
        fog: Some((density: 0.25, start: 4.0)),
        zones: [(
            id: 3,
            name: "pit",
            min: (0.0, 0.0, 0.0),
            max: (1.0, 2.0, 3.0),
            teleport_pos: (0.0, 1.0, 0.0),
            teleport_yaw_deg: 90.0,
            label_at: (0.5, 1.0, 0.5),
        )],
    "#;
    let text = document(
        "(0.0, 8.0, 0.0)",
        extra,
        &box_at(
            "(0.0, 0.0, 0.0)",
            "(1.0, 1.0, 1.0)",
            "(0.0, 0.0, 0.0)",
            "grey",
        ),
    );
    let desc = parse_level(&text).unwrap();
    let planned = plan_level(&desc, &MemBudgets::default()).unwrap();
    assert_eq!(
        planned.fog,
        Some(FogDesc {
            density: 0.25,
            start: 4.0
        })
    );
    assert_eq!(planned.zones.len(), 1);
    assert_eq!(planned.zones[0].id, 3);
    assert_eq!(planned.zones[0].name, "pit");
    near(planned.zones[0].max, Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(planned.solids.len(), 1);
    near(planned.sun.color, Vec3::new(0.2, 0.3, 0.4));
    assert_eq!(planned.sun.intensity, 2.0);
    assert_eq!(planned.spawn.yaw_deg, 15.0);
    assert!(!planned.materials[0].grid);
    assert!(planned.materials[1].grid);
}

#[test]
fn an_omitted_tag_defaults_and_bits_make_material_eq() {
    let tagged = r#"Box(at: (0.0, 0.0, 0.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey", tag: (climbable: true))"#;
    let solid = &plan(tagged).solids[0];
    assert_eq!(
        solid.tag,
        SurfaceTag {
            climbable: true,
            ..SurfaceTag::default()
        }
    );
    let nan = MaterialDesc {
        base_color: [f32::NAN, 0.0, 0.0, 1.0],
        grid: false,
    };
    assert_eq!(nan, nan);
    assert_ne!(nan, MaterialDesc { grid: true, ..nan });
}

#[test]
fn a_nested_empty_repeat_stops_at_the_entity_budget() {
    let nested = r#"Repeat(count: 2, step: (1.0, 0.0, 0.0), entry: Repeat(count: 4000000000, step: (1.0, 0.0, 0.0), entry: Group(name: "empty", offset: (0.0, 0.0, 0.0), entries: [])))"#;
    expect_kind(
        plan_at("(0.0, 8.0, 0.0)", nested),
        LevelErrorKind::Budget,
        "entries[0]",
    );
}

#[test]
fn a_plan_reserves_only_the_solids_it_adds() {
    let desc = parse_level(&document(
        "(0.0, 8.0, 0.0)",
        "",
        &box_at(
            "(0.0, 0.0, 0.0)",
            "(1.0, 1.0, 1.0)",
            "(0.0, 0.0, 0.0)",
            "grey",
        ),
    ))
    .expect("parse");
    let mut planned = crate::level::LevelPlan::default();
    super::super::plan::fill(&mut planned, &desc, &MemBudgets::default(), 1_000, 0).expect("fill");
    assert_eq!(planned.solids.len(), 1);
    assert!(
        planned.solids.capacity() < 64,
        "{}",
        planned.solids.capacity()
    );
}

#[test]
fn empty_repeats_and_stair_steps_stop_at_the_entity_budget() {
    let empty = r#"Repeat(count: 4000000000, step: (1.0, 0.0, 0.0), entry: Group(name: "empty", offset: (0.0, 0.0, 0.0), entries: []))"#;
    expect_kind(
        plan_at("(0.0, 8.0, 0.0)", empty),
        LevelErrorKind::Budget,
        "entries[0]",
    );
    let stairs = r#"Stairs(at: (0.0, 0.0, 0.0), steps: 4000000000, step_h: 0.2, step_d: 0.3, width: 1.0, yaw_deg: 0.0, mat: "grey", smooth_collider: true)"#;
    expect_kind(
        plan_at("(0.0, 8.0, 0.0)", stairs),
        LevelErrorKind::Budget,
        "entries[0]",
    );
}

#[test]
fn a_degenerate_hull_is_a_range_error() {
    let tiny = r#"Cylinder(at: (0.0, 1.0, 0.0), r: 1.0e-20, h: 1.0, mat: "grey")"#;
    expect_kind(
        plan_at("(0.0, 8.0, 0.0)", tiny),
        LevelErrorKind::Range,
        "entries[0]",
    );
    let huge = r#"Ramp(at: (0.0, 0.0, 0.0), size: (3.0e38, 1.0, 1.0), yaw_deg: 0.0, mat: "grey")"#;
    expect_kind(
        plan_at("(0.0, 8.0, 0.0)", huge),
        LevelErrorKind::Range,
        "entries[0]",
    );
    let wide = r#"Cylinder(at: (0.0, 1.0, 0.0), r: 3.0e38, h: 1.0, mat: "grey")"#;
    expect_kind(
        plan_at("(0.0, 8.0, 0.0)", wide),
        LevelErrorKind::Range,
        "entries[0]",
    );
}

#[test]
fn a_hull_above_the_coordinate_limit_is_rejected() {
    let far = 1.5e19;
    let span = 2.0e12;
    let points = [
        Vec3::new(far, 0.0, 0.0),
        Vec3::new(far + span, 0.0, 0.0),
        Vec3::new(far, span, 0.0),
        Vec3::new(far, 0.0, span),
    ];
    assert!(!crate::physics::convex_hull_ok(
        &points,
        glam::Affine3A::IDENTITY,
    ));
}

#[test]
fn sun_material_and_spawn_yaw_must_be_finite() {
    let mut desc = parse_level(&document("(0.0, 8.0, 0.0)", "", "")).unwrap();
    desc.sun.intensity = f32::NAN;
    expect_kind(
        plan_level(&desc, &MemBudgets::default()),
        LevelErrorKind::Range,
        "sun",
    );
    desc = parse_level(&document("(0.0, 8.0, 0.0)", "", "")).unwrap();
    desc.spawn.yaw_deg = f32::NAN;
    expect_kind(
        plan_level(&desc, &MemBudgets::default()),
        LevelErrorKind::Range,
        "spawn",
    );
    desc = parse_level(&document("(0.0, 8.0, 0.0)", "", "")).unwrap();
    desc.materials.get_mut("grey").unwrap().base_color[0] = f32::NAN;
    expect_kind(
        plan_level(&desc, &MemBudgets::default()),
        LevelErrorKind::Range,
        "grey",
    );
}
