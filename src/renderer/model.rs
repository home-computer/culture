use deps::{bytemuck, glam, smartstring::alias::String, wgpu};

use crate::asset::AssetHandle;

pub trait Vertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a>;
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Zeroable, bytemuck::Pod)]
pub struct ModelVertex {
    pub position: glam::Vec3,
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
    pub label: String,
    pub vertex_buffer: wgpu::Buffer,
    pub vertex_count: u32,
}

pub struct MeshRef(pub AssetHandle<Mesh>);

pub struct Model {
    pub visible: bool,
    pub mesh: MeshRef,
}
