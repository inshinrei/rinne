use glam::{Quat, Vec3};
use rinne::character::Character;
use rinne::parkour::{GroundTun, MoveIntent, tick};
use rinne::platform::{KeyCode, RawInput};
use rinne::world::{Entity, Transform};

pub(super) fn driving(frame: &rinne::input::InputFrame) -> bool {
    frame.held.contains(rinne::input::Action::Sprint) && frame.move_axis.y > 0.0
}

pub(super) fn hold_sprint(input: &mut rinne::input::Input) {
    input.set_focused(true);
    input.handle(&RawInput::Key {
        code: KeyCode::KeyW,
        pressed: true,
    });
    input.handle(&RawInput::Key {
        code: KeyCode::ShiftLeft,
        pressed: true,
    });
}

pub(super) fn step(ctx: &mut rinne::Ctx, player: Entity, center_y: f32) {
    let (pos, facing) = {
        let Ok(mut character) = ctx.world.ecs.get::<&mut Character>(player) else {
            return;
        };
        let intent = MoveIntent::from_input(&ctx.input_frame);
        tick(
            &mut character,
            &intent,
            &GroundTun::default(),
            ctx.time.tick_dt,
        );
        (character.pos, character.facing)
    };
    let Ok(mut transform) = ctx.world.ecs.get::<&mut Transform>(player) else {
        return;
    };
    transform.pos = pos + Vec3::Y * center_y;
    transform.rot = Quat::from_rotation_y((-facing.x).atan2(-facing.z));
}

pub(super) fn feet(ctx: &rinne::Ctx, player: Option<Entity>) -> (Vec3, f32) {
    player
        .and_then(|id| ctx.world.ecs.get::<&Character>(id).ok())
        .map(|character| {
            let vel = character.vel;
            (character.pos, Vec3::new(vel.x, 0.0, vel.z).length())
        })
        .unwrap_or((Vec3::ZERO, 0.0))
}
