use std::ops::Deref;

use deps::{
    anyhow::Error,
    bevy::ecs::{
        self as bevy_ecs,
        prelude::{IntoSystem, *},
        schedule::{ShouldRun, StageLabel},
    },
    futures::executor::block_on,
    tracing::{error, trace_span},
    wgpu,
    winit::window::Window,
};

use crate::{math, Plugin, StartupStage};

use crate::CoreStage;

pub mod camera;
pub mod instances;
pub mod model;
pub mod render_pass;

#[derive(Default)]
pub struct ActiveRenderContext {
    cmd_encoder: Option<wgpu::CommandEncoder>,
    swapchain_frame: Option<wgpu::SwapChainFrame>,
}

pub struct SwapchainFormat(wgpu::TextureFormat);

#[derive(Debug, Hash, PartialEq, Eq, Clone, SystemLabel)]
pub enum RendererSystemLabels {
    SetupWgpu,
    SubmitEncoder,
}

pub struct DrawingSurfaceSize(pub math::UVec2);
impl Deref for DrawingSurfaceSize {
    type Target = math::UVec2;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

mod renderer_systems {
    use super::*;

    pub fn setup_wgpu(mut commands: Commands, window: Res<Window>) {
        block_on(async {
            let surface_size = {
                let window_size = window.inner_size();
                math::uvec2(window_size.width, window_size.height)
            };
            // -- setup devices

            // The instance is a handle to our GPU
            // BackendBit::PRIMARY => Vulkan + Metal + DX12 + Browser WebGPU
            let wgpu_instance = wgpu::Instance::new(wgpu::BackendBit::PRIMARY);
            let drawing_surface = unsafe { wgpu_instance.create_surface(window.deref()) };
            let wgpu_adapter = wgpu_instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::default(),
                    compatible_surface: Some(&drawing_surface),
                })
                .await
                .ok_or_else(|| Error::msg("unable to request adapter"))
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

            let swapchain_format = wgpu_adapter
                .get_swap_chain_preferred_format(&drawing_surface)
                .expect("unable to get preferred swapchain format");

            let swap_chain_desc = wgpu::SwapChainDescriptor {
                usage: wgpu::TextureUsage::RENDER_ATTACHMENT,
                format: swapchain_format,
                width: surface_size.x,
                height: surface_size.y,
                present_mode: wgpu::PresentMode::Fifo,
            };

            let swap_chain = gpu_device.create_swap_chain(&drawing_surface, &swap_chain_desc);
            commands.insert_resource(wgpu_instance);
            commands.insert_resource(swap_chain_desc);
            commands.insert_resource(swap_chain);
            commands.insert_resource(drawing_surface);
            commands.insert_resource(wgpu_adapter);
            commands.insert_resource(gpu_device);
            commands.insert_resource(cmd_queue);
            commands.insert_resource(DrawingSurfaceSize(surface_size));
            commands.insert_resource(SwapchainFormat(swapchain_format))
        });
    }

    pub fn setup_encoder(
        mut commands: Commands,
        mut active_context: NonSendMut<ActiveRenderContext>,
        mut swap_chain_desc: ResMut<wgpu::SwapChainDescriptor>,
        gpu_device: Res<wgpu::Device>,
        drawing_surface: Res<wgpu::Surface>,
        swap_chain: Res<wgpu::SwapChain>,
        surface_size: Res<DrawingSurfaceSize>,
    ) -> ShouldRun {
        match swap_chain.get_current_frame() {
            Ok(frame) => {
                active_context.swapchain_frame.replace(frame);
                active_context.cmd_encoder.replace(
                    gpu_device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None }),
                );
                ShouldRun::Yes
            }
            // Recreate the swap_chain if lost or outdated
            Err(wgpu::SwapChainError::Lost) | Err(wgpu::SwapChainError::Outdated) => {
                swap_chain_desc.width = surface_size.x;
                swap_chain_desc.height = surface_size.y;
                commands.insert_resource(
                    gpu_device.create_swap_chain(&drawing_surface, &swap_chain_desc),
                );
                ShouldRun::No
            }
            // The system is out of memory, we should probably quit
            Err(wgpu::SwapChainError::OutOfMemory) => {
                panic!("out of memory: unable to allocate new frame")
            }
            Err(wgpu::SwapChainError::Timeout) => {
                error!("timeout trying to get current frame's from swap chain");
                ShouldRun::No
            }
        }
    }

    pub fn submit_encoder(
        // mut commands: Commands,
        cmd_queue: Res<wgpu::Queue>,
        mut active_cmd_encoder: NonSendMut<ActiveRenderContext>,
    ) {
        let _span = trace_span!("submitting encoder").entered();
        if let Some(cmd_encoder) = active_cmd_encoder.cmd_encoder.take() {
            cmd_queue.submit(Some(cmd_encoder.finish()))
        }
        // take frame and drop it
        if let Some(_frame) = active_cmd_encoder.swapchain_frame.take() {}
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, StageLabel)]
pub enum RenderStage {
    PreDraw,
    Draw,
    PostDraw,
}

pub struct RendererPlugin;

impl Plugin for RendererPlugin {
    fn build(&self, world: &mut World, schedule: &mut Schedule) {
        schedule.add_stage_after(
            CoreStage::PostUpdate,
            RenderStage::Draw,
            Schedule::default()
                .with_run_criteria(renderer_systems::setup_encoder.system())
                .with_stage(RenderStage::PreDraw, SystemStage::parallel())
                .with_stage(RenderStage::Draw, SystemStage::parallel())
                .with_stage_after(
                    RenderStage::Draw,
                    RenderStage::PostDraw,
                    SystemStage::parallel(),
                ),
        );
        schedule.stage(CoreStage::Startup, |schedule: &mut Schedule| {
            schedule.add_system_to_stage(
                StartupStage::PreStartup,
                renderer_systems::setup_wgpu
                    .system()
                    .label(RendererSystemLabels::SetupWgpu),
            )
        });
        schedule.stage(RenderStage::Draw, |schedule: &mut Schedule| {
            schedule.add_system_to_stage(
                RenderStage::PostDraw,
                renderer_systems::submit_encoder
                    .system()
                    .label(RendererSystemLabels::SubmitEncoder),
            )
        });
        world.insert_non_send(ActiveRenderContext::default());

        /*.add_system_to_stage(
            CoreStage::Update,
            IntoSystem::system(resize_event_handler as FunctionSystem<_, _, _, _, _>),
        ); */
        // .add_event::<ResizeEvent>()
    }
}

/*
pub struct ResizeEvent(pub [u32; 2]);

fn resize_event_handler(
    mut commands: Commands,
    events: EventReader<ResizeEvent>,
    swap_chain_desc: Res<wgpu::SwapChainDescriptor>,
    // swap_chain: ResMut<wgpu::SwapChain>,
    gpu_device: Res<wgpu::Device>,
    drawing_surface: Res<wgpu::Surface>,
) {
    let surface_size: math::UVec2;
    // self.surface_size = surface_size;
    for event in events.iter() {
        surface_size = event.0.into();
    }
    swap_chain_desc.width = surface_size.x;
    swap_chain_desc.height = surface_size.y;
    // commands.remove_resource(swap_chain);
    commands.insert_resource(gpu_device.create_swap_chain(&drawing_surface, &swap_chain_desc));
} */
