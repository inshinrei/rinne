use std::mem::size_of;

use arrayvec::ArrayVec;
use glam::{Quat, Vec3};

use crate::physics::{ColliderId, ContactBuf, Queries, QueryFilter, QueryShape, ShapeHit};

mod ground;
mod step;

pub use ground::{ANY_SLOPE, GroundInfo, GroundParams, GroundSnap};
pub use step::Step;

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
    pub stepped: bool,
}

const _: () = assert!(size_of::<MoveResult>() == 288);

pub struct Motor;

impl Motor {
    #[allow(clippy::too_many_arguments)]
    pub fn move_and_slide(
        q: &mut Queries<'_>,
        body: &Body,
        max_slides: u32,
        slope_limit: f32,
        step: Step,
        mut pos: Vec3,
        mut velocity: Vec3,
        dt: f32,
    ) -> MoveResult {
        if rejected(body, pos, velocity, dt, slope_limit) {
            return MoveResult {
                pos: if pos.is_finite() { pos } else { Vec3::ZERO },
                velocity: Vec3::ZERO,
                hits: ArrayVec::new(),
                stepped: false,
            };
        }
        if dt == 0.0 || velocity == Vec3::ZERO {
            return MoveResult {
                pos,
                velocity,
                hits: ArrayVec::new(),
                stepped: false,
            };
        }

        let max_slides = max_slides.clamp(1, MAX_SLIDES as u32);
        let mut time_left = dt;
        let mut planes = ArrayVec::<Vec3, 2>::new();
        let mut ignored = ArrayVec::<ColliderId, 4>::new();
        let mut hits = ArrayVec::new();
        let mut stepped = false;
        let shape = capsule(body);
        for _ in 0..max_slides {
            let delta = velocity * time_left;
            let distance = delta.length();
            if !distance.is_finite() || distance < 1e-6 {
                break;
            }
            let dir = delta / distance;
            let center = pos + Vec3::Y * (body.height * 0.5);
            let sweep = sweep_block(
                q,
                &SweepIn {
                    shape,
                    center,
                    dir,
                    distance,
                    skin: body.skin,
                    ignored: &ignored,
                    velocity,
                    slope_limit,
                },
            );
            let Sweep::Blocked { hit, normal } = sweep else {
                if matches!(sweep, Sweep::Clear) {
                    pos += dir * distance;
                    stepped |= step::hold(q, body, step, &mut pos, &ignored);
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
            if let Some(landed) = step::attempt(
                q,
                body,
                step,
                slope_limit,
                pos,
                velocity,
                time_left,
                &hit,
                normal,
                &ignored,
            ) {
                pos = landed.pos;
                time_left = landed.time_left;
                stepped = true;
                continue;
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
            velocity = clip_velocity(velocity, &planes, slope_limit);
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
            stepped,
        }
    }
}

const OPPOSE: f32 = 1e-4;
const CORNER: f32 = 0.1;
const SHELL: f32 = 0.05;

enum Sweep {
    Clear,
    Halt,
    Blocked { hit: ShapeHit, normal: Vec3 },
}

struct SweepIn<'a> {
    shape: QueryShape,
    center: Vec3,
    dir: Vec3,
    distance: f32,
    skin: f32,
    ignored: &'a [ColliderId],
    velocity: Vec3,
    slope_limit: f32,
}

fn sweep_block(q: &mut Queries<'_>, cast: &SweepIn<'_>) -> Sweep {
    let filter = QueryFilter {
        exclude_sensors: true,
        only_tags: None,
    };
    let mut skipped = ArrayVec::<ColliderId, 4>::new();
    for id in cast.ignored {
        if skipped.try_push(*id).is_err() {
            break;
        }
    }
    loop {
        let Some(hit) = q.shape_cast_excluding(
            cast.shape,
            cast.center,
            cast.dir,
            cast.distance,
            filter,
            &skipped,
        ) else {
            return resting(q, cast, &skipped).unwrap_or(Sweep::Clear);
        };
        let Some(normal) = shell_normal(
            q,
            cast.shape,
            cast.center,
            cast.dir,
            cast.skin,
            &hit,
            &skipped,
        ) else {
            return Sweep::Halt;
        };
        let Some(normal) = slope_wall(normal, cast.velocity, cast.slope_limit) else {
            return Sweep::Halt;
        };
        if cast.dir.dot(normal) < -OPPOSE {
            return Sweep::Blocked { hit, normal };
        }
        // A side-face snap blocks when the raw normal opposes by at least 0.1.
        if normal.y.abs() < 0.3 && cast.dir.dot(hit.normal) < -CORNER {
            let normal = hit.normal;
            return Sweep::Blocked { hit, normal };
        }
        if skipped.contains(&hit.collider) || skipped.try_push(hit.collider).is_err() {
            return Sweep::Clear;
        }
    }
}

fn resting(q: &mut Queries<'_>, cast: &SweepIn<'_>, skipped: &[ColliderId]) -> Option<Sweep> {
    let mut found = ContactBuf::new();
    q.contacts(
        cast.shape,
        cast.center,
        Quat::IDENTITY,
        cast.skin,
        &mut found,
    );
    let hit = found
        .into_iter()
        .find(|hit| !skipped.contains(&hit.collider))?;
    let normal = plane_of(q, hit.collider, hit.normal, cast.dir, true)?;
    let normal = slope_wall(normal, cast.velocity, cast.slope_limit)?;
    if cast.dir.dot(normal) >= -OPPOSE {
        return None;
    }
    Some(Sweep::Blocked {
        hit: ShapeHit {
            toi: 0.0,
            point: cast.center,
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

fn shell_normal(
    q: &mut Queries<'_>,
    shape: QueryShape,
    center: Vec3,
    dir: Vec3,
    skin: f32,
    hit: &ShapeHit,
    skipped: &[ColliderId],
) -> Option<Vec3> {
    let sunk = in_shell(hit, skin);
    let mut normal = hit.normal;
    if sunk && let Some(contact) = contact_normal(q, shape, center, skin, hit.collider, skipped) {
        normal = contact;
    }
    plane_of(q, hit.collider, normal, dir, sunk)
}

fn in_shell(hit: &ShapeHit, skin: f32) -> bool {
    hit.toi < skin || hit.started_penetrating
}

fn plane_of(
    q: &Queries<'_>,
    collider: ColliderId,
    normal: Vec3,
    dir: Vec3,
    sunk: bool,
) -> Option<Vec3> {
    let raw = q.cuboid_face(collider, normal, dir).unwrap_or(normal);
    plane_normal(raw, sunk)
}

fn clears_slope(normal_y: f32, slope_limit: f32) -> bool {
    normal_y >= slope_limit.cos() - 8.0 * f32::EPSILON
}

fn slope_wall(normal: Vec3, velocity: Vec3, slope_limit: f32) -> Option<Vec3> {
    let steep = normal.y > 0.0 && !clears_slope(normal.y, slope_limit);
    let into = velocity.dot(normal);
    if steep && into < 0.0 {
        let slid = velocity - normal * into;
        if slid.y > 1e-4 && velocity.y <= 1e-4 {
            let flat = Vec3::new(normal.x, 0.0, normal.z);
            let len = flat.length();
            if len < 1e-6 {
                return None;
            }
            return Some(flat / len);
        }
    }
    Some(normal)
}

fn capsule(body: &Body) -> QueryShape {
    QueryShape::Capsule {
        radius: body.radius,
        half_height: body.height * 0.5 - body.radius,
    }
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

fn body_rejected(body: &Body) -> bool {
    !body.radius.is_finite()
        || !body.height.is_finite()
        || !body.skin.is_finite()
        || body.radius <= 0.0
        || body.skin <= 0.0
        || body.height < body.radius * 2.0
}

fn slope_rejected(slope_limit: f32) -> bool {
    !slope_limit.is_finite() || !(0.0..=std::f32::consts::FRAC_PI_2).contains(&slope_limit)
}

fn rejected(body: &Body, pos: Vec3, velocity: Vec3, dt: f32, slope_limit: f32) -> bool {
    !pos.is_finite()
        || !velocity.is_finite()
        || !dt.is_finite()
        || dt < 0.0
        || body_rejected(body)
        || slope_rejected(slope_limit)
        || !(velocity * dt).is_finite()
}

fn clip_velocity(velocity: Vec3, planes: &[Vec3], slope_limit: f32) -> Vec3 {
    let velocity = along_walkable(velocity, planes, slope_limit);
    match planes {
        [normal] => clip_plane(velocity, *normal),
        [first, second] => {
            if let Some(ramp) = floor_ramp(*first, *second, velocity, slope_limit) {
                return clip_plane(velocity, ramp);
            }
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

fn along_walkable(velocity: Vec3, planes: &[Vec3], slope_limit: f32) -> Vec3 {
    let horizontal = Vec3::new(velocity.x, 0.0, velocity.z);
    if velocity.y >= 0.0 || horizontal.length_squared() <= 1e-8 {
        return velocity;
    }
    if planes
        .iter()
        .any(|plane| clears_slope(plane.y, slope_limit))
    {
        horizontal
    } else {
        velocity
    }
}

fn clip_plane(velocity: Vec3, normal: Vec3) -> Vec3 {
    let dot = velocity.dot(normal);
    if dot < 0.0 {
        velocity - normal * dot
    } else {
        velocity
    }
}

fn floor_ramp(first: Vec3, second: Vec3, velocity: Vec3, slope_limit: f32) -> Option<Vec3> {
    if !clears_slope(first.y, slope_limit) || !clears_slope(second.y, slope_limit) {
        return None;
    }
    let (floor, ramp) = if first.y >= second.y {
        (first, second)
    } else {
        (second, first)
    };
    if floor.y < 0.95 || ramp.y < 0.5 || ramp.y >= floor.y - 1e-4 {
        return None;
    }
    let wish = Vec3::new(velocity.x, 0.0, velocity.z);
    if wish.length_squared() <= 1e-8 {
        return None;
    }
    if ramp.dot(wish) < floor.dot(wish) - 1e-4 {
        Some(ramp)
    } else {
        None
    }
}

#[cfg(test)]
mod contact_tests;
#[cfg(test)]
mod ground_tests;
#[cfg(test)]
mod step_gait;
#[cfg(test)]
mod step_tests;
#[cfg(test)]
mod tests;
