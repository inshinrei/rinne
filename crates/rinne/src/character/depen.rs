use glam::{Quat, Vec3};

use crate::physics::{ContactBuf, CoreBuf, Queries};

use super::{Body, Motor, body_rejected, capsule};

const ITERS: u32 = 4;

impl Motor {
    pub fn depenetrate(q: &mut Queries<'_>, body: &Body, pos: Vec3, max: f32) -> (Vec3, f32) {
        if body_rejected(body) || !pos.is_finite() || !max.is_finite() || max < 0.0 {
            let kept = if pos.is_finite() { pos } else { Vec3::ZERO };
            return (kept, 0.0);
        }
        let mut pos = pos;
        let mut moved = 0.0;
        let mut hits = ContactBuf::new();
        let mut core = CoreBuf::new();
        for _ in 0..ITERS {
            query(q, body, pos, &mut hits, &mut core);
            if !core.is_empty() {
                break;
            }
            let Some((dir, depth)) = push_of(&hits, body.skin) else {
                break;
            };
            let step = depth.min(max - moved);
            if step <= 0.0 {
                break;
            }
            pos += dir * step;
            moved += step;
        }
        (pos, moved)
    }
}

pub(super) fn overlapping(q: &mut Queries<'_>, body: &Body, pos: Vec3) -> bool {
    let mut hits = ContactBuf::new();
    let mut core = CoreBuf::new();
    query(q, body, pos, &mut hits, &mut core);
    !core.is_empty() || hits.iter().any(|hit| hit.depth > body.skin)
}

fn query(q: &mut Queries<'_>, body: &Body, pos: Vec3, hits: &mut ContactBuf, core: &mut CoreBuf) {
    let center = pos + Vec3::Y * (body.height * 0.5);
    q.contacts_and_core(capsule(body), center, Quat::IDENTITY, body.skin, hits, core);
}

fn push_of(hits: &ContactBuf, skin: f32) -> Option<(Vec3, f32)> {
    let mut sum = Vec3::ZERO;
    let mut deepest = 0.0_f32;
    for hit in hits {
        if hit.depth > skin {
            sum += hit.normal;
            deepest = deepest.max(hit.depth - skin);
        }
    }
    let len = sum.length();
    if !len.is_finite() || len < 1.0e-6 || deepest <= 0.0 {
        return None;
    }
    Some((sum / len, deepest))
}
