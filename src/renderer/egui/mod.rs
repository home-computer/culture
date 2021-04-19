// TODO: clipboard
// TODO: web support

use std::{borrow::Cow, ops::Deref, path::PathBuf};

use deps::{
    bevy::ecs::{self as bevy_ecs, prelude::*},
    bytemuck,
    egui::{
        self,
        math::{pos2, vec2},
        paint::ClippedShape,
        ClippedMesh, CtxRef, Key,
    },
    wgpu::{self, util::DeviceExt},
    winit::{self, event::*},
};
#[cfg(feature = "clipboard")]
use deps::{
    clipboard::{ClipboardContext, ClipboardProvider},
    webbrowser,
};

use crate::{
    asset::{AssetId, AssetMaster, AssetStorage, PlaintextFile},
    event::EventReader,
    math, AppBevy, CoreStage, Plugin, Time, WinitEvent,
};

use super::{
    render_pass::RendererPassSystemLabels, ActiveRenderContext, DrawingSurfaceSize, RenderStage,
    SwapchainFormat,
};

#[cfg(feature = "web")]
fn handle_links(output: &egui::Output) {
    if let Some(url) = &output.open_url {
        if let Err(err) = webbrowser::open(&url) {
            eprintln!("Failed to open url: {}", err);
        }
    }
}

#[cfg(feature = "clipboard")]
fn handle_clipboard(output: &egui::Output, clipboard: Option<&mut ClipboardContext>) {
    if !output.copied_text.is_empty() {
        if let Some(clipboard) = clipboard {
            if let Err(err) = clipboard.set_contents(output.copied_text.clone()) {
                eprintln!("Copy/Cut error: {}", err);
            }
        }
    }
}

pub struct EguiCommandContext(pub CtxRef);

impl Deref for EguiCommandContext {
    type Target = CtxRef;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

pub struct EguiFrameContext {
    _output: egui::Output,
    paint_jobs: Vec<ClippedMesh>,
}

/// Provides the integration between egui and winit.
pub struct EguiPlatform {
    context: CtxRef,
    scale_factor: f64,
    raw_input: egui::RawInput,
    modifier_state: ModifiersState,
    pointer_pos: egui::Pos2,

    #[cfg(feature = "clipboard")]
    clipboard: Option<ClipboardContext>,
}

impl EguiPlatform {
    /// Handles the given winit event and updates the egui context. Should be called before starting a new frame with `start_frame()`.
    pub fn handle_event<T>(&mut self, winit_event: &Event<T>) {
        match winit_event {
            Event::WindowEvent {
                window_id: _window_id,
                event,
            } => match event {
                WindowEvent::Resized(physical_size) => {
                    self.raw_input.screen_rect = Some(egui::Rect::from_min_size(
                        Default::default(),
                        vec2(physical_size.width as f32, physical_size.height as f32)
                            / self.scale_factor as f32,
                    ));
                }
                WindowEvent::ScaleFactorChanged {
                    scale_factor,
                    new_inner_size,
                } => {
                    self.scale_factor = *scale_factor;
                    self.raw_input.pixels_per_point = Some(*scale_factor as f32);
                    self.raw_input.screen_rect = Some(egui::Rect::from_min_size(
                        Default::default(),
                        vec2(new_inner_size.width as f32, new_inner_size.height as f32)
                            / self.scale_factor as f32,
                    ));
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    if let winit::event::MouseButton::Other(..) = button {
                    } else {
                        self.raw_input.events.push(egui::Event::PointerButton {
                            pos: self.pointer_pos,
                            button: match button {
                                winit::event::MouseButton::Left => egui::PointerButton::Primary,
                                winit::event::MouseButton::Right => egui::PointerButton::Secondary,
                                winit::event::MouseButton::Middle => egui::PointerButton::Middle,
                                winit::event::MouseButton::Other(_) => unreachable!(),
                            },
                            pressed: *state == winit::event::ElementState::Pressed,
                            modifiers: Default::default(),
                        });
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    match delta {
                        winit::event::MouseScrollDelta::LineDelta(x, y) => {
                            let line_height = 24.0; // TODO as in egui_glium
                            self.raw_input.scroll_delta = vec2(*x, *y) * line_height;
                        }
                        winit::event::MouseScrollDelta::PixelDelta(delta) => {
                            // Actually point delta
                            self.raw_input.scroll_delta = vec2(delta.x as f32, delta.y as f32);
                        }
                    }
                }
                WindowEvent::CursorMoved { position, .. } => {
                    self.pointer_pos = pos2(
                        position.x as f32 / self.scale_factor as f32,
                        position.y as f32 / self.scale_factor as f32,
                    );
                    self.raw_input
                        .events
                        .push(egui::Event::PointerMoved(self.pointer_pos));
                }
                WindowEvent::CursorLeft { .. } => {
                    self.raw_input.events.push(egui::Event::PointerGone);
                }
                WindowEvent::ModifiersChanged(input) => self.modifier_state = *input,
                WindowEvent::KeyboardInput { input, .. } => {
                    if let Some(virtual_keycode) = input.virtual_keycode {
                        let pressed = input.state == winit::event::ElementState::Pressed;

                        if pressed {
                            let is_ctrl = self.modifier_state.ctrl();
                            if is_ctrl && virtual_keycode == VirtualKeyCode::C {
                                self.raw_input.events.push(egui::Event::Copy)
                            } else if is_ctrl && virtual_keycode == VirtualKeyCode::X {
                                self.raw_input.events.push(egui::Event::Cut)
                            } else if is_ctrl && virtual_keycode == VirtualKeyCode::V {
                                #[cfg(feature = "clipboard")]
                                if let Some(ref mut clipboard) = self.clipboard {
                                    if let Ok(contents) = clipboard.get_contents() {
                                        self.raw_input.events.push(egui::Event::Text(contents))
                                    }
                                }
                            } else if let Some(key) = winit_to_egui_key_code(virtual_keycode) {
                                self.raw_input.events.push(egui::Event::Key {
                                    key,
                                    pressed: input.state == winit::event::ElementState::Pressed,
                                    modifiers: winit_to_egui_modifiers(self.modifier_state),
                                });
                            }
                        }
                    }
                }
                WindowEvent::ReceivedCharacter(ch) => {
                    if is_printable(*ch)
                        && !self.modifier_state.ctrl()
                        && !self.modifier_state.logo()
                    {
                        self.raw_input
                            .events
                            .push(egui::Event::Text(ch.to_string()));
                    }
                }
                _ => {}
            },
            Event::DeviceEvent { .. } => {}
            _ => {}
        }
    }

    /// Returns `true` if egui should handle the event exclusively. Check this to
    /// avoid unexpected interactions, e.g. a mouse click registering "behind" the UI.
    pub fn captures_event<T>(&self, winit_event: &Event<T>) -> bool {
        match winit_event {
            Event::WindowEvent {
                window_id: _window_id,
                event,
            } => match event {
                WindowEvent::ReceivedCharacter(_)
                | WindowEvent::KeyboardInput { .. }
                | WindowEvent::ModifiersChanged(_) => self.context().wants_keyboard_input(),

                WindowEvent::MouseWheel { .. } | WindowEvent::MouseInput { .. } => {
                    self.context().wants_pointer_input()
                }

                WindowEvent::CursorMoved { .. } => self.context().is_using_pointer(),

                _ => false,
            },

            _ => false,
        }
    }

    /// Updates the internal time for egui used for animations. `elapsed_seconds` should be the seconds since some point in time (for example application start).
    pub fn update_time(&mut self, elapsed_seconds: f64) {
        self.raw_input.time = Some(elapsed_seconds);
    }

    /// Starts a new frame by providing a new `Ui` instance to write into.
    pub fn begin_frame(&mut self) {
        self.context.begin_frame(self.raw_input.take());
    }

    /// Ends the frame. Returns what has happened as `Output` and gives you the draw instructions as `PaintJobs`.
    pub fn end_frame(&mut self) -> (egui::Output, Vec<ClippedShape>) {
        // otherwise the below line gets flagged by clippy if both clipboard and webbrowser features are disabled
        #[allow(clippy::let_and_return)]
        let parts = self.context.end_frame();

        #[cfg(feature = "clipboard")]
        handle_clipboard(&parts.0, self.clipboard.as_mut());

        #[cfg(feature = "web")]
        handle_links(&parts.0);

        parts
    }

    /// Returns the internal egui context.
    pub fn context(&self) -> CtxRef {
        self.context.clone()
    }
}

/* /// A custom event type for the winit app.
enum Event {
    RequestRedraw,
}

/// This is the repaint signal type that egui needs for requesting a repaint from another thread.
/// It sends the custom RequestRedraw event to the winit event loop.
struct ExampleRepaintSignal(std::sync::Mutex<deps::winit::event_loop::EventLoopProxy<Event>>);

impl deps::epi::RepaintSignal for ExampleRepaintSignal {
    fn request_repaint(&self) {
        self.0.lock().unwrap().send_event(Event::RequestRedraw).ok();
    }
} */

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EguiUniforms {
    screen_size: math::Vec2,
}

/// Wraps the buffers and includes additional information.
#[derive(Debug)]
struct SizedBuffer {
    buffer: wgpu::Buffer,
    size: usize,
}

pub struct EguiRenderPassResources {
    pipeline: wgpu::RenderPipeline,
    index_buffers: Vec<SizedBuffer>,
    vertex_buffers: Vec<SizedBuffer>,
    uniform_buffer: SizedBuffer,
    uniform_bind_group: wgpu::BindGroup,
    texture_bind_group_layout: wgpu::BindGroupLayout,
    texture_bind_group: Option<wgpu::BindGroup>,
    texture_version: Option<u64>,
    next_user_texture_id: u64,
    pending_user_textures: Vec<(u64, egui::Texture)>,
    user_textures: Vec<Option<wgpu::BindGroup>>,
    pub clear_color: Option<wgpu::Color>,
}

impl EguiRenderPassResources {
    fn get_texture_bind_group(&self, texture_id: egui::TextureId) -> &wgpu::BindGroup {
        match texture_id {
            egui::TextureId::Egui => self
                .texture_bind_group
                .as_ref()
                .expect("egui texture was not set before the first draw"),
            egui::TextureId::User(id) => {
                let id = id as usize;
                assert!(id < self.user_textures.len());
                &(self
                    .user_textures
                    .get(id)
                    .unwrap_or_else(|| panic!("user texture {} not found", id))
                    .as_ref()
                    .unwrap_or_else(|| panic!("user texture {} freed", id)))
            }
        }
    }

    // Assumes egui_texture contains srgb data.
    // This does not match how egui::Texture is documented as of writing, but this is how it is used for user textures.
    fn egui_texture_to_wgpu(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        egui_texture: &egui::Texture,
        label: &str,
    ) -> wgpu::BindGroup {
        let size = wgpu::Extent3d {
            width: egui_texture.width as u32,
            height: egui_texture.height as u32,
            depth_or_array_layers: 1,
        };

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(format!("{}_texture", label).as_str()),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsage::SAMPLED | wgpu::TextureUsage::COPY_DST,
        });

        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
            },
            egui_texture.pixels.as_slice(),
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(
                    std::num::NonZeroU32::new(
                        (egui_texture.pixels.len() / egui_texture.height) as u32,
                    )
                    .unwrap(),
                ),
                rows_per_image: Some(
                    std::num::NonZeroU32::new(
                        (egui_texture.pixels.len() / egui_texture.height) as u32,
                    )
                    .unwrap(),
                ),
            },
            size,
        );

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(format!("{}_texture_bind_group", label).as_str()),
            layout: &self.texture_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&wgpu::TextureViewDescriptor::default()),
                ),
            }],
        });

        bind_group
    }

    /// Registers a `wgpu::Texture` with a `egui::TextureId`.
    ///
    /// This enables the application to reference
    /// the texture inside an image ui element. This effectively enables off-screen rendering inside
    /// the egui UI. Texture must have the texture format `TextureFormat::Rgba8UnormSrgb` and
    /// Texture usage `TextureUsage::SAMPLED`.
    pub fn egui_texture_from_wgpu_texture(
        &mut self,
        device: &wgpu::Device,
        texture: &wgpu::Texture,
    ) -> egui::TextureId {
        // We've bound it here, so that we don't add it as a pending texture.
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(format!("{}_texture_bind_group", self.next_user_texture_id).as_str()),
            layout: &self.texture_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&wgpu::TextureViewDescriptor::default()),
                ),
            }],
        });
        let texture_id = egui::TextureId::User(self.next_user_texture_id);
        self.user_textures.push(Some(bind_group));
        self.next_user_texture_id += 1;

        texture_id
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, StageLabel)]
pub enum EguiStage {
    EndFrame,
    PreDraw,
    Draw,
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, SystemLabel)]
pub enum EguiSystemLabels {
    SetupRenderPass,
    EndFrame,
    UpdateTextures,
    UpdateUserTextures,
    UpdateBuffers,
    Draw,
}

pub struct EguiPlugin;

impl EguiPlugin {
    fn setup_egui_context(mut commands: Commands, surface_size_res: Res<DrawingSurfaceSize>) {
        let context = CtxRef::default();
        //context.set_style(egui::Style {
        //    visuals: egui::Visuals {
        //        dark_mode: false,
        //        ..Default::default()
        //    },

        //    ..Default::default()
        //});
        // context.set_fonts(egui::FontDefinitions::default());
        let raw_input = egui::RawInput {
            pixels_per_point: Some(surface_size_res.scale_factor as f32),
            screen_rect: Some(egui::Rect::from_min_size(
                Default::default(),
                vec2(
                    surface_size_res.size.x as f32,
                    surface_size_res.size.y as f32,
                ) / surface_size_res.scale_factor as f32,
            )),
            ..Default::default()
        };

        let platform = EguiPlatform {
            context,
            scale_factor: surface_size_res.scale_factor,
            raw_input,
            modifier_state: winit::event::ModifiersState::empty(),
            pointer_pos: Default::default(),
            #[cfg(feature = "clipboard")]
            clipboard: ClipboardContext::new().ok(),
        };
        commands.insert_resource(EguiCommandContext(platform.context()));
        commands.insert_resource(EguiFrameContext {
            _output: egui::Output::default(),
            paint_jobs: vec![],
        });
        commands.insert_resource(platform);
    }

    fn begin_frame(
        mut egui_platform: ResMut<EguiPlatform>,
        mut active_context: ResMut<EguiCommandContext>,
        mut winit_events: EventReader<WinitEvent>,
    ) {
        winit_events
            .iter()
            .for_each(|e| egui_platform.handle_event(e));
        egui_platform.begin_frame();
        active_context.0 = egui_platform.context();
    }

    fn end_frame(
        mut egui_platform: ResMut<EguiPlatform>,
        mut frame_context: ResMut<EguiFrameContext>,
        time: Res<Time>,
    ) {
        // dbg!(time.delta_t.as_secs_f64());
        // dbg!(time.since_startup.as_secs_f64());
        egui_platform.update_time(time.since_startup.as_secs_f64() + 1.);

        // End the UI frame. We could now handle the output and draw the UI with the backend.
        let (output, paint_commands) = egui_platform.end_frame();
        let paint_jobs = egui_platform.context().tessellate(paint_commands);
        *frame_context = EguiFrameContext {
            _output: output,
            paint_jobs,
        }
    }

    // - - - - render pass systems

    #[allow(clippy::too_many_arguments)]
    pub fn setup_egui_pass(
        mut commands: Commands,
        swap_chain_format: Res<SwapchainFormat>,
        gpu_device: Res<wgpu::Device>,
        asset_master: Res<AssetMaster>,
        mut shaders_assets: ResMut<AssetStorage<wgpu::ShaderModule>>,
    ) {
        let sampler = gpu_device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("egui_texture_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform_bind_group_layout =
            gpu_device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("egui_uniform_bind_group_layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStage::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            has_dynamic_offset: false,
                            min_binding_size: None,
                            ty: wgpu::BufferBindingType::Uniform,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStage::FRAGMENT,
                        ty: wgpu::BindingType::Sampler {
                            filtering: true,
                            comparison: false,
                        },
                        count: None,
                    },
                ],
            });

        let uniform_buffer = SizedBuffer {
            buffer: gpu_device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("egui_uniform_buffer"),
                contents: bytemuck::cast_slice(&[EguiUniforms {
                    screen_size: [0.0, 0.0].into(),
                }]),
                usage: wgpu::BufferUsage::UNIFORM | wgpu::BufferUsage::COPY_DST,
            }),
            size: std::mem::size_of::<EguiUniforms>(),
        };

        let uniform_bind_group = gpu_device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("egui_uniform_bind_group"),
            layout: &uniform_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer {
                        buffer: &uniform_buffer.buffer,
                        offset: 0,
                        size: None,
                    },
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let texture_bind_group_layout =
            gpu_device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("egui_texture_bind_group_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStage::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                }],
            });

        let (vs_module, fs_module) = {
            let vs_handle = shaders_assets.add(
                #[cfg(feature = "web")]
                gpu_device
                    .create_shader_module(&wgpu::include_spirv!("shader/egui-web.vert.spirv")),
                #[cfg(not(feature = "web"))]
                gpu_device.create_shader_module(&wgpu::include_spirv!("shader/egui.vert.spirv")),
            );
            let fs_handle = shaders_assets.add(
                gpu_device.create_shader_module(&wgpu::include_spirv!("shader/egui.frag.spirv")),
            );
            (
                shaders_assets.get(&vs_handle).unwrap(),
                shaders_assets.get(&fs_handle).unwrap(),
            )
        };

        let pipeline = gpu_device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("egui_pipeline"),
            layout: Some(
                &gpu_device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("egui_pipeline_layout"),
                    bind_group_layouts: &[&uniform_bind_group_layout, &texture_bind_group_layout],
                    push_constant_ranges: &[],
                },
            )),
            vertex: wgpu::VertexState {
                module: &vs_module,
                entry_point: "main",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 5 * 4,
                    step_mode: wgpu::InputStepMode::Vertex,
                    // 0: vec2 position
                    // 1: vec2 texture coordinates
                    // 2: uint color
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &fs_module,
                entry_point: "main",
                // targets: &[swap_chain_format.0.clone().into()],
                targets: &[wgpu::ColorTargetState {
                    blend: Some(wgpu::BlendState{
                        color: wgpu::BlendComponent{
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    format: swap_chain_format.0.clone(),
                    write_mask: wgpu::ColorWrite::ALL,
                }],
            }),
            primitive: wgpu::PrimitiveState{
                //front_face: wgpu::FrontFace::Cw,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
        });
        /*
        let shader = {
            let shader_path = PathBuf::from("shaders/egui.wgsl");
            let shader_source: PlaintextFile =
                asset_master.loader.load_asset(&shader_path).unwrap();

            let handle = shaders_assets.set_by_id(
                AssetId::Path(Cow::Owned(shader_path)),
                gpu_device.create_shader_module(&wgpu::ShaderModuleDescriptor {
                    label: Some("egui_shader"),
                    source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(&shader_source.content[..])),
                    flags: wgpu::ShaderFlags::all(),
                }),
            );
            shaders_assets.get(&handle).unwrap()
        };
        let pipeline = gpu_device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("egui_pipeline"),
            layout: Some(
                &gpu_device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("egui_pipeline_layout"),
                    bind_group_layouts: &[&uniform_bind_group_layout, &texture_bind_group_layout],
                    push_constant_ranges: &[],
                },
            )),
            vertex: wgpu::VertexState {
                #[cfg(feature = "web")]
                entry_point: "vs_main_web",
                #[cfg(not(feature = "web"))]
                entry_point: "vs_main",
                module: shader,
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 5 * 4,
                    step_mode: wgpu::InputStepMode::Vertex,
                    // 0: vec2 position
                    // 1: vec2 texture coordinates
                    // 2: uint color
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32],
                }],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_main",
                targets: &[wgpu::ColorTargetState {
                    blend: Some(wgpu::BlendState{
                        color: wgpu::BlendComponent{
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    format: swap_chain_format.0.clone(),
                    write_mask: wgpu::ColorWrite::ALL,
                }],
            }),
        });
        deps::tracing::info!("we're here");
        */

        commands.insert_resource(EguiRenderPassResources {
            pipeline,
            vertex_buffers: Vec::with_capacity(64),
            index_buffers: Vec::with_capacity(64),
            uniform_buffer,
            uniform_bind_group,
            texture_bind_group_layout,
            texture_version: None,
            texture_bind_group: None,
            next_user_texture_id: 0,
            pending_user_textures: Vec::new(),
            user_textures: Vec::new(),
            // clear_color: Some(wgpu::Color::WHITE),
            clear_color: None,
        });
    }

    /// Updates the texture used by egui for the fonts etc. Should be called before `execute()`.
    pub fn update_texture(
        mut egui_res: ResMut<EguiRenderPassResources>,
        cmd_queue: Res<wgpu::Queue>,
        gpu_device: Res<wgpu::Device>,
        egui_context: Res<EguiCommandContext>,
    ) {
        let egui_texture = egui_context.texture();
        // Don't update the texture if it hasn't changed.
        if egui_res.texture_version == Some(egui_texture.version) {
            return;
        }
        deps::tracing::info!("updating texture");
        // we need to convert the texture into rgba_srgb format
        let mut pixels: Vec<u8> = Vec::with_capacity(egui_texture.pixels.len() * 4);
        for srgba in egui_texture.srgba_pixels() {
            pixels.push(srgba.r());
            pixels.push(srgba.g());
            pixels.push(srgba.b());
            pixels.push(srgba.a());
        }
        let egui_texture = egui::Texture {
            version: egui_texture.version,
            width: egui_texture.width,
            height: egui_texture.height,
            pixels,
        };
        let bind_group =
            egui_res.egui_texture_to_wgpu(&gpu_device, &cmd_queue, &egui_texture, "egui");

        egui_res.texture_version = Some(egui_texture.version);
        egui_res.texture_bind_group = Some(bind_group);
    }

    /// Updates the user textures that the app allocated. Should be called before `execute()`.
    pub fn update_user_textures(
        mut egui_res: ResMut<EguiRenderPassResources>,
        cmd_queue: Res<wgpu::Queue>,
        gpu_device: Res<wgpu::Device>,
    ) {
        let pending_user_textures = std::mem::take(&mut egui_res.pending_user_textures);
        for (id, texture) in pending_user_textures {
            let bind_group = egui_res.egui_texture_to_wgpu(
                &gpu_device,
                &cmd_queue,
                &texture,
                format!("user_texture{}", id).as_str(),
            );
            egui_res.user_textures.push(Some(bind_group));
        }
    }

    /// Uploads the uniform, vertex and index data used by the render pass. Should run before `draw`.
    pub fn update_buffers(
        mut egui_res: ResMut<EguiRenderPassResources>,
        cmd_queue: Res<wgpu::Queue>,
        gpu_device: Res<wgpu::Device>,
        surface_size_res: Res<DrawingSurfaceSize>,
        egui_frame_context: Res<EguiFrameContext>,
    ) {
        let index_size = egui_res.index_buffers.len();
        let vertex_size = egui_res.vertex_buffers.len();

        let logical_size = surface_size_res.logical_size();

        update_buffer(
            &mut egui_res,
            &gpu_device,
            &cmd_queue,
            BufferType::Uniform,
            0,
            deps::bytemuck::cast_slice(&[EguiUniforms {
                screen_size: logical_size.as_f32(),
            }]),
        );

        for (i, egui::ClippedMesh(_, mesh)) in egui_frame_context.paint_jobs.iter().enumerate() {
            // update index buffers
            let data: &[u8] = deps::bytemuck::cast_slice(&mesh.indices);
            if i < index_size {
                update_buffer(
                    &mut egui_res,
                    &gpu_device,
                    &cmd_queue,
                    BufferType::Index,
                    i,
                    data,
                )
            } else {
                let buffer = gpu_device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("egui_index_buffer"),
                    contents: data,
                    usage: wgpu::BufferUsage::INDEX | wgpu::BufferUsage::COPY_DST,
                });
                egui_res.index_buffers.push(SizedBuffer {
                    buffer,
                    size: data.len(),
                });
            }

            // update vertex buffers
            let data: &[u8] = as_byte_slice(&mesh.vertices);
            if i < vertex_size {
                update_buffer(
                    &mut egui_res,
                    &gpu_device,
                    &cmd_queue,
                    BufferType::Vertex,
                    i,
                    data,
                )
            } else {
                let buffer = gpu_device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("egui_vertex_buffer"),
                    contents: data,
                    usage: wgpu::BufferUsage::VERTEX | wgpu::BufferUsage::COPY_DST,
                });

                egui_res.vertex_buffers.push(SizedBuffer {
                    buffer,
                    size: data.len(),
                });
            }
        }

        /// Enum for selecting the right buffer type.
        #[derive(Debug)]
        enum BufferType {
            Uniform,
            Index,
            Vertex,
        }

        /// Updates the buffers used by egui. Will properly re-size the buffers if needed.
        fn update_buffer(
            egui_res: &mut EguiRenderPassResources,
            device: &wgpu::Device,
            queue: &wgpu::Queue,
            buffer_type: BufferType,
            index: usize,
            data: &[u8],
        ) {
            let (buffer, storage, name) = match buffer_type {
                BufferType::Index => (
                    &mut egui_res.index_buffers[index],
                    wgpu::BufferUsage::INDEX,
                    "index",
                ),
                BufferType::Vertex => (
                    &mut egui_res.vertex_buffers[index],
                    wgpu::BufferUsage::VERTEX,
                    "vertex",
                ),
                BufferType::Uniform => (
                    &mut egui_res.uniform_buffer,
                    wgpu::BufferUsage::UNIFORM,
                    "uniform",
                ),
            };

            if data.len() > buffer.size {
                buffer.size = data.len();
                buffer.buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(format!("egui_{}_buffer", name).as_str()),
                    contents: &data,
                    usage: storage | wgpu::BufferUsage::COPY_DST,
                });
            } else {
                queue.write_buffer(&buffer.buffer, 0, data);
            }
        }
    }

    #[allow(clippy::too_many_arguments, unused_parens)]
    pub fn draw(
        mut active_render_context: NonSendMut<ActiveRenderContext>,
        egui_res: Res<EguiRenderPassResources>,
        surface_size_res: Res<DrawingSurfaceSize>,
        egui_frame_context: Res<EguiFrameContext>,
    ) {
        let load_operation = if let Some(color) = egui_res.clear_color {
            wgpu::LoadOp::Clear(color)
        } else {
            wgpu::LoadOp::Load
        };
        let swapchain_frame = active_render_context.swapchain_frame.take().unwrap();
        {
            let mut pass = active_render_context
                .cmd_encoder
                .as_mut()
                .unwrap()
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[wgpu::RenderPassColorAttachment {
                        view: &swapchain_frame.output.view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: load_operation,
                            store: true,
                        },
                    }],
                    depth_stencil_attachment: None,
                    label: Some("egui main render pass"),
                });
            pass.push_debug_group("egui_pass");
            pass.set_pipeline(&egui_res.pipeline);

            pass.set_bind_group(0, &egui_res.uniform_bind_group, &[]);

            let scale_factor = surface_size_res.scale_factor as f32;
            let physical_width = surface_size_res.size.x;
            let physical_height = surface_size_res.size.y;

            for ((egui::ClippedMesh(clip_rect, mesh), vertex_buffer), index_buffer) in
                egui_frame_context
                    .paint_jobs
                    .iter()
                    .zip(egui_res.vertex_buffers.iter())
                    .zip(egui_res.index_buffers.iter())
            {
                // Transform clip rect to physical pixels.
                let clip_min_x = scale_factor * clip_rect.min.x;
                let clip_min_y = scale_factor * clip_rect.min.y;
                let clip_max_x = scale_factor * clip_rect.max.x;
                let clip_max_y = scale_factor * clip_rect.max.y;

                // Make sure clip rect can fit within an `u32`.
                let clip_min_x = clip_min_x.clamp(0.0, physical_width as f32);
                let clip_min_y = clip_min_y.clamp(0.0, physical_height as f32);
                let clip_max_x = clip_max_x.clamp(clip_min_x, physical_width as f32);
                let clip_max_y = clip_max_y.clamp(clip_min_y, physical_height as f32);

                let clip_min_x = clip_min_x.round() as u32;
                let clip_min_y = clip_min_y.round() as u32;
                let clip_max_x = clip_max_x.round() as u32;
                let clip_max_y = clip_max_y.round() as u32;

                let width = (clip_max_x - clip_min_x).max(1);
                let height = (clip_max_y - clip_min_y).max(1);

                {
                    // clip scissor rectangle to target size
                    let x = clip_min_x.min(physical_width);
                    let y = clip_min_y.min(physical_height);
                    let width = width.min(physical_width - x);
                    let height = height.min(physical_height - y);

                    // skip rendering with zero-sized clip areas
                    if width == 0 || height == 0 {
                        continue;
                    }

                    pass.set_scissor_rect(x, y, width, height);
                }
                pass.set_bind_group(1, egui_res.get_texture_bind_group(mesh.texture_id), &[]);

                pass.set_index_buffer(index_buffer.buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.set_vertex_buffer(0, vertex_buffer.buffer.slice(..));
                pass.draw_indexed(0..mesh.indices.len() as u32, 0, 0..1);
            }

            pass.pop_debug_group();
        }
        active_render_context
            .swapchain_frame
            .replace(swapchain_frame);
        /*
        // Begin to draw the UI frame.
        let egui_start = Instant::now();
        egui_res.platform.begin_frame();


        // End the UI frame. We could now handle the output and draw the UI with the backend.
        let (_output, paint_commands) = egui_res.platform.end_frame();
        let paint_jobs = platform.context().tessellate(paint_commands);

        egui_res.render_pass.update_texture(
            &gpu_device,
            &cmd_queue,
            &egui_res.platform.context().texture(),
        );
        egui_res
            .render_pass
            .update_user_textures(&gpu_device, &cmd_queue);
        egui_res.render_pass.update_buffers(
            &mut gpu_device,
            &mut cmd_queue,
            &paint_jobs,
            &screen_descriptor,
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("encoder"),
        });

        // Record all render passes.
        egui_res.render_pass
            ..execute(
                &mut encoder,
                &output_frame.output.view,
                &paint_jobs,
                &screen_descriptor,
                Some(wgpu::Color::BLACK),
            ); */
    }
}

impl Plugin for EguiPlugin {
    fn build(&self, app: &mut AppBevy) {
        app.add_startup_system(
            crate::StartupStage::SetupScaffolding,
            Self::setup_egui_context.system(),
        )
        .add_startup_system(
            crate::StartupStage::SetupSystems,
            Self::setup_egui_pass
                .system()
                .label(EguiSystemLabels::SetupRenderPass),
        );
        app.schedule
            .add_system_to_stage(CoreStage::First, Self::begin_frame.system())
            .stage(RenderStage::Draw, |schedule: &mut Schedule| {
                schedule
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        Self::end_frame.system().label(EguiSystemLabels::EndFrame),
                    )
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        Self::update_texture
                            .system()
                            .label(EguiSystemLabels::UpdateTextures)
                            .after(EguiSystemLabels::EndFrame),
                    )
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        Self::update_user_textures
                            .system()
                            .label(EguiSystemLabels::UpdateUserTextures)
                            .after(EguiSystemLabels::UpdateTextures),
                    )
                    .add_system_to_stage(
                        RenderStage::PreDraw,
                        Self::update_buffers
                            .system()
                            .label(EguiSystemLabels::UpdateBuffers)
                            .after(EguiSystemLabels::UpdateUserTextures),
                    )
                    .add_system_to_stage(
                        RenderStage::Draw,
                        Self::draw
                            .system()
                            .label(EguiSystemLabels::Draw)
                            .after(RendererPassSystemLabels::Draw),
                    )
            });
    }
}

/// Translates winit to egui keycodes.
#[inline]
fn winit_to_egui_key_code(key: VirtualKeyCode) -> Option<egui::Key> {
    Some(match key {
        VirtualKeyCode::Escape => Key::Escape,
        VirtualKeyCode::Insert => Key::Insert,
        VirtualKeyCode::Home => Key::Home,
        VirtualKeyCode::Delete => Key::Delete,
        VirtualKeyCode::End => Key::End,
        VirtualKeyCode::PageDown => Key::PageDown,
        VirtualKeyCode::PageUp => Key::PageUp,
        VirtualKeyCode::Left => Key::ArrowLeft,
        VirtualKeyCode::Up => Key::ArrowUp,
        VirtualKeyCode::Right => Key::ArrowRight,
        VirtualKeyCode::Down => Key::ArrowDown,
        VirtualKeyCode::Back => Key::Backspace,
        VirtualKeyCode::Return => Key::Enter,
        VirtualKeyCode::Tab => Key::Tab,
        VirtualKeyCode::Space => Key::Space,

        VirtualKeyCode::A => Key::A,
        VirtualKeyCode::K => Key::K,
        VirtualKeyCode::U => Key::U,
        VirtualKeyCode::W => Key::W,
        VirtualKeyCode::Z => Key::Z,

        _ => {
            return None;
        }
    })
}

/// Translates winit to egui modifier keys.
#[inline]
fn winit_to_egui_modifiers(modifiers: ModifiersState) -> egui::Modifiers {
    egui::Modifiers {
        alt: modifiers.alt(),
        ctrl: modifiers.ctrl(),
        shift: modifiers.shift(),
        #[cfg(target_os = "macos")]
        mac_cmd: modifiers.logo(),
        #[cfg(target_os = "macos")]
        command: modifiers.logo(),
        #[cfg(not(target_os = "macos"))]
        mac_cmd: false,
        #[cfg(not(target_os = "macos"))]
        command: modifiers.ctrl(),
    }
}

/// We only want printable characters and ignore all special keys.
#[inline]
fn is_printable(chr: char) -> bool {
    let is_in_private_use_area = '\u{e000}' <= chr && chr <= '\u{f8ff}'
        || '\u{f0000}' <= chr && chr <= '\u{ffffd}'
        || '\u{100000}' <= chr && chr <= '\u{10fffd}';

    !is_in_private_use_area && !chr.is_ascii_control()
}

// Needed since we can't use bytemuck for external types.
fn as_byte_slice<T>(slice: &[T]) -> &[u8] {
    let len = slice.len() * std::mem::size_of::<T>();
    let ptr = slice.as_ptr() as *const u8;
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

/* use std::iter;
use std::time::Instant;

use chrono::Timelike;
use egui::FontDefinitions;
use egui_wgpu_backend::{RenderPass, ScreenDescriptor};
use egui_winit_platform::{Platform, PlatformDescriptor};
use epi::*;
use futures_lite::future::block_on;
use winit::event::Event::*;
use winit::event_loop::ControlFlow;

const INITIAL_WIDTH: u32 = 1920;
const INITIAL_HEIGHT: u32 = 1080;
const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;

/// A custom event type for the winit app.
enum Event {
    RequestRedraw,
}

/// This is the repaint signal type that egui needs for requesting a repaint from another thread.
/// It sends the custom RequestRedraw event to the winit event loop.
struct ExampleRepaintSignal(std::sync::Mutex<winit::event_loop::EventLoopProxy<Event>>);

impl epi::RepaintSignal for ExampleRepaintSignal {
    fn request_repaint(&self) {
        self.0.lock().unwrap().send_event(Event::RequestRedraw).ok();
    }
}

/// A simple egui + wgpu + winit based example.
fn main() {
    let event_loop = winit::event_loop::EventLoop::with_user_event();
    let window = winit::window::WindowBuilder::new()
        .with_decorations(true)
        .with_resizable(true)
        .with_transparent(false)
        .with_title("egui-wgpu_winit example")
        .with_inner_size(winit::dpi::PhysicalSize {
            width: INITIAL_WIDTH,
            height: INITIAL_HEIGHT,
        })
        .build(&event_loop)
        .unwrap();

    let instance = wgpu::Instance::new(wgpu::BackendBit::PRIMARY);
    let surface = unsafe { instance.create_surface(&window) };

    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
    }))
    .unwrap();

    let (mut device, mut queue) = block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            features: wgpu::Features::default(),
            limits: wgpu::Limits::default(),
            label: None,
        },
        None,
    ))
    .unwrap();

    let size = window.inner_size();
    let mut sc_desc = wgpu::SwapChainDescriptor {
        usage: wgpu::TextureUsage::RENDER_ATTACHMENT,
        format: OUTPUT_FORMAT,
        width: size.width as u32,
        height: size.height as u32,
        present_mode: wgpu::PresentMode::Mailbox,
    };
    let mut swap_chain = device.create_swap_chain(&surface, &sc_desc);

    let repaint_signal = std::sync::Arc::new(ExampleRepaintSignal(std::sync::Mutex::new(
        event_loop.create_proxy(),
    )));

    // We use the egui_winit_platform crate as the platform.
    let mut platform = Platform::new(PlatformDescriptor {
        physical_width: size.width as u32,
        physical_height: size.height as u32,
        scale_factor: window.scale_factor(),
        font_definitions: FontDefinitions::default(),
        style: Default::default(),
    });

    // We use the egui_wgpu_backend crate as the render backend.
    let mut egui_rpass = RenderPass::new(&device, OUTPUT_FORMAT);

    // Display the demo application that ships with egui.
    let mut demo_app = egui_demo_lib::WrapApp::default();

    let start_time = Instant::now();
    let mut previous_frame_time = None;
    event_loop.run(move |event, _, control_flow| {
        // Pass the winit events to the platform integration.
        platform.handle_event(&event);

        match event {
            RedrawRequested(..) => {
                platform.update_time(start_time.elapsed().as_secs_f64());

                let output_frame = match swap_chain.get_current_frame() {
                    Ok(frame) => frame,
                    Err(e) => {
                        eprintln!("Dropped frame with error: {}", e);
                        return;
                    }
                };

                // Begin to draw the UI frame.
                let egui_start = Instant::now();
                platform.begin_frame();
                let mut app_output = epi::backend::AppOutput::default();

                let mut frame = epi::backend::FrameBuilder {
                    info: epi::IntegrationInfo {
                        web_info: None,
                        cpu_usage: previous_frame_time,
                        seconds_since_midnight: Some(seconds_since_midnight()),
                        native_pixels_per_point: Some(window.scale_factor() as _),
                    },
                    tex_allocator: Some(&mut egui_rpass),
                    output: &mut app_output,
                    repaint_signal: repaint_signal.clone(),
                }
                .build();

                // Draw the demo application.
                demo_app.update(&platform.context(), &mut frame);

                // End the UI frame. We could now handle the output and draw the UI with the backend.
                let (_output, paint_commands) = platform.end_frame();
                let paint_jobs = platform.context().tessellate(paint_commands);

                let frame_time = (Instant::now() - egui_start).as_secs_f64() as f32;
                previous_frame_time = Some(frame_time);

                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("encoder"),
                });

                // Upload all resources for the GPU.
                let screen_descriptor = ScreenDescriptor {
                    physical_width: sc_desc.width,
                    physical_height: sc_desc.height,
                    scale_factor: window.scale_factor() as f32,
                };
                egui_rpass.update_texture(&device, &queue, &platform.context().texture());
                egui_rpass.update_user_textures(&device, &queue);
                egui_rpass.update_buffers(&mut device, &mut queue, &paint_jobs, &screen_descriptor);

                // Record all render passes.
                egui_rpass.execute(
                    &mut encoder,
                    &output_frame.output.view,
                    &paint_jobs,
                    &screen_descriptor,
                    Some(wgpu::Color::BLACK),
                );

                // Submit the commands.
                queue.submit(iter::once(encoder.finish()));
                *control_flow = ControlFlow::Poll;
            }
            MainEventsCleared | UserEvent(Event::RequestRedraw) => {
                window.request_redraw();
            }
            WindowEvent { event, .. } => match event {
                winit::event::WindowEvent::Resized(size) => {
                    sc_desc.width = size.width;
                    sc_desc.height = size.height;
                    swap_chain = device.create_swap_chain(&surface, &sc_desc);
                }
                winit::event::WindowEvent::CloseRequested => {
                    *control_flow = ControlFlow::Exit;
                }
                _ => {}
            },
            _ => (),
        }
    });
}

/// Time of day as seconds since midnight. Used for clock in demo app.
pub fn seconds_since_midnight() -> f64 {
    let time = chrono::Local::now().time();
    time.num_seconds_from_midnight() as f64 + 1e-9 * (time.nanosecond() as f64)
} */
