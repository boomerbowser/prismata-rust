//! A wgpu device on a named backend, with validation errors caught rather
//! than panicking (wgpu 30 panics on an uncaptured error by default, S-07),
//! and texture read-back.

use std::sync::{Arc, Mutex};

use s05_scene::Rgba;

/// A backend of the device matrix that wgpu can reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// Apple's Metal.
    Metal,
    /// Vulkan (here: lavapipe, or the Pixel's driver).
    Vulkan,
    /// OpenGL ES through wgpu's GL backend (here: llvmpipe).
    Gl,
    /// Direct3D 12 on a real adapter.
    Dx12,
    /// Direct3D 12 on WARP, Windows' software adapter.
    Warp,
}

impl Backend {
    /// Parses a command-line name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "metal" => Self::Metal,
            "vulkan" => Self::Vulkan,
            "gl" => Self::Gl,
            "dx12" => Self::Dx12,
            "warp" => Self::Warp,
            _ => return None,
        })
    }

    fn backends(self) -> wgpu::Backends {
        match self {
            Self::Metal => wgpu::Backends::METAL,
            Self::Vulkan => wgpu::Backends::VULKAN,
            Self::Gl => wgpu::Backends::GL,
            Self::Dx12 | Self::Warp => wgpu::Backends::DX12,
        }
    }
}

/// A device and what is known of it.
pub struct Gpu {
    /// The device.
    pub device: wgpu::Device,
    /// Its queue.
    pub queue: wgpu::Queue,
    /// The adapter's name, driver and type, for the tables.
    pub adapter: String,
    /// Whether the adapter has compute shaders (OpenGL ES 3.0 does not).
    pub compute: bool,
    /// The first validation or out-of-memory error since the last `take_error`.
    errors: Arc<Mutex<Option<String>>>,
}

impl Gpu {
    /// Opens `backend`. On the GL backend wgpu asks for OpenGL ES; under
    /// Mesa, `MESA_GLES_VERSION_OVERRIDE=3.0` makes it a 3.0 device with no
    /// compute shaders, like the television class.
    ///
    /// # Errors
    /// When there is no such adapter, or no device on it.
    pub fn open(backend: Backend) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: backend.backends(),
            flags: wgpu::InstanceFlags::from_env_or_default(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: backend == Backend::Warp,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("no {backend:?} adapter: {e}"))?;
        let info = adapter.get_info();
        let downlevel = adapter.get_downlevel_capabilities();
        let compute = downlevel
            .flags
            .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("s05"),
            required_features: wgpu::Features::empty(),
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| format!("no device: {e}"))?;
        let errors: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let sink = Arc::clone(&errors);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            if let Ok(mut slot) = sink.lock() {
                slot.get_or_insert_with(|| error.to_string());
            }
        }));
        Ok(Self {
            device,
            queue,
            adapter: format!(
                "{} ({:?}, {}, {})",
                info.name, info.device_type, info.driver, info.driver_info
            ),
            compute,
            errors,
        })
    }

    /// Takes the first error raised since the last call.
    pub fn take_error(&self) -> Option<String> {
        self.errors.lock().ok().and_then(|mut slot| slot.take())
    }

    /// A target texture.
    #[must_use]
    pub fn target(&self, width: u32, height: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("s05 target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Not an sRGB format: the values are kept as encoded, so they can
            // be compared with the encoded-sRGB reference byte for byte.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: usage | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// Waits for the queue to drain.
    pub fn wait(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// Reads `texture` back.
    ///
    /// # Errors
    /// When the buffer cannot be mapped.
    pub fn read(&self, texture: &wgpu::Texture) -> Result<Rgba, String> {
        let width = texture.width();
        let height = texture.height();
        let row = (width * 4).next_multiple_of(256);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("s05 read-back"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.wait();
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let mapped = buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|e| e.to_string())?;
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for chunk in mapped.chunks_exact(row as usize) {
            data.extend_from_slice(chunk.get(..(width * 4) as usize).unwrap_or_default());
        }
        drop(mapped);
        buffer.unmap();
        Ok(Rgba {
            width,
            height,
            data,
        })
    }

    /// Uploads a CPU renderer's pixels into `texture`: what a CPU candidate
    /// costs to reach the compositor.
    pub fn upload(&self, texture: &wgpu::Texture, image: &Rgba) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &image.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * 4),
                rows_per_image: None,
            },
            texture.size(),
        );
    }
}
