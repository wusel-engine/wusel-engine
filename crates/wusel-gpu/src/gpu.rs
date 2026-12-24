//! wgpu device setup shared by the window and offscreen (screenshot) paths.

use anyhow::{Context, Result};

#[derive(Clone)]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// Card, interface and driver (for crash reports).
    pub name: String,
}

impl Gpu {
    pub fn new(
        compatible_surface: Option<&wgpu::Surface<'_>>,
        instance: wgpu::Instance,
    ) -> Result<Self> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .context("no suitable GPU adapter")?;
        let info = adapter.get_info();
        log::info!("GPU: {info:?}");
        let name = format!("{} ({:?}, {})", info.name, info.backend, info.driver);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("wusel-engine"),
                // for finer pictures (fine.rs), where the card has it
                required_features: adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC,
                required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
                // (otherwise it takes 200 MB before there is anything, and more in such steps; and
                // with `MemoryUsage` still 64 MB for the next small picture)
                memory_hints: wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: 8 << 20..16 << 20 },
                ..Default::default()
            }))?;
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            name,
        })
    }

    /// Instance for offscreen use, or for a window when given winit's display handle.
    pub fn instance(display: Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>) -> wgpu::Instance {
        let mut desc = match display {
            Some(d) => wgpu::InstanceDescriptor::new_with_display_handle_from_env(d),
            None => wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
        };
        if wgpu::Backends::from_env().is_none() {
            desc.backends = wgpu::Backends::PRIMARY;
        }
        wgpu::Instance::new(desc)
    }
}
