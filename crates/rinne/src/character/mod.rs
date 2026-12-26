use std::mem::size_of;

use arrayvec::ArrayVec;
use glam::{Quat, Vec3};

use crate::physics::{ColliderId, ContactBuf, Queries, QueryFilter, QueryShape, ShapeHit};

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Character {
    pub pos: Vec3,
    pub vel: Vec3,
    pub facing: Vec3,
}

const _: () = assert!(size_of::<Character>() == 36);

impl Default for Character {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            facing: Vec3::NEG_Z,
        }
    }
}

pub const MAX_SLIDES: usize = 8;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Body {
    pub radius: f32,
    pub height: f32,
    pub skin: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SlideHit {
    pub normal: Vec3,
    pub point: Vec3,
    pub collider: ColliderId,
}

const _: () = assert!(size_of::<SlideHit>() == 32);

#[derive(Clone, Debug, PartialEq)]
pub struct MoveResult {
    pub pos: Vec3,
    pub velocity: Vec3,
    pub hits: ArrayVec<SlideHit, MAX_SLIDES>,
}

pub struct Motor;

impl Motor {
    pub fn move_and_slide(
        q: &mut Queries<'_>,
        body: &Body,
        max_slides: u32,
        mut pos: Vec3,
        mut velocity: Vec3,
        dt: f32,
    ) -> MoveResult {
        if rejected(body, pos, velocity, dt) {
            return MoveResult {
                pos: if pos.is_finite() { pos } else { Vec3::ZERO },
                velocity: Vec3::ZERO,
                hits: ArrayVec::new(),
            };
        }
        if dt == 0.0 || velocity == Vec3::ZERO {
            return MoveResult {
                pos,
                velocity,
                hits: ArrayVec::new(),
            };
        }

        let max_slides = max_slides.clamp(1, MAX_SLIDES as u32);
        let mut time_left = dt;
        let mut planes = ArrayVec::<Vec3, 2>::new();
        let mut ignored = ArrayVec::<ColliderId, 4>::new();
        let mut hits = ArrayVec::new();
        let shape = QueryShape::Capsule {
            radius: body.radius,
            half_height: body.height * 0.5 - body.radius,
        };
        for _ in 0..max_slides {
            let delta = velocity * time_left;
            let distance = delta.length();
            if !distance.is_finite() || distance < 1e-6 {
                break;
            }
            let dir = delta / distance;
            let center = pos + Vec3::Y * (body.height * 0.5);
            let sweep = sweep_block(q, shape, center, dir, distance, body.skin, &ignored);
            let Sweep::Blocked { hit, normal } = sweep else {
                if matches!(sweep, Sweep::Clear) {
                    pos += dir * distance;
                } else {
                    velocity = Vec3::ZERO;
                }
                break;
            };
            let travel = if hit.started_penetrating {
                0.0
            } else {
                (hit.toi - body.skin).clamp(0.0, distance)
            };
            pos += dir * travel;
            if travel > 0.0 {
                time_left = (time_left - travel / distance * time_left).max(0.0);
            }
            if planes.iter().any(|plane| plane.dot(normal) > 0.999) {
                if travel == 0.0 {
                    let tangent = velocity - normal * velocity.dot(normal);
                    if tangent.length() <= 1e-3 || ignored.try_push(hit.collider).is_err() {
                        velocity = Vec3::ZERO;
                        break;
                    }
                    velocity = tangent;
                }
                continue;
            }
            if planes.is_full() {
                velocity = Vec3::ZERO;
                break;
            }
            planes.push(normal);
            velocity = clip_velocity(velocity, &planes);
            let _ = hits.try_push(SlideHit {
                normal,
                point: hit.point,
                collider: hit.collider,
            });
        }

        MoveResult {
            pos,
            velocity,
            hits,
        }
    }
}

const OPPOSE: f32 = 1e-4;
const SHELL: f32 = 0.05;

enum Sweep {
    Clear,
    Halt,
    Blocked { hit: ShapeHit, normal: Vec3 },
}

fn sweep_block(
    q: &mut Queries<'_>,
    shape: QueryShape,
    center: Vec3,
    dir: Vec3,
    distance: f32,
    skin: f32,
    ignored: &[ColliderId],
) -> Sweep {
    let filter = QueryFilter {
        exclude_sensors: true,
        only_tags: None,
    };
    let mut skipped = ArrayVec::<ColliderId, 4>::new();
    for id in ignored {
        if skipped.try_push(*id).is_err() {
            break;
        }
    }
    loop {
        let Some(mut hit) = q.shape_cast_excluding(shape, center, dir, distance, filter, &skipped)
        else {
            return resting(q, shape, center, dir, skin, &skipped).unwrap_or(Sweep::Clear);
        };
        let in_shell = hit.toi < skin || hit.started_penetrating;
        if in_shell
            && let Some(normal) = contact_normal(q, shape, center, skin, hit.collider, &skipped)
        {
            hit.normal = normal;
        }
        let raw = q
            .cuboid_face(hit.collider, hit.normal, dir)
            .unwrap_or(hit.normal);
        let Some(normal) = plane_normal(raw, in_shell) else {
            return Sweep::Halt;
        };
        if dir.dot(normal) < -OPPOSE {
            return Sweep::Blocked { hit, normal };
        }
        if skipped.contains(&hit.collider) || skipped.try_push(hit.collider).is_err() {
            return Sweep::Clear;
        }
    }
}

fn resting(
    q: &mut Queries<'_>,
    shape: QueryShape,
    center: Vec3,
    dir: Vec3,
    skin: f32,
    skipped: &[ColliderId],
) -> Option<Sweep> {
    let mut found = ContactBuf::new();
    q.contacts(shape, center, Quat::IDENTITY, skin, &mut found);
    let hit = found
        .into_iter()
        .find(|hit| !skipped.contains(&hit.collider))?;
    let raw = q
        .cuboid_face(hit.collider, hit.normal, dir)
        .unwrap_or(hit.normal);
    let normal = plane_normal(raw, true)?;
    if dir.dot(normal) >= -OPPOSE {
        return None;
    }
    Some(Sweep::Blocked {
        hit: ShapeHit {
            toi: 0.0,
            point: center,
            normal: hit.normal,
            collider: hit.collider,
            started_penetrating: hit.depth > 0.0,
        },
        normal,
    })
}

fn contact_normal(
    q: &mut Queries<'_>,
    shape: QueryShape,
    center: Vec3,
    skin: f32,
    collider: ColliderId,
    skipped: &[ColliderId],
) -> Option<Vec3> {
    if skipped.contains(&collider) {
        return None;
    }
    let mut found = ContactBuf::new();
    q.contacts(shape, center, Quat::IDENTITY, skin, &mut found);
    found
        .into_iter()
        .find(|hit| hit.collider == collider)
        .map(|hit| hit.normal)
}

fn plane_normal(raw: Vec3, in_shell: bool) -> Option<Vec3> {
    if !raw.is_finite() || raw.length() < 1e-6 {
        return None;
    }
    let limit = if in_shell { SHELL } else { 1e-3 };
    let normal = raw.normalize();
    let snapped = Vec3::new(
        if normal.x.abs() < limit {
            0.0
        } else {
            normal.x
        },
        if normal.y.abs() < limit {
            0.0
        } else {
            normal.y
        },
        if normal.z.abs() < limit {
            0.0
        } else {
            normal.z
        },
    );
    if snapped.length_squared() < 1e-8 {
        return None;
    }
    Some(snapped.normalize())
}

fn rejected(body: &Body, pos: Vec3, velocity: Vec3, dt: f32) -> bool {
    !pos.is_finite()
        || !velocity.is_finite()
        || !dt.is_finite()
        || dt < 0.0
        || !body.radius.is_finite()
        || !body.height.is_finite()
        || !body.skin.is_finite()
        || body.radius <= 0.0
        || body.skin <= 0.0
        || body.height < body.radius * 2.0
        || !(velocity * dt).is_finite()
}

fn clip_velocity(velocity: Vec3, planes: &[Vec3]) -> Vec3 {
    match planes {
        [normal] => {
            let dot = velocity.dot(*normal);
            if dot < 0.0 {
                velocity - *normal * dot
            } else {
                velocity
            }
        }
        [first, second] => {
            let crease = first.cross(*second);
            if crease.length_squared() < 1e-8 {
                Vec3::ZERO
            } else {
                let dir = crease.normalize();
                let along = dir * velocity.dot(dir);
                if along.dot(*first) < -1e-4 || along.dot(*second) < -1e-4 {
                    Vec3::ZERO
                } else {
                    along
                }
            }
        }
        _ => velocity,
    }
}

#[cfg(test)]
mod contact_tests;
#[cfg(test)]
mod tests;
