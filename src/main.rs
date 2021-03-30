#![allow(incomplete_features)]
#![feature(specialization)]
#![feature(alloc_layout_extra)]

#[cfg(feature = "dylink")]
#[allow(unused_imports)]
#[allow(clippy::single_component_path_imports)]
use dylink;

// pub use deps::bytemuck::{Pod, Zeroable};

use crate::asset::*;
use crate::renderer::{camera::*, model::*, *};

use deps::{
    anyhow, bytemuck,
    futures::executor::block_on,
    glam,
    tracing::{
        info, subscriber::set_global_default as set_global_default_tracing_subscriber, Level,
    },
    tracing_subscriber::FmtSubscriber,
    wgpu::{self, util::DeviceExt},
    winit::*,
};
use std::{
    borrow::Borrow,
    path,
    sync::{Arc, RwLock},
};

pub mod asset;
pub mod ecs;
pub mod renderer;
// pub mod math;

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

    // info!("hola dylib!");
    info!("hello world!");
    App::new()?.start();
    // let renderer = block_on(test_run()).unwrap();
}

/* async fn test_run() -> anyhow::Result<()> {
    let winint_event_loop = event_loop::EventLoop::new();
    let window = window::WindowBuilder::new()
        .build(&winint_event_loop)
        .unwrap();

    let wgpu_instance = wgpu::Instance::new(wgpu::BackendBit::PRIMARY);
    let drawing_surface = unsafe { wgpu_instance.create_surface(&window) };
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
    let shader = gpu_device.create_shader_module(&wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(
            &"[[stage(vertex)]]
fn vs_main(
    [[location(0)]] position: vec4<f32>,
) -> [[builtin(position)]] vec4<f32> {
    return position;
}

[[stage(fragment)]]
fn fs_main() -> [[location(0)]] vec4<f32> {
    return vec4<f32>(1.0, 0.0, 0.0, 1.0);
}",
        )),
        flags: wgpu::ShaderFlags::all(),
    });
    Ok(())
} */

pub type RwArc<T> = Arc<RwLock<T>>;

#[allow(dead_code)]
struct App<'a> {
    asset_manager: LoadFromFS<'a>,
    renderer: Renderer,
    window: window::Window,
    // put it behind an Option so we can [`take`] it later to satify the borrow checker
    event_loop: Option<event_loop::EventLoop<()>>,
    render_pass_bundles: Vec<RenderPassBundle>,
    // store the buffers and bind groups behind reference counters
    // since they may be shared by different rnender passes
    bind_groups: Vec<RwArc<wgpu::BindGroup>>,
    buffers: Vec<RwArc<wgpu::Buffer>>,
    camera: Camera,
    last_render_time: std::time::Instant,
}

const DEGREE_TO_RADIAN_RATIO: f64 = 57.29578;
impl App<'static> {
    fn new() -> anyhow::Result<Self> {
        let mut asset_manager = LoadFromFS {
            path_prefix: path::Path::new("./assets"),
        };
        let winint_event_loop = event_loop::EventLoop::new();
        let window = window::WindowBuilder::new()
            .build(&winint_event_loop)
            .unwrap();

        let renderer = block_on(Renderer::new(&window))?;

        let main_render_pass = render_pass::MainRenderPass::new(&renderer, &mut asset_manager)
            .expect("unable to create main render pass");

        // let mut cam_uniform = camera::CamUniform::;
        /*         let cam_unfiorm_bind_group =
        renderer
            .gpu_device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &main_render_pass.layouts.camera,
                entries: &[],
            }); */
        let vertex_buffer_1 = Arc::new(RwLock::new(renderer.gpu_device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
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
            },
        )));
        let camera = Camera {
            look_at: glam::DVec3::ZERO,
            translation: glam::DVec3::Z * 5.,
            up: glam::DVec3::Y,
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
                vertical_fov_radians: 40. * (1.0 / DEGREE_TO_RADIAN_RATIO as f32),
            },
        };
        let cam_uniform_buffer =
            renderer
                .gpu_device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents: bytemuck::bytes_of(&CamUniform {
                        position: glam::vec4(
                            camera.translation.x as f32,
                            camera.translation.y as f32,
                            camera.translation.z as f32,
                            1.,
                        ),
                        // view_projection: glam::Mat4::IDENTITY,
                        view_projection: camera.view_projection_matrix(),
                    }),
                    usage: wgpu::BufferUsage::UNIFORM | wgpu::BufferUsage::COPY_DST,
                });
        let cam_unfiorm_bind_group = Arc::new(RwLock::new(renderer.gpu_device.create_bind_group(
            &wgpu::BindGroupDescriptor {
                label: None,
                layout: &main_render_pass.layouts.camera,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: cam_uniform_buffer.as_entire_binding(),
                }],
            },
        )));
        let cam_uniform_buffer = Arc::new(RwLock::new(cam_uniform_buffer));

        Ok(Self {
            buffers: vec![vertex_buffer_1.clone(), cam_uniform_buffer],
            bind_groups: vec![cam_unfiorm_bind_group.clone()],
            asset_manager,
            render_pass_bundles: vec![RenderPassBundle {
                render_pass: Box::new(main_render_pass),
                bind_groups: vec![render_pass::ActiveBindGroup {
                    slot: 0,
                    bind_group: cam_unfiorm_bind_group,
                    label: None,
                }],
                vertex_buffers: vec![render_pass::VertexBuffer {
                    slot: 0,
                    buffer: vertex_buffer_1,
                    label: None,
                }],
            }],
            event_loop: Some(winint_event_loop),
            window,
            renderer,
            camera,
            last_render_time: std::time::Instant::now(),
        })
    }
    fn update(&mut self) {
        let now = std::time::Instant::now();
        let delta_t = now - self.last_render_time;
        self.last_render_time = now;

        let delta_t = delta_t.as_secs_f64();
        self.camera.translation =
            (glam::DMat3::from_rotation_y((45. * (1. / DEGREE_TO_RADIAN_RATIO)) * delta_t))
                * self.camera.translation;

        self.renderer.cmd_queue.write_buffer(
            self.buffers[1].read().unwrap().borrow(),
            0,
            bytemuck::bytes_of(&CamUniform {
                position: glam::vec4(
                    self.camera.translation.x as f32,
                    self.camera.translation.y as f32,
                    self.camera.translation.z as f32,
                    1.,
                ),
                view_projection: self.camera.view_projection_matrix(),
            }),
        )
    }
    fn start(mut self) -> ! {
        // thread::spawn(|| {});
        // loop {}
        use event::*;
        let winint_event_loop = self.event_loop.take().unwrap();
        self.last_render_time = std::time::Instant::now();
        winint_event_loop.run(move |event, _, control_flow| {
            match event {
                Event::WindowEvent { window_id, event } => {
                    if window_id == self.window.id() {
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
                            WindowEvent::Resized(size) => self.renderer.resize_window(size),
                            _ => {}
                        }
                    }
                }
                Event::RedrawRequested(..) => {
                    self.update();
                    match self.renderer.draw(&mut self.render_pass_bundles[..]) {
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
                    }
                }
                Event::MainEventsCleared => self.window.request_redraw(),
                _ => {}
            }
        });
    }
}
