use deps::*;

use bevy::ecs::{self as bevy_ecs, prelude::*};

#[derive(Debug, Clone, Copy, Component)]
pub struct MSAASettings {
    pub sample_count: std::num::NonZeroU32,
}
impl MSAASettings {
    #[inline]
    pub fn is_multisampled(&self) -> bool {
        self.sample_count.get() > 1
    }
}
impl Default for MSAASettings {
    fn default() -> Self {
        Self {
            sample_count: std::num::NonZeroU32::new(1).unwrap(),
        }
    }
}

pub struct MSAAFramebuffer {
    pub sample_count: std::num::NonZeroU32,
    pub view: wgpu::TextureView,
}
impl MSAAFramebuffer {
    pub fn new(
        sample_count: std::num::NonZeroU32,
        gpu_device: &wgpu::Device,
        surface_config: &wgpu::SurfaceConfiguration,
    ) -> Self {
        let multisampled_texture_extent = wgpu::Extent3d {
            width: surface_config.width,
            height: surface_config.height,
            depth_or_array_layers: 1,
        };
        let multisampled_frame_descriptor = wgpu::TextureDescriptor {
            size: multisampled_texture_extent,
            mip_level_count: 1,
            sample_count: sample_count.into(),
            dimension: wgpu::TextureDimension::D2,
            format: surface_config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            label: Some("msaa_framebuffer"),
        };

        Self {
            sample_count,
            view: gpu_device
                .create_texture(&multisampled_frame_descriptor)
                .create_view(&wgpu::TextureViewDescriptor::default()),
        }
    }
    #[inline]
    pub fn is_multisampled(&self) -> bool {
        self.sample_count.get() > 1
    }
}

pub struct MSAAResources {
    pub frame_buffer: Option<MSAAFramebuffer>,
}
