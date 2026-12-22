//! The compositor: one pass over the target, broken wherever glass needs what is beneath it.
use crate::scene::{Board, Op, SLOTS};
use crate::words::Words;
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blur {
    /// Each pane blurs its own pixels at full size: the reference.
    Exact,
    /// Each pane blurs its own pixels, reduced first.
    Own,
    /// One blur of the whole target, as design 02 §3's shared pyramid at its best.
    Shared,
    /// `lite`: no sample. Panes show a frozen copy of Plastic, controls nothing.
    Lite,
}
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub name: String,
    format: wgpu::TextureFormat,
    paint: wgpu::RenderPipeline,
    ring: wgpu::RenderPipeline,
    middle: wgpu::RenderPipeline,
    reduce: wgpu::RenderPipeline,
    line: wgpu::RenderPipeline,
    smooth: wgpu::Sampler,
    tiled: wgpu::Sampler,
    grain: wgpu::TextureView,
    none: wgpu::TextureView,
    pub timed: bool,
}
/// What a board needs on the GPU, made once.
pub struct Ready {
    pub target: wgpu::Texture,
    view: wgpu::TextureView,
    size: [f32; 2],
    draws: Vec<Draw>,
    pub bytes: u64,
    /// The same with one pane's worth of blur textures, reused from pane to pane.
    pub pooled: u64,
}
struct Draw {
    bind: wgpu::BindGroup,
    split: bool,
    passes: Vec<(wgpu::TextureView, wgpu::BindGroup, bool)>,
}
pub fn read_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut r = d.read_info().unwrap();
    let mut b = vec![0; r.output_buffer_size().unwrap()];
    let i = r.next_frame(&mut b).unwrap();
    b.truncate(i.buffer_size());
    if i.color_type == png::ColorType::GrayscaleAlpha {
        b = b.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect();
    }
    (i.width, i.height, b)
}
impl Gpu {
    pub fn new(format: wgpu::TextureFormat, grain: &[u8]) -> Self {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        if let Ok(b) = std::env::var("WGPU_BACKEND") {
            d.backends = wgpu::Backends::from_comma_list(&b);
        }
        let instance = wgpu::Instance::new(d);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("an adapter");
        let info = adapter.get_info();
        let timed = adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        // the limits an OpenGL ES 3.0 device has: no storage buffers, no compute
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: limits,
            required_features: if timed {
                wgpu::Features::TIMESTAMP_QUERY
            } else {
                wgpu::Features::empty()
            },
            ..Default::default()
        }))
        .expect("a device");
        // one layout for the three paint pipelines, so a shape's halves share its bind group
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let tex = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let sam = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let buf = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let shared = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, buf),
                entry(1, tex),
                entry(2, tex),
                entry(3, tex),
                entry(4, sam),
                entry(5, sam),
            ],
        });
        let shared = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&shared)],
            ..Default::default()
        });
        let pipe = |src: &str, vs: &str, fs: &str, strip: bool, blend| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(fs),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: strip.then_some(&shared),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    topology: if strip {
                        wgpu::PrimitiveTopology::TriangleStrip
                    } else {
                        wgpu::PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (m, b) = (include_str!("material.wgsl"), include_str!("blur.wgsl"));
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let (paint, ring, middle) = (
            pipe(m, "vs", "fs", true, over),
            pipe(m, "vs_ring", "fs", true, over),
            pipe(m, "vs_middle", "fs_middle", true, over),
        );
        let (reduce, line) = (
            pipe(b, "vs", "reduce", false, None),
            pipe(b, "vs", "line", false, None),
        );
        let sampler = |mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        let (smooth, tiled) = (
            sampler(wgpu::AddressMode::ClampToEdge),
            sampler(wgpu::AddressMode::Repeat),
        );
        let up = |(w, h, data): (u32, u32, Vec<u8>)| upload(&device, &queue, w, h, &data);
        let grain = up(read_png(grain));
        let none = up((1, 1, vec![0; 4]));
        Self {
            name: format!("{} ({:?})", info.name, info.backend),
            format,
            paint,
            ring,
            middle,
            reduce,
            line,
            smooth,
            tiled,
            grain,
            none,
            timed,
            device,
            queue,
        }
    }
    fn texture(&self, w: u32, h: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | usage,
            view_formats: &[],
        })
    }
    pub fn ready(
        &self,
        board: &Board,
        words: &mut Words,
        scale: f32,
        blur: Blur,
        bends: bool,
    ) -> Ready {
        let (w, h) = (
            (board.size[0] * scale).round() as u32,
            (board.size[1] * scale).round() as u32,
        );
        let target = self.texture(w, h, wgpu::TextureUsages::COPY_SRC);
        let view = target.create_view(&Default::default());
        let each = u64::from(self.format.block_copy_size(None).unwrap());
        let mut out = Ready {
            view,
            target,
            size: [w as f32, h as f32],
            draws: vec![],
            bytes: u64::from(w * h) * each,
            pooled: u64::from(w * h) * each,
        };
        let mut frozen: Option<wgpu::TextureView> = None;
        let mut most = 0;
        for op in &board.ops {
            let mut v = op.v.clone();
            v[7] = [board.size[0], board.size[1], scale, 0.0];
            if !bends {
                v[6] = [0.0; 4];
            }
            let mut passes = vec![];
            let mut blurred = None;
            if op.glass.is_some() && blur == Blur::Lite {
                v[5][2] = 1.0;
                v[5][3] = 1.0;
                v[6] = [0.0; 4];
                if op.name.starts_with("Shell") {
                    v[5][1] = 0.0;
                } else {
                    blurred = Some(
                        frozen
                            .get_or_insert_with(|| self.plastic(board, scale))
                            .clone(),
                    );
                    v[9] = [0.0, 0.0, board.size[0], board.size[1]];
                }
            } else if let Some(g) = &op.glass {
                let before = out.bytes;
                let (view, at) = self.blur(
                    &mut out,
                    &mut passes,
                    op,
                    g.sigma * scale,
                    scale,
                    blur,
                    each,
                );
                v[9] = at;
                most = most.max(out.bytes - before);
                blurred = Some(view);
            }
            let word = op.text.as_ref().map(|_| {
                let (w, h, data) = words.draw(op, scale);
                v[0] = [op.rect[0], op.rect[1], w as f32 / scale, h as f32 / scale];
                v[8] = v[0];
                upload(&self.device, &self.queue, w, h, &data)
            });
            let buffer = self.uniform(&v[..SLOTS]);
            let tex = wgpu::BindingResource::TextureView;
            let bind = self.bind(
                &self.paint,
                &[
                    buffer.as_entire_binding(),
                    tex(blurred.as_ref().unwrap_or(&self.none)),
                    tex(&self.grain),
                    tex(word.as_ref().unwrap_or(&self.none)),
                    wgpu::BindingResource::Sampler(&self.smooth),
                    wgpu::BindingResource::Sampler(&self.tiled),
                ],
            );
            out.draws.push(Draw {
                bind,
                split: op.split && std::env::var_os("S04_WHOLE").is_none(),
                passes,
            });
        }
        out.pooled += most;
        out
    }
    /// The ground alone, drawn once.
    fn plastic(&self, board: &Board, scale: f32) -> wgpu::TextureView {
        let ground = Board {
            name: String::new(),
            size: board.size,
            ops: vec![],
        };
        let mut r = self.ready(&ground, &mut Words::none(), scale, Blur::Own, false);
        let mut v = board.ops[0].v.clone();
        v[7] = [board.size[0], board.size[1], scale, 0.0];
        let u = self.uniform(&v[..SLOTS]);
        let none = || wgpu::BindingResource::TextureView(&self.none);
        let bind = self.bind(
            &self.paint,
            &[
                u.as_entire_binding(),
                none(),
                none(),
                none(),
                wgpu::BindingResource::Sampler(&self.smooth),
                wgpu::BindingResource::Sampler(&self.tiled),
            ],
        );
        r.draws.push(Draw {
            bind,
            split: false,
            passes: vec![],
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.encode(&r, &mut enc);
        self.queue.submit([enc.finish()]);
        r.view
    }
    fn uniform(&self, v: &[[f32; 4]]) -> wgpu::Buffer {
        let bytes: Vec<u8> = v.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: &bytes,
                usage: wgpu::BufferUsages::UNIFORM,
            })
    }
    fn bind(
        &self,
        pipe: &wgpu::RenderPipeline,
        items: &[wgpu::BindingResource],
    ) -> wgpu::BindGroup {
        let entries: Vec<_> = items
            .iter()
            .enumerate()
            .map(|(i, r)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: r.clone(),
            })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipe.get_bind_group_layout(0),
            entries: &entries,
        })
    }
    /// Plans a pane's blur; returns where its result is and which part of the board it covers.
    #[allow(clippy::too_many_arguments)]
    fn blur(
        &self,
        out: &mut Ready,
        passes: &mut Vec<(wgpu::TextureView, wgpu::BindGroup, bool)>,
        op: &Op,
        sigma: f32,
        scale: f32,
        how: Blur,
        each: u64,
    ) -> (wgpu::TextureView, [f32; 4]) {
        let bounds = if how == Blur::Shared {
            [0.0, 0.0, out.size[0], out.size[1]]
        } else {
            op.rect.map(|v| (v * scale).round())
        };
        // reduced until the Gaussian is about six pixels wide
        let factor = if how == Blur::Exact {
            1.0
        } else {
            2f32.powf((sigma / 6.0).log2().floor().max(0.0))
        };
        // the box and the bilinear read widen the result; the Gaussian gives that back
        let small = (sigma * sigma / (factor * factor)
            - if factor > 1.0 {
                1.0 / 12.0 + 1.0 / 6.0
            } else {
                0.0
            })
        .max(0.01)
        .sqrt();
        let (w, h) = ((bounds[2] / factor).ceil(), (bounds[3] / factor).ceil());
        let views: Vec<_> = (0..3)
            .map(|_| {
                self.texture(w as u32, h as u32, wgpu::TextureUsages::empty())
                    .create_view(&Default::default())
            })
            .collect();
        out.bytes += (w * h) as u64 * each * 3;
        let count = (3.0 * small).ceil();
        let own = [0.0, 0.0, w, h];
        for (i, (src, box_, dir, size)) in [
            (&out.view, bounds, [0.0, 0.0], out.size),
            (&views[0], own, [1.0, 0.0], [w, h]),
            (&views[1], own, [0.0, 1.0], [w, h]),
        ]
        .into_iter()
        .enumerate()
        {
            let u = self.uniform(&[
                box_,
                [dir[0], dir[1], small, factor],
                [size[0], size[1], count, 0.0],
            ]);
            let pipe = if i == 0 { &self.reduce } else { &self.line };
            let mut items = vec![
                u.as_entire_binding(),
                wgpu::BindingResource::TextureView(src),
                wgpu::BindingResource::Sampler(&self.smooth),
            ];
            items.truncate(3);
            passes.push((views[i].clone(), self.bind(pipe, &items), i == 0));
        }
        let to = factor / scale;
        (
            views[2].clone(),
            [bounds[0] / scale, bounds[1] / scale, w * to, h * to],
        )
    }
    pub fn encode(&self, r: &Ready, enc: &mut wgpu::CommandEncoder) {
        let mut at = 0;
        let mut first = true;
        while at < r.draws.len() || first {
            if let Some(d) = r.draws.get(at) {
                for (view, bind, reduce) in &d.passes {
                    let mut p = pass(enc, view, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
                    p.set_pipeline(if *reduce { &self.reduce } else { &self.line });
                    p.set_bind_group(0, bind, &[]);
                    p.draw(0..3, 0..1);
                }
            }
            let mut p = pass(
                enc,
                &r.view,
                if first {
                    wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                } else {
                    wgpu::LoadOp::Load
                },
            );
            loop {
                let Some(d) = r.draws.get(at) else { break };
                p.set_bind_group(0, &d.bind, &[]);
                if d.split {
                    p.set_pipeline(&self.ring);
                    p.draw(0..10, 0..1);
                    p.set_pipeline(&self.middle);
                } else {
                    p.set_pipeline(&self.paint);
                }
                p.draw(0..4, 0..1);
                at += 1;
                if r.draws.get(at).is_some_and(|d| !d.passes.is_empty()) {
                    break;
                }
            }
            first = false;
        }
    }
    pub fn read(&self, r: &Ready) -> (u32, u32, Vec<[f32; 3]>) {
        let (w, h) = (r.target.width(), r.target.height());
        let each = self.format.block_copy_size(None).unwrap();
        let row = (w * each).div_ceil(256) * 256;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            r.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            r.target.size(),
        );
        self.queue.submit([enc.finish()]);
        let data = self.map(&buf);
        let mut px = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let i = (y * row + x * each) as usize;
                px.push(std::array::from_fn(|c| {
                    if each == 4 {
                        f32::from(data[i + c])
                    } else {
                        half(u16::from_le_bytes([data[i + c * 2], data[i + c * 2 + 1]])) * 255.0
                    }
                }));
            }
        }
        (w, h, px)
    }
    pub fn map(&self, buf: &wgpu::Buffer) -> Vec<u8> {
        buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        buf.slice(..).get_mapped_range().unwrap().to_vec()
    }
}
fn half(b: u16) -> f32 {
    let (s, e, m) = (b >> 15, i32::from((b >> 10) & 31), f32::from(b & 1023));
    let v = if e == 0 {
        m / 1024.0 * 2f32.powi(-14)
    } else {
        (1.0 + m / 1024.0) * 2f32.powi(e - 15)
    };
    if s == 1 { -v } else { v }
}
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    w: u32,
    h: u32,
    data: &[u8],
) -> wgpu::TextureView {
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            Default::default(),
            data,
        )
        .create_view(&Default::default())
}
fn pass<'a>(
    enc: &'a mut wgpu::CommandEncoder,
    view: &'a wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}
