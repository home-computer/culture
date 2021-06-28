use deps::*;

use bevy::ecs::{self as bevy_ecs, prelude::*};
use wgpu::{self, util::DeviceExt};

use std::{borrow::Cow, path::PathBuf};

use crate::{
    asset::{AssetHandle, AssetId, AssetMaster, AssetStorage, PlaintextFile},
    AppBevy, Plugin,
};

use super::{
    camera::{self, ActiveCameraResources, CamUniform},
    instances::{
        self, InstanceRaw, InstancedMaterial, InstancedMaterialRef, InstancedMesh,
        InstancingResources,
    },
    light::{self, ActiveLightResources, DirectionalLights, LightUniforms, OmniLights, SpotLights},
    material::{DefaultMaterial, Material},
    mesh::{MeshVertex, Vertex},
    msaa,
    texture::DepthBufferResources,
    ActiveRenderContext, RenderStage,
};

pub struct RenderPipeline {
    pub pipeline: wgpu::RenderPipeline,
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, SystemLabel)]
pub enum RendererPassSystemLabels {
    SetupRenderPass,
    Draw,
}

pub struct TransparencyMarker;

pub struct MainRenderPass {
    pub opaque_pipeline: AssetHandle<RenderPipeline>,
    pub transparent_pipeline: AssetHandle<RenderPipeline>,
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
        mut pipeline_assets: ResMut<AssetStorage<RenderPipeline>>,
        mut material_assets: ResMut<AssetStorage<InstancedMaterial>>,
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
            let texture = DepthBufferResources::create_texture(
                &gpu_device,
                &swap_chain_desc,
                msaa_settings.sample_count,
            );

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
        let instancing_resouces = {
            let instance_buffer_desc = wgpu::BufferDescriptor {
                // label: Some(&mesh.name /* format!("{} instance buffer", name) */),
                label: None,
                usage: wgpu::BufferUsage::VERTEX | wgpu::BufferUsage::COPY_DST,
                size: wgpu::BufferAddress::MIN,
                mapped_at_creation: false,
            };
            InstancingResources {
                instance_buffer: gpu_device.create_buffer(&instance_buffer_desc),
                instance_buffer_desc,
                instance_count: 0,
            }
        };
        let (opaque_pipeline, transparent_pipeline) = {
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
            let layout = gpu_device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Default Render Pipeline Layout"),
                bind_group_layouts: &[
                    &active_camera_resources.bind_group_layout,
                    &active_light_resources.bind_group_layout,
                ],
                push_constant_ranges: &[],
            });
            let depth_stencil_state = wgpu::DepthStencilState {
                format: DepthBufferResources::DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            };
            let multisample_state = wgpu::MultisampleState {
                count: dbg!(msaa_settings.sample_count.into()),
                ..wgpu::MultisampleState::default()
            };

            (
                // opaque pipeline
                pipeline_assets.add(RenderPipeline {
                    pipeline: gpu_device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some("main_opaque_pipeline"),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module: &shader,
                            entry_point: "vs_main",
                            buffers: &[MeshVertex::desc(), InstanceRaw::desc()],
                        },
                        fragment: Some(wgpu::FragmentState {
                            module: &shader,
                            entry_point: "fs_main",
                            targets: &[swap_chain_desc.format.clone().into()],
                        }),
                        primitive: wgpu::PrimitiveState {
                            front_face: wgpu::FrontFace::Ccw,
                            cull_mode: Some(wgpu::Face::Back),
                            // strip_index_format: Some(wgpu::IndexFormat::Uint16),
                            ..Default::default()
                        },
                        depth_stencil: Some(depth_stencil_state.clone()),
                        multisample: multisample_state.clone(),
                    }),
                }),
                // transparent pipeline
                pipeline_assets.add(RenderPipeline {
                    pipeline: gpu_device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some("main_opaque_pipeline"),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module: &shader,
                            entry_point: "vs_main",
                            buffers: &[MeshVertex::desc(), InstanceRaw::desc()],
                        },
                        fragment: Some(wgpu::FragmentState {
                            module: &shader,
                            entry_point: "fs_main",
                            targets: &[wgpu::ColorTargetState {
                                blend: Some(wgpu::BlendState {
                                    color: wgpu::BlendComponent {
                                        src_factor: wgpu::BlendFactor::One,
                                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                        operation: wgpu::BlendOperation::Add,
                                    },
                                    alpha: wgpu::BlendComponent {
                                        src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
                                        dst_factor: wgpu::BlendFactor::One,
                                        operation: wgpu::BlendOperation::Add,
                                    },
                                }),
                                write_mask: wgpu::ColorWrite::ALL,
                                format: swap_chain_desc.format.clone(),
                            }],
                        }),
                        primitive: wgpu::PrimitiveState {
                            front_face: wgpu::FrontFace::Ccw,
                            cull_mode: Some(wgpu::Face::Back),
                            // strip_index_format: Some(wgpu::IndexFormat::Uint16),
                            ..Default::default()
                        },
                        depth_stencil: Some(depth_stencil_state.clone()),
                        multisample: multisample_state.clone(),
                    }),
                }),
            )
        };
        let default_material = DefaultMaterial(InstancedMaterialRef::new(material_assets.add(
            InstancedMaterial::new(Material::StdMaterial {
                transparent: false,
                opaque_pipeline: opaque_pipeline.clone(),
                transparent_pipeline: transparent_pipeline.clone(),
            }),
        )));

        let main_pass = {
            MainRenderPass {
                opaque_pipeline,
                transparent_pipeline,
                //clear_color: wgpu::Color::BLACK,
                clear_color: wgpu::Color {
                    a: 1.,
                    r: 0.10,
                    g: 0.20,
                    b: 0.35,
                },
            }
        };
        commands.insert_resource(main_pass);
        commands.insert_resource(active_camera_resources);
        commands.insert_resource(active_light_resources);
        commands.insert_resource(depth_buffer);
        commands.insert_resource(msaa_resources);
        commands.insert_resource(instancing_resouces);
        commands.insert_resource(default_material);
    }

    #[allow(clippy::too_many_arguments, unused_parens)]
    pub fn draw(
        main_pass: Res<MainRenderPass>,
        mut active_render_context: NonSendMut<ActiveRenderContext>,
        materials: Res<AssetStorage<InstancedMaterial>>,
        meshes: Res<AssetStorage<InstancedMesh>>,
        pipelines: Res<AssetStorage<RenderPipeline>>,
        active_camera_resources: Res<ActiveCameraResources>,
        active_light_resources: Res<ActiveLightResources>,
        depth_buffer_resources: Res<DepthBufferResources>,
        instancing_resouces: Res<InstancingResources>,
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

            render_pass.push_debug_group("binding uniforms");
            render_pass.set_bind_group(0, &active_camera_resources.bind_group, &[]);
            render_pass.set_bind_group(1, &active_light_resources.bind_group, &[]);
            render_pass.pop_debug_group();

            render_pass.push_debug_group("drawing models");
            let mut draw_calls = 0;
            render_pass.set_vertex_buffer(1, instancing_resouces.instance_buffer.slice(..));
            for (_, i_material) in materials.iter() {
                match &i_material.material {
                    Material::StdMaterial {
                        opaque_pipeline, ..
                    } => {
                        render_pass.set_pipeline(&pipelines.get(opaque_pipeline).unwrap().pipeline);
                        for (mesh_id, instances_range) in i_material.mesh_id_to_range.iter() {
                            if let Some(i_mesh) = meshes.get_from_id(mesh_id) {
                                render_pass.insert_debug_marker(
                                    format!(
                                        "setting vertex buffer slot: {} mesh name: {:?}",
                                        0, i_mesh.mesh.name
                                    )
                                    .as_str(),
                                );
                                render_pass
                                    .set_vertex_buffer(0, i_mesh.mesh.vertex_buffer.slice(..));

                                if let Some(indices) = &i_mesh.mesh.indices {
                                    render_pass.set_index_buffer(
                                        indices.index_buffer.slice(..),
                                        wgpu::IndexFormat::Uint16,
                                    );

                                    render_pass.insert_debug_marker("Draw!");
                                    render_pass.draw_indexed(
                                        0..indices.index_count,
                                        0,
                                        instances_range.clone(),
                                    );
                                } else {
                                    render_pass.insert_debug_marker("Draw!");
                                    render_pass
                                        .draw(0..i_mesh.mesh.vertex_count, instances_range.clone());
                                }

                                draw_calls += 1;
                            } else {
                                tracing::error!(
                                    "this shouldn't happen: mesh registerd on material not found"
                                );
                            }
                        }
                    }
                    _ => {}
                }
            }
            deps::tracing::trace!("{} draw calls", draw_calls);
            render_pass.pop_debug_group();
            /* for (model) in models.iter().filter(|mesh| mesh.visible) {
                let mesh = opaque_meshs.get_from_id(&model.mesh_ref.mesh_id).unwrap();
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
                        instances::systems::update_instance_buffers.system(),
                    )
                    .add_system_to_stage(
                        RenderStage::Draw,
                        Self::draw.system().label(RendererPassSystemLabels::Draw),
                    )
            });

        app.add_resource(AssetStorage::<InstancedMesh>::new());
        app.add_resource(AssetStorage::<InstancedMaterial>::new());
        app.add_resource(AssetStorage::<RenderPipeline>::new());
    }
}
