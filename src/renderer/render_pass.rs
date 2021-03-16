use deps::{
    anyhow::Result,
    bytemuck,
    wgpu::{self, util::DeviceExt},
};
use std::{borrow::Cow, path::Path};

use crate::{
    model::{ModelVertex, Vertex},
    AssetManager, PlaintextFile, Renderer,
};

pub trait RenderPass {
    fn draw(
        &mut self,
        renderer: &Renderer,
        cmd_encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::TextureView,
    );
}

pub struct MainRenderPass {
    pipelines: Pipelines,
    buffers: Buffers,
    layouts: BindGroupLayouts,
}

struct Pipelines {
    main: wgpu::RenderPipeline,
}

struct Buffers {
    vertex: wgpu::Buffer,
}

#[allow(dead_code)]
struct BindGroupLayouts {
    texture: wgpu::BindGroupLayout,
    camera: wgpu::BindGroupLayout,
}
impl MainRenderPass {
    pub fn new(renderer: &Renderer, asset_manager: &mut impl AssetManager) -> Result<Self> {
        let layouts = BindGroupLayouts {
            texture: renderer.gpu_device.create_bind_group_layout(
                &wgpu::BindGroupLayoutDescriptor {
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStage::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                multisampled: false,
                                view_dimension: wgpu::TextureViewDimension::D2,
                                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStage::FRAGMENT,
                            ty: wgpu::BindingType::Sampler {
                                comparison: false,
                                filtering: true,
                            },
                            count: None,
                        },
                    ],
                    label: Some("texture_bind_group_layout"),
                },
            ),
            camera: renderer.gpu_device.create_bind_group_layout(
                &wgpu::BindGroupLayoutDescriptor {
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStage::all(),
                            ty: wgpu::BindingType::Texture {
                                multisampled: false,
                                view_dimension: wgpu::TextureViewDimension::D2,
                                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStage::all(),
                            ty: wgpu::BindingType::Sampler {
                                comparison: false,
                                filtering: true,
                            },
                            count: None,
                        },
                    ],
                    label: Some("texture_bind_group_layout"),
                },
            ),
        };

        let shader_source: PlaintextFile =
            asset_manager.get_asset(Path::new("shaders/shader.wgsl"))?;

        let shader = renderer
            .gpu_device
            .create_shader_module(&wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(&shader_source.content[..])),
                flags: wgpu::ShaderFlags::all(),
            });

        let pipelines = Pipelines {
            main: renderer
                .gpu_device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Main Pipeline"),
                    layout: Some(&renderer.gpu_device.create_pipeline_layout(
                        &wgpu::PipelineLayoutDescriptor {
                            label: Some("Default Render Pipeline Layout"),
                            bind_group_layouts: &[],
                            push_constant_ranges: &[],
                        },
                    )),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: "vs_main",
                        buffers: &[ModelVertex::desc()],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: "fs_main",
                        targets: &[renderer.swapchain_format.clone().into()],
                    }),
                    primitive: wgpu::PrimitiveState {
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                }),
        };

        let buffers = Buffers {
            vertex: renderer
                .gpu_device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("vertex buffer"),
                    usage: wgpu::BufferUsage::VERTEX,
                    contents: bytemuck::cast_slice(&[
                        ModelVertex {
                            position: [0., 1., 0.].into(),
                        },
                        ModelVertex {
                            position: [-1., -1., 0.].into(),
                        },
                        ModelVertex {
                            position: [1., -1., 0.].into(),
                        },
                    ]),
                }),
        };
        Ok(Self {
            buffers,
            pipelines,
            layouts,
        })
    }
}

impl RenderPass for MainRenderPass {
    fn draw(
        &mut self,
        renderer: &Renderer,
        cmd_encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::TextureView,
    ) {
        let mut render_pass = cmd_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Main pass"),
            color_attachments: &[wgpu::RenderPassColorAttachmentDescriptor {
                attachment: frame,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(renderer.clear_color),
                    store: true,
                },
            }],
            depth_stencil_attachment: None,
        });
        render_pass.set_pipeline(&self.pipelines.main);
        render_pass.set_vertex_buffer(0, self.buffers.vertex.slice(..));
        render_pass.draw(0..3, 0..1);
    }
}
