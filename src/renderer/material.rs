use super::{instances::InstancedMaterialRef, render_pass::RenderPipeline};
use crate::asset::AssetHandle;

pub enum Material {
    StdMaterial {
        transparent: bool,
        opaque_pipeline: AssetHandle<RenderPipeline>,
        transparent_pipeline: AssetHandle<RenderPipeline>,
    },
}

pub struct DefaultMaterial(pub InstancedMaterialRef);
