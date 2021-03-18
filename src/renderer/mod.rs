use deps::{
    anyhow::{Error, Result},
    glam,
    wgpu::{self, util::DeviceExt},
    winit::*,
};
pub mod camera;
pub mod model;
pub mod render_pass;
pub mod transform;

#[allow(dead_code)]
pub struct Renderer {
    wgpu_instance: wgpu::Instance,
    swap_chain: wgpu::SwapChain,
    swap_chain_desc: wgpu::SwapChainDescriptor,
    drawing_surface: wgpu::Surface,
    wgpu_adapter: wgpu::Adapter,
    pub cmd_queue: wgpu::Queue,
    pub gpu_device: wgpu::Device,
    clear_color: wgpu::Color,
    surface_size: glam::UVec2,
    swapchain_format: wgpu::TextureFormat,
}

pub struct RenderPassBundle {
    pub render_pass: Box<dyn render_pass::RenderPass>,
    pub vertex_buffers: Vec<render_pass::VertexBuffer>,
    pub bind_groups: Vec<render_pass::ActiveBindGroup>,
}

impl Renderer {
    pub async fn new(window: &window::Window) -> Result<Self> {
        let surface_size = {
            let window_size = window.inner_size();
            glam::uvec2(window_size.width, window_size.height)
        };
        // -- setup devices

        // The instance is a handle to our GPU
        // BackendBit::PRIMARY => Vulkan + Metal + DX12 + Browser WebGPU
        let wgpu_instance = wgpu::Instance::new(wgpu::BackendBit::PRIMARY);
        let drawing_surface = unsafe { wgpu_instance.create_surface(window) };
        let wgpu_adapter = wgpu_instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                compatible_surface: Some(&drawing_surface),
            })
            .await
            .ok_or_else(|| Error::msg("unable to request adapter"))?;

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
            .await?;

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

        Ok(Self {
            wgpu_instance,
            swap_chain_desc,
            swap_chain,
            drawing_surface,
            wgpu_adapter,
            gpu_device,
            cmd_queue,
            clear_color: wgpu::Color {
                ..Default::default()
            },
            surface_size,
            swapchain_format,
        })
    }

    pub fn create_buffer(&self, desc: &wgpu::util::BufferInitDescriptor) -> wgpu::Buffer {
        self.gpu_device.create_buffer_init(desc)
    }
    pub fn draw(&self, passes: &mut [RenderPassBundle]) -> Result<(), wgpu::SwapChainError> {
        let frame = self.swap_chain.get_current_frame()?.output;
        let mut cmd_encoder = self
            .gpu_device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        for RenderPassBundle {
            render_pass,
            vertex_buffers,
            bind_groups,
        } in passes
        {
            render_pass.draw(
                self,
                &mut cmd_encoder,
                &frame.view,
                &vertex_buffers[..],
                &bind_groups[..],
            );
        }
        self.cmd_queue.submit(Some(cmd_encoder.finish()));
        Ok(())
    }

    pub fn resize_window(&mut self, new_size: impl Into<[u32; 2]>) {
        let surface_size: glam::UVec2 = (new_size.into()).into();
        self.surface_size = surface_size;
        self.swap_chain_desc.width = surface_size.x;
        self.swap_chain_desc.height = surface_size.y;
        self.swap_chain = self
            .gpu_device
            .create_swap_chain(&self.drawing_surface, &self.swap_chain_desc);
    }
}
