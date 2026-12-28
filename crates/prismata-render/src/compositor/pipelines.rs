//! The shaders, and what they are bound to.
#![allow(
    clippy::default_trait_access,
    reason = "a descriptor of wgpu's names each of its own parts already"
)]

use std::num::NonZeroU64;

use wgpu::util::DeviceExt;
use wgpu::{
    AddressMode, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout,
    BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType, BlendState,
    Buffer, BufferBinding, BufferBindingType, ColorTargetState, ColorWrites, Device, Extent3d,
    FilterMode, FragmentState, PipelineLayoutDescriptor, PrimitiveState, PrimitiveTopology, Queue,
    RenderPipeline, RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor,
    ShaderModuleDescriptor, ShaderSource, ShaderStages, Texture, TextureDescriptor,
    TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView,
    TextureViewDimension, VertexState,
};

pub(super) struct Pipelines {
    plates: BindGroupLayout,
    pictures: BindGroupLayout,
    /// All of a plate at once.
    pub(super) plate: RenderPipeline,
    /// All but its plain middle.
    pub(super) ring: RenderPipeline,
    pub(super) middle: RenderPipeline,
    /// The outer shadows by themselves.
    pub(super) shade: RenderPipeline,
    pub(super) reduce: RenderPipeline,
    pub(super) line: RenderPipeline,
    pub(super) lay: RenderPipeline,
    pub(super) words: RenderPipeline,
    smooth: Sampler,
    tiled: Sampler,
    bytes: Option<NonZeroU64>,
}

/// What one pipeline is, besides its layout.
struct Shape {
    source: &'static str,
    vertex: &'static str,
    fragment: &'static str,
    strip: bool,
    blend: Option<BlendState>,
}

impl Pipelines {
    pub(super) fn new(device: &Device, format: TextureFormat, bytes: u64) -> Self {
        let bytes = NonZeroU64::new(bytes);
        let entry = |binding, ty| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let numbers = BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: None,
        };
        let picture = BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: true },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        };
        let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
        let layout = |entries: &[BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: None,
                entries,
            })
        };
        let plates = layout(&[
            entry(0, numbers),
            entry(1, picture),
            entry(2, picture),
            entry(3, sampler),
            entry(4, sampler),
            entry(5, picture),
        ]);
        let pictures = layout(&[entry(0, numbers), entry(1, picture), entry(2, sampler)]);
        let make = |on: &BindGroupLayout, shape: Shape| pipeline(device, format, on, &shape);
        let plate = |vertex, fragment| Shape {
            source: include_str!("plate.wgsl"),
            vertex,
            fragment,
            strip: true,
            blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        };
        let whole = |fragment, blend| Shape {
            source: include_str!("blur.wgsl"),
            vertex: "vs",
            fragment,
            strip: false,
            blend,
        };
        let reads = |mode| {
            device.create_sampler(&SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            })
        };
        Self {
            plate: make(&plates, plate("vs", "fs")),
            ring: make(&plates, plate("vs_ring", "fs")),
            middle: make(&plates, plate("vs_middle", "fs_middle")),
            shade: make(
                &plates,
                Shape {
                    blend: None,
                    ..plate("vs", "fs_shade")
                },
            ),
            reduce: make(&pictures, whole("reduce", None)),
            line: make(&pictures, whole("line", None)),
            lay: make(
                &pictures,
                whole("lay", Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
            ),
            words: make(
                &pictures,
                whole("words", Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
            ),
            smooth: reads(AddressMode::ClampToEdge),
            tiled: reads(AddressMode::Repeat),
            plates,
            pictures,
            bytes,
        }
    }

    fn numbers<'a>(&self, buffer: &'a Buffer) -> BindingResource<'a> {
        BindingResource::Buffer(BufferBinding {
            buffer,
            offset: 0,
            size: self.bytes,
        })
    }

    pub(super) fn plate_group(
        &self,
        device: &Device,
        buffer: &Buffer,
        behind: &TextureView,
        grain: &TextureView,
        shade: &TextureView,
    ) -> BindGroup {
        group(
            device,
            &self.plates,
            &[
                self.numbers(buffer),
                BindingResource::TextureView(behind),
                BindingResource::TextureView(grain),
                BindingResource::Sampler(&self.smooth),
                BindingResource::Sampler(&self.tiled),
                BindingResource::TextureView(shade),
            ],
        )
    }

    pub(super) fn picture_group(
        &self,
        device: &Device,
        buffer: &Buffer,
        picture: &TextureView,
    ) -> BindGroup {
        group(
            device,
            &self.pictures,
            &[
                self.numbers(buffer),
                BindingResource::TextureView(picture),
                BindingResource::Sampler(&self.smooth),
            ],
        )
    }
}

fn group(device: &Device, layout: &BindGroupLayout, all: &[BindingResource<'_>]) -> BindGroup {
    let entries: Vec<_> = (0..)
        .zip(all)
        .map(|(binding, resource)| BindGroupEntry {
            binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

fn pipeline(
    device: &Device,
    format: TextureFormat,
    on: &BindGroupLayout,
    shape: &Shape,
) -> RenderPipeline {
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(on)],
        ..Default::default()
    });
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some(shape.fragment),
        source: ShaderSource::Wgsl(shape.source.into()),
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(shape.fragment),
        layout: Some(&layout),
        vertex: VertexState {
            module: &module,
            entry_point: Some(shape.vertex),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: PrimitiveState {
            topology: if shape.strip {
                PrimitiveTopology::TriangleStrip
            } else {
                PrimitiveTopology::TriangleList
            },
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some(shape.fragment),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format,
                blend: shape.blend,
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// A square picture of four bytes a pixel.
pub(super) fn upload(device: &Device, queue: &Queue, side: u32, data: &[u8]) -> Texture {
    device.create_texture_with_data(
        queue,
        &TextureDescriptor {
            label: None,
            size: Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        data,
    )
}
