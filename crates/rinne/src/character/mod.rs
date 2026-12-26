use std::mem::size_of;

use arrayvec::ArrayVec;
use glam::{Quat, Vec3};

use crate::physics::{ColliderId, Queries, QueryFilter, QueryShape};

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
        let mut hits = ArrayVec::new();
        let shape = QueryShape::Capsule {
            radius: body.radius,
            half_height: body.height * 0.5 - body.radius,
        };
        let filter = QueryFilter {
            exclude_sensors: true,
            only_tags: None,
        };

        for _ in 0..max_slides {
            let delta = velocity * time_left;
            let distance = delta.length();
            if distance < 1e-6 {
                break;
            }
            let dir = delta / distance;
            let center = pos + Vec3::Y * (body.height * 0.5);
            let Some(hit) = q.shape_cast(shape, center, Quat::IDENTITY, dir, distance, filter)
            else {
                pos += delta;
                break;
            };
            let travel = (hit.toi - body.skin).clamp(0.0, distance);
            pos += dir * travel;
            if travel > 0.0 {
                time_left = (time_left - travel / distance * time_left).max(0.0);
            }
            let Some(normal) = plane_normal(hit.normal) else {
                velocity = Vec3::ZERO;
                break;
            };
            if planes.iter().any(|plane| plane.dot(normal) > 0.999) {
                if travel == 0.0 {
                    velocity = Vec3::ZERO;
                    break;
                }
                continue;
            }
            if planes.len() == 2 {
                velocity = Vec3::ZERO;
                break;
            }
            planes.push(normal);
            velocity = clip_velocity(velocity, &planes);
            hits.push(SlideHit {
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

fn plane_normal(raw: Vec3) -> Option<Vec3> {
    if !raw.is_finite() || raw.length() < 1e-6 {
        return None;
    }
    let normal = raw.normalize();
    let snapped = Vec3::new(
        if normal.x.abs() < 1e-3 { 0.0 } else { normal.x },
        if normal.y.abs() < 1e-3 { 0.0 } else { normal.y },
        if normal.z.abs() < 1e-3 { 0.0 } else { normal.z },
    );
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
        || body.skin < 0.0
        || body.height < body.radius * 2.0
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
mod tests;
