use glam::Vec3;

#[test]
fn walk_smoke_logs_the_sprint_feet() {
    let out = super::run("walk", None);
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let (pos, speed) = feet_after(&err);
    let (expect, expect_speed) = expected_walk();
    let miss = pos - expect;
    assert!(miss.length() < 1.0e-3, "{pos:?} {expect:?} {err}");
    assert!(
        (speed - expect_speed).abs() < 1.0e-3,
        "{speed} {expect_speed} {err}"
    );
}

#[test]
fn pace_smoke_logs_the_tuned_walk_speed() {
    let out = super::run_tuned("pace", "(version: 1, ground: (walk_speed: 8.0,))\n");
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let (pos, speed) = feet_after(&err);
    let (expect, expect_speed) = expected_feet(false, 8.0);
    let (_, walk_speed) = expected_feet(false, 4.0);
    assert!(expect_speed > walk_speed, "{expect_speed} {walk_speed}");
    let miss = pos - expect;
    assert!(miss.length() < 1.0e-3, "{pos:?} {expect:?} {err}");
    assert!(
        (speed - expect_speed).abs() < 1.0e-3,
        "{speed} {expect_speed} {err}"
    );
}

fn expected_walk() -> (Vec3, f32) {
    expected_feet(true, 4.0)
}

fn expected_feet(sprint: bool, walk_speed: f32) -> (Vec3, f32) {
    use rinne::camera::CameraRig;
    use rinne::character::Character;
    use rinne::parkour::{GroundTun, MoveIntent, tick};
    use rinne::platform::{KeyCode, RawInput};
    use rinne::render::CameraView;

    let mut input = rinne::input::Input::default();
    input.handle(&RawInput::Key {
        code: KeyCode::KeyW,
        pressed: true,
    });
    if sprint {
        input.handle(&RawInput::Key {
            code: KeyCode::ShiftLeft,
            pressed: true,
        });
    }
    let yaw = CameraRig::from_rotation(CameraView::default().rot).yaw;
    let frame = input.latch(yaw, 0.0);
    let intent = MoveIntent::from_input(&frame);
    let ground = GroundTun {
        walk_speed,
        ..GroundTun::default()
    };
    let mut character = Character::default();
    let dt = 1.0 / 120.0;
    for _ in 0..120 {
        tick(&mut character, &intent, &ground, dt);
    }
    let vel = character.vel;
    (character.pos, Vec3::new(vel.x, 0.0, vel.z).length())
}

fn feet_after(err: &str) -> (Vec3, f32) {
    let Some((_, rest)) = err.split_once("walk_feet ") else {
        panic!("{err}");
    };
    let mut nums = rest.split_whitespace();
    let parse = |token: Option<&str>| {
        token
            .unwrap_or_else(|| panic!("walk_feet missing in {err}"))
            .parse::<f32>()
            .unwrap_or_else(|_| panic!("walk_feet is not a number in {err}"))
    };
    (
        Vec3::new(parse(nums.next()), parse(nums.next()), parse(nums.next())),
        parse(nums.next()),
    )
}
