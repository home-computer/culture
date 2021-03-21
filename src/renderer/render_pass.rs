use deps::{anyhow::Result, smartstring::alias::String, wgpu};
use std::{borrow::Cow, path::Path};

use crate::{
    model::{ModelVertex, Vertex},
    AssetManager, PlaintextFile, Renderer, RwArc,
};

use super::camera;

pub trait RenderPass {
    fn draw(
        &mut self,
        renderer: &Renderer,
        cmd_encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::TextureView,
        vertex_buffers: &[VertexBuffer],
        bind_groups: &[ActiveBindGroup],
    );
}

pub struct ActiveBindGroup {
    pub label: Option<String>,
    pub slot: u32,
    pub bind_group: RwArc<wgpu::BindGroup>,
}

pub struct VertexBuffer {
    pub label: Option<String>,
    pub slot: u32,
    pub buffer: RwArc<wgpu::Buffer>,
    // pub count: u32,
}
pub struct MainRenderPass {
    pipelines: Pipelines,
    pub layouts: BindGroupLayouts,
}

struct Pipelines {
    main: wgpu::RenderPipeline,
}

pub struct BindGroupLayouts {
    pub camera: wgpu::BindGroupLayout,
}

impl MainRenderPass {
    pub fn new(renderer: &Renderer, asset_manager: &mut impl AssetManager) -> Result<Self> {
        let layouts = BindGroupLayouts {
            camera: renderer
                .gpu_device
                .create_bind_group_layout(&camera::CamUniform::BIND_GROUP_LAYOUT_DESC),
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
                            bind_group_layouts: &[&layouts.camera],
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
                        // cull_mode: Some(wgpu::Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                }),
        };

        Ok(Self { pipelines, layouts })
    }
}

impl RenderPass for MainRenderPass {
    fn draw(
        &mut self,
        renderer: &Renderer,
        cmd_encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::TextureView,
        vertex_buffers: &[VertexBuffer],
        bind_groups: &[ActiveBindGroup],
    ) {
        // acquire lock for resources behind RwLock before
        // instantiating render_pass
        let acquired_buffers: Vec<(
            &u32,
            &Option<String>,
            std::sync::RwLockReadGuard<wgpu::Buffer>,
        )> = vertex_buffers
            .iter()
            .map(
                |VertexBuffer {
                     label,
                     slot,
                     buffer,
                 }: &VertexBuffer| (slot, label, buffer.read().unwrap()),
            )
            .collect();
        let acquired_bind_groups: Vec<(
            &u32,
            &Option<String>,
            std::sync::RwLockReadGuard<wgpu::BindGroup>,
        )> = bind_groups
            .iter()
            .map(
                |ActiveBindGroup {
                     label,
                     slot,
                     bind_group,
                 }: &ActiveBindGroup| (slot, label, bind_group.read().unwrap()),
            )
            .collect();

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
        render_pass.push_debug_group("render data");
        render_pass.set_pipeline(&self.pipelines.main);

        for (slot, label, buffer) in acquired_buffers.iter() {
            render_pass.insert_debug_marker(
                format!("setting vertex buffer slot: {} label: {:?}", **slot, label).as_str(),
            );
            render_pass.set_vertex_buffer(**slot, buffer.slice(..))
        }

        for (slot, label, bind_group) in acquired_bind_groups.iter() {
            render_pass.insert_debug_marker(
                format!("setting bind group slot: {} label: {:?}", **slot, label).as_str(),
            );
            render_pass.set_bind_group(**slot, bind_group, &[]);
        }

        render_pass.insert_debug_marker("Draw!");
        render_pass.draw(0..3, 0..1);
    }
}
