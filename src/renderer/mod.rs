use deps::{
    anyhow::Result,
    bytemuck, glam,
    wgpu::{self, util::DeviceExt},
    winit::*,
};
use std::{borrow::Cow, path::Path};

use crate::asset::{AssetManager, PlaintextFile};
use model::Vertex;

use self::model::ModelVertex;

pub mod model;
pub mod transform;

#[allow(dead_code)]
pub struct Renderer {
    wgpu_instance: wgpu::Instance,
    swap_chain: wgpu::SwapChain,
    swap_chain_desc: wgpu::SwapChainDescriptor,
    drawing_surface: wgpu::Surface,
    wgpu_adapter: wgpu::Adapter,
    cmd_queue: wgpu::Queue,
    gpu_device: wgpu::Device,
    layouts: BindGroupLayouts,
    pipelines: Pipelines,
    buffers: Buffers,
    clear_color: wgpu::Color,
    surface_size: glam::UVec2,
}

#[allow(dead_code)]
struct BindGroupLayouts {
    texture: wgpu::BindGroupLayout,
}

struct Pipelines {
    main: wgpu::RenderPipeline,
}

struct Buffers {
    vertex: wgpu::Buffer,
}

impl Renderer {
    pub async fn new(
        window: &window::Window,
        asset_manager: &mut impl AssetManager,
    ) -> Result<Self> {
        let surface_size = {
            let window_size = window.inner_size();
            glam::uvec2(window_size.width, window_size.height)
        };
        // -- setup devices

        // The instance is a handle to our GPU
        // BackendBit::PRIMARY => Vulkan + Metal + DX12 + Browser WebGPU
        let wgpu_instance = wgpu::Instance::new(wgpu::BackendBit::PRIMARY);
        let drawing_surface = unsafe { wgpu_instance.create_surface(window) };
        let wgpu_adapter = wgpu_instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                compatible_surface: Some(&drawing_surface),
            })
            .await
            .unwrap();

        let (gpu_device, cmd_queue) = wgpu_adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    features: wgpu::Features::empty(),
                    limits: wgpu::Limits::default(),
                    // shader_validation: true,
                    label: Some("Screen"),
                },
                None, // Trace path
            )
            .await
            .unwrap();

        // - - setup pipeline

        // let vertex_shader_source: PlaintextFile = asset_manager.get_asset(Path::new(""))?;
        // let fragment_shader_source: PlaintextFile = asset_manager.get_asset(Path::new(""))?;
        let shader_source: PlaintextFile =
            asset_manager.get_asset(Path::new("shaders/shader.wgsl"))?;

        let shader = gpu_device.create_shader_module(&wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(&shader_source.content[..])),
            flags: wgpu::ShaderFlags::all(),
        });

        let layouts = BindGroupLayouts {
            texture: gpu_device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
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
            }),
        };

        let swapchain_format = wgpu_adapter
            .get_swap_chain_preferred_format(&drawing_surface)
            .expect("unable to get preferred swapchain format");

        let pipelines = Pipelines {
            main: gpu_device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Main Pipeline"),
                layout: Some(
                    &gpu_device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("Default Render Pipeline Layout"),
                        bind_group_layouts: &[],
                        push_constant_ranges: &[],
                    }),
                ),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: "vs_main",
                    buffers: &[model::ModelVertex::desc()],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: "fs_main",
                    targets: &[swapchain_format.clone().into()],
                }),
                primitive: wgpu::PrimitiveState {
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
            }),
        };

        let swap_chain_desc = wgpu::SwapChainDescriptor {
            usage: wgpu::TextureUsage::RENDER_ATTACHMENT,
            format: swapchain_format,
            width: surface_size.x,
            height: surface_size.y,
            present_mode: wgpu::PresentMode::Fifo,
        };

        let swap_chain = gpu_device.create_swap_chain(&drawing_surface, &swap_chain_desc);

        let buffers = Buffers {
            vertex: gpu_device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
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
            wgpu_instance,
            swap_chain_desc,
            swap_chain,
            drawing_surface,
            wgpu_adapter,
            gpu_device,
            cmd_queue,
            layouts,
            pipelines,
            clear_color: wgpu::Color {
                ..Default::default()
            },
            buffers,
            surface_size,
        })
    }

    pub fn draw(&self) -> Result<(), wgpu::SwapChainError> {
        let frame = self.swap_chain.get_current_frame()?.output;
        let mut cmd_encoder = self
            .gpu_device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut render_pass = cmd_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Main pass"),
                color_attachments: &[wgpu::RenderPassColorAttachmentDescriptor {
                    attachment: &frame.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear_color),
                        store: true,
                    },
                }],
                depth_stencil_attachment: None,
            });
            render_pass.set_pipeline(&self.pipelines.main);
            render_pass.set_vertex_buffer(0, self.buffers.vertex.slice(..));
            render_pass.draw(0..3, 0..1);
        }
        self.cmd_queue.submit(Some(cmd_encoder.finish()));
        Ok(())
    }

    pub fn resize_window(&mut self, new_size: impl Into<[u32; 2]>) {
        let surface_size: glam::UVec2 = (new_size.into()).into();
        self.surface_size = surface_size;
        self.swap_chain_desc.width = surface_size.x;
        self.swap_chain_desc.height = surface_size.y;
        self.swap_chain = self
            .gpu_device
            .create_swap_chain(&self.drawing_surface, &self.swap_chain_desc);
    }
}
