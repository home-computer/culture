use deps::*;

use bevy::ecs::{self as bevy_ecs, prelude::*};

use std::{collections::HashMap, ops::Range};

use crate::{
    asset::{AssetHandle, AssetId},
    math::{self, DMat4, Mat4},
    transform::{GlobalTransform, Transform},
};

use super::{
    camera::{ActiveCamera, CameraProjection},
    material::Material,
    mesh::Mesh,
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
            step_mode: wgpu::VertexStepMode::Instance,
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
}

#[derive(Clone, Component)]
pub struct InstancedMeshRef {
    pub mesh_id: AssetId,
    pub instance_id: u32,
}

impl InstancedMeshRef {
    pub fn new(mesh_handle: AssetHandle<InstancedMesh>) -> Self {
        Self {
            instance_id: 0,
            mesh_id: mesh_handle.id,
        }
    }
}

pub struct InstancedMaterial {
    pub material: Box<dyn Material>,
    pub mesh_id_to_range: HashMap<AssetId, Range<u32>>,
}
impl InstancedMaterial {
    pub fn new(material: Box<dyn Material>) -> Self {
        Self {
            material,
            mesh_id_to_range: Default::default(),
        }
    }
}

#[derive(Clone, Component)]
pub struct InstancedMaterialRef {
    pub material_id: AssetId,
    pub instance_id: u32,
}

impl InstancedMaterialRef {
    pub fn new(mesh_handle: AssetHandle<InstancedMaterial>) -> Self {
        Self {
            instance_id: 0,
            material_id: mesh_handle.id,
        }
    }
}

#[derive(Bundle)]
pub struct VisibleBundle {
    model: Model,
    transform: Transform,
    global_transform: GlobalTransform,
}

impl VisibleBundle {
    pub fn new(
        mesh_ref: InstancedMeshRef,
        mtr_ref: InstancedMaterialRef,
        transform: Transform,
    ) -> VisibleBundle {
        VisibleBundle {
            model: Model {
                mesh_ref,
                mtr_ref,
                visible: true,
            },
            global_transform: transform.clone().into(),
            transform,
        }
    }
}

#[derive(Clone, Component)]
pub struct Model {
    pub visible: bool,
    pub mesh_ref: InstancedMeshRef,
    pub mtr_ref: InstancedMaterialRef,
}

pub struct InstancingResources {
    pub instance_buffer_desc: wgpu::BufferDescriptor<'static>,
    pub instance_buffer: wgpu::Buffer,
    pub instance_count: usize,
}

pub mod systems {
    use std::collections::HashSet;

    use crate::asset::AssetStorage;

    use super::*;

    // pub struct UpdateInstanceBuffersState {}
    // TODO: optimize me
    pub fn update_instance_buffers(
        // mut state: UpdateInstanceBuffersState,
        cmd_queue: Res<wgpu::Queue>,
        gpu_device: Res<wgpu::Device>,
        mut visual_entts: Query<(&mut Model, &GlobalTransform)>,
        mut instancing_resouces: ResMut<InstancingResources>,
        mut materials: ResMut<AssetStorage<InstancedMaterial>>,
        cameras: Query<&GlobalTransform, With<CameraProjection>>,
        active_camera: Res<ActiveCamera>,
    ) {
        let camera_xform = cameras
            .get(active_camera.0)
            .expect("active camera not in world");

        let mut visible_objects_count = 0;
        let mut found_meshes = HashSet::new();

        // map the entts into buckets based upon the materials/meshes they reference
        let mut mtr_buckets = visual_entts
            .iter_mut()
            // filter out the hidden items
            .filter(|(m, ..)| m.visible)
            .fold(HashMap::new(), |mut mtr_buckets, (model, xform)| {
                found_meshes.insert(model.mesh_ref.mesh_id.clone());
                // get the bucket for the specific material
                // make a new bucket if none found
                let mesh_buckets = mtr_buckets
                    .entry(model.mtr_ref.material_id.clone())
                    .or_insert_with(HashMap::new);
                // get the bucket for the specific mesh under the current material
                // make a new bucket if none found
                let vec = mesh_buckets
                    .entry(model.mesh_ref.mesh_id.clone())
                    .or_insert_with(Vec::new);
                vec.push((model, xform));
                visible_objects_count += 1;
                mtr_buckets
            });

        tracing::trace!("objects to be drawn: {}", visible_objects_count);
        tracing::trace!("materials to be drawn: {}", mtr_buckets.len());
        tracing::trace!("meshes to be drawn: {}", found_meshes.len());

        const INSTANCE_RAW_MEM_SIZE: usize = std::mem::size_of::<InstanceRaw>();

        // remake the buffer if the size isn't enough
        let buffer_size = instancing_resouces.instance_buffer_desc.size;
        if buffer_size < (visible_objects_count * INSTANCE_RAW_MEM_SIZE) as u64 {
            // destroy the old buffer
            instancing_resouces.instance_buffer.destroy();

            // if size was zero
            instancing_resouces.instance_buffer_desc.size =
                (2 * visible_objects_count * INSTANCE_RAW_MEM_SIZE) as u64;
            /*if buffer_size == wgpu::BufferAddress::MIN {
                // just allocate what's enough
                (visible_objects_count * INSTANCE_RAW_MEM_SIZE) as u64
            } else {
                // double the size
                buffer_size * 2
            };*/
            instancing_resouces.instance_buffer =
                gpu_device.create_buffer(&instancing_resouces.instance_buffer_desc);
            tracing::trace!(
                "recreating instance_buffer with size: {:?}",
                instancing_resouces.instance_buffer_desc.size
            );
        }
        let mut data = Vec::with_capacity(visible_objects_count);

        // in clip space, camera's located at `[0.0, 0.0, 1.0]`
        // TODO: ahh shit
        let camera_position = camera_xform.translation + math::DVec3::Z;

        let mut obj_index = 0u32;
        for (mtr_id, mut mesh_buckets) in mtr_buckets.drain() {
            let i_mtr = materials.get_mut_from_id(&mtr_id).unwrap();
            i_mtr.mesh_id_to_range.clear();
            for (mesh_id, mut items) in mesh_buckets.drain() {
                let start_idx = obj_index;
                for (mut model, xform) in items.drain(0..) {
                    model.mesh_ref.instance_id = obj_index;
                    model.mtr_ref.instance_id = obj_index;
                    data.push(InstanceRaw {
                        transform: DMat4::from_scale_rotation_translation(
                            xform.scale,
                            xform.rotation,
                            xform.translation - camera_position,
                        )
                        .as_f32(),
                    });
                    obj_index += 1;
                }
                i_mtr.mesh_id_to_range.insert(mesh_id, start_idx..obj_index);
            }
        }
        cmd_queue.write_buffer(
            &instancing_resouces.instance_buffer,
            0,
            bytemuck::cast_slice(&data[..obj_index as usize]),
        )
    }
}
