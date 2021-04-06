use deps::{
    bevy::ecs::{self as bevy_ecs, prelude::*, system::SystemParam},
    bytemuck,
    smartstring::alias::String,
    wgpu::{self, util::DeviceExt},
};

use crate::{asset::AssetStorage, math};

use super::instances::{InstancedMesh, InstancedMeshRef};

pub trait Vertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a>;
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Zeroable, bytemuck::Pod)]
pub struct ModelVertex {
    pub position: math::Vec3,
}
impl Vertex for ModelVertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ModelVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::InputStepMode::Vertex,
            attributes: &[
                // position
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    shader_location: 0,
                    offset: 0,
                },
            ],
        }
    }
}

pub struct Mesh {
    pub name: String,
    pub vertex_buffer: wgpu::Buffer,
    pub vertex_count: u32,
    // pub index_buffer: wgpu::Buffer,
    // pub index_count: u32,
}

pub struct Model {
    pub visible: bool,
    pub mesh_ref: InstancedMeshRef,
}

#[derive(SystemParam)]
pub struct AddMeshes<'a> {
    gpu_device: Res<'a, wgpu::Device>,
    mesh_store: ResMut<'a, AssetStorage<InstancedMesh>>,
}

impl AddMeshes<'_> {
    pub fn add_mesh(
        &mut self,
        name: impl Into<String>,
        vertcies: &[ModelVertex],
    ) -> InstancedMeshRef {
        let name = name.into();
        let instance_buffer_desc = wgpu::BufferDescriptor {
            // label: Some(&mesh.name /* format!("{} instance buffer", name) */),
            label: None,
            usage: wgpu::BufferUsage::VERTEX | wgpu::BufferUsage::COPY_DST,
            size: wgpu::BufferAddress::MIN,
            mapped_at_creation: false,
        };
        let mesh_handle = self.mesh_store.add(InstancedMesh {
            instance_buffer: self.gpu_device.create_buffer(&instance_buffer_desc),
            instance_buffer_desc,
            instance_count: 0,
            mesh: Mesh {
                vertex_buffer: self.gpu_device.create_buffer_init(
                    &wgpu::util::BufferInitDescriptor {
                        label: Some(&name),
                        contents: bytemuck::cast_slice(vertcies),
                        usage: wgpu::BufferUsage::VERTEX,
                    },
                ),
                name,
                vertex_count: vertcies.len() as u32,
            },
        });
        InstancedMeshRef::new(mesh_handle)
    }
}
/*
#[test]
fn huh() {
    struct A<'a> {
        borrow: &'a str,
        own: std::string::String,
    }
    fn return_temp() -> A<'_> {
        let string = "yee haw".to_owned();
        A {
            borrow: &string,
            own: string,
        }
    }
    let test = return_temp();
}
 */
