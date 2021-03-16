#[cfg(feature = "dylink")]
#[allow(unused_imports)]
#[allow(clippy::single_component_path_imports)]
use dylink;

// pub use deps::bytemuck::{Pod, Zeroable};

use crate::asset::*;
use crate::renderer::*;

use deps::{
    futures::executor::block_on,
    tracing::{
        info, subscriber::set_global_default as set_global_default_tracing_subscriber, Level,
    },
    tracing_subscriber::FmtSubscriber,
    wgpu,
    winit::*,
};
use std::path;

pub mod asset;
pub mod renderer;

fn main() {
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
    App::new().start();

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

struct App<'a> {
    asset_manager: LoadFromFS<'a>,
}

impl<'a> App<'a> {
    fn new() -> Self {
        Self {
            asset_manager: LoadFromFS {
                path_prefix: path::Path::new("./assets"),
            },
        }
    }

    fn start(mut self) -> ! {
        let winint_event_loop = event_loop::EventLoop::new();
        let window = window::WindowBuilder::new()
            .build(&winint_event_loop)
            .unwrap();

        let mut renderer = block_on(Renderer::new(&window)).expect("unable to create renderer");

        let mut render_passes =
            vec![
                render_pass::MainRenderPass::new(&renderer, &mut self.asset_manager)
                    .expect("unable to create main render pass"),
            ];

        // thread::spawn(|| {});
        // loop {}
        use event::*;
        winint_event_loop.run(move |event, _, control_flow| match event {
            Event::WindowEvent { window_id, event } => {
                if window_id == window.id() {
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
                            _ => {}
                        },
                        WindowEvent::Resized(size) => renderer.resize_window(size),
                        _ => {}
                    }
                }
            }
            Event::RedrawRequested(..) => match renderer.draw(&mut render_passes[..]) {
                Ok(_) => {}
                // Recreate the swap_chain if lost
                Err(wgpu::SwapChainError::Lost) => renderer.resize_window(window.inner_size()),
                // The system is out of memory, we should probably quit
                Err(wgpu::SwapChainError::OutOfMemory) => {
                    *control_flow = event_loop::ControlFlow::Exit
                }
                // All other errors (Outdated, Timeout) should be resolved by the next frame
                Err(e) => eprintln!("{:?}", e),
            },
            Event::MainEventsCleared => window.request_redraw(),
            _ => {}
        });
    }
}
