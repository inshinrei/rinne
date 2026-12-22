use glam::{Vec2, Vec3};

use crate::character::Character;
use crate::diag::{AllocTag, NoAllocGuard, thread_stats};
use crate::input::{Action, ActionSet, InputFrame};

use super::{GroundTun, MoveIntent, Tunables, tick};

const DT_120: f32 = 1.0 / 120.0;
const DT_60: f32 = 1.0 / 60.0;

fn frame(yaw: f32, axis: Vec2) -> InputFrame {
    InputFrame {
        look_yaw: yaw,
        move_axis: axis,
        ..InputFrame::default()
    }
}

fn wish(dir: Vec3, mag: f32, sprint: bool) -> MoveIntent {
    MoveIntent {
        wish_dir: dir,
        wish_mag: mag,
        sprint_held: sprint,
        ..MoveIntent::default()
    }
}

fn horizontal_speed(character: &Character) -> f32 {
    Vec3::new(character.vel.x, 0.0, character.vel.z).length()
}

fn hold(character: &mut Character, intent: &MoveIntent, dt: f32, ticks: u32) {
    let ground = GroundTun::default();
    for _ in 0..ticks {
        tick(character, intent, &ground, dt);
    }
}

fn near(got: Vec3, expect: Vec3) {
    let miss = (got - expect).length();
    assert!(miss < 1.0e-4, "{got:?} {expect:?} {miss}");
}

fn speed_near(speed: f32, target: f32) {
    assert!((speed - target).abs() <= target * 0.02, "{speed} {target}");
}

#[test]
fn defaults_match_the_ground_table() {
    let ground = GroundTun::default();
    assert_eq!(ground.walk_speed, 4.0);
    assert_eq!(ground.sprint_speed, 7.5);
    assert_eq!(ground.accel, 10.0);
    assert_eq!(ground.friction, 8.0);
    assert_eq!(ground.stop_speed, 1.5);
    assert_eq!(ground.turn_rate, 720.0);
    assert_eq!(ground.sprint_cone, 50.0);
    let tunables = Tunables::default();
    assert_eq!(tunables.version, 1);
    assert_eq!(tunables.ground, ground);
}

#[test]
fn default_intent_is_idle() {
    assert_eq!(
        MoveIntent::default(),
        MoveIntent {
            wish_dir: Vec3::ZERO,
            wish_mag: 0.0,
            jump_pressed: false,
            jump_held: false,
            crouch_pressed: false,
            crouch_held: false,
            sprint_held: false,
            dash_pressed: false,
            interact_pressed: false,
            look_yaw: 0.0,
            look_pitch: 0.0,
        }
    );
}

#[test]
fn yaw_and_axis_pick_the_camera_plane() {
    let cases = [
        (0.0, Vec2::new(0.0, 1.0), Vec3::new(0.0, 0.0, -1.0)),
        (
            std::f32::consts::FRAC_PI_2,
            Vec2::new(0.0, 1.0),
            Vec3::new(-1.0, 0.0, 0.0),
        ),
        (0.0, Vec2::new(1.0, 0.0), Vec3::X),
        (0.0, Vec2::new(-1.0, 0.0), Vec3::NEG_X),
        (0.0, Vec2::new(0.0, -1.0), Vec3::Z),
    ];
    for (yaw, axis, expect) in cases {
        let intent = MoveIntent::from_input(&frame(yaw, axis));
        near(intent.wish_dir, expect);
        assert!(
            (intent.wish_mag - 1.0).abs() < 1.0e-4,
            "{}",
            intent.wish_mag
        );
    }
}

#[test]
fn a_diagonal_axis_stays_on_the_plane() {
    let intent = MoveIntent::from_input(&frame(0.0, Vec2::new(0.6, 0.8)));
    near(intent.wish_dir, Vec3::new(0.6, 0.0, -0.8));
    assert!(
        (intent.wish_mag - 1.0).abs() < 1.0e-4,
        "{}",
        intent.wish_mag
    );
}

#[test]
fn a_zero_axis_has_no_wish() {
    let intent = MoveIntent::from_input(&frame(0.4, Vec2::ZERO));
    assert_eq!(intent.wish_mag, 0.0);
    assert_eq!(intent.wish_dir, Vec3::ZERO);
}

#[test]
fn buttons_and_look_copy_from_the_frame() {
    let frame = InputFrame {
        look_yaw: 0.4,
        look_pitch: -0.2,
        held: ActionSet::empty().with(Action::Sprint),
        pressed: ActionSet::empty().with(Action::Jump),
        ..InputFrame::default()
    };
    let intent = MoveIntent::from_input(&frame);
    assert!(intent.sprint_held);
    assert!(intent.jump_pressed);
    assert!(!intent.jump_held);
    assert!(!intent.crouch_pressed);
    assert!(!intent.crouch_held);
    assert!(!intent.dash_pressed);
    assert!(!intent.interact_pressed);
    assert_eq!(intent.look_yaw, 0.4);
    assert_eq!(intent.look_pitch, -0.2);
}

#[test]
fn three_seconds_reaches_walk_and_sprint() {
    for (dt, ticks) in [(DT_120, 360), (DT_60, 180)] {
        let mut walk = Character::default();
        hold(&mut walk, &wish(Vec3::NEG_Z, 1.0, false), dt, ticks);
        speed_near(horizontal_speed(&walk), 4.0);
        assert_eq!(walk.pos.y, 0.0);
        assert!(walk.pos.z < 0.0, "{}", walk.pos.z);

        let mut sprint = Character::default();
        hold(&mut sprint, &wish(Vec3::NEG_Z, 1.0, true), dt, ticks);
        speed_near(horizontal_speed(&sprint), 7.5);
        assert_eq!(sprint.pos.y, 0.0);
        assert!(sprint.pos.z < 0.0, "{}", sprint.pos.z);
    }
}

#[test]
fn a_sideways_sprint_hold_does_not_sprint_on_the_first_tick() {
    let ground = GroundTun::default();
    let mut strafe = Character::default();
    tick(&mut strafe, &wish(Vec3::X, 1.0, true), &ground, DT_120);
    let mut walk = Character::default();
    tick(&mut walk, &wish(Vec3::X, 1.0, false), &ground, DT_120);
    let mut sprint = Character::default();
    tick(&mut sprint, &wish(Vec3::NEG_Z, 1.0, true), &ground, DT_120);
    let strafe_speed = horizontal_speed(&strafe);
    assert!((strafe_speed - horizontal_speed(&walk)).abs() < 1.0e-4);
    assert!(strafe_speed < horizontal_speed(&sprint));
}

#[test]
fn releasing_input_stops_and_stays_stopped() {
    let mut character = Character::default();
    hold(&mut character, &wish(Vec3::NEG_Z, 1.0, false), DT_120, 360);
    hold(&mut character, &MoveIntent::default(), DT_120, 240);
    assert!(horizontal_speed(&character) < 1.0e-3);
    tick(
        &mut character,
        &MoveIntent::default(),
        &GroundTun::default(),
        DT_120,
    );
    assert_eq!(horizontal_speed(&character), 0.0);
}

#[test]
fn one_forward_tick_pins_vertical_and_still_moves() {
    let mut character = Character {
        pos: Vec3::new(0.0, 3.0, 0.0),
        vel: Vec3::new(0.0, 9.0, 0.0),
        ..Character::default()
    };
    tick(
        &mut character,
        &wish(Vec3::NEG_Z, 1.0, false),
        &GroundTun::default(),
        DT_120,
    );
    assert_eq!(character.pos.y, 0.0);
    assert_eq!(character.vel.y, 0.0);
    assert!(character.pos.z < 0.0, "{}", character.pos.z);
}

#[test]
fn facing_turns_toward_the_wish_and_holds_when_the_rate_is_zero() {
    let mut turning = Character::default();
    hold(&mut turning, &wish(Vec3::X, 1.0, false), DT_120, 15);
    near(turning.facing, Vec3::X);

    let ground = GroundTun {
        turn_rate: 0.0,
        ..GroundTun::default()
    };
    let mut stuck = Character::default();
    for _ in 0..15 {
        tick(&mut stuck, &wish(Vec3::X, 1.0, false), &ground, DT_120);
    }
    assert_eq!(stuck.facing, Vec3::NEG_Z);
}

#[test]
fn zero_wish_leaves_facing_alone() {
    let mut character = Character {
        facing: Vec3::X,
        ..Character::default()
    };
    tick(
        &mut character,
        &MoveIntent::default(),
        &GroundTun::default(),
        DT_120,
    );
    assert_eq!(character.facing, Vec3::X);
}

#[test]
fn a_direct_wish_above_one_stays_on_the_table_speed() {
    let mut fast = Character::default();
    hold(&mut fast, &wish(Vec3::NEG_Z, 2.0, false), DT_120, 360);
    speed_near(horizontal_speed(&fast), 4.0);
    let mut sprint = Character::default();
    hold(&mut sprint, &wish(Vec3::NEG_Z, 2.0, true), DT_120, 360);
    speed_near(horizontal_speed(&sprint), 7.5);
    let mut wild = Character::default();
    tick(
        &mut wild,
        &wish(Vec3::NEG_Z, f32::INFINITY, true),
        &GroundTun::default(),
        DT_120,
    );
    assert_eq!(wild.pos, Vec3::ZERO);
    assert_eq!(wild.vel, Vec3::ZERO);
    assert_eq!(wild.facing, Vec3::NEG_Z);
}

#[test]
fn a_long_axis_clamps_the_wish_to_one() {
    let intent = MoveIntent::from_input(&frame(0.0, Vec2::new(2.0, 0.0)));
    near(intent.wish_dir, Vec3::X);
    assert!(
        (intent.wish_mag - 1.0).abs() < 1.0e-4,
        "{}",
        intent.wish_mag
    );
    let long = MoveIntent::from_input(&frame(0.0, Vec2::new(3.0, 4.0)));
    near(long.wish_dir, Vec3::new(0.6, 0.0, -0.8));
    assert!((long.wish_mag - 1.0).abs() < 1.0e-4, "{}", long.wish_mag);
    let mut character = Character::default();
    hold(&mut character, &intent, DT_120, 360);
    speed_near(horizontal_speed(&character), 4.0);
}

#[test]
fn a_non_finite_axis_is_idle() {
    for axis in [Vec2::new(f32::NAN, 1.0), Vec2::new(f32::INFINITY, 0.0)] {
        let intent = MoveIntent::from_input(&frame(0.0, axis));
        assert_eq!(intent.wish_mag, 0.0);
        assert_eq!(intent.wish_dir, Vec3::ZERO);
        let mut character = Character::default();
        tick(&mut character, &intent, &GroundTun::default(), DT_120);
        assert_eq!(character.pos, Vec3::ZERO);
        assert_eq!(character.vel, Vec3::ZERO);
        assert_eq!(character.facing, Vec3::NEG_Z);
    }
}

#[test]
fn a_non_positive_dt_pins_y_and_does_not_move() {
    for dt in [0.0, -1.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        let mut character = Character {
            pos: Vec3::new(1.0, 3.0, 2.0),
            vel: Vec3::new(4.0, 9.0, -1.0),
            facing: Vec3::X,
        };
        tick(
            &mut character,
            &wish(Vec3::NEG_Z, 1.0, true),
            &GroundTun::default(),
            dt,
        );
        assert_eq!(character.pos, Vec3::new(1.0, 0.0, 2.0));
        assert_eq!(character.vel, Vec3::new(4.0, 0.0, -1.0));
        assert_eq!(character.facing, Vec3::X);
    }
}

#[test]
fn tick_and_from_input_allocate_nothing() {
    let before = thread_stats(AllocTag::Ours);
    let _probe = Vec::<u8>::with_capacity(8);
    let after = thread_stats(AllocTag::Ours);
    assert!(
        after.allocs > before.allocs,
        "CountingAlloc is not installed for this test"
    );

    let sample = frame(0.0, Vec2::new(0.0, 1.0));
    let ground = GroundTun::default();
    let intent = MoveIntent::from_input(&sample);
    let mut character = Character::default();
    tick(&mut character, &intent, &ground, DT_120);

    {
        let _guard = NoAllocGuard::new("from_input");
        let again = MoveIntent::from_input(&sample);
        assert!(again.wish_mag > 0.0);
    }
    {
        let _guard = NoAllocGuard::new("tick");
        tick(&mut character, &intent, &ground, DT_120);
        assert!(character.pos.z < 0.0);
    }
}
