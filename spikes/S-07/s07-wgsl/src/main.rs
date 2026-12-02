//! Spike S-07: `resin-caustics` ported to WGSL and drawn through wgpu on this
//! Mac's Metal backend.
//!
//! Three frames of a 512×160 Resin control (radius 0.5, a pill):
//! 1. the ground alone, as a surface with no shader attached;
//! 2. the ground with the caustics composited at rest (`u_progress` 0);
//! 3. the ground with the caustics mid-motion (`u_progress` 0.6).
//!
//! The manifest's principle is that a shader never alters a resting
//! appearance, so 2 must equal 1 byte for byte, and 3 must differ (or the port
//! paints nothing at all). Composited with `screen`, as the manifest declares,
//! in encoded sRGB (design ADR 004). Throwaway.

use std::process::ExitCode;

const WIDTH: u32 = 512;
const HEIGHT: u32 = 160;

fn main() -> ExitCode {
    match pollster::block_on(run()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("s07-wgsl: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The manifest's uniforms, in declared order, padded as WGSL lays them out.
fn uniforms(time: f32, progress: f32) -> [f32; 16] {
    #[allow(clippy::cast_precision_loss, reason = "512 and 160 are exact in f32")]
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    [
        time, 0.0, // u_time, pad to vec2 alignment
        w, h,        // u_resolution
        0.5,      // u_radius: a pill
        progress, // u_progress
        0.0,      // u_pressure
        0.0,      // pad to vec2 alignment
        0.5, 0.5, // u_contact: the centre
        0.0, 0.0, // pad to vec3 alignment
        0.55, 0.35, 0.95, // u_tint
        1.0,  // u_intensity
    ]
}

#[allow(
    clippy::too_many_lines,
    reason = "a spike's whole GPU setup, kept in reading order"
)]
async fn run() -> Result<(), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::METAL,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no Metal adapter: {e}"))?;
    let info = adapter.get_info();
    println!(
        "adapter: {} ({:?}, {:?})",
        info.name, info.backend, info.device_type
    );
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("s07"),
            ..Default::default()
        })
        .await
        .map_err(|e| format!("device: {e}"))?;

    let source = include_str!("resin-caustics.wgsl");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("resin-caustics"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });

    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());

    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("uniforms"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("layout"),
        bind_group_layouts: &[Some(&layout)],
        ..Default::default()
    });

    // `screen` for a premultiplied source: dst + src·(1 − dst). Alpha untouched.
    let screen = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::OneMinusDst,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    };
    let pipeline = |entry: &str, blend: Option<wgpu::BlendState>| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let ground = pipeline("ground", None);
    let caustics = pipeline("fs", Some(screen));

    let draw = |progress: Option<f32>| -> Result<Vec<u8>, String> {
        let bytes: Vec<u8> = uniforms(0.4, progress.unwrap_or(0.0))
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &bytes);
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("uniforms"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let row = WIDTH * 4; // 2048: wgpu needs a multiple of 256
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(row * HEIGHT),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &bind, &[]);
            pass.set_pipeline(&ground);
            pass.draw(0..3, 0..1);
            if progress.is_some() {
                pass.set_pipeline(&caustics);
                pass.draw(0..3, 0..1);
            }
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(HEIGHT),
                },
            },
            wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| format!("poll: {e}"))?;
        let data = slice
            .get_mapped_range()
            .map_err(|e| format!("map: {e}"))?
            .to_vec();
        Ok(data)
    };

    let bare = draw(None)?;
    let rest = draw(Some(0.0))?;
    let moving = draw(Some(0.6))?;
    let differ = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x != y).count();
    let rest_differs = differ(&bare, &rest);
    let moving_differs = differ(&bare, &moving);
    let peak = bare
        .iter()
        .zip(&moving)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0);
    // Evidence: the moving frame as a binary PPM (no image crate needed).
    let out = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spikes/figures/S-07-caustics-moving.ppm"
    );
    let mut ppm = format!("P6 {WIDTH} {HEIGHT} 255\n").into_bytes();
    ppm.extend(moving.chunks(4).flat_map(|px| px.iter().take(3).copied()));
    std::fs::write(out, ppm).map_err(|e| format!("{out}: {e}"))?;
    println!(
        "rest frame vs no shader: {rest_differs} of {} pixels differ",
        WIDTH * HEIGHT
    );
    println!(
        "moving frame (u_progress 0.6) vs no shader: {moving_differs} pixels differ, largest channel change {peak}/255"
    );
    if rest_differs == 0 && moving_differs > 0 {
        Ok(())
    } else {
        Err("the rest frame changed, or the shader painted nothing".to_owned())
    }
}
