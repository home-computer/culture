use bitflags::bitflags;
use deps::{bevy::ecs as bevy_ecs, *};

use super::instances::{InstancedMaterial, InstancedMaterialRef};
use crate::math;

pub trait Material: Sync + Send + 'static {
    // fn bind_group_layout(&self) -> &'static wgpu::BindGroupLayoutDescriptor<'static>;
    fn is_transparent(&self) -> bool;
    // fn pipeline() -> AssetHandle<RenderPipeline>;

    fn ready_render_pass<'a: 'b, 'b>(&'a self, render_pass: &mut wgpu::RenderPass<'b>);
}

pub struct StdMaterial {
    // TODO: make me readonly
    pub desc: StdMaterialDesc,
    pub bind_group: wgpu::BindGroup,
    pub raw_buffer: wgpu::Buffer,
    //pub opaque_pipeline: AssetHandle<RenderPipeline>,
    //pub transparent_pipeline: AssetHandle<RenderPipeline>,
}

#[derive(Debug, Clone)]
pub struct StdMaterialDesc {
    pub transparent: bool,
    pub base_color: math::Vec4,
}

bitflags! {
    pub struct StdMaterialFlags: u32{
        const TRANSPARENT = (1 << 1);
    }
}

#[repr(C)]
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct StdMaterialRaw {
    base_color: math::Vec4,
    _padding: [u32; 3],
    flags: u32,
}

impl From<StdMaterialDesc> for StdMaterialRaw {
    fn from(desc: StdMaterialDesc) -> Self {
        Self {
            base_color: desc.base_color,
            _padding: [0; 3],
            flags: {
                if desc.transparent {
                    StdMaterialFlags::TRANSPARENT
                } else {
                    StdMaterialFlags::empty()
                }
            }
            .bits(),
        }
    }
}
impl StdMaterial {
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

    /// Get a reference to the std material's desc.
    pub fn desc(&self) -> &StdMaterialDesc {
        &self.desc
    }
}
impl Material for StdMaterial {
    /* fn bind_group_layout(&self) -> &'static wgpu::BindGroupLayoutDescriptor<'static> {
        &Self::BIND_GROUP_LAYOUT_DESC
    } */

    fn is_transparent(&self) -> bool {
        self.desc.transparent
    }

    fn ready_render_pass<'a: 'b, 'b>(&'a self, render_pass: &mut wgpu::RenderPass<'b>) {
        //render_pass.set_pipeline(&pipelines.get(&self.opaque_pipeline).unwrap().pipeline);
        render_pass.set_bind_group(2, &self.bind_group, &[]);
    }
}
pub struct DefaultStdMaterial {
    pub material: InstancedMaterialRef,
    pub bind_group_layout: wgpu::BindGroupLayout,
}

use crate::asset::AssetStorage;
use bevy::{ecs::prelude::*, ecs::system::SystemParam};
#[derive(SystemParam)]
pub struct AddStdMtr<'a> {
    gpu_device: Res<'a, wgpu::Device>,
    mtr_store: ResMut<'a, AssetStorage<InstancedMaterial>>,
    default_mtr: Res<'a, DefaultStdMaterial>,
}

impl AddStdMtr<'_> {
    pub fn add_std_material(
        &mut self,
        desc: StdMaterialDesc,
        name: impl Into<String>,
    ) -> InstancedMaterialRef {
        let name = name.into();
        use wgpu::util::DeviceExt;
        let raw_buffer = self
            .gpu_device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("{} uniform buffer", name)),
                contents: &bytemuck::bytes_of(&StdMaterialRaw::from(desc.clone())),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        InstancedMaterialRef::new(
            self.mtr_store
                .add(InstancedMaterial::new(Box::new(StdMaterial {
                    desc,
                    bind_group: self
                        .gpu_device
                        .create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some(&format!("{} bind group", name)),
                            layout: &self.default_mtr.bind_group_layout,
                            entries: &[wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                    buffer: &raw_buffer,
                                    offset: 0,
                                    size: None,
                                }),
                            }],
                        }),
                    raw_buffer,
                }))),
        )
    }
}
