#[cfg(feature = "dylink")]
#[allow(unused_imports)]
#[allow(clippy::single_component_path_imports)]
use dylink;
use deps::{
    tracing::{
        info, subscriber::set_global_default as set_global_default_tracing_subscriber, Level,
    },
    tracing_subscriber::FmtSubscriber,
    winit::{event::*, event_loop::*, window::WindowBuilder},
};

fn main() {
    // a builder for `FmtSubscriber`.
    let subscriber = FmtSubscriber::builder()
        // all spans/events with a level higher than TRACE (e.g, debug, info, warn, etc.)
        // will be written to stdout.
        .with_max_level(Level::TRACE)
        // completes the builder.
        .finish();

    set_global_default_tracing_subscriber(subscriber)
        .expect("setting default tracing subscriber failed");

    #[cfg(feature = "dylink")]
    info!("dylink enabled");
    
    // info!("hola dylib!");
    info!("hello world!");

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new().build(&event_loop).unwrap();
    event_loop.run(move |event, _, control_flow| match event {
        Event::WindowEvent { window_id, event } => {
            if window_id == window.id() {
                match event {
                    WindowEvent::CloseRequested => *control_flow = ControlFlow::Exit,
                    WindowEvent::KeyboardInput { input, .. } => match input {
                        KeyboardInput {
                            state: ElementState::Pressed,
                            virtual_keycode: Some(VirtualKeyCode::Escape),
                            ..
                        } => *control_flow = ControlFlow::Exit,
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
        _ => {}
    });
}
