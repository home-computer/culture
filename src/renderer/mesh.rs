use deps::*;

use bevy::ecs::{self as bevy_ecs, prelude::*, system::SystemParam};
use smartstring::alias::String;
use wgpu::{self, util::DeviceExt};

use crate::{asset::AssetStorage, math};

use super::instances::{InstancedMesh, InstancedMeshRef};

pub trait Vertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a>;
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Zeroable, bytemuck::Pod, Default)]
pub struct MeshVertex {
    pub position: math::Vec3,
    pub normal: math::Vec3,
    // pub tangent: math::Vec3,
    // pub tex_coords: math::Vec2,
    /*
    position: [f32; 3],
    tex_coords: [f32; 2],
    normal: [f32; 3],
    tangent: [f32; 3],
    bitangent: [f32; 3],
     */
}

impl Vertex for MeshVertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<MeshVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // position
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    shader_location: 0,
                    offset: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    shader_location: 1,
                    offset: std::mem::size_of::<math::Vec3>() as u64,
                },
                /* wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    shader_location: 2,
                    offset: 2 * std::mem::size_of::<math::Vec3>() as u64,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    shader_location: 3,
                    offset: 3 * std::mem::size_of::<math::Vec3>() as u64,
                }, */
            ],
        }
    }
}
/*
pub enum Indices<'a> {
    // U8(&'a [u8]),
    U16(&'a [u16]),
    U32(&'a [u32]),
}
impl Indices<'_> {
    fn len(&self) -> usize {
        match self {
            Indices::U16(indices) => indices.len(),
            Indices::U32(indices) => indices.len(),
        }
    }
    fn get_format(&self) -> wgpu::IndexFormat {
        match self {
            // Indices::U8(_) => {wgpu::IndexFormat::}
            Indices::U16(_) => wgpu::IndexFormat::Uint16,
            Indices::U32(_) => wgpu::IndexFormat::Uint32,
        }
    }
    fn get_buffer(&self) -> &'_ [u8] {
        match self {
            // Indices::U8(buff) => {buff}
            Indices::U16(indices) => bytemuck::cast_slice(indices),
            Indices::U32(indices) => bytemuck::cast_slice(indices),
        }
    }
}
 */

pub struct Mesh {
    pub name: String,
    pub vertex_buffer: wgpu::Buffer,
    pub vertex_count: u32,
    pub indices: Option<MeshIndices>,
}

pub struct MeshIndices {
    pub index_buffer: wgpu::Buffer,
    // pub index_format: wgpu::IndexFormat,
    pub index_count: u32,
    pub first_vertex: u16,
}

#[derive(SystemParam)]
pub struct AddMeshes<'w, 's> {
    gpu_device: Res<'w, wgpu::Device>,
    mesh_store: ResMut<'w, AssetStorage<InstancedMesh>>,
    #[system_param(ignore)]
    marker: std::marker::PhantomData<&'s ()>,
}

impl AddMeshes<'_, '_> {
    pub fn add_mesh(
        &mut self,
        name: impl Into<String>,
        vertcies: &[MeshVertex],
        // indices: Option<Indices>,
        indices: Option<&[u16]>,
    ) -> InstancedMeshRef {
        let name = name.into();
        let indices = indices.map(|i| MeshIndices {
            index_count: i.len() as u32,
            first_vertex: i[0],
            index_buffer: self
                .gpu_device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    // label: Some(format!("{} index buffer", name).into()),
                    label: Some(&format!("{} index buffer", name)),
                    contents: bytemuck::cast_slice(i),
                    usage: wgpu::BufferUsages::INDEX,
                }),
            // index_format: i.get_format(),
        });
        let mesh_handle = self.mesh_store.add(InstancedMesh {
            mesh: Mesh {
                vertex_buffer: self.gpu_device.create_buffer_init(
                    &wgpu::util::BufferInitDescriptor {
                        label: Some(&format!("{} vertex buffer", name)),
                        contents: bytemuck::cast_slice(vertcies),
                        usage: wgpu::BufferUsages::VERTEX,
                    },
                ),
                name,
                vertex_count: vertcies.len() as u32,
                indices,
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
