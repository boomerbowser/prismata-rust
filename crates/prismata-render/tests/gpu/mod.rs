//! A device to draw with, where there is one, and its pictures read back.

use prismata_render::wgpu;

pub(crate) struct Picture {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) rgb: Vec<[f32; 3]>,
}

/// A device, asked for no more than OpenGL ES 3.0 has. Nothing where there is none.
pub(crate) fn device() -> Option<(wgpu::Device, wgpu::Queue, String)> {
    let mut how = wgpu::InstanceDescriptor::new_without_display_handle();
    if let Ok(backend) = std::env::var("WGPU_BACKEND") {
        how.backends = wgpu::Backends::from_comma_list(&backend);
    }
    let instance = wgpu::Instance::new(how);
    let wants = wgpu::RequestAdapterOptions::default();
    let adapter = pollster::block_on(instance.request_adapter(&wants)).ok()?;
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let wants = wgpu::DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&wants)).ok()?;
    let info = adapter.get_info();
    Some((device, queue, format!("{} ({})", info.name, info.backend)))
}

pub(crate) fn read(device: &wgpu::Device, queue: &wgpu::Queue, of: &wgpu::Texture) -> Picture {
    let (width, height) = (of.width(), of.height());
    let row = (width * 4).next_multiple_of(256);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        of.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        of.size(),
    );
    queue.submit([encoder.finish()]);
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range().unwrap().to_vec();
    let rows = bytes.chunks_exact(row as usize);
    let rgb = rows.flat_map(|r| {
        let pixels = r[..(width * 4) as usize].as_chunks::<4>().0;
        pixels
            .iter()
            .map(|p| [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])])
    });
    Picture {
        width: width as usize,
        height: height as usize,
        rgb: rgb.collect(),
    }
}
