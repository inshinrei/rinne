use glam::{Quat, Vec3};
use rinne::character::Character;
use rinne::parkour::{GroundTun, MoveIntent, tick};
use rinne::platform::{KeyCode, RawInput};
use rinne::world::{Entity, Transform};

pub(super) struct WalkTick {
    pub step: bool,
    pub walked: u32,
}

pub(super) fn driving(frame: &rinne::input::InputFrame) -> bool {
    frame.held.contains(rinne::input::Action::Sprint) && frame.move_axis.y > 0.0
}

pub(super) fn sample(frame: &rinne::input::InputFrame, walked: u32) -> WalkTick {
    if walked >= 120 {
        return WalkTick {
            step: false,
            walked,
        };
    }
    WalkTick {
        step: true,
        walked: if driving(frame) {
            walked.saturating_add(1)
        } else {
            walked
        },
    }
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

#[cfg(test)]
mod tests {
    use rinne::character::Character;
    use rinne::input::Input;
    use rinne::parkour::{GroundTun, MoveIntent, tick};

    use super::{driving, hold_sprint, sample};

    fn idle_frame() -> rinne::input::InputFrame {
        let mut input = Input::default();
        input.set_focused(false);
        input.latch(0.0, 0.0)
    }

    fn drive_frame() -> rinne::input::InputFrame {
        let mut input = Input::default();
        input.set_focused(false);
        hold_sprint(&mut input);
        input.latch(0.0, 0.0)
    }

    #[test]
    fn hold_sprint_drives_when_the_input_starts_unfocused() {
        let frame = drive_frame();
        assert!(driving(&frame));
        assert!(frame.move_axis.y > 0.0);
    }

    #[test]
    fn idle_ticks_do_not_consume_the_sprint_sample() {
        let idle = idle_frame();
        let drive = drive_frame();
        let ground = GroundTun::default();
        let dt = 1.0 / 120.0;
        let mut walked = 0;
        let mut character = Character::default();
        for frame in std::iter::repeat_n(&idle, 8).chain(std::iter::repeat_n(&drive, 120)) {
            let decision = sample(frame, walked);
            if decision.step {
                let intent = MoveIntent::from_input(frame);
                tick(&mut character, &intent, &ground, dt);
            }
            walked = decision.walked;
        }
        assert_eq!(walked, 120);
        assert!(!sample(&drive, walked).step);
        let mut expect = Character::default();
        let intent = MoveIntent::from_input(&drive);
        for _ in 0..120 {
            tick(&mut expect, &intent, &ground, dt);
        }
        let miss = (character.pos - expect.pos).length();
        assert!(miss < 1.0e-4, "{miss}");
    }
}
