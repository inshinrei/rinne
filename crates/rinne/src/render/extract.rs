use std::cell::RefCell;

use glam::{Affine3A, Vec3};
use hecs::PreparedQuery;
use smallvec::SmallVec;

use super::debug::DebugDraw;
use super::{CameraView, DrawItem, Hemisphere, MeshRenderer, ModelRows, NO_SKIN, SKY_FLAT, Sun};
use crate::mem::{FrameArena, MemBudgets};
use crate::world::{
    Entity, GlobalTransform, Parent, PrevTransform, Static, Transform, Visible, World, interpolated,
};

// The lifetimes are only the query's type. `query` borrows the world for the call.
type DrawFetch = (
    Entity,
    &'static GlobalTransform,
    &'static MeshRenderer,
    Option<&'static Visible>,
    Option<&'static Transform>,
    Option<&'static PrevTransform>,
    Option<&'static Parent>,
);
type DrawQuery = PreparedQuery<DrawFetch>;

thread_local! {
    static DRAW: RefCell<DrawQuery> = RefCell::new(PreparedQuery::new());
}

#[derive(Debug)]
pub struct RenderApi {
    pub camera: CameraView,
    pub sun: Sun,
    pub ambient: Hemisphere,
    pub clear: Vec3,
    pub debug: DebugDraw,
}

impl RenderApi {
    pub fn from_budgets(budgets: &MemBudgets) -> Self {
        Self {
            camera: CameraView::default(),
            sun: Sun::default(),
            ambient: Hemisphere::default(),
            clear: SKY_FLAT,
            debug: DebugDraw::with_capacity(budgets.max_debug_lines as usize),
        }
    }
}

impl Default for RenderApi {
    fn default() -> Self {
        Self::from_budgets(&MemBudgets::default())
    }
}

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct DrawKey(u64);

impl DrawKey {
    fn material_then_mesh(material: u32, mesh: u32) -> Self {
        Self((u64::from(material) << 32) | u64::from(mesh))
    }
}

#[derive(Copy, Clone)]
struct Pending {
    index: u32,
    parent: Entity,
    local: Affine3A,
}

pub fn extract(
    world: &World,
    api: &RenderApi,
    alpha: f32,
    arena: &FrameArena,
    out: &mut super::RenderFrame,
) {
    out.view = api.camera;
    out.sun = api.sun;
    out.ambient = api.ambient;
    out.clear = api.clear;
    out.draws.clear();
    DRAW.with(|cell| {
        let mut query = cell.borrow_mut();
        let (drawable, deferred) = count(&mut query, &world.ecs);
        let mut items = arena.vec_with_capacity::<DrawItem>(drawable);
        let mut keys = arena.vec_with_capacity::<(DrawKey, u32)>(drawable);
        let mut pending = arena.vec_with_capacity::<Pending>(deferred);
        gather(
            &mut query,
            &world.ecs,
            alpha,
            &mut items,
            &mut keys,
            &mut pending,
        );
        drop(query);
        for job in pending.iter() {
            let pose = parent_pose(&world.ecs, job.parent, alpha) * job.local;
            items[job.index as usize].model = rows_of(pose);
        }
        keys.sort_unstable_by_key(|pair| pair.0);
        for (_, index) in keys.iter() {
            out.draws.push(items[*index as usize]);
        }
    });
}

fn count(query: &mut DrawQuery, ecs: &hecs::World) -> (usize, usize) {
    let mut drawable = 0;
    let mut deferred = 0;
    for (_, _, _, visible, transform, previous, parent) in query.query(ecs).iter() {
        if !shown(visible) {
            continue;
        }
        drawable += 1;
        if transform.is_some() && previous.is_some() && parent.is_some() {
            deferred += 1;
        }
    }
    (drawable, deferred)
}

fn gather(
    query: &mut DrawQuery,
    ecs: &hecs::World,
    alpha: f32,
    items: &mut bumpalo::collections::Vec<'_, DrawItem>,
    keys: &mut bumpalo::collections::Vec<'_, (DrawKey, u32)>,
    pending: &mut bumpalo::collections::Vec<'_, Pending>,
) {
    for (_, global, renderer, visible, transform, previous, parent) in query.query(ecs).iter() {
        if !shown(visible) {
            continue;
        }
        let index = items.len() as u32;
        let model = match (transform, previous, parent) {
            (Some(current), Some(previous), Some(parent)) => {
                pending.push(Pending {
                    index,
                    parent: parent.0,
                    local: affine_of(&interpolated(&previous.0, current, alpha)),
                });
                rows_of(global.0)
            }
            (Some(current), Some(previous), None) => {
                rows_of(affine_of(&interpolated(&previous.0, current, alpha)))
            }
            _ => rows_of(global.0),
        };
        let key = DrawKey::material_then_mesh(renderer.material.index(), renderer.mesh.index());
        keys.push((key, index));
        items.push(DrawItem {
            model,
            mesh: renderer.mesh,
            material: renderer.material,
            flags: u32::from(renderer.cast_shadow),
            palette_base: NO_SKIN,
        });
    }
}

fn shown(visible: Option<&Visible>) -> bool {
    visible.is_none_or(|flag| flag.0)
}

fn parent_pose(ecs: &hecs::World, mut entity: Entity, alpha: f32) -> Affine3A {
    let mut locals = SmallVec::<[Affine3A; 8]>::new();
    let cap = usize::try_from(ecs.len().saturating_add(1)).unwrap_or(usize::MAX);
    let base = loop {
        if locals.len() >= cap {
            break Affine3A::IDENTITY;
        }
        if let Some(local) = dynamic_local(ecs, entity, alpha) {
            locals.push(local);
            match ecs.get::<&Parent>(entity) {
                Ok(parent) => entity = parent.0,
                Err(_) => break Affine3A::IDENTITY,
            }
        } else {
            break ecs
                .get::<&GlobalTransform>(entity)
                .map(|global| global.0)
                .unwrap_or(Affine3A::IDENTITY);
        }
    };
    let mut pose = base;
    for local in locals.iter().rev() {
        pose *= *local;
    }
    pose
}

fn dynamic_local(ecs: &hecs::World, entity: Entity, alpha: f32) -> Option<Affine3A> {
    if ecs.satisfies::<&Static>(entity) {
        return None;
    }
    let current = ecs.get::<&Transform>(entity).ok()?;
    let previous = ecs.get::<&PrevTransform>(entity).ok()?;
    Some(affine_of(&interpolated(&previous.0, &current, alpha)))
}

fn affine_of(transform: &Transform) -> Affine3A {
    Affine3A::from_scale_rotation_translation(transform.scale, transform.rot, transform.pos)
}

fn rows_of(affine: Affine3A) -> ModelRows {
    let cols = glam::Mat4::from(affine).to_cols_array_2d();
    ModelRows {
        rows: [
            [cols[0][0], cols[1][0], cols[2][0], cols[3][0]],
            [cols[0][1], cols[1][1], cols[2][1], cols[3][1]],
            [cols[0][2], cols[1][2], cols[2][2], cols[3][2]],
        ],
    }
}

pub(crate) fn run_len(draws: &[DrawItem], start: usize, end: usize) -> usize {
    let Some(first) = draws.get(start) else {
        return 0;
    };
    let mut count = 1;
    while start + count < end && start + count < draws.len() {
        let next = &draws[start + count];
        if next.mesh != first.mesh || next.material != first.material {
            break;
        }
        count += 1;
    }
    count
}

#[cfg(test)]
#[path = "extract_tests.rs"]
mod tests;
