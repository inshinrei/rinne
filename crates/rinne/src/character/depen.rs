use glam::Vec3;

use crate::physics::{ContactBuf, CoreBuf, Queries};

use super::{Body, Motor, body_rejected, capsule};

const ITERS: u32 = 4;
const PUSH_EPS: f32 = 1.0e-6;

impl Motor {
    pub fn depenetrate(q: &mut Queries<'_>, body: &Body, pos: Vec3, max: f32) -> (Vec3, f32) {
        let (pos, moved, _) = Self::depenetrate_checked(q, body, pos, max);
        (pos, moved)
    }

    pub(super) fn depenetrate_checked(
        q: &mut Queries<'_>,
        body: &Body,
        pos: Vec3,
        max: f32,
    ) -> (Vec3, f32, bool) {
        if body_rejected(body) || !pos.is_finite() || !max.is_finite() || max < 0.0 {
            return (pos, 0.0, false);
        }
        let mut pos = pos;
        let mut moved = 0.0;
        let mut hits = ContactBuf::new();
        let mut core = CoreBuf::new();
        let mut settled = false;
        let mut overlapping = false;
        for _ in 0..ITERS {
            query(q, body, pos, &mut hits, &mut core);
            if !core.is_empty() {
                overlapping = true;
                settled = true;
                break;
            }
            let Some((dir, depth)) = push_of(&hits, body.skin) else {
                overlapping = hits.iter().any(|hit| past_skin(hit.depth, body.skin));
                settled = true;
                break;
            };
            let step = depth.min(max - moved);
            if step <= 0.0 {
                break;
            }
            pos += dir * step;
            moved += step;
        }
        if !settled {
            overlapping = still_overlapping(q, body, pos);
        }
        (pos, moved, overlapping)
    }
}

fn still_overlapping(q: &mut Queries<'_>, body: &Body, pos: Vec3) -> bool {
    let mut hits = ContactBuf::new();
    let mut core = CoreBuf::new();
    query(q, body, pos, &mut hits, &mut core);
    !core.is_empty() || hits.iter().any(|hit| past_skin(hit.depth, body.skin))
}

fn past_skin(depth: f32, skin: f32) -> bool {
    depth - skin >= PUSH_EPS
}

fn query(q: &mut Queries<'_>, body: &Body, pos: Vec3, hits: &mut ContactBuf, core: &mut CoreBuf) {
    let center = pos + Vec3::Y * (body.height * 0.5);
    q.contacts_deeper_than(capsule(body), center, 0.0, body.skin, hits, core);
}

fn push_of(hits: &ContactBuf, skin: f32) -> Option<(Vec3, f32)> {
    let mut sum = Vec3::ZERO;
    let mut deepest = 0.0_f32;
    for hit in hits {
        let excess = hit.depth - skin;
        if excess >= PUSH_EPS {
            sum += hit.normal * excess;
            deepest = deepest.max(excess);
        }
    }
    let len = sum.length();
    if !len.is_finite() || len < PUSH_EPS || deepest < PUSH_EPS {
        return None;
    }
    Some((sum / len, deepest))
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::push_of;
    use crate::physics::{ColliderId, Contact, ContactBuf};

    #[test]
    fn a_contact_with_excess_exactly_one_epsilon_returns_a_push() {
        let mut hits = ContactBuf::new();
        hits.try_push(Contact {
            normal: Vec3::Y,
            depth: 1.0e-6,
            collider: ColliderId::new(0, 1),
        })
        .expect("slot");
        let (dir, excess) = push_of(&hits, 0.0).expect("push");
        assert!(dir.dot(Vec3::Y) > 0.99, "{dir}");
        assert_eq!(excess, 1.0e-6);
    }
}
