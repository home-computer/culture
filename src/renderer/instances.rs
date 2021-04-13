use deps::{bevy::ecs::prelude::*, bytemuck, wgpu};

use std::collections::HashMap;

use crate::{
    asset::{AssetHandle, AssetId, AssetStorage},
    math::{self,DMat4, Mat4},
    transform::GlobalTransform,
};

use super::{
    camera::{ActiveCamera, CameraProjection},
    model::{Mesh, Model},
};

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct InstanceRaw {
    pub transform: Mat4,
}

impl From<&GlobalTransform> for InstanceRaw {
    #[inline]
    fn from(t: &GlobalTransform) -> Self {
        Self {
            transform: DMat4::from_scale_rotation_translation(t.scale, t.rotation, t.translation)
                .as_f32(),
        }
    }
}

impl InstanceRaw {
    pub fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        use std::mem;
        wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            // We need to switch from using a step mode of Vertex to Instance
            // This means that our shaders will only change to use the next
            // instance when the shader starts processing a new instance
            step_mode: wgpu::InputStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    // While our vertex shader only uses locations 0, and 1 now, in later tutorials we'll
                    // be using 2, 3, and 4, for Vertex. We'll start at slot 5 not conflict with them later
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // A mat4 takes up 4 vertex slots as it is technically 4 vec4s. We need to define a slot
                // for each vec4. We'll have to reassemble the mat4 in
                // the shader.
                wgpu::VertexAttribute {
                    offset: mem::size_of::<[f32; 4]>() as wgpu::BufferAddress,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: mem::size_of::<[f32; 8]>() as wgpu::BufferAddress,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: mem::size_of::<[f32; 12]>() as wgpu::BufferAddress,
                    shader_location: 8,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

pub struct InstancedMesh {
    pub mesh: Mesh,
    pub instance_buffer_desc: wgpu::BufferDescriptor<'static>,
    pub instance_buffer: wgpu::Buffer,
    pub instance_count: usize,
}

#[derive(Clone)]
pub struct InstancedMeshRef {
    pub mesh_id: AssetId,
    pub instance_id: usize,
}

impl InstancedMeshRef {
    pub fn new(mesh_handle: AssetHandle<InstancedMesh>) -> Self {
        Self {
            instance_id: 0,
            mesh_id: mesh_handle.id,
        }
    }
}

pub mod systems {

    use super::*;
    pub fn update_instance_buffers(
        cmd_queue: Res<wgpu::Queue>,
        gpu_device: Res<wgpu::Device>,
        mut visual_entts: Query<(
            &mut Model,
            &GlobalTransform,
            ChangeTrackers<GlobalTransform>,
        )>,
        mut meshes: ResMut<AssetStorage<InstancedMesh>>,
    ) {
        let mesh_buckets = visual_entts
            .iter_mut()
            // filter out the hidden items
            .filter(|(m, ..)| m.visible)
            // map the entts into buckets based upon the models they reference
            .fold(HashMap::new(), |mut map, (mesh, xform, is_dirty)| {
                let (vec, is_dirty_total) = map
                    .entry(mesh.mesh_ref.mesh_id.clone())
                    .or_insert((vec![], false));
                vec.push((mesh, xform));
                *is_dirty_total = *is_dirty_total || is_dirty.is_added() || is_dirty.is_changed();
                map
            });
        // .inspect(|it| {})
        deps::tracing::trace!("{} meshes to be drawn", mesh_buckets.len());
        let mut dirty_buckets = 0;
        mesh_buckets
            .into_iter()
            // only update instance buffer if there are changes
            .filter(|item| item.1 .1)
            // update the index buffer for each model
            .for_each(|(id, (items, ..))| {
                dirty_buckets += 1;
                let mesh = meshes.get_mut_from_id(&id).unwrap();
                mesh.instance_count = items.len();

                // remake the buffer if the size isn't enough
                const INSTANCE_RAW_MEM_SIZE: usize = std::mem::size_of::<InstanceRaw>();
                let buffer_size = mesh.instance_buffer_desc.size;
                if buffer_size < (items.len() * INSTANCE_RAW_MEM_SIZE) as u64 {
                    // destroy the old buffer
                    mesh.instance_buffer.destroy();

                    // if size was zero
                    mesh.instance_buffer_desc.size = if buffer_size == wgpu::BufferAddress::MIN {
                        // just allocate what's enough
                        (items.len() * INSTANCE_RAW_MEM_SIZE) as u64
                    } else {
                        // double the size
                        buffer_size * 2
                    };
                    mesh.instance_buffer = gpu_device.create_buffer(&mesh.instance_buffer_desc);
                }
                let data = items
                    .into_iter()
                    .enumerate()
                    .map(|(index, (mut model, xform))| {
                        // give instance id to each mesh ref
                        model.mesh_ref.instance_id = index;
                        InstanceRaw::from(xform)
                    })
                    .collect::<Vec<_>>();

                cmd_queue.write_buffer(&mesh.instance_buffer, 0, bytemuck::cast_slice(&data))
            });

        deps::tracing::trace!("{} index buffers updated", dirty_buckets);
    }

    pub fn update_instance_buffers_2(
        cmd_queue: Res<wgpu::Queue>,
        gpu_device: Res<wgpu::Device>,
        mut visual_entts: Query<(
            &mut Model,
            &GlobalTransform,
            ChangeTrackers<GlobalTransform>,
        )>,
        mut meshes: ResMut<AssetStorage<InstancedMesh>>,
        cameras: Query<(&GlobalTransform, ChangeTrackers<GlobalTransform>), With<CameraProjection>>,
        active_camera: Res<ActiveCamera>,
    ) {
        let (camera_xform, camera_changed) = cameras
            .get(active_camera.0)
            .expect("active camera not in world");

        let mesh_buckets = visual_entts
            .iter_mut()
            // filter out the hidden items
            .filter(|(m, ..)| m.visible)
            // map the entts into buckets based upon the models they reference
            .fold(HashMap::new(), |mut map, (mesh, xform, is_dirty)| {
                let (vec, is_dirty_total) = map
                    .entry(mesh.mesh_ref.mesh_id.clone())
                    .or_insert((vec![], false));
                vec.push((mesh, xform));
                *is_dirty_total = *is_dirty_total || is_dirty.is_added() || is_dirty.is_changed();
                map
            });
        // .inspect(|it| {})
        deps::tracing::trace!("{} meshes to be drawn", mesh_buckets.len());
        let mut dirty_buckets = 0;
        let camera_position = camera_xform.translation + math::DVec3::Z;
        mesh_buckets
            .into_iter()
            /* .inspect(|(id, ((members, _)))| {
                deps::tracing::info!("mesh {:?} has {} members", id, members.len())
            }) */
            // only update instance buffer if there are changes
            .filter(|item| item.1 .1 || camera_changed.is_changed())
            // update the index buffer for each model
            .for_each(|(id, (items, ..))| {
                dirty_buckets += 1;
                let mesh = meshes.get_mut_from_id(&id).unwrap();
                mesh.instance_count = items.len();

                // remake the buffer if the size isn't enough
                const INSTANCE_RAW_MEM_SIZE: usize = std::mem::size_of::<InstanceRaw>();
                let buffer_size = mesh.instance_buffer_desc.size;
                if buffer_size < (items.len() * INSTANCE_RAW_MEM_SIZE) as u64 {
                    // destroy the old buffer
                    mesh.instance_buffer.destroy();

                    // if size was zero
                    mesh.instance_buffer_desc.size = if buffer_size == wgpu::BufferAddress::MIN {
                        // just allocate what's enough
                        (items.len() * INSTANCE_RAW_MEM_SIZE) as u64
                    } else {
                        // double the size
                        buffer_size * 2
                    };
                    mesh.instance_buffer = gpu_device.create_buffer(&mesh.instance_buffer_desc);
                }
                let data = items
                    .into_iter()
                    .enumerate()
                    .map(|(index, (mut model, xform))| {
                        // give instance id to each mesh ref
                        model.mesh_ref.instance_id = index;
                        InstanceRaw {
                            transform: DMat4::from_scale_rotation_translation(
                                xform.scale,
                                xform.rotation,
                                xform.translation - camera_position,
                            )
                            .as_f32(),
                        }
                    })
                    .collect::<Vec<_>>();

                cmd_queue.write_buffer(&mesh.instance_buffer, 0, bytemuck::cast_slice(&data))
            });

        deps::tracing::trace!("{} index buffers updated", dirty_buckets);
    }
}
