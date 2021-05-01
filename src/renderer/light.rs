/*use crate::{
    math,
    transform::{GlobalTransform, Transform},
};
use deps::{
    bevy::ecs::{self as bevy_ecs, prelude::*},
    bytemuck, wgpu,
};

use super::camera::ActiveCamera;

// TODO: directinoal light
// TODO: omni light
pub enum Light {
    Directional {
        color: math::Vec4,
    },
    Omni {
        color: math::Vec4,
        // radius of the sphere of the light emitter (anything within will get the full force)
        radius: f32,
        // max distance at which light will propagate
        range: f32,
    },
    Spot {
        color: math::Vec4,
        angle: f32,
        // radius of the sphere of the light emitter (anything within will get the full force)
        radius: f32,
        // max distance at which light will propagate
        range: f32,
    },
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

#[repr(C, packed)]
#[derive(Debug, Copy, Clone)]
pub struct LightUniform {
    pub directional_light_count: u32,
    pub directional_lights: [DirectionLightUniform; DirectionLightUniform::MAX_LIGHT_COUNT],
    pub omni_light_count: u32,
    pub omni_lights: [OmniLightUniform; OmniLightUniform::MAX_LIGHT_COUNT],
    pub spot_light_count: u32,
    pub spot_lights: [SpotLightUniform; SpotLightUniform::MAX_LIGHT_COUNT],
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
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                },
                // count: std::num::NonZeroU32::new(Self::MAX_LIGHT_COUNT as u32),
                count: None,
            }],
        };
    pub fn as_byte_slice(&self) -> &[u8] {
        const LEN: usize = std::mem::size_of::<LightUniform>();
        let ptr = self as *const LightUniform as *const u8;
        unsafe { std::slice::from_raw_parts(ptr, dbg!(LEN)) }
    }
}
impl Default for LightUniform {
    fn default() -> Self {
        Self {
            directional_light_count: 0,
            directional_lights: [DirectionLightUniform::default();
                DirectionLightUniform::MAX_LIGHT_COUNT],
            omni_light_count: 0,
            omni_lights: [OmniLightUniform::default(); OmniLightUniform::MAX_LIGHT_COUNT],
            spot_light_count: 0,
            spot_lights: [SpotLightUniform::default(); SpotLightUniform::MAX_LIGHT_COUNT],
        }
    }
}

#[repr(C)]
#[derive(Debug, Copy, Default, Clone /*bytemuck::Pod, bytemuck::Zeroable*/)]
pub struct DirectionLightUniform {
    pub color: math::Vec4,
    pub direction: math::Vec4,
}
impl DirectionLightUniform {
    pub const MAX_LIGHT_COUNT: usize = 64;
}

#[repr(C)]
#[derive(Debug, Copy, Default, Clone /*bytemuck::Pod, bytemuck::Zeroable*/)]
pub struct OmniLightUniform {
    pub position: math::Vec4,
    pub color: math::Vec4,
    pub range: f32,
    pub radius: f32,
    _pading: [f32; 2], // need to have size as multiple of 16 bytes to put in wgsl array
}

#[test]
fn test_layout() {
    dbg!(std::mem::align_of::<OmniLightUniform>());
    dbg!(std::mem::size_of::<OmniLightUniform>());
    dbg!(core::alloc::Layout::new::<OmniLightUniform>());
}

impl OmniLightUniform {
    pub const MAX_LIGHT_COUNT: usize = 64;
}

#[repr(C, packed(16))]
#[derive(Debug, Copy, Default, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpotLightUniform {
    pub position: math::Vec4,
    pub direction: math::Vec4,
    pub color: math::Vec4,
    pub radius: f32,
    pub range: f32,
    pub angle: f32,
    _padding: f32, // need to have size as multiple of 16 bytes to put in wgsl array
}

impl SpotLightUniform {
    pub const MAX_LIGHT_COUNT: usize = 64;
}

pub mod systems {
    use super::*;
    pub fn update_light_uniform_buffer(
        lights: Query<(&GlobalTransform, &Light)>,
        cmd_queue: Res<wgpu::Queue>,
        active_light_resources: Res<ActiveLightResources>,
        cameras: Query<&GlobalTransform>,
        active_camera: Option<Res<ActiveCamera>>,
    ) {
        let cam_xform = cameras
            .get(active_camera.expect("no active camera found").0)
            .unwrap();

        let mut directional_light_count = 0;
        let mut directional_lights =
            [DirectionLightUniform::default(); DirectionLightUniform::MAX_LIGHT_COUNT];
        let mut omni_light_count = 0;
        let mut omni_lights = [OmniLightUniform::default(); OmniLightUniform::MAX_LIGHT_COUNT];
        let mut spot_light_count = 0;
        let mut spot_lights = [SpotLightUniform::default(); SpotLightUniform::MAX_LIGHT_COUNT];
        for (xform, light) in lights.iter() {
            match light {
                Light::Directional { color } => {
                    directional_lights[directional_light_count] = DirectionLightUniform {
                        color: color.clone(),
                        direction: math::DVec4::from((xform.rotation * math::DVec3::Z, 0.0))
                            .as_f32(),
                    };
                    directional_light_count += 1;
                }
                Light::Omni {
                    color,
                    radius,
                    range,
                } => {
                    omni_lights[omni_light_count] = OmniLightUniform {
                        color: color.clone().into(),
                        radius: radius.clone(),
                        range: range.clone(),
                        position: ((xform.translation - cam_xform.translation).as_f32(), 1.0)
                            .into(),
                        _pading: [0.0; 2],
                        // _padding_1: 0.,
                        // _padding_2: 0.,
                    };
                    omni_light_count += 1;
                }
                Light::Spot {
                    color,
                    angle,
                    radius,
                    range,
                } => {
                    spot_lights[spot_light_count] = SpotLightUniform {
                        angle: angle.clone().into(),
                        color: color.clone().into(),
                        radius: radius.clone(),
                        range: range.clone(),
                        position: ((xform.translation - cam_xform.translation).as_f32(), 1.0)
                            .into(),
                        direction: math::DVec4::from((xform.rotation * math::DVec3::Z, 0.0))
                            .as_f32(),
                        _padding: 0.0,
                    };
                    spot_light_count += 1;
                }
            }
        }

        cmd_queue.write_buffer(
            &active_light_resources.uniform_buffer,
            0,
            LightUniform {
                directional_light_count: directional_light_count as u32,
                directional_lights,
                omni_light_count: omni_light_count as u32,
                omni_lights,
                spot_light_count: spot_light_count as u32,
                spot_lights,
            }
            .as_byte_slice(),
        );
    }
}
*/
use crate::{
    math,
    transform::{GlobalTransform, Transform},
};
use deps::{
    bevy::ecs::{self as bevy_ecs, prelude::*},
    bytemuck::{self, Zeroable},
    wgpu,
};

use super::camera::ActiveCamera;

// TODO: directinoal light
// TODO: omni light
pub enum Light {
    Directional {
        color: math::Vec4,
    },
    Omni {
        color: math::Vec4,
        // radius of the sphere of the light emitter (anything within will get the full force)
        radius: f32,
        // max distance at which light will propagate
        range: f32,
    },
    Spot {
        color: math::Vec4,
        angle: f32,
        // radius of the sphere of the light emitter (anything within will get the full force)
        radius: f32,
        // max distance at which light will propagate
        range: f32,
    },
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

#[repr(C, packed)]
#[derive(Debug, Copy, Clone /* bytemuck::Pod, bytemuck::Zeroable*/)]
pub struct LightUniforms {
    directional: DirectionalLights,
    _padding_1: [u8; LightUniforms::PADDING_1_SIZE],
    omni: OmniLights,
    _padding_2: [u8; LightUniforms::PADDING_2_SIZE],
    spot: SpotLights,
}

impl LightUniforms {
    pub fn zeroed() -> Self {
        Self {
            directional: DirectionalLights::zeroed(),
            _padding_1: [0u8; Self::PADDING_1_SIZE],
            omni: OmniLights::zeroed(),
            _padding_2: [0u8; Self::PADDING_2_SIZE],
            spot: SpotLights::zeroed(),
        }
    }

    pub fn as_byte_slice(&self) -> &[u8] {
        const LEN: usize = std::mem::size_of::<LightUniforms>();
        let ptr = self as *const LightUniforms as *const u8;
        unsafe { std::slice::from_raw_parts(ptr, LEN) }
    }

    pub const PADDING_1_SIZE: usize = 256 - (std::mem::size_of::<DirectionalLights>() % 256);
    pub const PADDING_2_SIZE: usize = 256
        - ((std::mem::size_of::<DirectionalLights>()
            + LightUniforms::PADDING_1_SIZE
            + std::mem::size_of::<OmniLights>())
            % 256);
    pub const LIGHT_BIND_GROUP_LAYOUT_DESC: wgpu::BindGroupLayoutDescriptor<'static> =
        wgpu::BindGroupLayoutDescriptor {
            label: Some("bind_group_layout_light_uniforms"),
            entries: &[
                // directional lights
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStage::all(),
                    ty: wgpu::BindingType::Buffer {
                        has_dynamic_offset: false,
                        min_binding_size: None,
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                    },
                    count: None,
                },
                // omni lights
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStage::all(),
                    ty: wgpu::BindingType::Buffer {
                        has_dynamic_offset: false,
                        min_binding_size: None,
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                    },
                    count: None,
                },
                // spot lights
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStage::all(),
                    ty: wgpu::BindingType::Buffer {
                        has_dynamic_offset: false,
                        min_binding_size: None,
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                    },
                    count: None,
                },
            ],
        };
}

#[repr(C)]
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DirectionalLights {
    pub count: u32,
    _padding_1: [u32; (std::mem::size_of::<DirectionLightUniform>() - 4) / 4],
    pub lights: [DirectionLightUniform; DirectionLightUniform::MAX_LIGHT_COUNT],
}

#[repr(C)]
#[derive(Debug, Copy, Default, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DirectionLightUniform {
    pub direction: math::Vec4,
    pub color: math::Vec4,
}
impl DirectionLightUniform {
    pub const MAX_LIGHT_COUNT: usize = 64;
}

#[repr(C)]
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct OmniLights {
    pub count: u32,
    _padding_1: [u32; (std::mem::size_of::<OmniLightUniform>() - 4) / 4],
    pub lights: [OmniLightUniform; OmniLightUniform::MAX_LIGHT_COUNT],
}

#[repr(C)]
#[derive(Debug, Copy, Default, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct OmniLightUniform {
    pub position: math::Vec4,
    pub color: math::Vec4,
    pub range: f32,
    pub radius: f32,
    _pading: [f32; 2], // need to have size as multiple of 16 bytes to put in wgsl array
}

#[test]
fn test_layout() {
    dbg!(std::mem::align_of::<OmniLightUniform>());
    dbg!(std::mem::size_of::<OmniLightUniform>());
    dbg!(core::alloc::Layout::new::<OmniLightUniform>());
}

impl OmniLightUniform {
    pub const MAX_LIGHT_COUNT: usize = 64;
}

#[repr(C)]
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpotLights {
    pub count: u32,
    _padding_1: [u32; (std::mem::size_of::<SpotLightUniform>() - 4) / 4], // 7 u32s
    pub lights: [SpotLightUniform; SpotLightUniform::MAX_LIGHT_COUNT],
}

#[repr(C, packed(16))]
#[derive(Debug, Copy, Default, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpotLightUniform {
    pub position: math::Vec4,
    pub direction: math::Vec4,
    pub color: math::Vec4,
    pub radius: f32,
    pub range: f32,
    pub angle: f32,
    _padding: f32, // need to have size as multiple of 16 bytes to put in wgsl array
}

impl SpotLightUniform {
    pub const MAX_LIGHT_COUNT: usize = 64;
}

pub mod systems {
    use super::*;
    pub fn update_light_uniform_buffer(
        lights: Query<(&GlobalTransform, &Light)>,
        cmd_queue: Res<wgpu::Queue>,
        active_light_resources: Res<ActiveLightResources>,
        cameras: Query<&GlobalTransform>,
        active_camera: Option<Res<ActiveCamera>>,
    ) {
        let cam_xform = cameras
            .get(active_camera.expect("no active camera found").0)
            .unwrap();

        let mut directional_light_count = 0;
        let mut directional_lights =
            [DirectionLightUniform::default(); DirectionLightUniform::MAX_LIGHT_COUNT];
        let mut omni_light_count = 0;
        let mut omni_lights = [OmniLightUniform::default(); OmniLightUniform::MAX_LIGHT_COUNT];
        let mut spot_light_count = 0;
        let mut spot_lights = [SpotLightUniform::default(); SpotLightUniform::MAX_LIGHT_COUNT];
        for (xform, light) in lights.iter() {
            match light {
                Light::Directional { color } => {
                    directional_lights[directional_light_count] = DirectionLightUniform {
                        color: *color,
                        direction: math::DVec4::from((xform.rotation * math::DVec3::Z, 0.0))
                            .as_f32(),
                    };
                    directional_light_count += 1;
                }
                Light::Omni {
                    color,
                    radius,
                    range,
                } => {
                    omni_lights[omni_light_count] = OmniLightUniform {
                        color: *color,
                        radius: *radius,
                        range: *range,
                        position: ((xform.translation - cam_xform.translation).as_f32(), 1.0)
                            .into(),
                        _pading: [0.0; 2],
                        // _padding_1: 0.,
                        // _padding_2: 0.,
                    };
                    omni_light_count += 1;
                }
                Light::Spot {
                    color,
                    angle,
                    radius,
                    range,
                } => {
                    spot_lights[spot_light_count] = SpotLightUniform {
                        angle: *angle,
                        color: *color,
                        radius: *radius,
                        range: *range,
                        position: ((xform.translation - cam_xform.translation).as_f32(), 1.0)
                            .into(),
                        direction: math::DVec4::from((xform.rotation * math::DVec3::Z, 0.0))
                            .as_f32(),
                        _padding: 0.0,
                    };
                    spot_light_count += 1;
                }
            }
        }

        cmd_queue.write_buffer(
            &active_light_resources.uniform_buffer,
            0,
            &LightUniforms {
                directional: DirectionalLights {
                    count: directional_light_count as u32,
                    lights: directional_lights,
                    _padding_1: [0u32; 7],
                },
                omni: OmniLights {
                    count: omni_light_count as u32,
                    lights: omni_lights,
                    _padding_1: [0u32;11],
                },
                spot: SpotLights {
                    count: spot_light_count as u32,
                    lights: spot_lights,
                    _padding_1: [0u32; 15],
                },
                _padding_1: [0u8; LightUniforms::PADDING_1_SIZE],
                _padding_2: [0u8; LightUniforms::PADDING_2_SIZE],
            }
            .as_byte_slice(),
        );
    }
}
