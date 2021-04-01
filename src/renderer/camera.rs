use deps::{
    bevy::ecs::{
        self as bevy_ecs,
        prelude::{Bundle, Res, ResMut},
    },
    bytemuck::{self, Pod, Zeroable},
    wgpu::{self, util::DeviceExt},
};

use crate::{
    asset::{AssetHandle, AssetStorage},
    math,
};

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
// unsafe impl bytemuck::Zeroable for CamUniform {}
// unsafe impl bytemuck::Pod for CamUniform {}

/// Camera defines a standard camera
#[derive(Debug, Copy, Clone)]
pub struct Camera {
    pub translation: math::DVec3,
    pub look_at: math::DVec3,
    pub up: math::DVec3,
    pub projection: Projection,
}
impl Camera {
    pub fn get_cam_uniform(&self) -> CamUniform {
        CamUniform {
            position: math::vec4(
                self.translation.x as f32,
                self.translation.y as f32,
                self.translation.z as f32,
                1.,
            ),
            view_projection: self.view_projection_matrix(),
        }
    }
    pub fn view_projection_matrix(&self) -> math::Mat4 {
        self.projection.matrix() * self.view_matrix()
    }
    pub fn view_projection_matrix_2(&self) -> math::Mat4 {
        self.projection.matrix() * self.view_matrix_2()
    }

    pub fn view_matrix(&self) -> math::Mat4 {
        math::Mat4::look_at_rh(
            self.translation.as_f32(),
            self.look_at.as_f32(),
            self.up.as_f32(),
        )
    }

    /// This assumes assumes the world space origin is the camera
    /// not just view space, world space
    /// Be sure to translate all your transforms relative to the camera
    ///
    // Lifted from Real-Time Rendering (4th. Ed) - Akienne-Moller et. al.
    // Chap 4 - 4.7 Projections
    pub fn view_matrix_2(&self) -> math::Mat4 {
        let look_at = self.look_at - self.translation;
        let look_at: math::Vec3A = look_at.as_f32().into();
        let up: math::Vec3A = self.up.as_f32().into();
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
}

#[derive(Debug, Copy, Clone)]
pub enum Projection {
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

impl Projection {
    // Modifed from Real-Time Rendering (4th. Ed) - Akienne-Moller et. al.
    // Chap 4 - 4.7 Projections
    pub fn matrix(&self) -> math::Mat4 {
        match self {
            Projection::Ortho {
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
            Projection::Perspective {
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
    camera: Camera,
    uniform_buffer: AssetHandle<wgpu::Buffer>,
    uniform_bind_group: AssetHandle<wgpu::BindGroup>,
}
impl CameraBundle {
    pub fn new(
        camera: Camera,
        gpu_device: Res<wgpu::Device>,
        buffers: &mut ResMut<AssetStorage<wgpu::Buffer>>,
        bind_groups: &mut ResMut<AssetStorage<wgpu::BindGroup>>,
        camera_bind_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let uniform_buffer = buffers.add(gpu_device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::bytes_of(&camera.get_cam_uniform()),
                usage: wgpu::BufferUsage::UNIFORM | wgpu::BufferUsage::COPY_DST,
            },
        ));

        let uniform_bind_group =
            bind_groups.add(gpu_device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: camera_bind_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffers.get(&uniform_buffer).unwrap().as_entire_binding(),
                }],
            }));
        Self {
            camera,
            uniform_bind_group,
            uniform_buffer,
        }
    }
}
