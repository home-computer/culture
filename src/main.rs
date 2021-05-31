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
    egui,
    parking_lot::RwLock,
    smartstring::alias::String,
    tracing::subscriber::set_global_default as set_global_default_tracing_subscriber,
    tracing_subscriber::{fmt, EnvFilter},
    winit::{
        event::{self as winint_event},
        event_loop,
        window::{self, WindowId},
    },
};

use core::f64;
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use asset::{
    gltf::{GltfPlugin, LoadGltf},
    AssetsPlugin,
};
use event::{EventReader, Events};
use renderer::{
    camera::{ActiveCamera, CameraBundle, CameraProjection},
    egui::{EguiCommandContext, EguiPlugin},
    light::{Light, LightBundle},
    model::{AddMeshes, Model, ModelVertex},
    msaa::MSAASettings,
    render_pass::MainRenderPassPlugin,
    DrawingSurfaceSize, RendererPlugin, SurfaceResizeEvent,
};
use transform::{GlobalTransform, Parent, Transform, TransformPlugin};

pub mod asset;
// pub mod ecs;
pub mod event;
pub mod math;
pub mod renderer;
pub mod transform;

const INITIAL_TRANSLATION: math::DVec3 = math::const_dvec3!([0., 0., 0.]);
// const INITIAL_TRANSLATION: math::DVec3 = math::const_dvec3!([1000000., 1000000., 1000000.]);

fn main() -> anyhow::Result<()> {
    let subscriber = fmt()
        .pretty()
        .compact()
        .with_timer(deps::tracing_subscriber::fmt::time::uptime())
        // setup the env filter
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            // if not found in env, just set a default at INFO level
            EnvFilter::from_default_env().add_directive(deps::tracing::Level::INFO.into())
        }))
        // completes the builder.
        .finish();

    set_global_default_tracing_subscriber(subscriber)
        .expect("setting default tracing subscriber failed");

    #[cfg(feature = "dylink")]
    deps::tracing::info!("dylink enabled");

    AppBevy::new()
        .with_plugin(AssetsPlugin)
        .with_plugin(TransformPlugin)
        .with_plugin(RendererPlugin)
        .with_resource(MSAASettings {
            sample_count: std::num::NonZeroU32::new(2).unwrap(),
        })
        .with_plugin(MainRenderPassPlugin)
        .with_plugin(EguiPlugin)
        .with_plugin(GltfPlugin)
        .with_resource(CameraMovementSettings {
            angular_speed: std::f64::consts::PI / 2.,
            linear_speed: 20.0,
            shift_multiplier: 4.0,
            ..Default::default()
        })
        .with_startup_system(StartupStage::SpawnEntities, add_gltf_to_draw.system())
        .with_startup_system(StartupStage::SpawnEntities, add_shit_to_draw.system())
        .with_system(move_camera_system.system())
        .with_system(draw_on_egui.system())
        .with_system(rotate_diamonds_system.system())
        .with_system(rotate_lights_system.system())
        //.with_system(check_visual_entts.system())
        .run();
}

pub struct RotationMark;
pub struct LightRotationMark;

fn add_shit_to_draw(mut commands: Commands, mut meshes: AddMeshes) {
    let parent: Parent = commands
        .spawn_bundle((
            GlobalTransform::default(),
            Transform {
                // translation: INITIAL_TRANSLATION + [50., 50., -100.].into(),
                translation: INITIAL_TRANSLATION + [0., 0., -150.].into(),
                ..Default::default()
            },
        ))
        .id()
        .into();
    let cube_mesh = meshes.add_mesh(
        "cube",
        &[
            // front
            ModelVertex {
                position: [-0.5, 0.5, 0.5].into(),
                normal: math::Vec3::Z,
            },
            ModelVertex {
                position: [0.5, 0.5, 0.5].into(),
                normal: math::Vec3::Z,
            },
            ModelVertex {
                position: [0.5, -0.5, 0.5].into(),
                normal: math::Vec3::Z,
            },
            ModelVertex {
                position: [-0.5, -0.5, 0.5].into(),
                normal: math::Vec3::Z,
            },
            // back
            ModelVertex {
                position: [-0.5, 0.5, -0.5].into(),
                normal: -math::Vec3::Z,
            },
            ModelVertex {
                position: [0.5, 0.5, -0.5].into(),
                normal: -math::Vec3::Z,
            },
            ModelVertex {
                position: [0.5, -0.5, -0.5].into(),
                normal: -math::Vec3::Z,
            },
            ModelVertex {
                position: [-0.5, -0.5, -0.5].into(),
                normal: -math::Vec3::Z,
            },
            // top
            ModelVertex {
                position: [-0.5, 0.5, -0.5].into(),
                normal: math::Vec3::Y,
            },
            ModelVertex {
                position: [0.5, 0.5, -0.5].into(),
                normal: math::Vec3::Y,
            },
            ModelVertex {
                position: [0.5, 0.5, 0.5].into(),
                normal: math::Vec3::Y,
            },
            ModelVertex {
                position: [-0.5, 0.5, 0.5].into(),
                normal: math::Vec3::Y,
            },
            // bottom
            ModelVertex {
                position: [-0.5, -0.5, -0.5].into(),
                normal: -math::Vec3::Y,
            },
            ModelVertex {
                position: [0.5, -0.5, -0.5].into(),
                normal: -math::Vec3::Y,
            },
            ModelVertex {
                position: [0.5, -0.5, 0.5].into(),
                normal: -math::Vec3::Y,
            },
            ModelVertex {
                position: [-0.5, -0.5, 0.5].into(),
                normal: -math::Vec3::Y,
            },
            // right
            ModelVertex {
                position: [0.5, 0.5, 0.5].into(),
                normal: math::Vec3::X,
            },
            ModelVertex {
                position: [0.5, 0.5, -0.5].into(),
                normal: math::Vec3::X,
            },
            ModelVertex {
                position: [0.5, -0.5, -0.5].into(),
                normal: math::Vec3::X,
            },
            ModelVertex {
                position: [0.5, -0.5, 0.5].into(),
                normal: math::Vec3::X,
            },
            //left
            ModelVertex {
                position: [-0.5, 0.5, 0.5].into(),
                normal: -math::Vec3::X,
            },
            ModelVertex {
                position: [-0.5, 0.5, -0.5].into(),
                normal: -math::Vec3::X,
            },
            ModelVertex {
                position: [-0.5, -0.5, -0.5].into(),
                normal: -math::Vec3::X,
            },
            ModelVertex {
                position: [-0.5, -0.5, 0.5].into(),
                normal: -math::Vec3::X,
            },
        ][..],
        // Some(Indices::U32(&[0, 1, 2, 2, 3, 0])),
        Some(&[
            0, 3, 2, 0, 2, 1, // front
            4, 5, 6, 4, 6, 7, // back
            8, 11, 10, 8, 10, 9, // top
            12, 13, 14, 12, 14, 15, // bottom
            16, 19, 18, 16, 18, 17, // right
            20, 21, 22, 20, 22, 23, // left
        ]),
    );
    // clone reference to move it since we'll be
    // needing the cube later on
    let mesh_ref = cube_mesh.clone();
    commands.spawn_batch(
        (-50..50)
            .into_iter()
            .filter(|n| n % 5 == 0 && *n != 0)
            .flat_map(move |row| {
                let mesh_ref = mesh_ref.clone();
                let parent = parent;
                (-25..25)
                    .into_iter()
                    .filter(|n| n % 5 == 0 && *n != 0)
                    .flat_map(move |column| {
                        let mesh_ref = mesh_ref.clone();
                        let parent = parent;
                        (-50..50)
                            .into_iter()
                            .filter(|n| n % 5 == 0 && *n != 0)
                            .map(move |depth| {
                                (
                                    Transform {
                                        translation: INITIAL_TRANSLATION
                                            + [row as f64, column as f64, depth as f64].into(),
                                        scale: [1., 1., 0.1].into(),
                                        rotation: math::DQuat::from_rotation_z(90.),
                                    },
                                    GlobalTransform::default(),
                                    Model {
                                        visible: true,
                                        mesh_ref: mesh_ref.clone(),
                                    },
                                    RotationMark,
                                    parent,
                                )
                            })
                    })
            }),
    );

    /* commands.spawn_bundle((
        Transform {
            scale: math::DVec3::ONE,
            translation: initial_translation,
            ..Default::default()
        },
        Model {
            visible: true,
            mesh_ref: mesh_ref.clone(),
        },
    )); */
    let camera = commands
        .spawn_bundle(CameraBundle::new(
            Transform {
                translation: INITIAL_TRANSLATION,
                ..Default::default()
            },
            CameraProjection::Perspective {
                far: 1000.,
                near: 0.1,
                aspect_ratio: 1.,
                vertical_fov_radians: 40. * (1.0 / math::DEGREE_TO_RADIAN_RATIO),
            },
        ))
        .id();
    commands.insert_resource(ActiveCamera(camera.clone()));
    /*
     *commands
     *    .spawn_bundle(LightBundle::new(
     *        Light::Directional {
     *            color: math::Vec4::ONE,
     *        },
     *        Transform {
     *            ..Default::default()
     *        },
     *    ))
     *    .insert_bundle((
     *        Model {
     *            visible: true,
     *            mesh_ref: cube_mesh.clone(),
     *        },
     *        LightRotationMark,
     *    ));
     *commands
     *    .spawn_bundle(LightBundle::new(
     *        Light::Directional {
     *            color: math::Vec4::ONE,
     *        },
     *        Transform {
     *            rotation: math::DQuat::from_rotation_y(0.5 * std::f64::consts::PI),
     *            ..Default::default()
     *        },
     *    ))
     *    .insert_bundle((
     *        Model {
     *            visible: true,
     *            mesh_ref: cube_mesh.clone(),
     *        },
     *        LightRotationMark,
     *    ));
     */
    commands
        .spawn_bundle(LightBundle::new(
            Light::Omni {
                color: math::Vec4::ONE * 0.75,
                radius: 10.,
                range: 30.,
            },
            Transform {
                rotation: math::DQuat::from_rotation_y(0.5 * std::f64::consts::PI),
                ..Default::default()
            },
        ))
        .insert_bundle((
            Model {
                visible: true,
                mesh_ref: cube_mesh.clone(),
            },
            LightRotationMark,
            parent,
        ));
    commands
        .spawn_bundle(LightBundle::new(
            Light::Spot {
                color: math::Vec4::ONE * 0.75,
                radius: 0.1,
                range: 20.,
                umbra_angle: std::f32::consts::PI / 3., // 60 degrees
                penumbra_angle: std::f32::consts::PI / 9., // 15 degrees
            },
            Transform {
                rotation: math::DQuat::from_rotation_y(std::f64::consts::PI),
                ..Default::default()
            },
        ))
        .insert(Parent::from(camera));
}

fn add_gltf_to_draw(mut commands: Commands, mut gltf_loader: LoadGltf) {
    let scenes = gltf_loader
        .load_gltf("models/ball_fighter.gltf", &mut commands)
        .unwrap();
    // let initial_translation: math::DVec3 = [1000000., 1000000., 1000000.].into();

    commands.entity(scenes[0]).insert_bundle((
        GlobalTransform::default(),
        Transform {
            translation: INITIAL_TRANSLATION + [0., 0., -20.].into(),
            rotation: math::DQuat::from_rotation_y(std::f64::consts::PI * 0.5),
            ..Default::default()
        },
        RotationMark,
    ));
}

fn rotate_lights_system(
    // mut cameras: Query<&mut Transform, With<CameraProjection>>,
    // active_camera: Res<ActiveCamera>,
    mut lights: Query<&mut Transform, With<LightRotationMark>>,
    delta_t: Res<FrameTime>,
) {
    /*let mut camera_xform = cameras
    .get_mut(active_camera.0)
    .expect("active camera not in world"); */
    let rotator =
        math::DQuat::from_rotation_y((10. * (1. / math::DEGREE_TO_RADIAN_RATIO)) * delta_t.0);
    for mut xform in lights.iter_mut() {
        xform.rotation *= rotator;
        xform.translation = rotator * xform.translation;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CameraMovementSettings {
    linear_speed: f64,
    angular_speed: f64,
    shift_multiplier: f64,
    linear_input: math::IVec3,
    angular_input: math::IVec3,
    shift_on: bool,
}

fn move_camera_system(
    mut key_events: EventReader<KeyboardInputEvent>,
    mut cameras: Query<&mut Transform, With<CameraProjection>>,
    active_camera: Res<ActiveCamera>,
    delta_t: Res<FrameTime>,
    mut cam_settings: ResMut<CameraMovementSettings>,
) {
    {
        let mut linear_input = cam_settings.linear_input;
        let mut angular_input = cam_settings.angular_input;
        let mut shift_on = cam_settings.shift_on;

        for event in key_events.iter() {
            let amount = match event.state {
                winint_event::ElementState::Pressed => 1,
                winint_event::ElementState::Released => -1,
            };
            if let Some(key) = event.virtual_keycode {
                match key {
                    // inverse z dir since cam faces backward
                    winint_event::VirtualKeyCode::W => linear_input.z -= amount,
                    winint_event::VirtualKeyCode::S => linear_input.z += amount,
                    winint_event::VirtualKeyCode::D => linear_input.x += amount,
                    winint_event::VirtualKeyCode::A => linear_input.x -= amount,
                    winint_event::VirtualKeyCode::E => linear_input.y += amount,
                    winint_event::VirtualKeyCode::Q => linear_input.y -= amount,
                    winint_event::VirtualKeyCode::Numpad8 => angular_input.x += amount,
                    winint_event::VirtualKeyCode::Numpad5 => angular_input.x -= amount,
                    winint_event::VirtualKeyCode::Numpad4 => angular_input.y += amount,
                    winint_event::VirtualKeyCode::Numpad6 => angular_input.y -= amount,
                    winint_event::VirtualKeyCode::Numpad7 => angular_input.z += amount,
                    winint_event::VirtualKeyCode::Numpad9 => angular_input.z -= amount,
                    winint_event::VirtualKeyCode::LShift => shift_on = !shift_on,
                    _ => {}
                }
            }
        }

        cam_settings.linear_input = linear_input.clamp(-math::IVec3::ONE, math::IVec3::ONE);
        cam_settings.angular_input = angular_input.clamp(-math::IVec3::ONE, math::IVec3::ONE);
        cam_settings.shift_on = shift_on;
    }

    let mut linear_speed = cam_settings.linear_speed;

    if cam_settings.shift_on {
        linear_speed *= cam_settings.shift_multiplier
    }

    let delta_t = delta_t.0;
    let linear_vel = cam_settings.linear_input.as_f64() * linear_speed * delta_t;
    let angular_vel = cam_settings.angular_input.as_f64() * cam_settings.angular_speed * delta_t;

    // deps::tracing::info!("linear_vel: {}, angular_vel: {}", linear_vel, angular_vel);

    let mut camera_xform = cameras
        .get_mut(active_camera.0)
        .expect("active camera not in world");
    let cam_rotation = camera_xform.rotation;
    camera_xform.translation += cam_rotation * linear_vel;

    let rotator = math::DQuat::from_euler(
        math::EulerRot::YXZ,
        angular_vel.y,
        angular_vel.x,
        angular_vel.z,
    );
    camera_xform.rotation *= rotator;
    // deps::tracing::info!("resulting xform: {:?}", camera_xform);
}

fn rotate_diamonds_system(
    triangle_xforms: Query<&mut Transform, With<RotationMark>>,
    delta_t: Res<FrameTime>,
) {
    let rotator =
        math::DQuat::from_rotation_y((45. * (1. / math::DEGREE_TO_RADIAN_RATIO)) * delta_t.0);
    triangle_xforms.for_each_mut(move |mut xform| {
        xform.rotation = rotator * xform.rotation;
    });
}

/* fn check_visual_entts(mut visual_entts: Query<(&mut Model, &GlobalTransform)>) {
    let map = visual_entts
        .iter_mut()
        // filter out the hidden items
        .filter(|(m, ..)| m.visible)
        // map the entts into buckets based upon the models they reference
        .fold(HashMap::new(), |mut map, (mesh, xform)| {
            map.entry(mesh.mesh_ref.mesh_id.clone())
                .or_insert(vec![])
                .push((mesh, xform));
            map
        });
    for (mesh, members) in map {
        deps::tracing::info!("mesh {:?} has {} members", mesh, members.len());
    }
}
 */

fn draw_on_egui(egui_cmds: Res<EguiCommandContext>) {
    egui::Window::new("stuff")
        .resizable(true)
        .show(&egui_cmds, |ui| {
            ui.label("Bonjurno");

            if ui.button("Click me").clicked() {
                deps::tracing::info!("clicked");
            }
        });
}

pub type RwArc<T> = Arc<RwLock<T>>;

#[derive(StageLabel, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum CoreStage {
    /// Don't add any stages before first
    First,
    PreUpdate,
    Update,
    FixedUpdate,
    PostUpdate,
    /// Don't add any stages after last
    Last,
    Startup,
    Exit,
}

#[derive(StageLabel, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum StartupStage {
    /// Stage when to add stuff that system setup depends on
    SetupScaffolding,
    /// Stage to add stuff that systems depend on
    SetupSystems,
    /// Stage when to add entities and components
    SpawnEntities,
    PostStartup,
}

pub trait Plugin {
    fn build(&self, app: &mut AppBevy);
    fn name(&self) -> String {
        std::any::type_name::<Self>().into()
    }
}

pub struct Time {
    since_startup: Duration,
    delta_t: Duration,
    frame_number: u64,
}

struct FrameTime(f64);

pub struct AppBevy {
    pub world: World,
    pub schedule: Schedule,
    // put it behind an Option so we can [`take`] it later to satify the borrow checker
    event_loop: Option<event_loop::EventLoop<()>>,
    last_render_time: Instant,
}

pub struct AppExitEvent;
pub type KeyboardInputEvent = winint_event::KeyboardInput;
pub type WinitEvent = winint_event::Event<'static, ()>;
pub struct WinitWindowEvent {
    window_id: WindowId,
    event: winint_event::WindowEvent<'static>,
}

impl AppBevy {
    pub fn new() -> Self {
        let event_loop = event_loop::EventLoop::new();
        let window = window::WindowBuilder::new()
            .with_title("culture")
            .build(&event_loop)
            .unwrap();

        Self {
            world: World::new(),
            schedule: Schedule::default()
                .with_stage(
                    CoreStage::Startup,
                    Schedule::default()
                        .with_run_criteria(RunOnce::default())
                        .with_stage(StartupStage::SpawnEntities, SystemStage::parallel())
                        .with_stage_before(
                            StartupStage::SpawnEntities,
                            StartupStage::SetupSystems,
                            SystemStage::parallel(),
                        )
                        .with_stage_before(
                            StartupStage::SetupSystems,
                            StartupStage::SetupScaffolding,
                            SystemStage::parallel(),
                        )
                        .with_stage_after(
                            StartupStage::SpawnEntities,
                            StartupStage::PostStartup,
                            SystemStage::parallel(),
                        ),
                )
                .with_stage(CoreStage::First, SystemStage::parallel())
                .with_stage(CoreStage::PreUpdate, SystemStage::parallel())
                .with_stage(CoreStage::Update, SystemStage::parallel())
                .with_stage(CoreStage::PostUpdate, SystemStage::parallel())
                /*.with_stage_before(
                    CoreStage::Update,
                    CoreStage::PreUpdate,
                    SystemStage::parallel(),
                )
                .with_stage_after(
                    CoreStage::Update,
                    CoreStage::PostUpdate,
                    SystemStage::parallel(),
                )*/
                .with_stage(CoreStage::Last, SystemStage::parallel()),
            event_loop: Some(event_loop),
            last_render_time: Instant::now(),
        }
        .with_resource(window.id())
        .with_resource(DrawingSurfaceSize {
            scale_factor: window.scale_factor(),
            size: {
                let window_size = window.inner_size();
                math::uvec2(window_size.width, window_size.height)
            },
        })
        .with_resource(window)
        .with_resource(ReportExecutionOrderAmbiguities)
        .with_event::<AppExitEvent>()
        .with_event::<WinitEvent>()
        .with_event::<WinitWindowEvent>()
        .with_event::<KeyboardInputEvent>()
    }

    pub fn with_event<T: Component>(mut self) -> Self {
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

    pub fn with_startup_system(
        mut self,
        stage: StartupStage,
        system: impl Into<SystemDescriptor>,
    ) -> Self {
        self.schedule
            .stage(CoreStage::Startup, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(stage, system)
            });
        self
    }

    pub fn with_resource<T: Component>(mut self, resource: T) -> Self {
        self.world.insert_resource(resource);
        self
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

    pub fn add_system(&mut self, system: impl Into<SystemDescriptor>) -> &mut Self {
        /*    self.schedule
        .stage(CoreStage::Startup, |schedule: &mut Schedule| {
            schedule.add_system_to_stage(StartupStage::Startup, system)
        }); */
        self.schedule.add_system_to_stage(CoreStage::Update, system);
        self
    }

    pub fn add_late_update_system(&mut self, system: impl Into<SystemDescriptor>) -> &mut Self {
        /*    self.schedule
        .stage(CoreStage::Startup, |schedule: &mut Schedule| {
            schedule.add_system_to_stage(StartupStage::Startup, system)
        }); */
        self.schedule
            .add_system_to_stage(CoreStage::PostUpdate, system);
        self
    }

    pub fn add_startup_system(
        &mut self,
        stage: StartupStage,
        system: impl Into<SystemDescriptor>,
    ) -> &mut Self {
        self.schedule
            .stage(CoreStage::Startup, |schedule: &mut Schedule| {
                schedule.add_system_to_stage(stage, system)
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
        {
            let mut time = self.world.get_resource_or_insert_with(|| Time {
                delta_t: Duration::default(),
                since_startup: Duration::default(),
                frame_number: 0,
            });
            time.since_startup += delta_t;
            time.delta_t = delta_t;
            time.frame_number = 1;
        }
        self.last_render_time = now;

        let delta_t = delta_t.as_secs_f64();

        self.world.insert_resource(FrameTime(delta_t));
        self.schedule.run(&mut self.world);
    }

    fn get_event_store<T: Component>(&mut self) -> Option<Mut<Events<T>>> {
        self.world.get_resource_mut::<Events<T>>()
    }

    pub fn run(mut self) -> ! {
        use deps::winit::event::*;
        let winint_event_loop = self.event_loop.take().unwrap();
        self.last_render_time = std::time::Instant::now();
        let mut exit_this_frame = false;
        let mut key_events = HashMap::new();
        let mut winit_events = Vec::<WinitEvent>::new();
        let mut winit_window_events = Vec::<WinitWindowEvent>::new();
        winint_event_loop.run(move |event, _, control_flow| {
            deps::tracing::trace!("winit event: {:?}", event);
            let event = if let Some(event) = event.to_static() {
                event
            } else {
                deps::tracing::warn!("non static winit event");
                return;
            };
            winit_events.push(event.clone());
            {
                let app_exit_events = self.get_event_store::<AppExitEvent>().unwrap();
                if app_exit_events
                    .get_reader()
                    .iter(&app_exit_events)
                    .last()
                    .is_some()
                {
                    // don't quit immediately as event might not be a `MainEventsCleared` event
                    exit_this_frame = true;
                }
            }

            match event {
                Event::WindowEvent { window_id, event } => {
                    deps::tracing::debug!("window event: {:?}", event);
                    winit_window_events.push(WinitWindowEvent {
                        window_id,
                        event: event.clone(),
                    });
                    if window_id == *self.world.get_resource::<WindowId>().unwrap() {
                        match event {
                            WindowEvent::CloseRequested => self
                                .get_event_store::<AppExitEvent>()
                                .unwrap()
                                .send(AppExitEvent),
                            WindowEvent::KeyboardInput { input, .. } => {
                                if let Some(key_kode) = input.virtual_keycode {
                                    if let ElementState::Released = input.state {
                                        key_events.insert(key_kode, input);
                                    } else if !key_events.contains_key(&key_kode) {
                                        key_events.insert(key_kode, input);
                                    }
                                } else {
                                    deps::tracing::warn!("some weird input shit {:#?}", input);
                                }
                            }
                            WindowEvent::Resized(size) => self
                                .get_event_store::<SurfaceResizeEvent>()
                                .unwrap()
                                .send(SurfaceResizeEvent(math::uvec2(size.width, size.height))),
                            _ => {}
                        }
                    }
                }
                Event::MainEventsCleared => {
                    {
                        let mut store = self.get_event_store::<KeyboardInputEvent>().unwrap();
                        for (_, event) in key_events.drain() {
                            store.send(event);
                        }
                    }
                    {
                        let mut store = self.get_event_store::<WinitEvent>().unwrap();
                        for event in winit_events.drain(0..) {
                            store.send(event);
                        }
                    }
                    {
                        let mut store = self.get_event_store::<WinitWindowEvent>().unwrap();
                        for event in winit_window_events.drain(0..) {
                            store.send(event);
                        }
                    }
                    self.update();
                    // do this after update to give systems a chance to clean up while the AppExit event is in tow
                    if exit_this_frame {
                        *control_flow = event_loop::ControlFlow::Exit;
                    }
                }
                _ => {}
            };
        })
    }
}
