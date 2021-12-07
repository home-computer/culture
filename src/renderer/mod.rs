use deps::*;

use anyhow::Error;
use bevy::ecs::{
    self as bevy_ecs,
    prelude::{IntoSystem, *},
    schedule::{ShouldRun, StageLabel},
};
use futures_lite::future::block_on;
use tracing::{error, trace_span};

use std::ops::{Deref, DerefMut};

use crate::{asset::AssetStorage, math, AppBevy, Plugin};

use crate::{CoreStage, WinitWindow};

use self::{
    camera::{ActiveCamera, CameraProjection},
    texture::DepthBufferResources,
};

pub mod camera;
pub mod egui;
pub mod instances;
pub mod light;
pub mod material;
pub mod mesh;
pub mod msaa;
pub mod render_pass;
pub mod texture;
pub mod wboit;

#[derive(Default)]
pub struct ActiveRenderContext {
    cmd_encoder: Option<wgpu::CommandEncoder>,
    current_frame: Option<wgpu::SurfaceTexture>,
    current_frame_view: Option<wgpu::TextureView>,
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, SystemLabel)]
pub enum RendererSystemLabels {
    SetupWgpu,
    SubmitEncoder,
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, StageLabel)]
pub enum RenderStage {
    PreDraw,
    Draw,
    PostDraw,
    ResizeEvent,
}

pub struct RendererPlugin;

impl Plugin for RendererPlugin {
    fn build(&self, app: &mut AppBevy) {
        app.add_startup_system(
            crate::StartupStage::SetupScaffolding,
            Self::setup_wgpu
                .system()
                .label(RendererSystemLabels::SetupWgpu),
        );
        app.schedule.add_stage_after(
            CoreStage::PostUpdate,
            RenderStage::Draw,
            Schedule::default()
                .with_run_criteria(Self::setup_encoder.system())
                .with_stage(RenderStage::PreDraw, SystemStage::parallel())
                .with_stage(RenderStage::Draw, SystemStage::parallel())
                .with_stage_after(
                    RenderStage::Draw,
                    RenderStage::PostDraw,
                    SystemStage::parallel(),
                ),
        );
        app.schedule
            .stage(RenderStage::Draw, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(
                    RenderStage::PostDraw,
                    Self::submit_encoder
                        .system()
                        .label(RendererSystemLabels::SubmitEncoder),
                )
            });
        app.world.insert_non_send(ActiveRenderContext::default());
        app.add_resource(AssetStorage::<wgpu::ShaderModule>::new())
            .add_resource(AssetStorage::<wgpu::BindGroupLayout>::new())
            .add_resource(AssetStorage::<wgpu::RenderPipeline>::new())
            .add_resource(AssetStorage::<wgpu::RenderPipeline>::new())
            .add_resource(AssetStorage::<wgpu::BindGroup>::new())
            .add_resource(AssetStorage::<wgpu::Buffer>::new())
            .add_event::<SurfaceResizeEvent>()
            .add_system(resize_event_handler.system());
    }
}

impl RendererPlugin {
    fn setup_wgpu(mut commands: Commands, window: Res<WinitWindow>) {
        block_on(async {
            let surface_size = {
                let window_size = window.0.inner_size();
                math::uvec2(window_size.width, window_size.height)
            };
            // -- setup devices

            // The instance is a handle to our GPU
            // BackendBit::PRIMARY => Vulkan + Metal + DX12 + Browser WebGPU
            let wgpu_instance = wgpu::Instance::new(wgpu::Backends::PRIMARY);
            let drawing_surface = unsafe { wgpu_instance.create_surface(&window.0) };
            let wgpu_adapter = wgpu_instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::default(),
                    compatible_surface: Some(&drawing_surface),
                    ..Default::default()
                })
                .await
                .ok_or_else(|| Error::msg("unable to request adapter"))
                .unwrap();

            let (gpu_device, cmd_queue) = wgpu_adapter
                .request_device(
                    &wgpu::DeviceDescriptor {
                        features: wgpu::Features::empty(),
                        limits: wgpu::Limits::downlevel_defaults()
                            .using_resolution(wgpu_adapter.limits()),
                        // limits: wgpu::Limits::default(),
                        // shader_validation: true,
                        label: Some("Screen"),
                    },
                    None, // Trace path
                )
                .await
                .unwrap();

            let swapchain_format = drawing_surface
                .get_preferred_format(&wgpu_adapter)
                .expect("unable to get preferred swapchain format");

            let surface_config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: swapchain_format,
                //format: wgpu::TextureFormat::Bgra8UnormSrgb,
                width: surface_size.x,
                height: surface_size.y,
                present_mode: wgpu::PresentMode::Fifo,
            };

            drawing_surface.configure(&gpu_device, &surface_config);

            commands.insert_resource(wgpu_instance);
            commands.insert_resource(surface_config);
            commands.insert_resource(drawing_surface);
            commands.insert_resource(wgpu_adapter);
            commands.insert_resource(gpu_device);
            commands.insert_resource(cmd_queue);
        });
    }

    fn setup_encoder(
        mut active_context: NonSendMut<ActiveRenderContext>,
        gpu_device: Res<wgpu::Device>,
        surface: Res<wgpu::Surface>,
        surface_size: Res<DrawingSurfaceSize>,
        mut resize_events: EventWriter<SurfaceResizeEvent>,
    ) -> ShouldRun {
        /*{
            // band-aid over https://github.com/gfx-rs/wgpu/issues/2038
            let view = active_context.current_frame_view.take();
            let encoder = active_context.cmd_encoder.take();
            if let Some(frame) = active_context.current_frame.take() {
                if !frame.presented{
                    let view = view.unwrap();
                    let encoder = encoder.unwrap();
                }
            }
        }*/
        match surface.get_current_texture() {
            Ok(surface_texture) => {
                let frame_view =
                    surface_texture
                        .texture
                        .create_view(&wgpu::TextureViewDescriptor {
                            ..Default::default()
                        });
                active_context.current_frame.replace(surface_texture);
                active_context.current_frame_view.replace(frame_view);
                active_context.cmd_encoder.replace(
                    gpu_device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None }),
                );
                ShouldRun::Yes
            }
            // Recreate the swap_chain if lost or outdated
            Err(wgpu::SurfaceError::Outdated) => {
                // assumes resize event has been emitted elsewhere
                deps::tracing::trace!("swap chain outdated, waiting till next frame");
                ShouldRun::No
            }
            Err(wgpu::SurfaceError::Lost) => {
                deps::tracing::trace!("swap chain lost, emitting resize event");
                resize_events.send(SurfaceResizeEvent(surface_size.size));
                ShouldRun::No
            }
            // The system is out of memory, we should probably quit
            Err(wgpu::SurfaceError::OutOfMemory) => {
                panic!("out of memory: unable to allocate new frame")
            }
            Err(wgpu::SurfaceError::Timeout) => {
                error!("timeout trying to get current frame's from swap chain");
                ShouldRun::No
            }
        }
    }

    fn submit_encoder(
        // mut commands: Commands,
        cmd_queue: Res<wgpu::Queue>,
        mut active_cmd_encoder: NonSendMut<ActiveRenderContext>,
    ) {
        let _span = trace_span!("submitting encoder").entered();
        if let Some(cmd_encoder) = active_cmd_encoder.cmd_encoder.take() {
            cmd_queue.submit(Some(cmd_encoder.finish()))
        }
        // take frame and drop it
        if let Some(frame) = active_cmd_encoder.current_frame.take() {
            frame.present();
        }
    }
}

#[derive(Component)]
pub struct DrawingSurfaceSize {
    pub size: math::UVec2,
    /// HiDPI scale factor.
    pub scale_factor: f64,
}

impl DrawingSurfaceSize {
    pub fn logical_size(&self) -> math::UVec2 {
        (self.size.as_f64() / self.scale_factor).as_u32()
    }
}

#[derive(Component)]
pub struct SurfaceResizeEvent(pub math::UVec2);

impl Deref for SurfaceResizeEvent {
    type Target = math::UVec2;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

// FIXME: make this modular
#[allow(clippy::too_many_arguments)]
fn resize_event_handler(
    mut resize_events: EventReader<SurfaceResizeEvent>,
    mut surface_config: ResMut<wgpu::SurfaceConfiguration>,
    gpu_device: Res<wgpu::Device>,
    cmd_queue: Res<wgpu::Queue>,
    drawing_surface: Res<wgpu::Surface>,
    mut surface_size_res: ResMut<DrawingSurfaceSize>,
    // main render pass stuff
    mut cameras: Query<&mut CameraProjection>,
    active_camera: Option<Res<ActiveCamera>>,
    mut depth_buffer_resources: ResMut<DepthBufferResources>,
    msaa_settings: Option<Res<msaa::MSAASettings>>,
    mut msaa_resources: ResMut<msaa::MSAAResources>,
    mut wboit_resoruces: ResMut<wboit::WboitResources>,
    egui_resources: ResMut<egui::EguiRenderPassResources>,
) {
    if let Some(SurfaceResizeEvent(surface_size)) = resize_events.iter().last() {
        //  if let Some(SurfaceResizeEvent(surface_size)) = surface_size {

        surface_config.width = surface_size.x;
        surface_config.height = surface_size.y;
        surface_size_res.size = *surface_size;
        drawing_surface.configure(&gpu_device, &surface_config);

        // - - - main render pass stuff
        let mut projection = cameras
            .get_mut(active_camera.expect("no active camera found").0)
            .unwrap();
        match projection.deref_mut() {
            CameraProjection::Ortho { .. } => {}
            CameraProjection::Perspective { aspect_ratio, .. } => {
                *aspect_ratio = surface_size.x as f64 / surface_size.y as f64;
            }
        }

        let msaa_settings = msaa_settings.map(|s| *s).unwrap_or_default();
        if msaa_settings.is_multisampled() {
            msaa_resources
                .frame_buffer
                .replace(msaa::MSAAFramebuffer::new(
                    msaa_settings.sample_count,
                    &gpu_device,
                    &surface_config,
                ));
        }
        depth_buffer_resources.texture = DepthBufferResources::create_texture(
            &gpu_device,
            &surface_config,
            msaa_settings.sample_count,
        );
        *wboit_resoruces = wboit::WboitResources::new(&msaa_settings, &gpu_device, &surface_config);
        cmd_queue.write_buffer(
            &egui_resources.uniform_buffer.buffer,
            0,
            bytemuck::cast_slice(&[egui::EguiUniforms {
                screen_size: [0.0, 0.0].into(),
            }]),
        );
    }
}
