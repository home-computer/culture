use deps::{
    bevy::ecs::{self as bevy_ecs, prelude::*},
    bytemuck,
    wgpu::{self, util::DeviceExt},
};
use std::{borrow::Cow, path::PathBuf};

use crate::{
    asset::{AssetId, AssetMaster, AssetStorage, PlaintextFile},
    math,
    transform::Transform,
    CoreStage, Plugin, StartupStage,
};

use super::{
    camera::{self, ActiveCameraResources, CamUniform, CameraProjection},
    instances::InstanceRaw,
    instances::{self, InstancedMesh},
    model::{ModelVertex, Vertex},
    ActiveRenderContext, RenderStage, SwapchainFormat,
};

#[derive(Debug, Hash, PartialEq, Eq, Clone, SystemLabel)]
pub enum RendererPassSystemLabels {
    SetupRenderPass,
}

pub struct MainRenderPass {
    main_pipeline: wgpu::RenderPipeline,
    pub clear_color: wgpu::Color,
}

mod render_pass_systems {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    pub fn setup_render_pass(
        mut commands: Commands,
        swap_chain_format: Res<SwapchainFormat>,
        gpu_device: Res<wgpu::Device>,
        asset_master: Res<AssetMaster>,
        mut shaders_assets: ResMut<AssetStorage<wgpu::ShaderModule>>,
    ) {
        let active_camera_resources = {
            let bind_group_layout =
                gpu_device.create_bind_group_layout(&CamUniform::BIND_GROUP_LAYOUT_DESC);
            let uniform_buffer = gpu_device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("CamUniform buffer"),
                contents: &bytemuck::bytes_of(
                    &CameraProjection::default()
                        .get_cam_uniform(&Transform::from_translation(-math::DVec3::Z)),
                ),
                usage: wgpu::BufferUsage::UNIFORM | wgpu::BufferUsage::COPY_DST,
            });
            let bind_group = gpu_device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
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

        let main_pass = {
            let shader_handle = {
                let shader_path = PathBuf::from("shaders/shader.wgsl");
                let shader_source: PlaintextFile =
                    asset_master.loader.load_asset(&shader_path).unwrap();

                shaders_assets.set_by_id(
                    AssetId::Path(Cow::Owned(shader_path)),
                    gpu_device.create_shader_module(&wgpu::ShaderModuleDescriptor {
                        label: None,
                        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(&shader_source.content[..])),
                        flags: wgpu::ShaderFlags::all(),
                    }),
                )
            };

            let shader = shaders_assets.get(&shader_handle).unwrap();
            let camera_layout = &active_camera_resources.bind_group_layout;

            MainRenderPass {
                main_pipeline: gpu_device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Main Pipeline"),
                    layout: Some(&gpu_device.create_pipeline_layout(
                        &wgpu::PipelineLayoutDescriptor {
                            label: Some("Default Render Pipeline Layout"),
                            bind_group_layouts: &[camera_layout],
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
                        targets: &[swap_chain_format.0.clone().into()],
                    }),
                    primitive: wgpu::PrimitiveState {
                        // cull_mode: Some(wgpu::Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                }),
                clear_color: wgpu::Color::BLACK,
            }
        };
        commands.insert_resource(main_pass);
        commands.insert_resource(active_camera_resources);
    }

    #[allow(clippy::too_many_arguments, unused_parens)]
    pub fn draw(
        main_pass: Res<MainRenderPass>,
        mut active_render_context: NonSendMut<ActiveRenderContext>,
        meshes: Res<AssetStorage<InstancedMesh>>,
        active_camera_resources: Res<ActiveCameraResources>,
        // models: Query<(&Model)>,
    ) {
        let swapchain_frame = active_render_context.swapchain_frame.take().unwrap();
        {
            let mut render_pass = active_render_context
                .cmd_encoder
                .as_mut()
                .unwrap()
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Main pass"),
                    color_attachments: &[wgpu::RenderPassColorAttachmentDescriptor {
                        attachment: &swapchain_frame.output.view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(main_pass.clear_color),
                            store: true,
                        },
                    }],
                    depth_stencil_attachment: None,
                });
            render_pass.push_debug_group("render data");
            render_pass.set_pipeline(&main_pass.main_pipeline);

            // bind uniforms
            render_pass.set_bind_group(0, &active_camera_resources.bind_group, &[]);

            render_pass.push_debug_group("binding uniforms");
            // draw models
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
                render_pass.insert_debug_marker("Draw!");
                render_pass.draw(0..mesh.mesh.vertex_count, 0..mesh.instance_count as u32);
                draw_calls += 1;
            }
            deps::tracing::trace!("{} draw calls", draw_calls);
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

pub struct MainRenderPassPlugin;

impl Plugin for MainRenderPassPlugin {
    fn build(&self, world: &mut World, schedule: &mut Schedule) {
        schedule
            .stage(CoreStage::Startup, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(
                    StartupStage::Startup,
                    render_pass_systems::setup_render_pass
                        .system()
                        .label(RendererPassSystemLabels::SetupRenderPass),
                )
            })
            .stage(RenderStage::Draw, |schedule: &mut Schedule| {
                schedule
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        camera::systems::update_cam_uniform_buffer.system(),
                    )
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        instances::systems::update_instance_buffers.system(),
                    )
                    .add_system_to_stage(RenderStage::Draw, render_pass_systems::draw.system())
            });

        world.insert_resource(AssetStorage::<wgpu::ShaderModule>::new());
        world.insert_resource(AssetStorage::<wgpu::BindGroupLayout>::new());
        world.insert_resource(AssetStorage::<wgpu::RenderPipeline>::new());
        world.insert_resource(AssetStorage::<InstancedMesh>::new());
        world.insert_resource(AssetStorage::<wgpu::RenderPipeline>::new());
        world.insert_resource(AssetStorage::<wgpu::BindGroup>::new());
        world.insert_resource(AssetStorage::<wgpu::Buffer>::new());
    }
}
