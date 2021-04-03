#![allow(incomplete_features)]
#![feature(specialization)]
#![feature(alloc_layout_extra)]

#[cfg(feature = "dylink")]
#[allow(unused_imports)]
#[allow(clippy::single_component_path_imports)]
use dylink;

use deps::{
    anyhow,
    bevy::ecs::{
        self as bevy_ecs,
        component::Component,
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

use core::f64;
use std::{sync::Arc, time::Instant};

use asset::AssetsPlugin;
use event::Events;
use renderer::{
    camera::{ActiveCamera, CameraBundle, CameraProjection},
    model::{AddMeshes, Model, ModelVertex},
    render_pass::MainRenderPassPlugin,
    RendererPlugin, SurfaceResizeEvent,
};
use transform::Transform;

pub mod asset;
// pub mod ecs;
pub mod event;
pub mod math;
pub mod renderer;
pub mod transform;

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
        .with_late_startup_system(add_shit_to_draw.system())
        .with_system(rotate_camera_system.system())
        .with_system(rotate_triangles_system.system())
        .run();
}

fn add_shit_to_draw(mut commands: Commands, mut meshes: AddMeshes) {
    let triangle_mesh = meshes.add_mesh(
        "triangles",
        &[
            ModelVertex {
                position: [0., 1., 0.].into(),
            },
            ModelVertex {
                position: [-1., -1., 0.].into(),
            },
            ModelVertex {
                position: [1., -1., 0.].into(),
            },
        ][..],
    );
    commands.spawn_batch(
        (-50..50)
            .into_iter()
            .filter(|n| n % 5 == 0)
            .flat_map(move |row| {
                let mesh_ref = triangle_mesh.clone();
                (-25..25)
                    .into_iter()
                    .filter(|n| n % 5 == 0)
                    .flat_map(move |column| {
                        let mesh_ref = mesh_ref.clone();
                        (-50..50)
                            .into_iter()
                            .filter(|n| n % 5 == 0)
                            .map(move |depth| {
                                (
                                    Transform {
                                        scaling: math::DVec3::ONE,
                                        translation: [row as f64, column as f64, depth as f64]
                                            .into(),
                                        ..Default::default()
                                    },
                                    Model {
                                        visible: true,
                                        mesh_ref: mesh_ref.clone(),
                                    },
                                )
                            })
                    })
            }),
    );

    let camera = commands
        .spawn_bundle(CameraBundle {
            transform: Transform {
                // translation: [0., 0., 0.].into(),
                // rotation: math::DQuat::from_rotation_y(std::f64::consts::PI),
                ..Default::default()
            },
            projection: CameraProjection::Perspective {
                far: 100.,
                near: 0.,
                aspect_ratio: 1.,
                vertical_fov_radians: 40. * (1.0 / math::DEGREE_TO_RADIAN_RATIO as f32),
            },
        })
        .id();
    commands.insert_resource(ActiveCamera(camera));
}

fn rotate_camera_system(
    mut cameras: Query<&mut Transform, With<CameraProjection>>,
    active_camera: Res<ActiveCamera>,
    delta_t: Res<FrameTime>,
) {
    let mut camera_xform = cameras
        .get_mut(active_camera.0)
        .expect("active camera not in world");
    let rotator =
        math::DQuat::from_rotation_y((10. * (1. / math::DEGREE_TO_RADIAN_RATIO)) * delta_t.0);
    // camera_xform.translation = rotator * camera_xform.translation;
    camera_xform.rotation *= rotator;
}

fn rotate_triangles_system(
    triangle_xforms: Query<&mut Transform, With<Model>>,
    delta_t: Res<FrameTime>,
) {
    let rotator =
        math::DQuat::from_rotation_y((45. * (1. / math::DEGREE_TO_RADIAN_RATIO)) * delta_t.0);
    triangle_xforms.for_each_mut(move |mut xform| {
        xform.rotation *= rotator;
    });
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
    fn build(&self, app: &mut AppBevy);
    fn name(&self) -> String {
        std::any::type_name::<Self>().into()
    }
}

struct FrameTime(f64);

pub struct AppBevy {
    pub world: World,
    pub schedule: Schedule,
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

    /// Setup the application to manage events of type `T`.
    ///
    /// This is done by adding a `Resource` of type `Events::<T>`,
    /// and inserting a `Events::<T>::update_system` system into `CoreStage::PreUpdate`.
    pub fn add_event<T: Component>(&mut self) -> &mut Self {
        self.world.insert_resource(Events::<T>::default());
        self.schedule
            .add_system_to_stage(CoreStage::PreUpdate, Events::<T>::update_system.system());
        self
    }

    pub fn with_plugin(mut self, plugin: impl Plugin) -> Self {
        plugin.build(&mut self);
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

    pub fn with_early_startup_system(mut self, system: impl Into<SystemDescriptor>) -> Self {
        self.schedule
            .stage(CoreStage::Startup, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(StartupStage::PreStartup, system)
            });
        self
    }

    pub fn with_startup_system(mut self, system: impl Into<SystemDescriptor>) -> Self {
        self.schedule
            .stage(CoreStage::Startup, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(StartupStage::Startup, system)
            });
        self
    }

    pub fn with_late_startup_system(mut self, system: impl Into<SystemDescriptor>) -> Self {
        self.schedule
            .stage(CoreStage::Startup, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(StartupStage::PostStartup, system)
            });
        self
    }

    pub fn with_resource<T: Component>(mut self, resource: T) -> Self {
        self.world.insert_resource(resource);
        self
    }

    pub fn add_system(&mut self, system: impl Into<SystemDescriptor>) -> &mut Self {
        /*    self.schedule
        .stage(CoreStage::Startup, |schedule: &mut Schedule| {
            schedule.add_system_to_stage(StartupStage::Startup, system)
        }); */
        self.schedule.add_system_to_stage(CoreStage::Update, system);
        self
    }

    pub fn add_early_startup_system(&mut self, system: impl Into<SystemDescriptor>) -> &mut Self {
        self.schedule
            .stage(CoreStage::Startup, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(StartupStage::PreStartup, system)
            });
        self
    }

    pub fn add_startup_system(&mut self, system: impl Into<SystemDescriptor>) -> &mut Self {
        self.schedule
            .stage(CoreStage::Startup, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(StartupStage::Startup, system)
            });
        self
    }

    pub fn add_late_startup_system(&mut self, system: impl Into<SystemDescriptor>) -> &mut Self {
        self.schedule
            .stage(CoreStage::Startup, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(StartupStage::PostStartup, system)
            });
        self
    }

    pub fn add_resource<T: Component>(&mut self, resource: T) -> &mut Self {
        self.world.insert_resource(resource);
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
        use deps::winit::event::*;
        let winint_event_loop = self.event_loop.take().unwrap();
        self.last_render_time = std::time::Instant::now();
        winint_event_loop.run(move |event, _, control_flow| {
            trace!("winit event: {:?}", event);
            match event {
                Event::WindowEvent { window_id, event } => {
                    deps::tracing::debug!("window event: {:?}", event);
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
                            WindowEvent::Resized(size) => self
                                .world
                                .get_resource_mut::<Events<SurfaceResizeEvent>>()
                                .unwrap()
                                .send(SurfaceResizeEvent(math::uvec2(size.width, size.height))),
                            _ => {}
                        }
                    }
                }
                Event::MainEventsCleared => {
                    self.update();
                }
                _ => {}
            }
        })
    }
}
