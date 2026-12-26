use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::physics::SurfaceTag;

pub const LEVEL_VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LevelDesc {
    pub version: u32,
    pub name: String,
    pub spawn: Spawn,
    pub sun: SunDesc,
    #[serde(default)]
    pub fog: Option<FogDesc>,
    pub materials: BTreeMap<String, MaterialDesc>,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub zones: Vec<ZoneDesc>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Spawn {
    pub pos: [f32; 3],
    pub yaw_deg: f32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SunDesc {
    pub dir: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
}

#[derive(Copy, Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FogDesc {
    pub density: f32,
    pub start: f32,
}

#[derive(Copy, Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialDesc {
    pub base_color: [f32; 4],
    #[serde(default)]
    pub grid: bool,
}

// `f32` is not `Eq`. Bit patterns keep a NaN equal to itself so a material can key a cache.

impl PartialEq for MaterialDesc {
    fn eq(&self, other: &Self) -> bool {
        self.grid == other.grid && color_bits(self.base_color) == color_bits(other.base_color)
    }
}

impl Eq for MaterialDesc {}

fn color_bits(color: [f32; 4]) -> [u32; 4] {
    [
        color[0].to_bits(),
        color[1].to_bits(),
        color[2].to_bits(),
        color[3].to_bits(),
    ]
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneDesc {
    pub id: u16,
    pub name: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub teleport_pos: [f32; 3],
    pub teleport_yaw_deg: f32,
    pub label_at: [f32; 3],
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub enum Entry {
    Box {
        at: [f32; 3],
        size: [f32; 3],
        rot_deg: [f32; 3],
        mat: String,
        #[serde(default)]
        tag: SurfaceTag,
    },
    Ramp {
        at: [f32; 3],
        size: [f32; 3],
        yaw_deg: f32,
        mat: String,
    },
    Stairs {
        at: [f32; 3],
        steps: u32,
        step_h: f32,
        step_d: f32,
        width: f32,
        yaw_deg: f32,
        mat: String,
        smooth_collider: bool,
    },
    Cylinder {
        at: [f32; 3],
        r: f32,
        h: f32,
        mat: String,
        #[serde(default)]
        tag: SurfaceTag,
    },
    Group {
        name: String,
        offset: [f32; 3],
        entries: Vec<Entry>,
    },
    Repeat {
        count: u32,
        step: [f32; 3],
        entry: Box<Entry>,
    },
}
