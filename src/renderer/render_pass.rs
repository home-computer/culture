use deps::{
    bevy::ecs::{self as bevy_ecs, prelude::*},
    bytemuck,
    wgpu::{self, util::DeviceExt},
};
use std::{borrow::Cow, path::PathBuf};

use crate::{
    asset::{AssetId, AssetMaster, AssetStorage, PlaintextFile},
    AppBevy, Plugin,
};

use super::{
    camera::{self, ActiveCameraResources, CamUniform},
    instances::InstanceRaw,
    instances::{self, InstancedMesh},
    light::{self, ActiveLightResources, DirectionalLights, LightUniforms, OmniLights, SpotLights},
    model::{ModelVertex, Vertex},
    texture::DepthBufferResources,
    msaa,
    ActiveRenderContext, RenderStage, 
};

#[derive(Debug, Hash, PartialEq, Eq, Clone, SystemLabel)]
pub enum RendererPassSystemLabels {
    SetupRenderPass,
    Draw,
}

pub struct MainRenderPass {
    main_pipeline: wgpu::RenderPipeline,
    pub clear_color: wgpu::Color,
}

pub struct MainRenderPassPlugin;

impl MainRenderPassPlugin {
    #[allow(clippy::too_many_arguments)]
    pub fn setup_render_pass(
        mut commands: Commands,
        swap_chain_desc: Res<wgpu::SwapChainDescriptor>,
        gpu_device: Res<wgpu::Device>,
        asset_master: Res<AssetMaster>,
        mut shaders_assets: ResMut<AssetStorage<wgpu::ShaderModule>>,
        msaa_settings: Option<Res<msaa::MSAASettings>>,
    ) {
        let active_camera_resources = {
            let bind_group_layout =
                gpu_device.create_bind_group_layout(&CamUniform::BIND_GROUP_LAYOUT_DESC);
            let uniform_buffer = gpu_device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("CamUniform buffer"),
                contents: &bytemuck::bytes_of(&CamUniform::default()),
                usage: wgpu::BufferUsage::UNIFORM | wgpu::BufferUsage::COPY_DST,
            });
            let bind_group = gpu_device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("CamUniform bind group"),
                layout: &bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                }],
            });
            ActiveCameraResources {
                bind_group,
                bind_group_layout,
                uniform_buffer,
            }
        };

        let active_light_resources = {
            let bind_group_layout =
                gpu_device.create_bind_group_layout(&LightUniforms::LIGHT_BIND_GROUP_LAYOUT_DESC);
            let uniform_buffer = gpu_device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("LightUniform buffer"),
                contents: &LightUniforms::zeroed().as_byte_slice(),
                usage: wgpu::BufferUsage::STORAGE | wgpu::BufferUsage::COPY_DST,
            });
            let bind_group = gpu_device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("LightUniform bind group"),
                layout: &bind_group_layout,
                entries: &[
                    /*
                     wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform_buffer.as_entire_binding(),
                    },*/
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniform_buffer,
                            offset: 0 as wgpu::BufferAddress,
                            size: Some(
                                std::num::NonZeroU64::new(
                                    std::mem::size_of::<DirectionalLights>() as u64
                                )
                                .unwrap(),
                            ),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniform_buffer,
                            offset: (std::mem::size_of::<DirectionalLights>()
                                + LightUniforms::PADDING_1_SIZE)
                                as wgpu::BufferAddress,
                            size: Some(
                                std::num::NonZeroU64::new(std::mem::size_of::<OmniLights>() as u64)
                                    .unwrap(),
                            ),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniform_buffer,
                            offset: (std::mem::size_of::<DirectionalLights>()
                                + LightUniforms::PADDING_1_SIZE
                                + std::mem::size_of::<OmniLights>()
                                + LightUniforms::PADDING_2_SIZE)
                                as wgpu::BufferAddress,
                            size: Some(
                                std::num::NonZeroU64::new(std::mem::size_of::<SpotLights>() as u64)
                                    .unwrap(),
                            ),
                        }),
                    },
                ],
            });
            ActiveLightResources {
                bind_group,
                bind_group_layout,
                uniform_buffer,
            }
        };
        let msaa_settings = msaa_settings.map(|s| *s).unwrap_or_default();
        let msaa_resources = {
            if msaa_settings.sample_count.get() == 1 {
                msaa::MSAAResources { frame_buffer: None }
            } else {
                msaa::MSAAResources {
                    frame_buffer: Some(msaa::MSAAFramebuffer::new(
                        msaa_settings.sample_count,
                        &gpu_device,
                        &swap_chain_desc,
                    )),
                }
            }
        };
        let depth_buffer = {
            let texture = DepthBufferResources::create_texture(&gpu_device, &swap_chain_desc, msaa_settings.sample_count);

            let bind_group_layout =
                gpu_device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStage::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                multisampled: msaa_settings.sample_count.get() > 1u32,
                                view_dimension: wgpu::TextureViewDimension::D2,
                                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStage::FRAGMENT,
                            ty: wgpu::BindingType::Sampler {
                                comparison: true,
                                filtering: true,
                            },
                            count: None,
                        },
                    ],
                    label: Some("depth_texture_bind_group_layout"),
                });

            let bind_group = gpu_device.create_bind_group(&wgpu::BindGroupDescriptor {
                layout: &bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&texture.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&texture.sampler),
                    },
                ],
                label: Some("depth_bind_group"),
            });
            DepthBufferResources {
                bind_group_layout,
                bind_group,
                texture,
            }
        };

        let main_pass = {
            let shader_handle = {
                let shader_path = PathBuf::from("shaders/shader.wgsl");
                let shader_source: PlaintextFile =
                    asset_master.loader.load_asset(&shader_path).unwrap();

                shaders_assets.set_by_id(
                    AssetId::Path(Cow::Owned(shader_path)),
                    gpu_device.create_shader_module(&wgpu::ShaderModuleDescriptor {
                        label: Some("main_shader"),
                        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(&shader_source.content[..])),
                        flags: wgpu::ShaderFlags::all(),
                    }),
                )
            };

            let shader = shaders_assets.get(&shader_handle).unwrap();
            MainRenderPass {
                main_pipeline: gpu_device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Main Pipeline"),
                    layout: Some(&gpu_device.create_pipeline_layout(
                        &wgpu::PipelineLayoutDescriptor {
                            label: Some("Default Render Pipeline Layout"),
                            bind_group_layouts: &[
                                &active_camera_resources.bind_group_layout,
                                &active_light_resources.bind_group_layout,
                            ],
                            push_constant_ranges: &[],
                        },
                    )),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: "vs_main",
                        buffers: &[ModelVertex::desc(), InstanceRaw::desc()],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: "fs_main",
                        targets: &[swap_chain_desc.format.into()],
                    }),
                    primitive: wgpu::PrimitiveState {
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: Some(wgpu::Face::Back),
                        // strip_index_format: Some(wgpu::IndexFormat::Uint16),
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DepthBufferResources::DEPTH_FORMAT,
                        depth_write_enabled: true,
                        depth_compare: wgpu::CompareFunction::Less,
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: dbg!(msaa_settings.sample_count.into()),
                        ..wgpu::MultisampleState::default()
                    },
                }),
                /* clear_color: wgpu::Color {
                    a: 1.,
                    r: 0.15,
                    g: 0.25,
                    b: 0.35,
                },*/
                clear_color: wgpu::Color::BLACK,
            }
        };
        commands.insert_resource(main_pass);
        commands.insert_resource(active_camera_resources);
        commands.insert_resource(active_light_resources);
        commands.insert_resource(depth_buffer);
        commands.insert_resource(msaa_resources);
    }

    #[allow(clippy::too_many_arguments, unused_parens)]
    pub fn draw(
        main_pass: Res<MainRenderPass>,
        mut active_render_context: NonSendMut<ActiveRenderContext>,
        meshes: Res<AssetStorage<InstancedMesh>>,
        active_camera_resources: Res<ActiveCameraResources>,
        active_light_resources: Res<ActiveLightResources>,
        depth_buffer_resources: Res<DepthBufferResources>,
        msaa_resources: Res<msaa::MSAAResources>, // models: Query<(&Model)>,
    ) {
        let swapchain_frame = active_render_context.swapchain_frame.take().unwrap();
        {
            let color_attachments = {
                let ops = wgpu::Operations {
                    load: wgpu::LoadOp::Clear(main_pass.clear_color),
                    store: true,
                };
                [
                    if let Some(msaa_framebuffer) = &msaa_resources.frame_buffer {
                        wgpu::RenderPassColorAttachment {
                            view: &msaa_framebuffer.view,
                            ops,
                            resolve_target: Some(&swapchain_frame.output.view),
                        }
                    } else {
                        wgpu::RenderPassColorAttachment {
                            view: &swapchain_frame.output.view,
                            ops,
                            resolve_target: None,
                        }
                    },
                ]
            };
            let mut render_pass = active_render_context
                .cmd_encoder
                .as_mut()
                .unwrap()
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Main pass"),
                    color_attachments: &color_attachments,
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth_buffer_resources.texture.view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: true,
                        }),
                        stencil_ops: None,
                    }),
                });
            render_pass.push_debug_group("rendering");
            render_pass.set_pipeline(&main_pass.main_pipeline);

            render_pass.push_debug_group("binding uniforms");
            render_pass.set_bind_group(0, &active_camera_resources.bind_group, &[]);
            render_pass.set_bind_group(1, &active_light_resources.bind_group, &[]);
            render_pass.pop_debug_group();

            render_pass.push_debug_group("drawing models");
            let mut draw_calls = 0;
            for (_, mesh) in meshes.iter() {
                render_pass.insert_debug_marker(
                    format!(
                        "setting vertex buffer slot: {} mesh name: {:?}",
                        0, mesh.mesh.name
                    )
                    .as_str(),
                );
                render_pass.set_vertex_buffer(0, mesh.mesh.vertex_buffer.slice(..));
                render_pass.set_vertex_buffer(1, mesh.instance_buffer.slice(..));

                if let Some(indices) = &mesh.mesh.indices {
                    render_pass.set_index_buffer(
                        indices.index_buffer.slice(..),
                        wgpu::IndexFormat::Uint16,
                    );

                    render_pass.insert_debug_marker("Draw!");
                    render_pass.draw_indexed(
                        0..indices.index_count,
                        0,
                        0..mesh.instance_count as u32,
                    );
                } else {
                    render_pass.insert_debug_marker("Draw!");
                    render_pass.draw(0..mesh.mesh.vertex_count, 0..mesh.instance_count as u32);
                }

                draw_calls += 1;
            }
            deps::tracing::trace!("{} draw calls", draw_calls);
            render_pass.pop_debug_group();
            /* for (model) in models.iter().filter(|mesh| mesh.visible) {
                let mesh = meshes.get_from_id(&model.mesh_ref.mesh_id).unwrap();
                render_pass.insert_debug_marker(
                    format!(
                        "setting vertex buffer slot: {} mesh name: {:?}",
                        0, mesh.mesh.name
                    )
                    .as_str(),
                );
                render_pass.set_vertex_buffer(0, mesh.mesh.vertex_buffer.slice(..));
                render_pass.insert_debug_marker("Draw!");
                render_pass.draw(0..mesh.mesh.vertex_count, 0..1);
            } */
            render_pass.pop_debug_group();
        }
        active_render_context
            .swapchain_frame
            .replace(swapchain_frame);
    }
}

impl Plugin for MainRenderPassPlugin {
    fn build(&self, app: &mut AppBevy) {
        app.add_startup_system(
            crate::StartupStage::SetupSystems,
            Self::setup_render_pass
                .system()
                .label(RendererPassSystemLabels::SetupRenderPass),
        );
        app.schedule
            .stage(RenderStage::Draw, |schedule: &mut Schedule| {
                schedule
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        camera::systems::update_cam_uniform_buffer.system(),
                    )
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        light::systems::update_light_uniform_buffer.system(),
                    )
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        instances::systems::update_instance_buffers_2.system(),
                    )
                    .add_system_to_stage(
                        RenderStage::Draw,
                        Self::draw.system().label(RendererPassSystemLabels::Draw),
                    )
            });

        app.add_resource(AssetStorage::<InstancedMesh>::new());
    }
}
