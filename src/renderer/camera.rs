use std::ops::Deref;

use deps::{
    bevy::ecs::{
        self as bevy_ecs,
        prelude::{Bundle, Entity, Query, Res},
    },
    bytemuck::{self, Pod, Zeroable},
    wgpu,
};

use crate::{math, transform::Transform};

#[repr(C)]
#[derive(Debug, Clone, Copy, Zeroable, Pod)]
pub struct CamUniform {
    pub position: math::Vec4,
    pub view_projection: math::Mat4,
}
impl CamUniform {
    pub const BIND_GROUP_LAYOUT_DESC: wgpu::BindGroupLayoutDescriptor<'static> =
        wgpu::BindGroupLayoutDescriptor {
            label: Some("bind_group_layout_cam_uniform"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStage::all(),
                ty: wgpu::BindingType::Buffer {
                    has_dynamic_offset: false,
                    min_binding_size: None,
                    ty: wgpu::BufferBindingType::Uniform,
                },
                count: None,
            }],
        };
}

#[derive(Debug, Copy, Clone)]
pub enum CameraProjection {
    Ortho {
        near: f32, // hither
        far: f32,  // yon
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
    },
    Perspective {
        near: f32, // hither
        far: f32,  // yon
        vertical_fov_radians: f32,
        aspect_ratio: f32,
    },
}
impl Default for CameraProjection {
    fn default() -> Self {
        CameraProjection::Perspective {
            far: 10.,
            near: 0.,
            aspect_ratio: 1.,
            vertical_fov_radians: 40. * (1.0 / math::DEGREE_TO_RADIAN_RATIO as f32),
        }
    }
}

impl CameraProjection {
    #[inline]
    pub fn get_cam_uniform(&self, transform: &Transform) -> CamUniform {
        CamUniform {
            position: math::Vec4::from(((transform.translation.as_f32()), 1.)),
            view_projection: self.view_projection_matrix(transform),
        }
    }

    #[inline]
    pub fn view_projection_matrix(&self, transform: &Transform) -> math::Mat4 {
        self.projection_matrix() * CameraProjection::view_matrix(transform)
    }
    #[inline]
    pub fn view_projection_matrix_2(&self, transform: &Transform) -> math::Mat4 {
        self.projection_matrix() * CameraProjection::view_matrix_2(transform)
    }

    #[inline]
    pub fn view_matrix(transform: &Transform) -> math::Mat4 {
        /* let look_at =
            transform.rotation * math::DQuat::from(math::DVec4::Z) * transform.rotation.conjugate();
        let up =
            transform.rotation * math::DQuat::from(math::DVec4::Y) * transform.rotation.conjugate(); */

        let look_at = transform.rotation * math::DVec3::Z;
        let up = transform.rotation * math::DVec3::Y;
        math::Mat4::look_at_rh(
            transform.translation.as_f32(),
            look_at.as_f32(),
            up.as_f32(),
        )
    }

    /// FIXME:: this has broken
    /// This assumes assumes the world space origin is the camera
    /// not just view space, world space
    /// Be sure to translate all your transforms relative to the camera
    ///
    // Lifted from Real-Time Rendering (4th. Ed) - Akienne-Moller et. al.
    // Chap 4 - 4.7 Projections
    #[inline]
    pub fn view_matrix_2(transform: &Transform) -> math::Mat4 {
        let look_at = transform.rotation * math::DVec3::Z;
        let look_at = look_at - transform.translation;
        let look_at: math::Vec3A = look_at.as_f32().into();

        let up = transform.rotation * math::DVec3::Y;
        let up: math::Vec3A = up.as_f32().into();
        // normalized vector from target to camera
        let view = -look_at.normalize();
        let right = -(view.cross(up)).normalize();
        let up = view.cross(right);
        math::Mat4::from_cols_array_2d(&[
            [right.x, up.x, view.x, 0.],
            [right.y, up.y, view.y, 0.],
            [right.z, up.z, view.z, 0.],
            [0., 0., 0., 1.],
        ])
    }

    // Modifed from Real-Time Rendering (4th. Ed) - Akienne-Moller et. al.
    // Chap 4 - 4.7 Projections
    #[inline]
    pub fn projection_matrix(&self) -> math::Mat4 {
        match self {
            CameraProjection::Ortho {
                near,
                far,
                left,
                right,
                bottom,
                top,
            } => {
                math::Mat4::from_cols_array_2d(&[
                    [2. / (right - left), 0., 0., 0.],
                    [0., 2. / (top - bottom), 0., 0.],
                    [0., 0., 1. / (near - far), 0.],
                    [
                        -(right + left) / (right - left),
                        -(top + bottom) / (top - bottom),
                        near / (near - far),
                        1.,
                    ],
                ])
                // math::Mat4::orthographic_rh(*left, *right, *bottom, *top, *near, *far)
            }
            CameraProjection::Perspective {
                near,
                far,
                vertical_fov_radians,
                aspect_ratio,
            } => {
                let c = 1. / (0.5 * vertical_fov_radians).tan();
                let r = far / (near - far);
                math::Mat4::from_cols_array_2d(&[
                    [c / aspect_ratio, 0., 0., 0.],
                    [0., c, 0., 0.],
                    [0., 0., r, -1.],
                    [0., 0., r * near, 0.],
                ])
                // math::Mat4::perspective_rh(*vertical_fov_radians, *aspect_ratio, *near, *far)
            }
        }
    }
}

#[derive(Bundle)]
pub struct CameraBundle {
    pub transform: Transform,
    pub projection: CameraProjection,
}

pub struct ActiveCamera(pub Entity);

impl Deref for ActiveCamera {
    type Target = Entity;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

pub struct ActiveCameraResources {
    pub bind_group: wgpu::BindGroup,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub uniform_buffer: wgpu::Buffer,
}

pub mod systems {
    use super::*;
    pub fn update_cam_uniform_buffer(
        cameras: Query<(&Transform, &CameraProjection)>,
        cmd_queue: Res<wgpu::Queue>,
        active_camera: Option<Res<ActiveCamera>>,
        active_camera_resources: Res<ActiveCameraResources>,
    ) {
        let (xform, projection) = cameras
            .get(active_camera.expect("no active camera found").0)
            .unwrap();

        cmd_queue.write_buffer(
            &active_camera_resources.uniform_buffer,
            0,
            bytemuck::bytes_of(&projection.get_cam_uniform(xform)),
        );
    }
}
