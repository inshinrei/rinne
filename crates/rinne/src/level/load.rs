use std::mem::size_of;

use glam::{Affine3A, Quat, Vec2, Vec3, Vec4};
use smallvec::SmallVec;

use crate::assets::MeshData;
use crate::mem::{Handle, MemBudgets};
use crate::physics::{ColliderId, ColliderShape, PhysicsWorld, SurfaceTag};
use crate::render::primitives;
use crate::render::{GridParams, Material, MeshRenderer, RenderError, Renderer};
use crate::world::{Children, Entity, GlobalTransform, Parent, Static, Transform, Visible, World};

use super::desc::MaterialDesc;
use super::error::LevelError;
use super::plan::{self, LevelPlan, LevelSpawn, LevelSun, MeshKind, parse_level};

pub struct LevelHandle {
    pub root: Entity,
    pub colliders: Vec<ColliderId>,
    pub stair_meshes: Vec<Handle<MeshData>>,
    pub spawn: LevelSpawn,
    pub sun: LevelSun,
}

/// Meshes and materials for one greybox level. A reload drops every material the new plan does not name.
#[derive(Default)]
pub struct GreyboxCache {
    cuboid: Option<Handle<MeshData>>,
    wedge: Option<Handle<MeshData>>,
    cylinder: Option<Handle<MeshData>>,
    materials: Vec<(MaterialDesc, Handle<Material>)>,
    loaded: u64,
    scratch: LevelPlan,
}

impl GreyboxCache {
    #[cfg(test)]
    pub(crate) fn loaded_bytes(&self) -> u64 {
        self.loaded
    }
}

pub trait GreyboxHost {
    type Error;

    fn upload(&mut self, mesh: MeshData) -> Result<Handle<MeshData>, Self::Error>;
    fn material(&mut self, material: Material) -> Result<Handle<Material>, Self::Error>;
    fn drop_mesh(&mut self, handle: Handle<MeshData>);
    fn drop_material(&mut self, handle: Handle<Material>);
}

#[derive(Debug)]
pub enum LoadError<E> {
    Level(LevelError),
    Host(E),
}

impl<E: std::fmt::Display> std::fmt::Display for LoadError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Level(err) => write!(f, "{err}"),
            Self::Host(err) => write!(f, "{err}"),
        }
    }
}

impl GreyboxHost for Renderer {
    type Error = RenderError;

    fn upload(&mut self, mesh: MeshData) -> Result<Handle<MeshData>, Self::Error> {
        Renderer::upload_mesh(self, mesh)
    }

    fn material(&mut self, material: Material) -> Result<Handle<Material>, Self::Error> {
        Ok(Renderer::add_material(self, material))
    }

    fn drop_mesh(&mut self, handle: Handle<MeshData>) {
        Renderer::drop_mesh(self, handle);
    }

    fn drop_material(&mut self, handle: Handle<Material>) {
        Renderer::drop_material(self, handle);
    }
}

pub fn load_level<H: GreyboxHost>(
    text: &str,
    budgets: &MemBudgets,
    world: &mut World,
    physics: &mut PhysicsWorld,
    cache: &mut GreyboxCache,
    host: &mut H,
) -> Result<LevelHandle, LoadError<H::Error>> {
    let (entities, colliders) = occupancy(world, physics, None);
    let plan = owned_plan(cache, text, budgets, entities, colliders)?;
    let built = match prepare(cache, host, &plan) {
        Ok(built) => built,
        Err(err) => {
            cache.scratch = plan;
            return Err(LoadError::Host(err));
        }
    };
    let handle = place(world, physics, cache, &plan, built, Vec::new());
    cache.scratch = plan;
    Ok(handle)
}

#[cfg(test)]
pub(crate) fn spawn_plan<H: GreyboxHost>(
    plan: &LevelPlan,
    world: &mut World,
    physics: &mut PhysicsWorld,
    cache: &mut GreyboxCache,
    host: &mut H,
) -> Result<LevelHandle, LoadError<H::Error>> {
    let built = prepare(cache, host, plan).map_err(LoadError::Host)?;
    Ok(place(world, physics, cache, plan, built, Vec::new()))
}

pub fn reload_level<H: GreyboxHost>(
    text: &str,
    budgets: &MemBudgets,
    world: &mut World,
    physics: &mut PhysicsWorld,
    cache: &mut GreyboxCache,
    host: &mut H,
    level: &mut LevelHandle,
) -> Result<(), LoadError<H::Error>> {
    let (entities, colliders) = occupancy(world, physics, Some(level));
    let plan = owned_plan(cache, text, budgets, entities, colliders)?;
    let built = match prepare(cache, host, &plan) {
        Ok(built) => built,
        Err(err) => {
            cache.scratch = plan;
            return Err(LoadError::Host(err));
        }
    };
    unload_parts(world, physics, host, level);
    evict_materials(cache, host, &plan);
    let colliders = std::mem::take(&mut level.colliders);
    *level = place(world, physics, cache, &plan, built, colliders);
    cache.scratch = plan;
    Ok(())
}

fn owned_plan<E>(
    cache: &mut GreyboxCache,
    text: &str,
    budgets: &MemBudgets,
    base_entities: u64,
    base_colliders: u64,
) -> Result<LevelPlan, LoadError<E>> {
    let mut plan = std::mem::take(&mut cache.scratch);
    let desc = match parse_level(text) {
        Ok(desc) => desc,
        Err(err) => {
            cache.scratch = plan;
            return Err(LoadError::Level(err));
        }
    };
    if let Err(err) = plan::fill(&mut plan, &desc, budgets, base_entities, base_colliders) {
        cache.scratch = plan;
        return Err(LoadError::Level(err));
    }
    Ok(plan)
}

pub fn unload_level<H: GreyboxHost>(
    world: &mut World,
    physics: &mut PhysicsWorld,
    host: &mut H,
    mut level: LevelHandle,
) {
    unload_parts(world, physics, host, &mut level);
}

struct Built {
    materials: Vec<Handle<Material>>,
    stairs: Vec<Handle<MeshData>>,
}

fn prepare<H: GreyboxHost>(
    cache: &mut GreyboxCache,
    host: &mut H,
    plan: &LevelPlan,
) -> Result<Built, H::Error> {
    let mut stairs = Vec::with_capacity(plan.stairs.len());
    for spec in &plan.stairs {
        let data = primitives::stairs(spec.steps, spec.size);
        let bytes = mesh_bytes(&data);
        match host.upload(data) {
            Ok(handle) => {
                cache.loaded += bytes;
                stairs.push(handle);
            }
            Err(err) => {
                drop_meshes(host, stairs);
                return Err(err);
            }
        }
    }
    if let Err(err) = ensure_units(cache, host, plan) {
        drop_meshes(host, stairs);
        return Err(err);
    }
    let mut materials = Vec::with_capacity(plan.materials.len());
    for desc in &plan.materials {
        match ensure_material(cache, host, *desc) {
            Ok(handle) => materials.push(handle),
            Err(err) => {
                drop_meshes(host, stairs);
                return Err(err);
            }
        }
    }
    Ok(Built { materials, stairs })
}

fn ensure_units<H: GreyboxHost>(
    cache: &mut GreyboxCache,
    host: &mut H,
    plan: &LevelPlan,
) -> Result<(), H::Error> {
    let mut cuboid = false;
    let mut wedge = false;
    let mut cylinder = false;
    for solid in &plan.solids {
        match solid.kind {
            MeshKind::Cuboid => cuboid = true,
            MeshKind::Wedge => wedge = true,
            MeshKind::Cylinder => cylinder = true,
            MeshKind::Stairs(_) => {}
        }
    }
    if cuboid {
        let slot = cache.cuboid;
        cache.cuboid = Some(unit(slot, host, &mut cache.loaded, || {
            primitives::cuboid(Vec3::ONE)
        })?);
    }
    if wedge {
        let slot = cache.wedge;
        cache.wedge = Some(unit(slot, host, &mut cache.loaded, || {
            primitives::wedge(Vec3::ONE)
        })?);
    }
    if cylinder {
        let slot = cache.cylinder;
        cache.cylinder = Some(unit(slot, host, &mut cache.loaded, || {
            primitives::cylinder(0.5, 1.0, 16)
        })?);
    }
    Ok(())
}

fn unit<H: GreyboxHost>(
    slot: Option<Handle<MeshData>>,
    host: &mut H,
    loaded: &mut u64,
    build: impl FnOnce() -> MeshData,
) -> Result<Handle<MeshData>, H::Error> {
    if let Some(handle) = slot {
        return Ok(handle);
    }
    let data = build();
    let bytes = mesh_bytes(&data);
    let handle = host.upload(data)?;
    *loaded += bytes;
    Ok(handle)
}

fn ensure_material<H: GreyboxHost>(
    cache: &mut GreyboxCache,
    host: &mut H,
    desc: MaterialDesc,
) -> Result<Handle<Material>, H::Error> {
    if let Some((_, handle)) = cache.materials.iter().find(|(have, _)| *have == desc) {
        return Ok(*handle);
    }
    let handle = host.material(to_material(desc))?;
    cache.materials.push((desc, handle));
    Ok(handle)
}

fn place(
    world: &mut World,
    physics: &mut PhysicsWorld,
    cache: &GreyboxCache,
    plan: &LevelPlan,
    built: Built,
    mut colliders: Vec<ColliderId>,
) -> LevelHandle {
    let count = u32::try_from(plan.solids.len()).unwrap_or(u32::MAX);
    world.reserve::<(Transform, GlobalTransform, MeshRenderer, Visible, Static)>(count);
    world.reserve::<(
        Transform,
        GlobalTransform,
        Parent,
        MeshRenderer,
        Visible,
        Static,
    )>(count);
    let root = world.spawn((
        Transform {
            rot: Quat::IDENTITY,
            pos: Vec3::ZERO,
            scale: Vec3::ONE,
        },
        Static,
        Children(SmallVec::<[Entity; 4]>::with_capacity(plan.solids.len())),
    ));
    colliders.clear();
    colliders.reserve(collider_total(plan));
    for solid in &plan.solids {
        let entity = world.spawn((
            solid.transform,
            GlobalTransform(Affine3A::IDENTITY),
            MeshRenderer {
                mesh: mesh_handle(cache, solid.kind, &built.stairs),
                material: built.materials[solid.material as usize],
                cast_shadow: false,
            },
            Visible(true),
            Static,
        ));
        world.set_parent(entity, Some(root));
        add_collider(
            physics,
            &mut colliders,
            solid.shape.clone(),
            solid.collider_pose,
            solid.tag,
        );
        for (pose, shape) in &solid.extra {
            add_collider(physics, &mut colliders, shape.clone(), *pose, solid.tag);
        }
    }
    physics.update_queries();
    LevelHandle {
        root,
        colliders,
        stair_meshes: built.stairs,
        spawn: plan.spawn,
        sun: plan.sun,
    }
}

fn mesh_handle(
    cache: &GreyboxCache,
    kind: MeshKind,
    stairs: &[Handle<MeshData>],
) -> Handle<MeshData> {
    match kind {
        MeshKind::Cuboid => cache.cuboid.expect("cuboid mesh"),
        MeshKind::Wedge => cache.wedge.expect("wedge mesh"),
        MeshKind::Cylinder => cache.cylinder.expect("cylinder mesh"),
        MeshKind::Stairs(index) => stairs[usize::from(index)],
    }
}

fn add_collider(
    physics: &mut PhysicsWorld,
    colliders: &mut Vec<ColliderId>,
    shape: ColliderShape,
    pose: Transform,
    tag: SurfaceTag,
) {
    let affine = Affine3A::from_scale_rotation_translation(pose.scale, pose.rot, pose.pos);
    colliders.push(physics.add_static(shape, affine, tag));
}

fn collider_total(plan: &LevelPlan) -> usize {
    plan.solids
        .iter()
        .fold(0, |sum, solid| sum + 1 + solid.extra.len())
}

fn unload_parts<H: GreyboxHost>(
    world: &mut World,
    physics: &mut PhysicsWorld,
    host: &mut H,
    level: &mut LevelHandle,
) {
    world.despawn_recursive(level.root);
    for id in level.colliders.drain(..) {
        physics.remove(id);
    }
    drop_meshes(host, std::mem::take(&mut level.stair_meshes));
    physics.update_queries();
}

fn occupancy(world: &World, physics: &PhysicsWorld, level: Option<&LevelHandle>) -> (u64, u64) {
    let mut entities = world.ecs.len() as u64;
    let mut colliders = physics.live_colliders() as u64;
    if let Some(level) = level {
        entities = entities.saturating_sub(level_entities(world, level));
        colliders = colliders.saturating_sub(level.colliders.len() as u64);
    }
    (entities, colliders)
}

fn level_entities(world: &World, level: &LevelHandle) -> u64 {
    let children = world
        .ecs
        .get::<&Children>(level.root)
        .map(|kids| kids.0.len())
        .unwrap_or(0);
    1 + children as u64
}

fn evict_materials<H: GreyboxHost>(cache: &mut GreyboxCache, host: &mut H, plan: &LevelPlan) {
    let mut kept = Vec::with_capacity(plan.materials.len());
    for (desc, handle) in cache.materials.drain(..) {
        if plan.materials.contains(&desc) {
            kept.push((desc, handle));
        } else {
            host.drop_material(handle);
        }
    }
    cache.materials = kept;
}

fn drop_meshes<H: GreyboxHost>(host: &mut H, meshes: Vec<Handle<MeshData>>) {
    for handle in meshes {
        host.drop_mesh(handle);
    }
}

fn to_material(desc: MaterialDesc) -> Material {
    Material {
        base_color: Vec4::from_array(desc.base_color),
        unlit: false,
        grid: desc.grid.then(GridParams::default),
    }
}

fn mesh_bytes(mesh: &MeshData) -> u64 {
    let bytes = mesh.positions.len() * size_of::<Vec3>()
        + mesh.normals.len() * size_of::<Vec3>()
        + mesh.uvs.len() * size_of::<Vec2>()
        + mesh.indices.len() * size_of::<u32>();
    bytes as u64
}
