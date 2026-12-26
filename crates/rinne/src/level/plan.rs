use glam::Vec3;

use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, SurfaceTag};
use crate::world::Transform;

use super::check::vec3;
use super::desc::{Entry, FogDesc, LEVEL_VERSION, LevelDesc, MaterialDesc, ZoneDesc};
use super::error::{LevelError, LevelErrorKind};
use super::place::{Hulls, place};

#[derive(Clone, Debug)]
pub struct LevelPlan {
    pub spawn: LevelSpawn,
    pub sun: LevelSun,
    pub fog: Option<FogDesc>,
    pub zones: Vec<Zone>,
    pub materials: Vec<MaterialDesc>,
    pub solids: Vec<Solid>,
    pub stairs: Vec<StairSpec>,
}

#[derive(Copy, Clone, Debug)]
pub struct LevelSpawn {
    pub pos: Vec3,
    pub yaw_deg: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct LevelSun {
    pub dir: Vec3,
    pub color: Vec3,
    pub intensity: f32,
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub id: u16,
    pub name: String,
    pub min: Vec3,
    pub max: Vec3,
    pub teleport_pos: Vec3,
    pub teleport_yaw_deg: f32,
    pub label_at: Vec3,
}

#[derive(Clone, Debug)]
pub struct Solid {
    pub kind: MeshKind,
    pub transform: Transform,
    pub material: u16,
    pub tag: SurfaceTag,
    pub shape: ColliderShape,
    pub collider_pose: Transform,
    pub extra: Vec<(Transform, ColliderShape)>,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum MeshKind {
    Cuboid,
    Wedge,
    Cylinder,
    Stairs(u16),
}

#[derive(Copy, Clone, Debug)]
pub struct StairSpec {
    pub steps: u32,
    pub size: Vec3,
}

struct Usage {
    solids: u64,
    colliders: u64,
}

pub fn parse_level(text: &str) -> Result<LevelDesc, LevelError> {
    match ron::from_str::<LevelDesc>(text) {
        Ok(desc) => version(desc),
        Err(err) => match ron::from_str::<VersionPeek>(text) {
            Ok(peek) if peek.version != LEVEL_VERSION => Err(version_error(peek.version)),
            _ => Err(LevelError::new(
                "level",
                LevelErrorKind::Parse,
                err.to_string(),
            )),
        },
    }
}

impl Default for LevelPlan {
    fn default() -> Self {
        Self {
            spawn: LevelSpawn {
                pos: Vec3::ZERO,
                yaw_deg: 0.0,
            },
            sun: LevelSun {
                dir: Vec3::ZERO,
                color: Vec3::ZERO,
                intensity: 0.0,
            },
            fog: None,
            zones: Vec::new(),
            materials: Vec::new(),
            solids: Vec::new(),
            stairs: Vec::new(),
        }
    }
}

pub fn plan_level(desc: &LevelDesc, budgets: &MemBudgets) -> Result<LevelPlan, LevelError> {
    let mut plan = LevelPlan::default();
    fill(&mut plan, desc, budgets)?;
    Ok(plan)
}

pub(crate) fn fill(
    plan: &mut LevelPlan,
    desc: &LevelDesc,
    budgets: &MemBudgets,
) -> Result<(), LevelError> {
    version_of(desc.version)?;
    let spawn_pos = vec3(desc.spawn.pos);
    let mut usage = Usage {
        solids: 1,
        colliders: 0,
    };
    charge(&desc.entries, &mut usage, budgets)?;
    plan.zones.clear();
    plan.materials.clear();
    plan.solids.clear();
    plan.stairs.clear();
    plan.solids
        .reserve(count_to_len(usage.solids.saturating_sub(1)));
    let mut hulls = Hulls::new();
    for (index, entry) in desc.entries.iter().enumerate() {
        let path = format!("entries[{index}]");
        place(
            entry,
            Vec3::ZERO,
            &path,
            &desc.materials,
            &mut hulls,
            &mut plan.stairs,
            &mut plan.solids,
        )?;
    }
    if !spawn_pos.is_finite() {
        return Err(LevelError::new(
            "spawn",
            LevelErrorKind::Spawn,
            "position is non-finite",
        ));
    }
    if plan.solids.iter().any(|solid| open_box(solid, spawn_pos)) {
        return Err(LevelError::new(
            "spawn",
            LevelErrorKind::Spawn,
            "position is inside a box",
        ));
    }
    plan.spawn = LevelSpawn {
        pos: spawn_pos,
        yaw_deg: desc.spawn.yaw_deg,
    };
    plan.sun = LevelSun {
        dir: vec3(desc.sun.dir),
        color: vec3(desc.sun.color),
        intensity: desc.sun.intensity,
    };
    plan.fog = desc.fog;
    plan.zones.extend(desc.zones.iter().map(zone));
    plan.materials.extend(desc.materials.values().copied());
    Ok(())
}

fn charge(entries: &[Entry], usage: &mut Usage, budgets: &MemBudgets) -> Result<(), LevelError> {
    for (index, entry) in entries.iter().enumerate() {
        let path = format!("entries[{index}]");
        charge_entry(entry, &path, usage, budgets)?;
    }
    Ok(())
}

fn charge_entry(
    entry: &Entry,
    path: &str,
    usage: &mut Usage,
    budgets: &MemBudgets,
) -> Result<(), LevelError> {
    match entry {
        Entry::Group { entries, .. } => {
            for (index, child) in entries.iter().enumerate() {
                let child_path = format!("{path}.Group.entries[{index}]");
                charge_entry(child, &child_path, usage, budgets)?;
            }
            Ok(())
        }
        Entry::Repeat { count, entry, .. } => {
            let (solids, colliders) = weight(entry);
            admit(
                path,
                usage,
                solids.saturating_mul(u64::from(*count)),
                colliders.saturating_mul(u64::from(*count)),
                budgets,
            )
        }
        other => {
            let (solids, colliders) = weight(other);
            admit(path, usage, solids, colliders, budgets)
        }
    }
}

fn admit(
    path: &str,
    usage: &mut Usage,
    solids: u64,
    colliders: u64,
    budgets: &MemBudgets,
) -> Result<(), LevelError> {
    let next_solids = usage.solids.saturating_add(solids);
    let next_colliders = usage.colliders.saturating_add(colliders);
    if next_solids > u64::from(budgets.max_entities) {
        return Err(LevelError::new(path, LevelErrorKind::Budget, "entities"));
    }
    if next_colliders > u64::from(budgets.max_colliders) {
        return Err(LevelError::new(path, LevelErrorKind::Budget, "colliders"));
    }
    usage.solids = next_solids;
    usage.colliders = next_colliders;
    Ok(())
}

fn weight(entry: &Entry) -> (u64, u64) {
    match entry {
        Entry::Repeat { count, entry, .. } => {
            let (solids, colliders) = weight(entry);
            (
                solids.saturating_mul(u64::from(*count)),
                colliders.saturating_mul(u64::from(*count)),
            )
        }
        Entry::Group { entries, .. } => entries.iter().fold((0, 0), |sum, entry| {
            let add = weight(entry);
            (sum.0.saturating_add(add.0), sum.1.saturating_add(add.1))
        }),
        Entry::Stairs {
            steps,
            smooth_collider,
            ..
        } => {
            let colliders = if *smooth_collider {
                1
            } else {
                u64::from(*steps)
            };
            (1, colliders)
        }
        _ => (1, 1),
    }
}

fn open_box(solid: &Solid, spawn: Vec3) -> bool {
    if !matches!(solid.kind, MeshKind::Cuboid) {
        return false;
    }
    let half = solid.transform.scale * 0.5;
    let local = solid.transform.rot.inverse() * (spawn - solid.transform.pos);
    // Inverse rotation can put a face point a ulp inside the slab.
    let skin = 1.0e-4;
    local.x.abs() + skin < half.x && local.y.abs() + skin < half.y && local.z.abs() + skin < half.z
}

fn zone(desc: &ZoneDesc) -> Zone {
    Zone {
        id: desc.id,
        name: desc.name.clone(),
        min: vec3(desc.min),
        max: vec3(desc.max),
        teleport_pos: vec3(desc.teleport_pos),
        teleport_yaw_deg: desc.teleport_yaw_deg,
        label_at: vec3(desc.label_at),
    }
}

fn version(desc: LevelDesc) -> Result<LevelDesc, LevelError> {
    version_of(desc.version)?;
    Ok(desc)
}

fn version_of(found: u32) -> Result<(), LevelError> {
    if found == LEVEL_VERSION {
        Ok(())
    } else {
        Err(version_error(found))
    }
}

fn version_error(found: u32) -> LevelError {
    LevelError::new(
        "version",
        LevelErrorKind::Version,
        format!("expected version {LEVEL_VERSION}, found {found}"),
    )
}

fn count_to_len(count: u64) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}

#[derive(serde::Deserialize)]
struct VersionPeek {
    version: u32,
}
