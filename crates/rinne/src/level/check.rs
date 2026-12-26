use glam::{EulerRot, Quat, Vec3};

use crate::world::Transform;

use super::error::{LevelError, LevelErrorKind};

pub(super) fn positive_vec(path: &str, what: &str, value: Vec3) -> Result<Vec3, LevelError> {
    if value.is_finite() && value.x > 0.0 && value.y > 0.0 && value.z > 0.0 {
        Ok(value)
    } else {
        Err(range_error(path, what))
    }
}

pub(super) fn positive_scalar(path: &str, what: &str, value: f32) -> Result<f32, LevelError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(range_error(path, what))
    }
}

pub(super) fn finite_vec(path: &str, what: &str, value: Vec3) -> Result<Vec3, LevelError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(finite_error(path, what))
    }
}

pub(super) fn finite_scalar(path: &str, what: &str, value: f32) -> Result<f32, LevelError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(finite_error(path, what))
    }
}

pub(super) fn euler(rot_deg: Vec3) -> Quat {
    if rot_deg.x == 0.0 && rot_deg.z == 0.0 {
        return yaw_quat(rot_deg.y);
    }
    Quat::from_euler(
        EulerRot::YXZ,
        rot_deg.y.to_radians(),
        rot_deg.x.to_radians(),
        rot_deg.z.to_radians(),
    )
}

pub(super) fn yaw_quat(yaw_deg: f32) -> Quat {
    if yaw_deg == 0.0 {
        Quat::IDENTITY
    } else {
        Quat::from_rotation_y(yaw_deg.to_radians())
    }
}

pub(super) fn xform(pos: Vec3, rot: Quat, scale: Vec3) -> Transform {
    Transform { rot, pos, scale }
}

pub(super) fn vec3(value: [f32; 3]) -> Vec3 {
    Vec3::from_array(value)
}

fn finite_error(path: &str, what: &str) -> LevelError {
    LevelError::new(
        path,
        LevelErrorKind::Range,
        format!("{what} must be finite"),
    )
}

fn range_error(path: &str, what: &str) -> LevelError {
    LevelError::new(
        path,
        LevelErrorKind::Range,
        format!("{what} must be finite and > 0"),
    )
}
