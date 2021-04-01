use deps::{
    bevy::ecs::{self as bevy_ecs, prelude::*},
    bytemuck,
    tracing::info,
    wgpu::{self, util::DeviceExt},
};
use std::{borrow::Cow, ops::Deref, path::PathBuf};

use crate::{
    asset::AssetHandle,
    asset::{AssetId, AssetStorage},
    model::{ModelVertex, Vertex},
    renderer::SwapchainFormat,
    AssetMaster, CoreStage, PlaintextFile, Plugin, StartupStage,
};

use super::{camera::*, model::*, ActiveRenderContext, RenderStage, RendererSystemLabels};

use crate::math;

pub struct MainRenderPass {
    pipelines: Pipelines,
    layouts: BindGroupLayouts,
    clear_color: wgpu::Color,
}

struct Pipelines {
    main: AssetHandle<wgpu::RenderPipeline>,
}

struct BindGroupLayouts {
    camera: AssetHandle<wgpu::BindGroupLayout>,
}

pub struct ActiveCamera(pub Entity);

impl Deref for ActiveCamera {
    type Target = Entity;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, SystemLabel)]
pub enum RendererPassSystemLabels {
    SetupRenderPass,
}

mod render_pass_systems {
    use super::*;

    pub fn setup(
        mut commands: Commands,
        swap_chain_format: Res<SwapchainFormat>,
        gpu_device: Res<wgpu::Device>,
        asset_master: Res<AssetMaster>,
        mut shaders: ResMut<AssetStorage<wgpu::ShaderModule>>,
        mut bind_group_layouts: ResMut<AssetStorage<wgpu::BindGroupLayout>>,
        mut pipelines: ResMut<AssetStorage<wgpu::RenderPipeline>>,
    ) {
        let layouts = {
            let camera_bind_group_layout = bind_group_layouts
                .add(gpu_device.create_bind_group_layout(&CamUniform::BIND_GROUP_LAYOUT_DESC));

            BindGroupLayouts {
                camera: camera_bind_group_layout,
            }
        };

        let shader_handle = {
            let shader_path = PathBuf::from("shaders/shader.wgsl");
            let shader_source: PlaintextFile =
                asset_master.loader.load_asset(&shader_path).unwrap();

            shaders.set_by_id(
                AssetId::Path(Cow::Owned(shader_path)),
                gpu_device.create_shader_module(&wgpu::ShaderModuleDescriptor {
                    label: None,
                    source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(&shader_source.content[..])),
                    flags: wgpu::ShaderFlags::all(),
                }),
            )
        };

        let pipelines = {
            let shader = shaders.get(&shader_handle).unwrap();
            let camera_layout = bind_group_layouts.get(&layouts.camera).unwrap();
            Pipelines {
                main: pipelines.add(gpu_device.create_render_pipeline(
                    &wgpu::RenderPipelineDescriptor {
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
                            buffers: &[ModelVertex::desc()],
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
                    },
                )),
            }
        };

        commands.insert_resource(MainRenderPass {
            pipelines,
            layouts,
            clear_color: wgpu::Color::BLACK,
        });
    }

    pub fn add_stuff_to_draw(
        mut commands: Commands,
        main_pass: Res<MainRenderPass>,
        gpu_device: Res<wgpu::Device>,
        bind_group_layouts: Res<AssetStorage<wgpu::BindGroupLayout>>,
        mut bind_groups: ResMut<AssetStorage<wgpu::BindGroup>>,
        mut buffers: ResMut<AssetStorage<wgpu::Buffer>>,
        mut meshes: ResMut<AssetStorage<Mesh>>,
    ) {
        info!("add_stuff_to_draw is running");
        let mesh = meshes.add(Mesh {
            label: "triangle".into(),
            vertex_buffer: gpu_device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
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
                usage: wgpu::BufferUsage::VERTEX,
            }),
            vertex_count: 3,
        });
        commands.spawn().insert(Model {
            visible: true,
            mesh: MeshRef(mesh),
        });

        // setup the camera

        let camera = Camera {
            look_at: math::DVec3::ZERO,
            translation: math::DVec3::Z * 5.,
            up: math::DVec3::Y,
            /* projection: Projection::Ortho {
                far: 10.,
                near: 0.,
                bottom: -1.,
                top: 1.,
                left: -1.,
                right: 1.,
            }, */
            projection: Projection::Perspective {
                far: 10.,
                near: 0.,
                aspect_ratio: 1.,
                vertical_fov_radians: 40. * (1.0 / math::DEGREE_TO_RADIAN_RATIO as f32),
            },
        };

        let camera_layout = bind_group_layouts.get(&main_pass.layouts.camera).unwrap();

        let camera = commands
            .spawn_bundle(CameraBundle::new(
                camera,
                gpu_device,
                &mut buffers,
                &mut bind_groups,
                camera_layout,
            ))
            .id();
        commands.insert_resource(ActiveCamera(camera));
    }

    pub fn update_cam_uniform_buffers(
        cameras: Query<(&Camera, &AssetHandle<wgpu::Buffer>)>,
        buffers: ResMut<AssetStorage<wgpu::Buffer>>,
        cmd_queue: Res<wgpu::Queue>,
    ) {
        for (camera, buffer) in cameras.iter() {
            let buffer = buffers.get(buffer).unwrap();
            cmd_queue.write_buffer(buffer, 0, bytemuck::bytes_of(&camera.get_cam_uniform()));
        }
    }

    #[allow(clippy::too_many_arguments, unused_parens)]
    pub fn draw(
        main_pass: Res<MainRenderPass>,
        mut active_render_context: NonSendMut<ActiveRenderContext>,
        pipelines: Res<AssetStorage<wgpu::RenderPipeline>>,
        bind_groups: Res<AssetStorage<wgpu::BindGroup>>,
        models: Query<&Model>,
        meshes: Res<AssetStorage<Mesh>>,
        active_camera: Res<ActiveCamera>,
        cameras: Query<&AssetHandle<wgpu::BindGroup>, With<Camera>>,
    ) {
        info!("draw is running");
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
            render_pass.set_pipeline(pipelines.get(&main_pass.pipelines.main).unwrap());

            // bind uniforms
            let cam_bind_group = bind_groups
                .get(
                    cameras
                        .get(active_camera.0)
                        .expect("active camera not in world"),
                )
                .unwrap();

            render_pass.set_bind_group(0, cam_bind_group, &[]);

            // draw models
            for (model) in models.iter().filter(|mesh| mesh.visible) {
                let mesh = meshes.get(&model.mesh.0).unwrap();
                render_pass.insert_debug_marker(
                    format!(
                        "setting vertex buffer slot: {} mesh name: {:?}",
                        0, mesh.label
                    )
                    .as_str(),
                );
                render_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                render_pass.insert_debug_marker("Draw!");
                render_pass.draw(0..mesh.vertex_count, 0..1);
            }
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
                schedule
                    .add_system_to_stage(
                        StartupStage::Startup,
                        render_pass_systems::setup
                            .system()
                            .label(RendererPassSystemLabels::SetupRenderPass)
                            .after(RendererSystemLabels::SetupWgpu),
                    )
                    .add_system_to_stage(
                        StartupStage::PostStartup,
                        render_pass_systems::add_stuff_to_draw.system(),
                    )
            })
            .stage(RenderStage::Draw, |schedule: &mut Schedule| {
                schedule
                    .add_system_to_stage(RenderStage::Draw, render_pass_systems::draw.system())
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        render_pass_systems::update_cam_uniform_buffers.system(),
                    )
            });

        world.insert_resource(AssetStorage::<wgpu::ShaderModule>::new());
        world.insert_resource(AssetStorage::<wgpu::BindGroupLayout>::new());
        world.insert_resource(AssetStorage::<wgpu::RenderPipeline>::new());
        world.insert_resource(AssetStorage::<Mesh>::new());
        world.insert_resource(AssetStorage::<wgpu::RenderPipeline>::new());
        world.insert_resource(AssetStorage::<wgpu::BindGroup>::new());
        world.insert_resource(AssetStorage::<wgpu::Buffer>::new());
    }
}

/*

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

fn draw(
    renderer: &RendererPlugin,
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
 */
/*
impl MainRenderPass {

}

impl RenderPass for MainRenderPass {

}
 */
