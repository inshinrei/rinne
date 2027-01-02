use glam::{Quat, Vec3};
use rapier3d::parry::math::Pose;
use rapier3d::parry::query::{
    DefaultQueryDispatcher, ShapeCastOptions, ShapeCastStatus, contact, intersection_test,
};
use rapier3d::parry::shape::{Shape, ShapeType};
use rapier3d::prelude::{
    BroadPhaseBvh, Collider, ColliderHandle, ColliderSet, QueryFilter as RapierFilter,
    QueryFilterFlags, Ray, RigidBodySet,
};

use super::Meta;
use super::capsule::{CapsuleHit, capsule_hit};
use super::convert::{pose_from, query_shape, vec3_to_vector, vector_to_vec3};
use super::keep::{keep_contact, keep_core, keep_sensor};
use super::types::{
    ColliderId, Contact, ContactBuf, CoreBuf, QueryFilter, QueryScratch, QueryShape, QueryStats,
    RayHit, SensorBuf, SensorKind, ShapeHit, SurfaceTag, finite_quat, finite_vec,
};

const HARD_LIMIT: u32 = 128;

enum Kind {
    Ray,
    Shape,
    Overlap,
    Contact,
    Sensor,
}

struct CastControl<'a> {
    filter: QueryFilter,
    exclude: &'a [ColliderId],
    stop_at_penetration: bool,
}

pub struct Queries<'a> {
    pub(crate) colliders: &'a ColliderSet,
    pub(crate) bodies: &'a RigidBodySet,
    pub(crate) broad_phase: &'a BroadPhaseBvh,
    pub(crate) dispatcher: &'a DefaultQueryDispatcher,
    pub(crate) meta: &'a [Meta],
    pub(crate) scratch: &'a mut QueryScratch,
    pub(crate) stats: &'a mut QueryStats,
}

impl Queries<'_> {
    pub fn raycast(
        &mut self,
        origin: Vec3,
        dir: Vec3,
        max: f32,
        filter: QueryFilter,
    ) -> Option<RayHit> {
        self.bump(Kind::Ray);
        let dir = unit_dir(origin, dir, max)?;
        let meta = self.meta;
        let colliders = self.colliders;
        let bodies = self.bodies;
        let broad_phase = self.broad_phase;
        let dispatcher = self.dispatcher;
        let want = filter.only_tags;
        let pred = move |handle: ColliderHandle, _: &Collider| tag_matches(meta, handle, want);
        let scene = scene_filter(flags_for(&filter, false), want.is_some(), &pred);
        let pipeline = broad_phase.as_query_pipeline(dispatcher, bodies, colliders, scene);
        let ray = Ray::new(vec3_to_vector(origin), vec3_to_vector(dir));
        let (handle, hit) = pipeline.cast_ray_and_get_normal(&ray, max, true)?;
        let collider = id_of(meta, handle)?;
        Some(RayHit {
            point: origin + dir * hit.time_of_impact,
            normal: vector_to_vec3(hit.normal),
            toi: hit.time_of_impact,
            collider,
        })
    }

    pub fn shape_cast(
        &mut self,
        shape: QueryShape,
        from: Vec3,
        rot: Quat,
        dir: Vec3,
        max: f32,
        filter: QueryFilter,
    ) -> Option<ShapeHit> {
        self.cast_shape(
            shape,
            from,
            rot,
            dir,
            max,
            CastControl {
                filter,
                exclude: &[],
                stop_at_penetration: true,
            },
        )
    }

    pub(crate) fn shape_cast_excluding(
        &mut self,
        shape: QueryShape,
        from: Vec3,
        dir: Vec3,
        max: f32,
        filter: QueryFilter,
        exclude: &[ColliderId],
    ) -> Option<ShapeHit> {
        self.cast_shape(
            shape,
            from,
            Quat::IDENTITY,
            dir,
            max,
            CastControl {
                filter,
                exclude,
                stop_at_penetration: false,
            },
        )
    }

    fn cast_shape(
        &mut self,
        shape: QueryShape,
        from: Vec3,
        rot: Quat,
        dir: Vec3,
        max: f32,
        control: CastControl<'_>,
    ) -> Option<ShapeHit> {
        self.bump(Kind::Shape);
        if !finite_vec(from) || !finite_quat(rot) {
            return None;
        }
        let dir = unit_dir(from, dir, max)?;
        let stack = query_shape(shape);
        let meta = self.meta;
        let colliders = self.colliders;
        let bodies = self.bodies;
        let broad_phase = self.broad_phase;
        let dispatcher = self.dispatcher;
        let want = control.filter.only_tags;
        let exclude = control.exclude;
        let pred = move |handle: ColliderHandle, _: &Collider| {
            if !tag_matches(meta, handle, want) {
                return false;
            }
            let (index, generation) = handle.into_raw_parts();
            exclude
                .iter()
                .all(|id| id.index() != index || id.generation() != generation)
        };
        let scene = scene_filter(
            flags_for(&control.filter, false),
            want.is_some() || !exclude.is_empty(),
            &pred,
        );
        let pipeline = broad_phase.as_query_pipeline(dispatcher, bodies, colliders, scene);
        let options = ShapeCastOptions {
            max_time_of_impact: max,
            target_distance: 0.0,
            stop_at_penetration: control.stop_at_penetration,
            compute_impact_geometry_on_penetration: true,
        };
        let (handle, hit) = pipeline.cast_shape(
            &pose_from(from, rot),
            vec3_to_vector(dir),
            stack.as_shape(),
            options,
        )?;
        let collider = id_of(meta, handle)?;
        Some(ShapeHit {
            toi: hit.time_of_impact,
            point: vector_to_vec3(hit.witness1),
            normal: vector_to_vec3(hit.normal1),
            collider,
            started_penetrating: hit.status == ShapeCastStatus::PenetratingOrWithinTargetDist,
        })
    }

    pub fn overlap_any(
        &mut self,
        shape: QueryShape,
        at: Vec3,
        rot: Quat,
        filter: QueryFilter,
    ) -> bool {
        self.bump(Kind::Overlap);
        if !finite_vec(at) || !finite_quat(rot) {
            return false;
        }
        let stack = query_shape(shape);
        let meta = self.meta;
        let colliders = self.colliders;
        let bodies = self.bodies;
        let broad_phase = self.broad_phase;
        let dispatcher = self.dispatcher;
        let want = filter.only_tags;
        let pred = move |handle: ColliderHandle, _: &Collider| tag_matches(meta, handle, want);
        let scene = scene_filter(flags_for(&filter, false), want.is_some(), &pred);
        let pipeline = broad_phase.as_query_pipeline(dispatcher, bodies, colliders, scene);
        pipeline
            .intersect_shape(pose_from(at, rot), stack.as_shape())
            .next()
            .is_some()
    }

    pub fn contacts(
        &mut self,
        shape: QueryShape,
        at: Vec3,
        rot: Quat,
        prediction: f32,
        out: &mut ContactBuf,
    ) {
        self.contacts_and_core(shape, at, rot, prediction, out, &mut CoreBuf::new());
    }

    pub fn contacts_and_core(
        &mut self,
        shape: QueryShape,
        at: Vec3,
        rot: Quat,
        prediction: f32,
        out: &mut ContactBuf,
        core: &mut CoreBuf,
    ) {
        self.bump(Kind::Contact);
        out.clear();
        core.clear();
        if !finite_vec(at) || !finite_quat(rot) || !prediction.is_finite() {
            return;
        }
        let stack = query_shape(shape);
        let pose = pose_from(at, rot);
        let filter = QueryFilter {
            exclude_sensors: true,
            only_tags: None,
        };
        self.collect(stack.as_shape(), pose, prediction, filter, false);
        let count = self.scratch.candidates.len();
        for slot in 0..count {
            let index = self.scratch.candidates[slot];
            match self.contact_at(index, stack.as_shape(), &pose, prediction) {
                Some(CapsuleHit::Surface(hit)) => keep_contact(out, hit),
                Some(CapsuleHit::Core(id)) => keep_core(core, id),
                None => continue,
            }
        }
    }

    pub fn sensors_at(&mut self, shape: QueryShape, at: Vec3, out: &mut SensorBuf) {
        self.bump(Kind::Sensor);
        out.clear();
        if !finite_vec(at) {
            return;
        }
        let stack = query_shape(shape);
        let pose = pose_from(at, Quat::IDENTITY);
        self.collect(stack.as_shape(), pose, 0.0, QueryFilter::default(), true);
        let count = self.scratch.candidates.len();
        for slot in 0..count {
            let index = self.scratch.candidates[slot];
            let Some(hit) = self.sensor_at(index, stack.as_shape(), &pose) else {
                continue;
            };
            keep_sensor(out, hit);
        }
    }

    pub fn tag(&self, id: ColliderId) -> SurfaceTag {
        tag_of(self.meta, id)
    }

    pub(crate) fn overhead_exit(&self, id: ColliderId, point: Vec3, normal: Vec3) -> f32 {
        let handle = ColliderHandle::from_raw_parts(id.index(), id.generation());
        let Some(collider) = self.colliders.get(handle) else {
            return point.y;
        };
        if let Some(cuboid) = collider.shape().as_cuboid() {
            let rot = collider.position().rotation;
            let quat = Quat::from_xyzw(rot.x, rot.y, rot.z, rot.w);
            let ny = normal.y.abs();
            if ny >= 1e-3 && normal.dot(quat * Vec3::Y) >= 0.99 {
                return point.y - cuboid.half_extents.y * 2.0 / ny;
            }
            return collider.compute_aabb().mins.y;
        }
        let inside = point - normal * 1e-3;
        let ray = Ray::new(vec3_to_vector(inside), vec3_to_vector(Vec3::NEG_Y));
        let shape = collider.shape();
        let toi = shape.cast_ray(collider.position(), &ray, 32.0, false);
        inside.y - toi.unwrap_or(inside.y - point.y)
    }
    fn bump(&mut self, kind: Kind) {
        debug_assert!(self.stats.total < HARD_LIMIT);
        self.stats.total += 1;
        match kind {
            Kind::Ray => self.stats.rays += 1,
            Kind::Shape => self.stats.shape_casts += 1,
            Kind::Overlap => self.stats.overlaps += 1,
            Kind::Contact => self.stats.contacts += 1,
            Kind::Sensor => {}
        }
    }

    fn collect(
        &mut self,
        shape: &dyn Shape,
        pose: Pose,
        prediction: f32,
        filter: QueryFilter,
        sensors_only: bool,
    ) {
        let mut aabb = shape.compute_aabb(&pose);
        let pad = vec3_to_vector(Vec3::splat(prediction.max(0.0)));
        aabb.mins -= pad;
        aabb.maxs += pad;
        let meta = self.meta;
        let colliders = self.colliders;
        let bodies = self.bodies;
        let broad_phase = self.broad_phase;
        let dispatcher = self.dispatcher;
        let want = filter.only_tags;
        let pred = move |handle: ColliderHandle, _: &Collider| tag_matches(meta, handle, want);
        let scene = scene_filter(flags_for(&filter, sensors_only), want.is_some(), &pred);
        let pipeline = broad_phase.as_query_pipeline(dispatcher, bodies, colliders, scene);
        self.scratch.clear();
        for (handle, _) in pipeline.intersect_aabb_conservative(aabb) {
            self.scratch.candidates.push(handle.into_raw_parts().0);
        }
    }

    fn contact_at(
        &self,
        index: u32,
        shape: &dyn Shape,
        pose: &Pose,
        prediction: f32,
    ) -> Option<CapsuleHit> {
        let meta = self.meta.get(index as usize)?;
        if !meta.live() {
            return None;
        }
        let handle = ColliderHandle::from_raw_parts(index, meta.generation);
        let collider = self.colliders.get(handle)?;
        let id = ColliderId::new(index, meta.generation);
        if let Some(capsule) = shape.as_capsule() {
            return capsule_hit(
                capsule,
                pose,
                collider.position(),
                collider.shape(),
                prediction,
                id,
            );
        }
        let hit = contact(
            pose,
            shape,
            collider.position(),
            collider.shape(),
            prediction,
        )
        .ok()??;
        Some(CapsuleHit::Surface(Contact {
            normal: vector_to_vec3(hit.normal2),
            depth: -hit.dist,
            collider: id,
        }))
    }

    pub(crate) fn cuboid_face(&self, id: ColliderId, normal: Vec3, dir: Vec3) -> Option<Vec3> {
        if !normal.is_finite() || !dir.is_finite() {
            return None;
        }
        let handle = ColliderHandle::from_raw_parts(id.index(), id.generation());
        let collider = self.colliders.get(handle)?;
        if collider.shape().shape_type() != ShapeType::Cuboid {
            return None;
        }
        let rotation = collider.position().rotation;
        let quat = Quat::from_xyzw(rotation.x, rotation.y, rotation.z, rotation.w);
        let face = nearest_face(quat.inverse() * normal, quat.inverse() * dir)?;
        Some(quat * face)
    }

    fn sensor_at(
        &self,
        index: u32,
        shape: &dyn Shape,
        pose: &Pose,
    ) -> Option<(ColliderId, SensorKind)> {
        let meta = self.meta.get(index as usize)?;
        if !meta.live() {
            return None;
        }
        let kind = meta.sensor?;
        let handle = ColliderHandle::from_raw_parts(index, meta.generation);
        let collider = self.colliders.get(handle)?;
        let hit = intersection_test(pose, shape, collider.position(), collider.shape()).ok()?;
        if !hit.intersecting {
            return None;
        }
        Some((ColliderId::new(index, meta.generation), kind))
    }
}

fn nearest_face(normal: Vec3, dir: Vec3) -> Option<Vec3> {
    let weight = normal.abs();
    let best = weight.max_element();
    if best < 1e-6 {
        return None;
    }
    let mut face = None;
    let mut oppose = f32::MAX;
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        if weight.dot(axis) + 1e-4 < best {
            continue;
        }
        let sign = normal.dot(axis).signum();
        if sign == 0.0 {
            continue;
        }
        let candidate = axis * sign;
        let into = dir.dot(candidate);
        if into < oppose {
            oppose = into;
            face = Some(candidate);
        }
    }
    face
}

pub(crate) fn tag_of(meta: &[Meta], id: ColliderId) -> SurfaceTag {
    let Some(slot) = meta.get(id.index() as usize) else {
        return SurfaceTag::default();
    };
    if !slot.live() || slot.generation != id.generation() {
        return SurfaceTag::default();
    }
    slot.tag
}

fn id_of(meta: &[Meta], handle: ColliderHandle) -> Option<ColliderId> {
    let (index, generation) = handle.into_raw_parts();
    let slot = meta.get(index as usize)?;
    if !slot.live() || slot.generation != generation {
        return None;
    }
    Some(ColliderId::new(index, generation))
}

fn tag_matches(meta: &[Meta], handle: ColliderHandle, want: Option<SurfaceTag>) -> bool {
    let Some(want) = want else {
        return true;
    };
    let (index, generation) = handle.into_raw_parts();
    let Some(slot) = meta.get(index as usize) else {
        return false;
    };
    slot.live() && slot.generation == generation && slot.tag == want
}

fn unit_dir(origin: Vec3, dir: Vec3, max: f32) -> Option<Vec3> {
    if !finite_vec(origin) || !finite_vec(dir) || !max.is_finite() || max < 0.0 {
        return None;
    }
    let len_sq = dir.length_squared();
    if len_sq == 0.0 {
        return None;
    }
    let unit = dir / len_sq.sqrt();
    if unit.is_finite() { Some(unit) } else { None }
}

fn flags_for(filter: &QueryFilter, sensors_only: bool) -> QueryFilterFlags {
    if sensors_only {
        QueryFilterFlags::EXCLUDE_SOLIDS
    } else if filter.exclude_sensors {
        QueryFilterFlags::EXCLUDE_SENSORS
    } else {
        QueryFilterFlags::empty()
    }
}

fn scene_filter<'a>(
    flags: QueryFilterFlags,
    use_pred: bool,
    pred: &'a dyn Fn(ColliderHandle, &Collider) -> bool,
) -> RapierFilter<'a> {
    RapierFilter {
        flags,
        predicate: use_pred.then_some(pred),
        ..RapierFilter::default()
    }
}
