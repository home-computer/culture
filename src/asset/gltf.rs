use deps::*;

use anyhow::{Error, Result};
use bevy::ecs::{self as bevy_ecs, prelude::*, system::SystemParam};

use std::{collections::HashMap, path};

use crate::{
    math,
    renderer::{
        instances::{InstancedMeshRef, VisibleBundle},
        material::DefaultStdMaterial,
        mesh::{AddMeshes, MeshVertex},
    },
    transform::{GlobalTransform, Parent, Transform},
    AppBevy, Plugin,
};

use super::{Asset, AssetMaster, AssetStorage, LoadableAsset};

pub struct GltfPlugin;

impl Plugin for GltfPlugin {
    fn build(&self, app: &mut AppBevy) {
        app.add_resource(AssetStorage::<GltfAsset>::new());
    }
}

pub struct GltfAsset {
    document: gltf::Document,
    buffers: Vec<gltf::buffer::Data>,
    #[allow(dead_code)]
    images: Vec<gltf::image::Data>,
}
impl Asset for GltfAsset {}

impl LoadableAsset for GltfAsset {
    fn new_from_path<P: AsRef<path::Path>>(p: P) -> Result<Self> {
        let (document, buffers, images) = gltf::import(p).map_err(Error::new)?;
        Ok(GltfAsset {
            document,
            buffers,
            images,
        })
    }
    fn new_from_file(_: &mut std::fs::File) -> Result<Self> {
        unreachable!()
    }
}

#[derive(SystemParam)]
pub struct LoadGltf<'w, 's> {
    // pub commands: Commands<'w>,
    gltf_store: ResMut<'w, AssetStorage<GltfAsset>>,
    asset_master: Res<'w, AssetMaster>,
    default_mtr: Res<'w, DefaultStdMaterial>,
    add_mesh: AddMeshes<'w, 's>,
    #[system_param(ignore)]
    marker: std::marker::PhantomData<&'s ()>,
}

impl LoadGltf<'_, '_> {
    /// Be sure to insert transforms to returned entts.
    pub fn load_gltf<P: AsRef<path::Path>>(
        &mut self,
        p: P,
        commands: &mut Commands,
    ) -> Result<Vec<Entity>> {
        let asset: GltfAsset = self.asset_master.loader.load_asset(p)?;
        let mut processed_meshes = HashMap::new();

        let scenes = asset
            .document
            .scenes()
            .map(|scene| {
                let scene_root = commands.spawn().id();
                for node in scene.nodes() {
                    self.process_node(
                        commands,
                        &asset,
                        &mut processed_meshes,
                        scene_root.into(), /* &(|| None) */
                        &node,
                    )
                }
                scene_root
            })
            .collect::<Vec<_>>();

        self.gltf_store.add(asset);
        Ok(scenes)
    }

    fn process_node(
        &mut self,
        commands: &mut Commands,
        asset: &GltfAsset,
        processed_meshes: &mut HashMap<usize, InstancedMeshRef>,
        // parent_getter: &dyn Fn() -> Option<Parent>,
        parent: Parent,
        node: &gltf::scene::Node,
    ) {
        let entt_id = {
            // get the mesh earlier to avoid double borrowing self
            let mesh = node.mesh().map(|gltf_mesh| {
                processed_meshes
                    .entry(gltf_mesh.index())
                    .or_insert_with(|| self.process_mesh(gltf_mesh, asset))
                    .clone()
            });

            /*
            let mut entt =self.commands.spawn()
            if let Some(parent) = parent_getter() {
                entt.insert_bundle((Transform::from(node.transform()), parent));
            } else {
                entt.insert(Transform::from(node.transform()));
            } */

            // node.
            let xform = Transform::from(node.transform());
            if let Some(mesh_ref) = mesh {
                commands
                    .spawn_bundle(
                        /* (
                            xform,
                            GlobalTransform::default(),
                            Model {
                                visible: true,
                                mesh_ref,
                            },
                            parent,
                        ), */
                        VisibleBundle::new(mesh_ref, self.default_mtr.material.clone(), xform),
                    )
                    .insert(parent)
                    .id()
            } else {
                commands
                    .spawn_bundle((GlobalTransform::default(), xform, parent))
                    .id()
            }
        };
        for node in node.children() {
            self.process_node(
                commands,
                asset,
                processed_meshes,
                entt_id.into(), /* &(|| Some(entt_id.into())) */
                &node,
            );
        }
    }

    fn process_mesh(&mut self, gltf_mesh: gltf::mesh::Mesh, asset: &GltfAsset) -> InstancedMeshRef {
        let primitive = gltf_mesh.primitives().next().unwrap();
        let reader = primitive.reader(|buffer| asset.buffers.get(buffer.index()).map(|d| &d.0[..]));

        let pos_iter = reader.read_positions().unwrap();
        let normal_iter = reader.read_normals().unwrap();
        let mut vertcies = Vec::with_capacity(pos_iter.size_hint().0);
        // let  color_iter = vec![];
        // let  tex_coord_iter = reader.read_tex_coords(0).unwrap();
        // let  tangent_coord_iter = reader.read_tangents();
        // let tex_coords_type = primitive
        // .get(&gltf::Semantic::Colors(0))
        // .unwrap()
        // .data_type();

        let size_hint = pos_iter.size_hint();
        debug_assert_eq!(size_hint.0, size_hint.1.unwrap());
        debug_assert_eq!(size_hint, normal_iter.size_hint());
        for (pos, normal) in pos_iter.zip(normal_iter) {
            vertcies.push(MeshVertex {
                position: pos.into(),
                normal: normal.into(),
            });
        }
        /* match tex_coord_iter {
            gltf::mesh::util::ReadTexCoords::U8(iter) => {
                debug_assert_eq!(size_hint, iter.size_hint())
            }
            gltf::mesh::util::ReadTexCoords::U16(iter) => {
                debug_assert_eq!(size_hint, iter.size_hint())
            }
            gltf::mesh::util::ReadTexCoords::F32(iter) => {
                debug_assert_eq!(size_hint, iter.size_hint())
            }
        } */
        let name = gltf_mesh.name().or(Some("gltf mesh")).unwrap();
        /* if let Some(indices) = reader.read_indices() {
            match indices {
                gltf::mesh::util::ReadIndices::U8(_) => {
                    unimplemented!("u8 indices found in gltf: not yet supported")
                }
                gltf::mesh::util::ReadIndices::U16(iter) => self.add_mesh.add_mesh(
                    name,
                    &vertcies[..],
                    Some(Indices::U16(&iter.collect::<Vec<_>>())),
                ),
                gltf::mesh::util::ReadIndices::U32(iter) => self.add_mesh.add_mesh(
                    name,
                    &vertcies[..],
                    Some(Indices::U32(&iter.collect::<Vec<_>>())),
                ),
            }
        } else {
            self.add_mesh.add_mesh(name, &vertcies[..], None)
        } */
        let indices = reader.read_indices().map(|i| match i {
            gltf::mesh::util::ReadIndices::U8(iter) => iter.map(|i| i as u16).collect::<Vec<_>>(),
            gltf::mesh::util::ReadIndices::U16(iter) => iter.collect::<Vec<_>>(),
            gltf::mesh::util::ReadIndices::U32(_) => {
                unimplemented!("u32 indices are not supported yet")
            }
        });
        if let Some(indices) = indices {
            self.add_mesh.add_mesh(name, &vertcies[..], Some(&indices))
        } else {
            self.add_mesh.add_mesh(name, &vertcies[..], None)
        }
    }
}

impl From<gltf::scene::Transform> for Transform {
    fn from(xform: gltf::scene::Transform) -> Self {
        match xform {
            gltf::scene::Transform::Matrix { matrix } => {
                Self::from_4x4_matrix(math::Mat4::from_cols_array_2d(&matrix).as_f64())
            }
            gltf::scene::Transform::Decomposed {
                translation,
                rotation,
                scale,
            } => Self {
                translation: math::Vec3::from(translation).as_f64(),
                rotation: math::Quat::from_array(rotation).as_f64(),
                scale: math::Vec3::from(scale).as_f64(),
            },
        }
    }
}
