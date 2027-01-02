use glam::{Affine3A, Vec3};
use rinne::character::{Body, Recover, tick_recover};
use rinne::input::{Action, Input};
use rinne::mem::MemBudgets;
use rinne::physics::{ColliderShape, PhysicsWorld, SurfaceTag};
use rinne::platform::{KeyCode, RawInput};

#[test]
fn key_r_reset_returns_to_the_last_safe_position() {
    let mut world = PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 8,
        ..MemBudgets::default()
    });
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(8.0, 0.5, 8.0),
        },
        Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let body = Body {
        radius: 0.35,
        height: 1.8,
        skin: 0.02,
    };
    let mut recover = Recover::default();
    let mut pos = Vec3::ZERO;
    for _ in 0..61 {
        pos = tick_recover(
            &mut world.queries(),
            &body,
            &mut recover,
            pos,
            Vec3::ZERO,
            1.0 / 120.0,
            false,
        )
        .0;
        let _ = world.take_stats();
    }
    let safe = recover.safe.last().expect("safe");
    let mut input = Input::default();
    input.set_focused(true);
    input.handle(&RawInput::Key {
        code: KeyCode::KeyR,
        pressed: true,
    });
    let frame = input.latch(0.0, 0.0);
    assert!(frame.pressed.contains(Action::Reset));
    let stepped = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        Vec3::new(4.0, 0.0, 2.0),
        Vec3::X,
        1.0 / 120.0,
        frame.pressed.contains(Action::Reset),
    );
    assert_eq!(stepped.0, safe);
    assert_eq!(stepped.1, Vec3::ZERO);
}
