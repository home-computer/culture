use deps::*;

use super::msaa;

pub struct AccumulationTexture {
    pub sample_count: std::num::NonZeroU32,
    pub view: wgpu::TextureView,
}

pub const OIT_REVEALAGE_TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

impl AccumulationTexture {
    #[inline]
    pub fn new(
        sample_count: std::num::NonZeroU32,
        gpu_device: &wgpu::Device,
        surface_config: &wgpu::SurfaceConfiguration,
    ) -> Self {
        let size = wgpu::Extent3d {
            width: surface_config.width,
            height: surface_config.height,
            depth_or_array_layers: 1,
        };
        let multisampled_frame_descriptor = wgpu::TextureDescriptor {
            size,
            mip_level_count: 1,
            sample_count: sample_count.into(),
            dimension: wgpu::TextureDimension::D2,
            format: surface_config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            label: Some("wboit_accum_texture"),
        };

        Self {
            sample_count,
            view: gpu_device
                .create_texture(&multisampled_frame_descriptor)
                .create_view(&wgpu::TextureViewDescriptor::default()),
        }
    }
}

pub struct RevealageTexture {
    pub sample_count: std::num::NonZeroU32,
    pub view: wgpu::TextureView,
}

impl RevealageTexture {
    #[inline]
    pub fn new(
        sample_count: std::num::NonZeroU32,
        gpu_device: &wgpu::Device,
        surface_config: &wgpu::SurfaceConfiguration,
    ) -> Self {
        let size = wgpu::Extent3d {
            width: surface_config.width,
            height: surface_config.height,
            depth_or_array_layers: 1,
        };
        let frame_descriptor = wgpu::TextureDescriptor {
            size,
            mip_level_count: 1,
            sample_count: sample_count.into(),
            dimension: wgpu::TextureDimension::D2,
            format: OIT_REVEALAGE_TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            label: Some("wboit_revealage_texture"),
        };

        Self {
            sample_count,
            view: gpu_device
                .create_texture(&frame_descriptor)
                .create_view(&wgpu::TextureViewDescriptor::default()),
        }
    }
}

pub struct WboitResources {
    pub wboit_texture_bindg: wgpu::BindGroup,
    pub wboit_texture_bindg_layout: wgpu::BindGroupLayout,
    pub accum_texture: AccumulationTexture,
    pub revealage_texture: RevealageTexture,
}

impl WboitResources {
    pub fn new(
        msaa_settings: &msaa::MSAASettings,
        gpu_device: &wgpu::Device,
        surface_config: &wgpu::SurfaceConfiguration,
    ) -> Self {
        let accum_texture =
            AccumulationTexture::new(msaa_settings.sample_count, gpu_device, surface_config);
        let revealage_texture =
            RevealageTexture::new(msaa_settings.sample_count, gpu_device, surface_config);
        let (wboit_texture_bindg, wboit_texture_bindg_layout) = {
            let bind_group_layout_desc = wgpu::BindGroupLayoutDescriptor {
                label: Some("wboit_textures_bind_group_layout_desc"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: msaa_settings.is_multisampled(),
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: msaa_settings.is_multisampled(),
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                        },
                        count: None,
                    },
                ],
            };
            let bind_group_layout = gpu_device.create_bind_group_layout(&bind_group_layout_desc);
            (
                gpu_device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("wboit_textures_bind_group"),
                    layout: &bind_group_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&accum_texture.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&revealage_texture.view),
                        },
                    ],
                }),
                bind_group_layout,
            )
        };
        Self {
            wboit_texture_bindg,
            wboit_texture_bindg_layout,
            accum_texture,
            revealage_texture,
        }
    }
}
