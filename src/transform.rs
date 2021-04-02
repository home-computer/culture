use deps::serde::{self, Deserialize, Serialize};

use crate::math::{DQuat, DVec3};

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize, Default)]
#[serde(crate = "self::serde")]
pub struct Transform {
    pub translation: DVec3,
    pub rotation: DQuat,
    pub scaling: DVec3,
}

impl Transform {
    pub fn from_translation(translation: impl Into<DVec3>) -> Self {
        Self {
            translation: translation.into(),
            ..Default::default()
        }
    }
    pub fn from_rotation(rotation: impl Into<DQuat>) -> Self {
        Self {
            rotation: rotation.into(),
            ..Default::default()
        }
    }
    pub fn from_axis_angle_rotation(axis: impl Into<DVec3>, radians: f64) -> Self {
        Self {
            rotation: DQuat::from_axis_angle(axis.into(), radians),
            ..Default::default()
        }
    }
    pub fn from_euler_angles(x_radians: f64, y_radians: f64, z_radians: f64) -> Self {
        Self {
            rotation: DQuat::from_rotation_ypr(y_radians, x_radians, z_radians),
            ..Default::default()
        }
    }
}
