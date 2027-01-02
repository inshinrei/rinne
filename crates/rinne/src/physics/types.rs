use arrayvec::ArrayVec;
use glam::{Affine3A, Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ColliderId {
    index: u32,
    generation: u32,
}

impl ColliderId {
    pub(crate) fn new(index: u32, generation: u32) -> Self {
        Self { index, generation }
    }

    pub(crate) fn index(self) -> u32 {
        self.index
    }

    pub(crate) fn generation(self) -> u32 {
        self.generation
    }
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SurfaceTag {
    pub narrow: bool,
    pub no_wallrun: bool,
    pub no_ledge: bool,
    pub climbable: bool,
}

#[derive(Clone, Debug)]
pub enum ColliderShape {
    Cuboid {
        half: Vec3,
    },
    Capsule {
        radius: f32,
        half_height: f32,
    },
    Sphere {
        r: f32,
    },
    ConvexHull(Vec<Vec3>),
    TriMesh {
        verts: Vec<Vec3>,
        idx: Vec<[u32; 3]>,
    },
}

#[derive(Copy, Clone, Debug)]
pub enum QueryShape {
    Cuboid { half: Vec3 },
    Capsule { radius: f32, half_height: f32 },
    Sphere { r: f32 },
}

#[derive(Clone, Debug)]
pub struct Sensor {
    pub kind: SensorKind,
    pub shape: ColliderShape,
    pub pose: Affine3A,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum SensorKind {
    Ladder { face_normal: Vec3, top_y: f32 },
    Zone(u16),
    KillVolume,
    BoostPad { dir: Vec3, boost: f32, lift: f32 },
    Rail { id: u16 },
}

pub struct QueryScratch {
    pub(crate) candidates: Vec<u32>,
}

impl QueryScratch {
    pub(crate) fn with_capacity(n: usize) -> Self {
        Self {
            candidates: Vec::with_capacity(n),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.candidates.clear();
    }
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub struct QueryStats {
    pub total: u32,
    pub rays: u32,
    pub shape_casts: u32,
    pub overlaps: u32,
    pub contacts: u32,
}

#[derive(Copy, Clone, Debug)]
pub struct RayHit {
    pub point: Vec3,
    pub normal: Vec3,
    pub toi: f32,
    pub collider: ColliderId,
}

#[derive(Copy, Clone, Debug)]
pub struct ShapeHit {
    pub toi: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub collider: ColliderId,
    pub started_penetrating: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct Contact {
    pub normal: Vec3,
    pub depth: f32,
    pub collider: ColliderId,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct QueryFilter {
    pub exclude_sensors: bool,
    pub only_tags: Option<SurfaceTag>,
}

pub type ContactBuf = ArrayVec<Contact, 16>;
pub type CoreBuf = ArrayVec<ColliderId, 16>;
pub type SensorBuf = ArrayVec<(ColliderId, SensorKind), 8>;

pub(crate) fn finite_vec(v: Vec3) -> bool {
    v.is_finite()
}

pub(crate) fn finite_quat(q: Quat) -> bool {
    q.is_finite()
}
