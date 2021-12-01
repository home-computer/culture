use std::ops::Deref;

use deps::{
    bevy::ecs::{
        self as bevy_ecs,
        prelude::{Bundle, Entity, Query, Res},
    },
    bytemuck::{self, Pod, Zeroable},
    wgpu,
};

use crate::{
    math,
    transform::{GlobalTransform, Transform},
};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Zeroable, Pod)]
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
                visibility: wgpu::ShaderStages::all(),
                ty: wgpu::BindingType::Buffer {
                    has_dynamic_offset: false,
                    min_binding_size: None,
                    ty: wgpu::BufferBindingType::Uniform,
                },
                count: None,
            }],
        };
}

#[derive(Debug, Clone)]
pub enum CameraProjection {
    Ortho {
        near: f64, // hither
        far: f64,  // yon
        left: f64,
        right: f64,
        bottom: f64,
        top: f64,
    },
    Perspective {
        near: f64, // hither
        // far: f64,  // yon
        vertical_fov_radians: f64,
        aspect_ratio: f64,
    },
}
impl Default for CameraProjection {
    fn default() -> Self {
        CameraProjection::Perspective {
            // far: 10.,
            near: 0.01,
            aspect_ratio: 1.,
            vertical_fov_radians: 40. * (1.0 / math::DEGREE_TO_RADIAN_RATIO),
        }
    }
}

#[rustfmt::skip]
pub const OPENGL_TO_WGPU_MATRIX: math::DMat4 = math::const_dmat4!(
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 0.5, 0.0],
    [0.0, 0.0, 0.5, 1.0]
);

impl CameraProjection {
    #[inline]
    pub fn get_cam_uniform(&self, transform: &GlobalTransform) -> CamUniform {
        CamUniform {
            position: math::DVec4::from(((transform.translation), 1.)).as_f32(),
            view_projection: (self.projection_matrix()
                * CameraProjection::view_matrix_2(transform))
            .as_f32(),
        }
    }

    #[inline]
    pub fn view_matrix(xform: &GlobalTransform) -> math::DMat4 {
        /* let look_at =
            transform.rotation * math::DQuat::from(math::DVec4::Z) * transform.rotation.conjugate();
        let up =
            transform.rotation * math::DQuat::from(math::DVec4::Y) * transform.rotation.conjugate(); */

        // let eye_pos = transform.translation;
        /* let eye_pos = math::DVec3::ZERO;
        let look_dir = transform.rotation * math::DVec3::Z;
        let up = transform.rotation * math::DVec3::Y;

        // let view = (eye_pos -look_at).normalized();
        let view = -look_dir;
        let right = -(view.cross(up)).normalize();
        let up = view.cross(right);
        math::DMat4::from_cols_array_2d(&[
            [right.x, up.x, view.x, 0.],
            [right.y, up.y, view.y, 0.],
            [right.z, up.z, view.z, 0.],
            [
                -eye_pos.dot(right),
                -eye_pos.dot(up),
                -eye_pos.dot(view),
                1.,
            ],
        ]) */
        math::DMat4::from_rotation_translation(xform.rotation, xform.translation).inverse()
    }

    /// This assumes assumes the world space origin is the camera
    /// not just view space, world space
    /// Be sure to translate all your transforms relative to the camera
    ///
    // Lifted from Real-Time Rendering (4th. Ed) - Akienne-Moller et. al.
    // Chap 4 - 4.7 Projections
    #[inline]
    pub fn view_matrix_2(transform: &GlobalTransform) -> math::DMat4 {
        //math::DMat4::from_quat(transform.rotation).inverse()
        math::DMat4::from_rotation_translation(transform.rotation, math::DVec3::Z).inverse()
        /*
        let look_dir = transform.rotation * math::DVec3::Z;
        // let look_dir = look_dir - transform.translation;

        let up = transform.rotation * math::DVec3::Y;

        // normalized vector from target to camera
        let view = look_dir;
        let right = -(view.cross(up)).normalize();
        let up = view.cross(right);
        math::DMat4::from_cols_array_2d(&[
            [right.x, up.x, view.x, 0.],
            [right.y, up.y, view.y, 0.],
            [right.z, up.z, view.z, 0.],
            [0., 0., 0., 1.],
        ]) */
    }

    // Modifed from Real-Time Rendering (4th. Ed) - Akienne-Moller et. al.
    // Chap 4 - 4.7 Projections
    #[inline]
    pub fn projection_matrix(&self) -> math::DMat4 {
        match self {
            CameraProjection::Ortho {
                near,
                far,
                left,
                right,
                bottom,
                top,
            } => {
                /*  math::DMat4::from_cols_array_2d(&[
                    [2. / (right - left), 0., 0., 0.],
                    [0., 2. / (top - bottom), 0., 0.],
                    [0., 0., 1. / (near - far), 0.],
                    [
                        -(right + left) / (right - left),
                        -(top + bottom) / (top - bottom),
                        near / (near - far),
                        1.,
                    ],
                ]) */
                math::DMat4::orthographic_rh(*left, *right, *bottom, *top, *near, *far)
            }
            CameraProjection::Perspective {
                near,
                // far,
                vertical_fov_radians,
                aspect_ratio,
            } => {
                /* let c = 1. / (0.5 * vertical_fov_radians).tan();
                let r = far / (near - far);
                math::DMat4::from_cols_array_2d(&[
                        [c / aspect_ratio, 0., 0., 0.],
                        [0., c, 0., 0.],
                        [0., 0., r, -1.],
                        [0., 0., r * near, 0.],
                    ]) */
                /* OPENGL_TO_WGPU_MATRIX
                 *
                math::DMat4::perspective_rh_gl(*vertical_fov_radians, *aspect_ratio, *near, *far) */
                math::DMat4::perspective_infinite_reverse_rh(
                    *vertical_fov_radians,
                    *aspect_ratio,
                    *near,
                )
            }
        }
    }
}

#[derive(Bundle)]
pub struct CameraBundle {
    pub transform: Transform,
    pub global_transform: GlobalTransform,
    pub projection: CameraProjection,
}
impl CameraBundle {
    pub fn new(transform: Transform, projection: CameraProjection) -> CameraBundle {
        CameraBundle {
            global_transform: transform.clone().into(),
            transform,
            projection,
        }
    }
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
        cameras: Query<(&GlobalTransform, &CameraProjection)>,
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

#[test]
fn feature() {
    use super::instances::*;

    let mesh: &[math::Vec4] = &[
        [0., 1., 0., 1.].into(),
        [-1., -1., 0., 1.].into(),
        [1., -1., 0., 1.].into(),
    ][..];

    let xforms = (-50..50)
        .into_iter()
        .filter(|n| n % 5 == 0)
        .flat_map(move |row| {
            (-25..25)
                .into_iter()
                .filter(|n| n % 5 == 0)
                .flat_map(move |column| {
                    (-50..50)
                        .into_iter()
                        .filter(|n| n % 5 == 0)
                        .map(move |depth| GlobalTransform {
                            scale: math::DVec3::ONE,
                            translation: [row as f64, column as f64, depth as f64].into(),
                            ..Default::default()
                        })
                })
        })
        .collect::<Vec<_>>();

    let proj = CameraProjection::Perspective {
        near: 0.,
        aspect_ratio: 1.,
        vertical_fov_radians: 40. * (1.0 / math::DEGREE_TO_RADIAN_RATIO),
    };
    let mut output = vec![];
    for ii in 0..5 {
        let cam_xform = GlobalTransform {
            translation: [0., ii as f64, 0.].into(),
            ..Default::default()
        };
        let vproj_mat = proj.get_cam_uniform(&cam_xform);
        let model_mats = xforms
            .iter()
            .map(|xform| InstanceRaw::from(xform))
            .collect::<Vec<_>>();
        output.push(
            model_mats
                .into_iter()
                .flat_map(|inst| {
                    mesh.iter()
                        .cloned()
                        .map(move |v| vproj_mat.view_projection * (inst.transform * v))
                })
                .collect::<Vec<_>>(),
        );
    }
    let mut equal_count = 0;
    for ii in 0..output.len() {
        for jj in 0..output.len() {
            /* if ii != jj && output[ii].iter().eq(output[jj].iter()) {
                equal_count += 1;
            } */
            if ii != jj
                && output[ii]
                    .iter()
                    .zip(output[jj].iter())
                    // .all(|(a, b)| (a.x - b.x + a.y - b.y + a.z - b.z + a.w - b.w) < f32::EPSILON)
                    .all(|(a, b)| (*a - *b).length() < f32::EPSILON)
            {
                equal_count += 1;
            }
        }
    }

    for v in output {
        let mut sum = 0.;
        let mut count = 0.;
        let mut max = 0.;
        let mut min = 0.;
        for v in v {
            count += 1.;
            let value = v.z;
            sum += value;
            if value > max {
                max = value;
            }
            if value < min {
                min = value;
            }
        }
        println!("avg z value {}, max {}, min {}", sum / count, max, min);
    }
    dbg!(equal_count);
}

#[test]
fn perspectiv_projection_z_range() {
    // triangle mesh in homogenous coords
    let mesh: &[math::DVec4] = &[
        [0., 1., 0., 1.].into(),
        [-1., -1., 0., 1.].into(),
        [1., -1., 0., 1.].into(),
    ][..];

    // scale, translation and rotation for instances of mesh
    let xforms = (-50..50)
        .into_iter()
        .filter(|n| n % 5 == 0)
        .flat_map(move |row| {
            (-25..25)
                .into_iter()
                .filter(|n| n % 5 == 0)
                .flat_map(move |column| {
                    (-50..50)
                        .into_iter()
                        .filter(|n| n % 5 == 0)
                        .map(move |depth| {
                            (
                                math::DVec3::ONE,                                 // scale
                                [row as f64, column as f64, depth as f64].into(), // translation
                                math::DQuat::IDENTITY,                            // rotation
                            )
                        })
                })
        })
        .collect::<Vec<(math::DVec3, math::DVec3, math::DQuat)>>();
    // model matrices for instances
    let model_mats = xforms
        .into_iter()
        .map(|(scale, pos, rot)| math::DMat4::from_scale_rotation_translation(scale, rot, pos))
        .collect::<Vec<_>>();

    let far = 50.;
    let near = 5.;
    let aspect_ratio = 1.;
    let vertical_fov_radians = 40. * (1.0 / math::DEGREE_TO_RADIAN_RATIO);

    let proj_mat = math::DMat4::perspective_rh(vertical_fov_radians, aspect_ratio, near, far);

    let cam_location: math::DVec3 = [0., 0., 1.].into();
    // let cam_roatation: math::DQuat = math::DQuat::from_rotation_y(std::f64::consts::PI);
    let cam_rotation: math::DQuat = math::DQuat::IDENTITY;
    let view_matrix = math::DMat4::from_rotation_translation(cam_rotation, cam_location).inverse();

    const OPENGL_TO_WGPU_MATRIX: math::DMat4 = math::const_dmat4!(
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 0.5, 0.0],
        [0.0, 0.0, 0.5, 1.0]
    );
    // no need to use opengl_to_wgpu as perspective rh maps from [0, 1]
    let v_proj_matrix = /*OPENGL_TO_WGPU_MATRIX * */proj_mat * view_matrix;

    let output = model_mats
        .iter()
        .flat_map(|model_matrix| {
            mesh.iter()
                .cloned()
                .map(move |v| v_proj_matrix.mul_vec4(model_matrix.mul_vec4(v)))
        })
        // perspective divide
        // .map(|v| (v / v.w))
        .collect::<Vec<_>>();

    let mut sum = 0.;
    let mut count = 0;
    let mut max = 0.;
    let mut min = 0.;
    let mut nan_count = 0;
    let mut eq_count = 0;
    for v in &output {
        //        dbg!(v);
        let value = v.z;
        if v.z - v.w < f64::EPSILON {
            eq_count += 1;
        }
        if value.is_nan() {
            nan_count += 1;
            continue;
        }

        count += 1;
        sum += value;
        if value > max {
            max = value;
        }
        if value < min {
            min = value;
        }
    }
    println!(
        "avg z value: {}, max: {}, min: {}, sum: {} , nan count: {}, eq count: {}, total count: {}",
        sum / (count as f64),
        max,
        min,
        sum,
        nan_count,
        eq_count,
        output.len()
    );
}
