use deps::*;

use bevy::ecs::{self as bevy_ecs, prelude::*, system::SystemParam};
use image::{self, GenericImageView};
use smartstring::alias::String;

use crate::asset::{Asset, AssetHandle, AssetStorage};

pub struct Texture {
    pub name: String,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}
impl Asset for Texture {}

#[derive(SystemParam)]
pub struct AddTexture<'w, 's> {
    cmd_queue: Res<'w, wgpu::Queue>,
    gpu_device: Res<'w, wgpu::Device>,
    // asset_master: Res<'a, AssetMaster>,
    texture_store: ResMut<'w, AssetStorage<Texture>>,
    #[system_param(ignore)]
    marker: std::marker::PhantomData<&'s ()>,
}

impl AddTexture<'_, '_> {
    pub fn add_from_image(
        &mut self,
        name: impl Into<String>,
        img: &image::DynamicImage,
        // indices: Option<Indices>,
    ) -> AssetHandle<Texture> {
        let name = name.into();
        let rgba = img.to_rgba8();
        let (width, height) = img.dimensions();

        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.gpu_device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&name),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        });

        self.cmd_queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(std::num::NonZeroU32::new(4 * width).unwrap()),
                rows_per_image: Some(std::num::NonZeroU32::new(height).unwrap()),
            },
            size,
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = self.gpu_device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        self.texture_store.add(Texture {
            name,
            sampler,
            texture,
            view,
        })

        /*
        let instance_buffer_desc = wgpu::BufferDescriptor {
            // label: Some(&mesh.name /* format!("{} instance buffer", name) */),
            label: None,
            usage: wgpu::BufferUsage::VERTEX | wgpu::BufferUsage::COPY_DST,
            size: wgpu::BufferAddress::MIN,
            mapped_at_creation: false,
        };
        let indices = indices.map(|i| MeshIndices {
            index_count: i.len() as u32,
            first_vertex: i[0],
            index_buffer: self
                .gpu_device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    // label: Some(format!("{} index buffer", name).into()),
                    label: Some(&name),
                    contents: bytemuck::cast_slice(i),
                    usage: wgpu::BufferUsage::INDEX,
                }),
            // index_format: i.get_format(),
        });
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
                indices,
            },
        });
        InstancedMeshRef::new(mesh_handle) */
    }
}

pub struct DepthBufferResources {
    pub texture: Texture,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
}

impl DepthBufferResources {
    pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

    pub fn create_texture(
        gpu_device: &wgpu::Device,
        surface_config: &wgpu::SurfaceConfiguration,
        sample_count: std::num::NonZeroU32,
    ) -> Texture {
        let size = wgpu::Extent3d {
            width: surface_config.width,
            height: surface_config.height,
            depth_or_array_layers: 1,
        };
        let desc = wgpu::TextureDescriptor {
            label: Some("Depth Buffer"),
            size,
            mip_level_count: 1,
            sample_count: sample_count.get(),
            dimension: wgpu::TextureDimension::D2,
            format: DepthBufferResources::DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        };
        let texture = gpu_device.create_texture(&desc);

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = gpu_device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            compare: Some(wgpu::CompareFunction::GreaterEqual),
            lod_min_clamp: -100.0,
            lod_max_clamp: 100.0,
            ..Default::default()
        });

        Texture {
            name: "Depth Buffer".into(),
            sampler,
            texture,
            view,
        }
    }
}
/*
#[derive(SystemParam)]
pub struct CreateDepthTexture<'a> {
    pub surface_config: Res<'a, wgpu::SurfaceConfiguration>,
    cmd_queue: Res<'a, wgpu::Queue>,
    gpu_device: Res<'a, wgpu::Device>,
    texture_store: ResMut<'a, AssetStorage<Texture>>,
}

impl CreateDepthTexture<'_> {
}
 */
