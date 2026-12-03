//! Size baseline shared by the GPU probes: a wgpu device and a target
//! texture, which the library has whichever renderer it picks.

/// A device, a queue and an `Rgba8Unorm` target with `usage`.
#[must_use]
pub fn device(usage: wgpu::TextureUsages) -> Option<(wgpu::Device, wgpu::Queue, wgpu::Texture)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 256,
            height: 256,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: usage | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    Some((device, queue, texture))
}
