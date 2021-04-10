use crate::{
    math,
    transform::{GlobalTransform, Transform},
};
use deps::{
    bevy::ecs::{self as bevy_ecs, prelude::*},
    bytemuck, wgpu,
};

use super::camera::ActiveCamera;

pub struct Light {
    pub color: math::Vec3,
}

#[derive(Bundle)]
pub struct LightBundle {
    pub light: Light,
    pub transform: Transform,
    pub global_transform: GlobalTransform,
}
impl LightBundle {
    pub fn new(light: Light, transform: Transform) -> LightBundle {
        LightBundle {
            light,
            global_transform: transform.clone().into(),
            transform,
        }
    }
}

pub struct ActiveLightResources {
    pub bind_group: wgpu::BindGroup,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub uniform_buffer: wgpu::Buffer,
}

#[repr(C)]
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LightUniform {
    pub position: math::Vec3,
    pub color: math::Vec3,
}

impl LightUniform {
    pub const BIND_GROUP_LAYOUT_DESC: wgpu::BindGroupLayoutDescriptor<'static> =
        wgpu::BindGroupLayoutDescriptor {
            label: Some("bind_group_layout_light_uniform"),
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

pub mod systems {
    use super::*;
    pub fn update_light_uniform_buffer(
        lights: Query<(&GlobalTransform, &Light)>,
        cmd_queue: Res<wgpu::Queue>,
        active_camera_resources: Res<ActiveLightResources>,
        cameras: Query<&GlobalTransform>,
        active_camera: Option<Res<ActiveCamera>>,
    ) {
        let cam_xform = cameras
            .get(active_camera.expect("no active camera found").0)
            .unwrap();

        if let Some((xform, light)) = lights.iter().next() {
            cmd_queue.write_buffer(
                &active_camera_resources.uniform_buffer,
                0,
                bytemuck::bytes_of(&LightUniform {
                    /* position: math::Vec4::from((
                        (xform.translation - cam_xform.translation).as_f32(),
                        1.,
                    )), */
                    position: (xform.translation - cam_xform.translation).as_f32(),
                    color: light.color,
                }),
            );
        }
    }
}
