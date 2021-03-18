use deps::{
    bytemuck::{self, Pod, Zeroable},
    glam, wgpu,
};

#[repr(C)]
#[derive(Debug, Clone, Copy, Zeroable, Pod)]
pub struct CamUniform {
    pub position: glam::Vec4,
    pub view_projection: glam::Mat4,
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
    pub translation: glam::DVec3,
    pub look_at: glam::DVec3,
    pub up: glam::DVec3,
    pub projection: Projection,
}
impl Camera {
    pub fn view_projection_matrix(&self) -> glam::Mat4 {
        self.projection.matrix() * self.view_matrix()
    }
    pub fn view_projection_matrix_2(&self) -> glam::Mat4 {
        self.projection.matrix() * self.view_matrix_2()
    }

    pub fn view_matrix(&self) -> glam::Mat4 {
        glam::Mat4::look_at_rh(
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
    pub fn view_matrix_2(&self) -> glam::Mat4 {
        let look_at = self.look_at - self.translation;
        let look_at: glam::Vec3A = look_at.as_f32().into();
        let up: glam::Vec3A = self.up.as_f32().into();
        // normalized vector from target to camera
        let view = -look_at.normalize();
        let right = -(view.cross(up)).normalize();
        let up = view.cross(right);
        glam::Mat4::from_cols_array_2d(&[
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
    pub fn matrix(&self) -> glam::Mat4 {
        match self {
            Projection::Ortho {
                near,
                far,
                left,
                right,
                bottom,
                top,
            } => {
                glam::Mat4::from_cols_array_2d(&[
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
                // glam::Mat4::orthographic_rh(*left, *right, *bottom, *top, *near, *far)
            }
            Projection::Perspective {
                near,
                far,
                vertical_fov_radians,
                aspect_ratio,
            } => {
                let c = 1. / (0.5 * vertical_fov_radians).tan();
                let r = far / (near - far);
                glam::Mat4::from_cols_array_2d(&[
                    [c / aspect_ratio, 0., 0., 0.],
                    [0., c, 0., 0.],
                    [0., 0., r, -1.],
                    [0., 0., r * near, 0.],
                ])
                // glam::Mat4::perspective_rh(*vertical_fov_radians, *aspect_ratio, *near, *far)
            }
        }
    }
}
