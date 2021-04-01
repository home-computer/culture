#![allow(incomplete_features)]
#![feature(specialization)]
#![feature(alloc_layout_extra)]

#[cfg(feature = "dylink")]
#[allow(unused_imports)]
#[allow(clippy::single_component_path_imports)]
use dylink;
use renderer::camera::Camera;

// pub use deps::bytemuck::{Pod, Zeroable};

use crate::asset::*;
use crate::renderer::{render_pass::*, *};

use core::f64;
use deps::{
    anyhow,
    bevy::ecs::{
        self as bevy_ecs,
        prelude::*,
        schedule::{ReportExecutionOrderAmbiguities, RunOnce, SystemDescriptor},
    },
    parking_lot::RwLock,
    smartstring::alias::String,
    tracing::{
        info, subscriber::set_global_default as set_global_default_tracing_subscriber, trace, Level,
    },
    tracing_subscriber::FmtSubscriber,
    winit::{window::WindowId, *},
};
use std::{sync::Arc, time::Instant};

pub mod asset;
// pub mod ecs;
pub mod math;
pub mod renderer;

fn main() -> anyhow::Result<()> {
    // a builder for `FmtSubscriber`.
    let subscriber = FmtSubscriber::builder()
        // all spans/events with a level higher than TRACE (e.g, debug, info, warn, etc.)
        // will be written to stdout.
        .with_max_level(Level::INFO)
        // completes the builder.
        .finish();

    set_global_default_tracing_subscriber(subscriber)
        .expect("setting default tracing subscriber failed");

    #[cfg(feature = "dylink")]
    info!("dylink enabled");

    AppBevy::new()
        .with_plugin(AssetsPlugin)
        .with_plugin(RendererPlugin)
        .with_plugin(MainRenderPassPlugin)
        .with_system(rotate_camera_system.system())
        .run();
}
fn rotate_camera_system(
    mut cameras: Query<&mut Camera>,
    active_camera: Res<ActiveCamera>,
    delta_t: Res<FrameTime>,
) {
    let mut camera = cameras
        .get_mut(active_camera.0)
        .expect("active camera not in world");
    camera.translation =
        (math::DMat3::from_rotation_y((45. * (1. / math::DEGREE_TO_RADIAN_RATIO)) * delta_t.0))
            * camera.translation;
}

pub type RwArc<T> = Arc<RwLock<T>>;

#[derive(StageLabel, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum CoreStage {
    PreUpdate,
    Update,
    FixedUpdate,
    PostUpdate,
    Startup,
    Exit,
}

#[derive(StageLabel, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum StartupStage {
    PreStartup,
    Startup,
    PostStartup,
}

pub trait Plugin {
    fn build(&self, world: &mut World, schedule: &mut Schedule);
    fn name(&self) -> String {
        std::any::type_name::<Self>().into()
    }
}

struct FrameTime(f64);

struct AppBevy {
    world: World,
    schedule: Schedule,
    // put it behind an Option so we can [`take`] it later to satify the borrow checker
    event_loop: Option<event_loop::EventLoop<()>>,
    last_render_time: Instant,
}

impl AppBevy {
    pub fn new() -> Self {
        let mut world = World::new();
        let schedule = Schedule::default()
            .with_stage(
                CoreStage::Startup,
                Schedule::default()
                    .with_run_criteria(RunOnce::default())
                    .with_stage(StartupStage::Startup, SystemStage::parallel())
                    .with_stage_before(
                        StartupStage::Startup,
                        StartupStage::PreStartup,
                        SystemStage::parallel(),
                    )
                    .with_stage_after(
                        StartupStage::Startup,
                        StartupStage::PostStartup,
                        SystemStage::parallel(),
                    ),
            )
            .with_stage(CoreStage::Update, SystemStage::parallel())
            .with_stage_before(
                CoreStage::Update,
                CoreStage::PreUpdate,
                SystemStage::parallel(),
            )
            .with_stage_after(
                CoreStage::Update,
                CoreStage::PostUpdate,
                SystemStage::parallel(),
            );

        let event_loop = event_loop::EventLoop::new();
        let window = window::WindowBuilder::new().build(&event_loop).unwrap();
        world.insert_resource(window.id());
        world.insert_resource(window);
        world.insert_resource(ReportExecutionOrderAmbiguities);

        Self {
            world,
            schedule,
            event_loop: Some(event_loop),
            last_render_time: Instant::now(),
        }
    }

    pub fn with_plugin(mut self, plugin: impl Plugin) -> Self {
        plugin.build(&mut self.world, &mut self.schedule);
        self
    }

    pub fn with_system(mut self, system: impl Into<SystemDescriptor>) -> Self {
        /*    self.schedule
        .stage(CoreStage::Startup, |schedule: &mut Schedule| {
            schedule.add_system_to_stage(StartupStage::Startup, system)
        }); */
        self.schedule.add_system_to_stage(CoreStage::Update, system);
        self
    }

    fn update(&mut self) {
        let now = std::time::Instant::now();
        let delta_t = now - self.last_render_time;
        self.last_render_time = now;

        let delta_t = delta_t.as_secs_f64();

        self.world.insert_resource(FrameTime(delta_t));
        self.schedule.run(&mut self.world);
    }

    pub fn run(mut self) -> ! {
        // thread::spawn(|| {});
        // loop {}
        use event::*;
        let winint_event_loop = self.event_loop.take().unwrap();
        self.last_render_time = std::time::Instant::now();
        winint_event_loop.run(move |event, _, control_flow| {
            trace!("winit event: {:?}", event);
            match event {
                Event::WindowEvent { window_id, event } => {
                    if window_id == *self.world.get_resource::<WindowId>().unwrap() {
                        match event {
                            WindowEvent::CloseRequested => {
                                *control_flow = event_loop::ControlFlow::Exit
                            }
                            WindowEvent::KeyboardInput { input, .. } => match input {
                                KeyboardInput {
                                    state: ElementState::Pressed,
                                    virtual_keycode: Some(VirtualKeyCode::Escape),
                                    ..
                                } => *control_flow = event_loop::ControlFlow::Exit,
                                KeyboardInput {
                                    state: ElementState::Pressed,
                                    virtual_keycode: Some(VirtualKeyCode::Q),
                                    ..
                                } => *control_flow = event_loop::ControlFlow::Exit,
                                _ => {}
                            },
                            WindowEvent::Resized(_size) => { /* todo!() */ }
                            _ => {}
                        }
                    }
                }
                Event::MainEventsCleared => {
                    self.update();
                    /* match self.renderer.draw(&mut self.render_pass_bundles[..]) {
                        Ok(_) => {}
                        // Recreate the swap_chain if lost
                        Err(wgpu::SwapChainError::Lost) => {
                            self.renderer.resize_window(self.window.inner_size())
                        }
                        // The system is out of memory, we should probably quit
                        Err(wgpu::SwapChainError::OutOfMemory) => {
                            *control_flow = event_loop::ControlFlow::Exit
                        }
                        // All other errors (Outdated, Timeout) should be resolved by the next frame
                        Err(e) => eprintln!("{:?}", e),
                    } */
                }
                _ => {}
            }
        })
    }
}
